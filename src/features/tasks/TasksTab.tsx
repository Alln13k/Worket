// Project tab: tasks as a list or a board, with quick add.
import { useEffect, useState, type MouseEvent } from "react";
import { ArrowRight, CheckSquare, Pencil, Trash2 } from "lucide-react";
import { useTasks } from "@/lib/queries";
import { progressPct, TASK_STATUS_LABELS } from "@/lib/tasks";
import type { Project, Task, TaskStatus } from "@/lib/types";
import { EmptyState } from "@/components/EmptyState";
import { useMenu } from "@/components/Menu";
import { TaskRow } from "./TaskRow";
import { TaskBoard } from "./TaskBoard";
import { TaskDetail } from "./TaskDetail";
import { QuickAdd } from "./QuickAdd";
import { useTaskActions } from "./useTaskActions";

type View = "list" | "board";
const VIEW_KEY = "worket.tasks.view";

function savedView(): View {
  try {
    return localStorage.getItem(VIEW_KEY) === "board" ? "board" : "list";
  } catch {
    return "list";
  }
}

export function TasksTab({ project }: { project: Project }) {
  const [view, setView] = useState<View>(savedView);
  const [showDone, setShowDone] = useState(false);
  const [open, setOpen] = useState<string | null>(null);
  const { data: tasks = [], isLoading } = useTasks({
    projectId: project.id,
    includeDone: view === "board" || showDone,
  });
  const actions = useTaskActions();
  const menu = useMenu();

  useEffect(() => {
    try {
      localStorage.setItem(VIEW_KEY, view);
    } catch {
      /* per-viewer convenience only */
    }
  }, [view]);

  const rowMenu = (e: MouseEvent, t: Task) =>
    menu.open(e, [
      { label: "Ouvrir", icon: <Pencil />, onSelect: () => setOpen(t.id) },
      "separator",
      ...(["todo", "doing", "done"] as TaskStatus[])
        .filter((s) => s !== t.status)
        .map((s) => ({
          label: `Vers « ${TASK_STATUS_LABELS[s]} »`,
          icon: <ArrowRight />,
          onSelect: () => actions.setStatus(t, s),
        })),
      "separator",
      {
        label: "Supprimer",
        icon: <Trash2 />,
        danger: true,
        onSelect: () => actions.remove(t),
      },
    ]);

  const pct = progressPct(project.tasksDone, project.tasksTotal);

  return (
    <div className="tasks-tab">
      <div className="tasks-tab__bar">
        <div className="segmented" role="radiogroup" aria-label="Affichage">
          <button
            type="button"
            role="radio"
            aria-checked={view === "list"}
            className={view === "list" ? "on" : ""}
            onClick={() => setView("list")}
          >
            Liste
          </button>
          <button
            type="button"
            role="radio"
            aria-checked={view === "board"}
            className={view === "board" ? "on" : ""}
            onClick={() => setView("board")}
          >
            Tableau
          </button>
        </div>
        {project.tasksTotal > 0 && (
          <div
            className="tasks-progress"
            title={`${project.tasksDone} terminées sur ${project.tasksTotal}`}
          >
            <div className="progress">
              <span style={{ width: `${pct}%` }} />
            </div>
            <span>{pct} %</span>
          </div>
        )}
        {view === "list" && (
          <label className="toggle-inline">
            <input
              type="checkbox"
              checked={showDone}
              onChange={(e) => setShowDone(e.target.checked)}
            />
            Afficher les terminées
          </label>
        )}
      </div>

      <QuickAdd
        projectId={project.id}
        placeholder="Ajouter une tâche à ce projet"
      />

      {isLoading ? (
        <div className="spinner" />
      ) : tasks.length === 0 && view === "list" ? (
        <EmptyState icon={<CheckSquare />} title="Aucune tâche ouverte">
          Écrivez une tâche ci-dessus. Ajoutez « demain » ou « !haute » à la fin
          pour fixer l'échéance ou la priorité.
        </EmptyState>
      ) : view === "list" ? (
        <div className="task-list glass glass--thin">
          {tasks.map((t) => (
            <TaskRow
              key={t.id}
              task={t}
              onToggle={actions.toggleDone}
              onOpen={(x) => setOpen(x.id)}
              onMenu={rowMenu}
            />
          ))}
        </div>
      ) : (
        <TaskBoard tasks={tasks} onOpen={(t) => setOpen(t.id)} />
      )}

      <TaskDetail taskId={open} onClose={() => setOpen(null)} />
      {menu.element}
    </div>
  );
}
