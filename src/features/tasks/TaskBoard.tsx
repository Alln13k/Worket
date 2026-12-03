// Kanban: three columns. Drag a card, or use its menu (works without a mouse).
import { useState, type DragEvent, type MouseEvent } from "react";
import { ArrowRight, Pencil, Trash2 } from "lucide-react";
import { TASK_STATUS_LABELS } from "@/lib/tasks";
import type { Task, TaskStatus } from "@/lib/types";
import { useMenu } from "@/components/Menu";
import { TaskCheck, TaskMeta } from "./TaskRow";
import { useTaskActions } from "./useTaskActions";

const COLUMNS: TaskStatus[] = ["todo", "doing", "done"];
const MIME = "application/x-worket-task";

export function TaskBoard({
  tasks,
  onOpen,
}: {
  tasks: Task[];
  onOpen: (t: Task) => void;
}) {
  const actions = useTaskActions();
  const menu = useMenu();
  const [dragging, setDragging] = useState<string | null>(null);
  const [over, setOver] = useState<{
    col: TaskStatus;
    before: string | null;
  } | null>(null);

  const drop = (e: DragEvent, col: TaskStatus, before: string | null) => {
    e.preventDefault();
    e.stopPropagation();
    const id = e.dataTransfer.getData(MIME);
    setDragging(null);
    setOver(null);
    const t = tasks.find((x) => x.id === id);
    if (t && before !== t.id) actions.move(t, col, before);
  };

  const openMenu = (e: MouseEvent | HTMLElement, t: Task) =>
    menu.open(e, [
      { label: "Ouvrir", icon: <Pencil />, onSelect: () => onOpen(t) },
      "separator",
      ...COLUMNS.filter((c) => c !== t.status).map((c) => ({
        label: `Vers « ${TASK_STATUS_LABELS[c]} »`,
        icon: <ArrowRight />,
        onSelect: () => actions.move(t, c, null),
      })),
      "separator",
      {
        label: "Supprimer",
        icon: <Trash2 />,
        danger: true,
        onSelect: () => actions.remove(t),
      },
    ]);

  return (
    <div className="board">
      {COLUMNS.map((col) => {
        const items = tasks.filter((t) => t.status === col);
        return (
          <section
            key={col}
            className={`board__col ${over?.col === col && !over.before ? "board__col--over" : ""}`}
            aria-label={TASK_STATUS_LABELS[col]}
            onDragOver={(e) => {
              if (!dragging) return;
              e.preventDefault();
              setOver({ col, before: null });
            }}
            onDragLeave={(e) => {
              if (!e.currentTarget.contains(e.relatedTarget as Node))
                setOver(null);
            }}
            onDrop={(e) => drop(e, col, null)}
          >
            <header className="board__head">
              <span className={`board__dot board__dot--${col}`} />
              {TASK_STATUS_LABELS[col]}
              <span className="faint">{items.length}</span>
            </header>
            <div className="board__cards">
              {items.map((t) => (
                <article
                  key={t.id}
                  className={`card-task glass glass--regular ${dragging === t.id ? "card-task--dragging" : ""} ${over?.before === t.id ? "card-task--before" : ""}`}
                  draggable
                  tabIndex={0}
                  onDragStart={(e) => {
                    e.dataTransfer.setData(MIME, t.id);
                    e.dataTransfer.effectAllowed = "move";
                    setDragging(t.id);
                  }}
                  onDragEnd={() => {
                    setDragging(null);
                    setOver(null);
                  }}
                  onDragOver={(e) => {
                    if (!dragging) return;
                    e.preventDefault();
                    e.stopPropagation();
                    setOver({ col, before: t.id });
                  }}
                  onDrop={(e) => drop(e, col, t.id)}
                  onClick={() => onOpen(t)}
                  onContextMenu={(e) => {
                    e.preventDefault();
                    openMenu(e, t);
                  }}
                  onKeyDown={(e) => {
                    if (e.key === "Enter") onOpen(t);
                    if (
                      e.key === "ContextMenu" ||
                      (e.shiftKey && e.key === "F10")
                    ) {
                      e.preventDefault();
                      openMenu(e.currentTarget, t);
                    }
                  }}
                >
                  <div className="card-task__top">
                    <TaskCheck task={t} onToggle={actions.toggleDone} />
                    <span className="card-task__title">{t.title}</span>
                  </div>
                  <TaskMeta task={t} />
                </article>
              ))}
              {items.length === 0 && (
                <div className="board__empty faint">Déposez une tâche ici</div>
              )}
            </div>
          </section>
        );
      })}
      {menu.element}
    </div>
  );
}
