import { useEffect, useLayoutEffect, useRef, useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import {
  Bot,
  Copy,
  ExternalLink,
  FolderOpen,
  ListPlus,
  RotateCw,
  Square,
  TerminalSquare,
} from "lucide-react";
import { Button, IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { ipc } from "@/lib/ipc";
import { useRunner } from "@/lib/runnerStore";
import { failurePrompt, RUN_STATUS_LABELS, runDuration } from "@/lib/devenv";
import { formatDuration } from "@/lib/format";
import type { AppError, ProcessRun, RunLine } from "@/lib/types";
import { toast, useUi } from "@/app/store";
import { useInvalidateTasks } from "@/lib/queries";

const EMPTY: RunLine[] = [];

export function RunStatus({ run }: { run: ProcessRun }) {
  return (
    <span className={`run-status run-status--${run.status}`}>
      <span className="run-status__dot" />
      {RUN_STATUS_LABELS[run.status]}
      {run.status === "failed" && run.exitCode !== null
        ? ` (${run.exitCode})`
        : ""}
    </span>
  );
}

/** Live output of one run, with the actions that make sense for its state. */
export function Console({
  run,
  onRerun,
}: {
  run: ProcessRun | null;
  onRerun?: (run: ProcessRun) => void;
}) {
  const lines = useRunner((s) => (run ? (s.lines[run.id] ?? EMPTY) : EMPTY));
  const loadOutput = useRunner((s) => s.loadOutput);
  const invalidateTasks = useInvalidateTasks();
  const bodyRef = useRef<HTMLDivElement>(null);
  const [follow, setFollow] = useState(true);
  const [, tick] = useState(0);

  useEffect(() => {
    if (run) loadOutput(run.id);
    setFollow(true);
  }, [run?.id, loadOutput]); // eslint-disable-line react-hooks/exhaustive-deps

  useEffect(() => {
    if (run?.status !== "running") return;
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, [run?.status]);

  useLayoutEffect(() => {
    const el = bodyRef.current;
    if (el && follow) el.scrollTop = el.scrollHeight;
  }, [lines.length, follow]);

  if (!run) {
    return (
      <section className="console console--empty glass">
        <EmptyState icon={<TerminalSquare />} title="Aucune sortie à afficher">
          Lancez une commande ou un profil : sa sortie apparaît ici en direct.
        </EmptyState>
      </section>
    );
  }

  const copy = () =>
    navigator.clipboard
      .writeText(lines.map((l) => l.text).join("\n"))
      .then(() => toast.success("Sortie copiée"))
      .catch(() => toast.error("Impossible de copier"));

  const makeTask = async () => {
    const tail = lines
      .slice(-30)
      .map((l) => l.text)
      .join("\n");
    try {
      await ipc.taskCreate({
        projectId: run.projectId,
        title: `Corriger l'échec de « ${run.name} »`,
        notes: `Commande : \`${run.command}\`\nCode de sortie : ${run.exitCode ?? "aucun"}\n\n\`\`\`\n${tail}\n\`\`\``,
        priority: "high",
        tags: ["échec"],
      });
      invalidateTasks();
      toast.success("Tâche créée");
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const url = run.port ? `http://localhost:${run.port}` : null;
  return (
    <section className="console glass">
      <header className="console__head">
        <div className="console__title">
          <RunStatus run={run} />
          <strong className="truncate">{run.name}</strong>
          <span className="faint">
            {formatDuration(runDuration(run)) || "0 s"}
          </span>
        </div>
        <div className="console__actions">
          {url && run.status === "running" && (
            <Button
              size="sm"
              variant="ghost"
              icon={<ExternalLink />}
              onClick={() => openUrl(url).catch(() => {})}
            >
              localhost:{run.port}
            </Button>
          )}
          {run.status === "running" ? (
            <Button
              size="sm"
              icon={<Square />}
              onClick={() =>
                ipc.runStop(run.id).catch((e) => toast.error(e as AppError))
              }
            >
              Arrêter
            </Button>
          ) : (
            onRerun && (
              <Button
                size="sm"
                icon={<RotateCw />}
                onClick={() => onRerun(run)}
              >
                Relancer
              </Button>
            )
          )}
          {run.outputDir && run.status === "exited" && (
            <IconButton
              size="sm"
              label="Ouvrir le dossier de sortie"
              onClick={() =>
                ipc
                  .revealInExplorer(run.projectId, run.outputDir)
                  .catch((e) => toast.error(e as AppError))
              }
            >
              <FolderOpen />
            </IconButton>
          )}
          <IconButton size="sm" label="Copier la sortie" onClick={copy}>
            <Copy />
          </IconButton>
        </div>
      </header>
      <code className="console__cmd truncate" title={run.command}>
        {run.cwd ? `${run.cwd} › ` : ""}
        {run.command}
      </code>
      <div
        ref={bodyRef}
        className="console__body"
        role="log"
        aria-live="off"
        onScroll={(e) => {
          const el = e.currentTarget;
          setFollow(el.scrollHeight - el.scrollTop - el.clientHeight < 24);
        }}
      >
        {lines.length === 0 ? (
          <span className="faint">
            {run.status === "running"
              ? "En attente de sortie…"
              : "Aucune sortie enregistrée."}
          </span>
        ) : (
          lines.map((l, i) => (
            <div
              key={i}
              className={
                l.err ? "console__line console__line--err" : "console__line"
              }
            >
              {l.text || " "}
            </div>
          ))
        )}
      </div>
      {run.status === "failed" && (
        <footer className="console__foot">
          <span>
            Échec{run.exitCode !== null ? ` avec le code ${run.exitCode}` : ""}
            {run.restarts > 0
              ? ` après ${run.restarts} relance${run.restarts > 1 ? "s" : ""}`
              : ""}
            .
          </span>
          <div>
            <Button
              size="sm"
              variant="ghost"
              icon={<Bot />}
              onClick={() =>
                useUi.getState().askAssistant(failurePrompt(run, lines))
              }
            >
              Analyser avec l'assistant
            </Button>
            <Button
              size="sm"
              variant="ghost"
              icon={<ListPlus />}
              onClick={makeTask}
            >
              Créer une tâche
            </Button>
          </div>
        </footer>
      )}
    </section>
  );
}
