import { useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { EmptyState } from "@/components/EmptyState";
import { ipc } from "@/lib/ipc";
import { useActiveRuns, useRunner } from "@/lib/runnerStore";
import type { AppError, Project, ProcessRun } from "@/lib/types";
import { EnvironmentCard } from "./EnvironmentCard";
import { CommandsPanel } from "./CommandsPanel";
import { ProfilesPanel } from "./ProfilesPanel";
import { HistoryPanel } from "./HistoryPanel";
import { StackPanel } from "./StackPanel";
import { GitPanel } from "./GitPanel";
import { DeploymentsPanel } from "./DeploymentsPanel";
import { Console, RunStatus } from "./Console";
import { RunDialog, type RunRequest } from "./RunDialog";

type Section =
  | "commands"
  | "profiles"
  | "history"
  | "stack"
  | "git"
  | "deploys";
const SECTIONS: { key: Section; label: string }[] = [
  { key: "commands", label: "Commandes" },
  { key: "profiles", label: "Profils" },
  { key: "history", label: "Historique" },
  { key: "stack", label: "Stack" },
  { key: "git", label: "Git" },
  { key: "deploys", label: "Déploiements" },
];

/** Project control panel for developers: what the project is, how it runs, what is running. */
export function DevTab({ project }: { project: Project }) {
  const [section, setSection] = useState<Section>("commands");
  const [request, setRequest] = useState<RunRequest | null>(null);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const runs = useRunner((s) => s.runs);
  const active = useActiveRuns(project.id);
  const {
    data: env,
    error,
    isLoading,
  } = useQuery({
    queryKey: ["devenv", project.id],
    queryFn: () => ipc.devDetect(project.id),
    enabled: project.rootExists,
  });

  if (!project.rootExists) {
    return (
      <EmptyState title="Dossier introuvable">
        Reliez le projet à son dossier pour analyser son environnement.
      </EmptyState>
    );
  }
  if (error)
    return (
      <EmptyState title="Analyse impossible">
        {(error as unknown as AppError).message}
      </EmptyState>
    );
  if (isLoading || !env) return <div className="spinner spinner--page" />;

  const select = (run: ProcessRun) => {
    useRunner.getState().upsert(runs[run.id] ?? run);
    setSelectedId(run.id);
  };
  const selected =
    (selectedId && runs[selectedId]) || active[active.length - 1] || null;

  return (
    <div className="dev-tab">
      <EnvironmentCard projectId={project.id} env={env} />
      <div className="dev-grid">
        <section className="dev-side glass">
          <div
            className="segmented dev-side__nav"
            role="tablist"
            aria-label="Outils de développement"
          >
            {SECTIONS.map((s) => (
              <button
                key={s.key}
                role="tab"
                aria-selected={section === s.key}
                className={section === s.key ? "on" : ""}
                onClick={() => setSection(s.key)}
              >
                {s.label}
              </button>
            ))}
          </div>
          <div className="dev-side__body">
            {section === "commands" && (
              <CommandsPanel
                env={env}
                active={active}
                onRun={setRequest}
                onSelect={select}
              />
            )}
            {section === "profiles" && (
              <ProfilesPanel
                projectId={project.id}
                env={env}
                onShowRun={(id) => setSelectedId(id)}
              />
            )}
            {section === "history" && (
              <HistoryPanel
                projectId={project.id}
                selected={selected?.id ?? null}
                onSelect={select}
              />
            )}
            {section === "git" && <GitPanel projectId={project.id} />}
            {section === "deploys" && (
              <DeploymentsPanel projectId={project.id} />
            )}
            {section === "stack" && (
              <StackPanel projectId={project.id} env={env} />
            )}
          </div>
        </section>
        <div className="dev-main">
          {active.length > 1 && (
            <div
              className="run-chips"
              role="tablist"
              aria-label="Processus en cours"
            >
              {active.map((r) => (
                <button
                  key={r.id}
                  role="tab"
                  aria-selected={selected?.id === r.id}
                  className={`run-chip ${selected?.id === r.id ? "run-chip--on" : ""}`}
                  onClick={() => setSelectedId(r.id)}
                >
                  <RunStatus run={r} />
                  <span className="truncate">{r.name}</span>
                </button>
              ))}
            </div>
          )}
          <Console
            run={selected}
            onRerun={(r) =>
              setRequest({
                name: r.name,
                command: r.command,
                cwd: r.cwd,
                kind: r.kind,
                outputDir: r.outputDir,
                port: r.port,
                source: "relance",
              })
            }
          />
        </div>
      </div>
      <RunDialog
        projectId={project.id}
        request={request}
        onClose={() => setRequest(null)}
        onStarted={(r) => setSelectedId(r.id)}
      />
    </div>
  );
}
