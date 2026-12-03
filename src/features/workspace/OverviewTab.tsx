import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { FileText, Plus, Trash2 } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useInvalidateProject } from "@/lib/queries";
import { activityLabel, dirName, fileName, relativeTime } from "@/lib/format";
import { IconButton } from "@/components/Button";
import type { AppError, Objective, Project } from "@/lib/types";
import { toast } from "@/app/store";
import { ProjectSteer } from "./ProjectSteer";

type Tab =
  | "overview"
  | "tasks"
  | "dev"
  | "files"
  | "notes"
  | "resources"
  | "activity"
  | "dna"
  | "sessions";

export function OverviewTab({
  project,
  onOpenFile,
  onTab,
}: {
  project: Project;
  onOpenFile: (p: string) => void;
  onTab: (t: Tab) => void;
}) {
  const { data: r } = useQuery({
    queryKey: qk.resume(project.id),
    queryFn: () => ipc.resumeSummary(project.id),
  });
  return (
    <div className="overview">
      <div className="overview__main">
        {project.description && (
          <p className="overview__desc">{project.description}</p>
        )}
        {(project.tags.length > 0 || project.category) && (
          <div className="tag-row">
            {project.category && (
              <span className="tag tag--cat">{project.category}</span>
            )}
            {project.tags.map((t) => (
              <span key={t} className="tag">
                #{t}
              </span>
            ))}
          </div>
        )}
        <ProjectSteer project={project} onAllTasks={() => onTab("tasks")} />
        <Objectives projectId={project.id} />
        {r?.nextAction && (
          <section className="panel glass">
            <h3>Prochaine étape</h3>
            <p>{r.nextAction}</p>
          </section>
        )}
      </div>
      <aside className="overview__side">
        <section className="panel glass">
          <div className="panel__head">
            <h3>Fichiers récents</h3>
            <button className="link" onClick={() => onTab("files")}>
              Tous les fichiers
            </button>
          </div>
          {r?.recentFiles.length ? (
            r.recentFiles.slice(0, 8).map((f) => (
              <button
                key={f.path}
                className="resume-file"
                onClick={() => onOpenFile(f.path)}
              >
                <FileText />
                <span className="resume-file__name truncate">
                  {fileName(f.path)}
                </span>
                <span className="resume-file__dir mono truncate">
                  {dirName(f.path)}
                </span>
                <span className="faint">{relativeTime(f.openedAt)}</span>
              </button>
            ))
          ) : (
            <p className="faint">
              Les fichiers que vous ouvrez depuis Worket apparaîtront ici.
            </p>
          )}
        </section>
        <section className="panel glass">
          <div className="panel__head">
            <h3>Dernière activité</h3>
            <button className="link" onClick={() => onTab("activity")}>
              Historique
            </button>
          </div>
          {r?.changes.length ? (
            r.changes.slice(0, 8).map((e) => (
              <div key={e.id} className="resume-line">
                <span className="truncate">{activityLabel(e)}</span>
                <span className="faint">{relativeTime(e.createdAt)}</span>
              </div>
            ))
          ) : (
            <p className="faint">Rien d'enregistré pour l'instant.</p>
          )}
        </section>
      </aside>
    </div>
  );
}

function Objectives({ projectId }: { projectId: string }) {
  const qc = useQueryClient();
  const invalidate = useInvalidateProject();
  const { data: list = [] } = useQuery({
    queryKey: qk.objectives(projectId),
    queryFn: () => ipc.objectiveList(projectId),
  });
  const [draft, setDraft] = useState("");
  const refresh = () => {
    qc.invalidateQueries({ queryKey: qk.objectives(projectId) });
    invalidate(projectId);
  };
  const run = (p: Promise<unknown>) =>
    p.then(refresh).catch((e) => toast.error(e as AppError));
  const open = list.filter((o) => !o.done);
  const done = list.filter((o) => o.done);

  return (
    <section className="panel glass objectives">
      <div className="panel__head">
        <h3>Objectifs</h3>
        {list.length > 0 && (
          <span className="faint">
            {done.length} sur {list.length}
          </span>
        )}
      </div>
      {list.length > 0 && (
        <div className="progress" aria-hidden="true">
          <span style={{ width: `${(done.length / list.length) * 100}%` }} />
        </div>
      )}
      <div className="check-list">
        {[...open, ...done].map((o) => (
          <ObjectiveRow key={o.id} o={o} run={run} />
        ))}
      </div>
      <form
        className="objective-add"
        onSubmit={(e) => {
          e.preventDefault();
          if (!draft.trim()) return;
          run(ipc.objectiveAdd(projectId, draft.trim()));
          setDraft("");
        }}
      >
        <Plus />
        <input
          className="input--bare"
          placeholder="Ajouter un objectif"
          value={draft}
          onChange={(e) => setDraft(e.target.value)}
        />
      </form>
    </section>
  );
}

function ObjectiveRow({
  o,
  run,
}: {
  o: Objective;
  run: (p: Promise<unknown>) => void;
}) {
  const [title, setTitle] = useState(o.title);
  return (
    <div className={`check-row objective ${o.done ? "objective--done" : ""}`}>
      <input
        type="checkbox"
        className="check"
        checked={o.done}
        onChange={(e) => run(ipc.objectiveToggle(o.id, e.target.checked))}
        aria-label={o.title}
      />
      <input
        className="input--bare objective__title"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
        onBlur={() =>
          title.trim() &&
          title !== o.title &&
          run(ipc.objectiveRename(o.id, title.trim()))
        }
        onKeyDown={(e) => e.key === "Enter" && e.currentTarget.blur()}
      />
      <IconButton
        size="sm"
        label="Supprimer l'objectif"
        className="objective__del"
        onClick={() => run(ipc.objectiveRemove(o.id))}
      >
        <Trash2 />
      </IconButton>
    </div>
  );
}
