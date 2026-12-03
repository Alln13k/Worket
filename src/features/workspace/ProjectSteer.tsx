// Overview header: where the project stands, and what needs attention.
import { useState } from "react";
import { ipc } from "@/lib/ipc";
import { useInvalidateProject, useTasks } from "@/lib/queries";
import {
  daysUntil,
  groupMyWork,
  PRIORITY_LABELS,
  progressPct,
  projectHealth,
} from "@/lib/tasks";
import type { AppError, Priority, Project } from "@/lib/types";
import { toast } from "@/app/store";
import { TaskRow } from "@/features/tasks/TaskRow";
import { TaskDetail } from "@/features/tasks/TaskDetail";
import { useTaskActions } from "@/features/tasks/useTaskActions";

export function ProjectSteer({
  project,
  onAllTasks,
}: {
  project: Project;
  onAllTasks: () => void;
}) {
  const invalidate = useInvalidateProject();
  const actions = useTaskActions();
  const [open, setOpen] = useState<string | null>(null);
  const { data: tasks = [] } = useTasks({ projectId: project.id });
  const health = projectHealth(project);
  const pct = progressPct(project.tasksDone, project.tasksTotal);
  const attention = groupMyWork(tasks)
    .flatMap((g) => g.tasks)
    .slice(0, 5);

  const save = (fn: () => Promise<unknown>) =>
    fn()
      .then(() => invalidate(project.id))
      .catch((e) => toast.error(e as AppError));

  const left = project.deadline ? daysUntil(project.deadline) : null;

  return (
    <section className="panel glass">
      <div className="steer">
        <div className="steer__cell">
          <span className="steer__label">Avancement</span>
          <span className="steer__value">
            {project.tasksTotal ? `${pct} %` : "—"}
          </span>
          <div className="progress" aria-hidden>
            <span style={{ width: `${pct}%` }} />
          </div>
        </div>
        <div className="steer__cell">
          <span className="steer__label">État</span>
          <span className={`health health--${health.level}`}>
            {health.label}
          </span>
          <span className="faint" style={{ fontSize: "var(--fs-xs)" }}>
            {project.tasksTotal
              ? `${project.tasksDone} ${project.tasksDone > 1 ? "tâches terminées" : "tâche terminée"} sur ${project.tasksTotal}`
              : "Aucune tâche pour l'instant"}
          </span>
        </div>
        <label className="steer__cell">
          <span className="steer__label">Priorité</span>
          <select
            className="select"
            value={project.priority}
            onChange={(e) =>
              save(() =>
                ipc.projectSetPriority(project.id, e.target.value as Priority),
              )
            }
          >
            {(Object.keys(PRIORITY_LABELS) as Priority[]).map((p) => (
              <option key={p} value={p}>
                {PRIORITY_LABELS[p]}
              </option>
            ))}
          </select>
        </label>
        <label className="steer__cell">
          <span className="steer__label">
            Échéance
            {left !== null &&
              (left < 0
                ? ` · dépassée de ${-left} j`
                : left === 0
                  ? " · aujourd'hui"
                  : ` · dans ${left} j`)}
          </span>
          <input
            className="input"
            type="date"
            value={project.deadline ?? ""}
            onChange={(e) =>
              save(() =>
                ipc.projectSetDeadline(project.id, e.target.value || null),
              )
            }
          />
        </label>
      </div>

      {attention.length > 0 && (
        <>
          <div className="panel__head" style={{ marginTop: "var(--s-5)" }}>
            <h3>À traiter</h3>
            <button className="link" onClick={onAllTasks}>
              Toutes les tâches
            </button>
          </div>
          <div className="task-list">
            {attention.map((t) => (
              <TaskRow
                key={t.id}
                task={t}
                compact
                onToggle={actions.toggleDone}
                onOpen={(x) => setOpen(x.id)}
              />
            ))}
          </div>
        </>
      )}
      <TaskDetail taskId={open} onClose={() => setOpen(null)} />
    </section>
  );
}
