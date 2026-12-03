import { useEffect, useState } from "react";
import { useNavigate } from "react-router-dom";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Activity, ExternalLink, Square, SquareStack } from "lucide-react";
import { Button, IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { ipc } from "@/lib/ipc";
import { useProjects } from "@/lib/queries";
import { useRunner } from "@/lib/runnerStore";
import { runDuration } from "@/lib/devenv";
import { formatDuration } from "@/lib/format";
import type { AppError, ProcessRun } from "@/lib/types";
import { confirm, toast } from "@/app/store";
import { RunStatus } from "./Console";

/** Everything Worket started, across all projects. Only Worket's own processes are listed and stopped. */
export function ProcessesPage() {
  const runs = useRunner((s) => s.runs);
  const profiles = useRunner((s) => s.profiles);
  const { data: projects = [] } = useProjects();
  const navigate = useNavigate();
  const [, tick] = useState(0);
  useEffect(() => {
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, []);

  const all = Object.values(runs).sort((a, b) =>
    b.startedAt.localeCompare(a.startedAt),
  );
  const live = all.filter((r) => r.status === "running");
  const ended = all.filter((r) => r.status !== "running").slice(0, 20);
  const liveProfiles = Object.values(profiles).filter(
    (p) => p.status === "running" || p.status === "starting",
  );
  const project = (id: string) => projects.find((p) => p.id === id);

  const stop = (r: ProcessRun) =>
    ipc.runStop(r.id).catch((e) => toast.error(e as AppError));
  const stopAll = async () => {
    const ok = await confirm({
      title: "Tout arrêter ?",
      message: `${live.length} processus lancé${live.length > 1 ? "s" : ""} par Worket ${live.length > 1 ? "vont" : "va"} être arrêté${live.length > 1 ? "s" : ""}. Les autres programmes de votre PC ne sont pas touchés.`,
      confirmLabel: "Tout arrêter",
      danger: true,
    });
    if (!ok) return;
    await Promise.all([
      ...liveProfiles.map((p) => ipc.profileStop(p.profileId).catch(() => {})),
      ...live.map((r) => ipc.runStop(r.id).catch(() => {})),
    ]);
  };

  const row = (r: ProcessRun) => {
    const p = project(r.projectId);
    return (
      <div key={r.id} className="proc-row">
        <button
          className="proc-row__main"
          onClick={() => navigate(`/projects/${r.projectId}?tab=dev`)}
        >
          {p && <ProjectGlyph project={p} size="sm" />}
          <span className="proc-row__text">
            <span className="proc-row__title">
              <strong>{r.name}</strong>
              <span className="faint">{p?.name ?? "Projet supprimé"}</span>
            </span>
            <code className="faint">{r.command}</code>
          </span>
        </button>
        <RunStatus run={r} />
        <span className="faint proc-row__time">
          {formatDuration(runDuration(r))}
        </span>
        {r.status === "running" && r.port && (
          <IconButton
            label={`Ouvrir localhost:${r.port}`}
            onClick={() =>
              openUrl(`http://localhost:${r.port}`).catch(() => {})
            }
          >
            <ExternalLink />
          </IconButton>
        )}
        {r.status === "running" && (
          <Button size="sm" icon={<Square />} onClick={() => stop(r)}>
            Arrêter
          </Button>
        )}
      </div>
    );
  };

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>Processus</h1>
          <p>
            Les commandes lancées depuis Worket, tous projets confondus. Worket
            n'arrête jamais un programme qu'il n'a pas lancé.
          </p>
        </div>
        {live.length > 0 && (
          <Button variant="danger" icon={<SquareStack />} onClick={stopAll}>
            Tout arrêter
          </Button>
        )}
      </div>

      {all.length === 0 ? (
        <section className="panel glass">
          <EmptyState icon={<Activity />} title="Rien ne tourne">
            Lancez une commande depuis l'onglet Développement d'un projet : elle
            apparaîtra ici.
          </EmptyState>
        </section>
      ) : (
        <>
          <section className="panel glass proc-list">
            <h3>En cours · {live.length}</h3>
            {live.length === 0 ? (
              <p className="faint">Aucun processus actif.</p>
            ) : (
              live.map(row)
            )}
          </section>
          {ended.length > 0 && (
            <section className="panel glass proc-list">
              <h3>Terminés depuis l'ouverture de Worket</h3>
              {ended.map(row)}
            </section>
          )}
        </>
      )}
    </div>
  );
}
