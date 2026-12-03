// One task line: check, title, and only the signals that matter.
import type { DragEvent, KeyboardEvent, MouseEvent } from "react";
import { Check, Flag, Lock, Repeat, Timer } from "lucide-react";
import { dueLabel, dueState, PRIORITY_LABELS } from "@/lib/tasks";
import type { Task } from "@/lib/types";

interface Props {
  task: Task;
  showProject?: boolean;
  compact?: boolean;
  onToggle: (t: Task) => void;
  onOpen: (t: Task) => void;
  onMenu?: (e: MouseEvent, t: Task) => void;
  draggable?: boolean;
  onDragStart?: (e: DragEvent, t: Task) => void;
}

export function TaskCheck({
  task,
  onToggle,
}: {
  task: Task;
  onToggle: (t: Task) => void;
}) {
  const done = task.status === "done";
  return (
    <button
      type="button"
      className={`task-check ${done ? "task-check--done" : ""} task-check--${task.priority}`}
      role="checkbox"
      aria-checked={done}
      aria-label={
        done ? `Rouvrir « ${task.title} »` : `Terminer « ${task.title} »`
      }
      onClick={(e) => {
        e.stopPropagation();
        onToggle(task);
      }}
    >
      {done && <Check />}
    </button>
  );
}

export function TaskMeta({
  task,
  showProject,
}: {
  task: Task;
  showProject?: boolean;
}) {
  const due = task.status !== "done" ? dueState(task.dueDate) : null;
  return (
    <span className="task-meta">
      {task.blocked && (
        <span
          className="task-meta__item task-meta__item--blocked"
          title="Attend une autre tâche"
        >
          <Lock /> Bloquée
        </span>
      )}
      {(task.priority === "high" || task.priority === "critical") && (
        <span
          className={`task-meta__item task-prio task-prio--${task.priority}`}
          title={`Priorité ${PRIORITY_LABELS[task.priority].toLowerCase()}`}
        >
          <Flag /> {PRIORITY_LABELS[task.priority]}
        </span>
      )}
      {task.dueDate && (
        <span
          className={`task-meta__item task-due ${due ? `task-due--${due}` : ""}`}
        >
          {dueLabel(task.dueDate)}
        </span>
      )}
      {task.recurrence && (
        <span className="task-meta__item" title="Tâche répétée">
          <Repeat />
        </span>
      )}
      {task.timerStartedAt && (
        <span
          className="task-meta__item task-meta__item--live"
          title="Chronomètre en marche"
        >
          <Timer />
        </span>
      )}
      {task.subtasksTotal > 0 && (
        <span className="task-meta__item" title="Sous-tâches terminées">
          {task.subtasksDone}/{task.subtasksTotal}
        </span>
      )}
      {task.tags.map((t) => (
        <span key={t} className="task-meta__item task-tag">
          #{t}
        </span>
      ))}
      {showProject && task.projectName && (
        <span className="task-meta__item task-meta__project">
          {task.projectName}
        </span>
      )}
    </span>
  );
}

export function TaskRow({
  task,
  showProject,
  compact,
  onToggle,
  onOpen,
  onMenu,
  draggable,
  onDragStart,
}: Props) {
  const onKey = (e: KeyboardEvent) => {
    if (e.key === "Enter") onOpen(task);
    else if (e.key === " ") {
      e.preventDefault();
      onToggle(task);
    }
  };
  return (
    <div
      className={`task-row ${task.status === "done" ? "task-row--done" : ""} ${compact ? "task-row--compact" : ""}`}
      tabIndex={0}
      onClick={() => onOpen(task)}
      onKeyDown={onKey}
      onContextMenu={
        onMenu
          ? (e) => {
              e.preventDefault();
              onMenu(e, task);
            }
          : undefined
      }
      draggable={draggable}
      onDragStart={onDragStart ? (e) => onDragStart(e, task) : undefined}
    >
      <TaskCheck task={task} onToggle={onToggle} />
      <span className="task-row__title">
        {task.status === "doing" && (
          <span className="task-doing-dot" title="En cours" />
        )}
        {task.title}
      </span>
      <TaskMeta task={task} showProject={showProject} />
    </div>
  );
}
