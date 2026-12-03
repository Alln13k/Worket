// Full task editor: fields, checklist (subtasks), dependency and timer.
import { useEffect, useMemo, useState, type FormEvent } from "react";
import { useQuery } from "@tanstack/react-query";
import { Pause, Play, Plus, Trash2, X } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { useProjects, useTasks } from "@/lib/queries";
import { formatDuration } from "@/lib/format";
import {
  PRIORITY_LABELS,
  RECURRENCE_LABELS,
  TASK_STATUS_LABELS,
  taskToInput,
} from "@/lib/tasks";
import type {
  Priority,
  Recurrence,
  Task,
  TaskInput,
  TaskStatus,
} from "@/lib/types";
import { Dialog } from "@/components/Dialog";
import { Button, IconButton } from "@/components/Button";
import { TaskCheck } from "./TaskRow";
import { useTaskActions } from "./useTaskActions";

export function TaskDetail({
  taskId,
  onClose,
}: {
  taskId: string | null;
  onClose: () => void;
}) {
  const { data: task } = useQuery({
    queryKey: ["tasks", "one", taskId],
    queryFn: () => ipc.taskGet(taskId!),
    enabled: !!taskId,
  });
  if (!taskId || !task) return null;
  return <Editor key={task.id} task={task} onClose={onClose} />;
}

function Editor({ task, onClose }: { task: Task; onClose: () => void }) {
  const actions = useTaskActions();
  const [form, setForm] = useState<TaskInput>(() => taskToInput(task));
  const [tags, setTags] = useState(task.tags.join(", "));
  const [saving, setSaving] = useState(false);
  const { data: projects = [] } = useProjects();
  const { data: subtasks = [] } = useTasks({
    parentId: task.id,
    includeDone: true,
  });
  const { data: siblings = [] } = useTasks(
    { projectId: task.projectId ?? undefined },
    !task.parentId,
  );

  const set = <K extends keyof TaskInput>(k: K, v: TaskInput[K]) =>
    setForm((f) => ({ ...f, [k]: v }));
  const dirty = useMemo(() => {
    const a = JSON.stringify({
      ...taskToInput(task),
      tags: task.tags.join(", "),
    });
    const b = JSON.stringify({ ...form, tags });
    return a !== b;
  }, [form, tags, task]);

  // Live timer display.
  const [, tick] = useState(0);
  useEffect(() => {
    if (!task.timerStartedAt) return;
    const t = setInterval(() => tick((n) => n + 1), 1000);
    return () => clearInterval(t);
  }, [task.timerStartedAt]);
  const spent =
    task.spentSecs +
    (task.timerStartedAt
      ? Math.max(
          0,
          (Date.now() - new Date(task.timerStartedAt).getTime()) / 1000,
        )
      : 0);

  const save = async (e?: FormEvent) => {
    e?.preventDefault();
    setSaving(true);
    const input: TaskInput = {
      ...form,
      tags: tags
        .split(",")
        .map((t) => t.trim().replace(/^#/, ""))
        .filter(Boolean),
    };
    const r = await actions.update(task, input);
    setSaving(false);
    if (r) onClose();
  };

  const dependencyChoices = siblings.filter(
    (t) => t.id !== task.id && t.dependsOn !== task.id,
  );

  return (
    <Dialog
      open
      wide
      onClose={onClose}
      title={task.parentId ? "Sous-tâche" : "Tâche"}
      description={task.projectName ?? "Tâche personnelle"}
      footer={
        <>
          <Button
            variant="ghost"
            icon={<Trash2 />}
            className="task-detail__delete"
            onClick={async () => {
              if (await actions.remove(task)) onClose();
            }}
          >
            Supprimer
          </Button>
          <Button onClick={onClose}>Fermer</Button>
          <Button
            variant="primary"
            disabled={!dirty || saving || !form.title.trim()}
            onClick={() => save()}
          >
            Enregistrer
          </Button>
        </>
      }
    >
      <form className="task-detail" onSubmit={save}>
        <input
          className="input task-detail__title"
          value={form.title}
          maxLength={300}
          onChange={(e) => set("title", e.target.value)}
          aria-label="Titre"
          autoFocus
        />

        <div className="task-detail__grid">
          <div className="field">
            <span>Colonne</span>
            <div className="segmented" role="radiogroup" aria-label="Colonne">
              {(Object.keys(TASK_STATUS_LABELS) as TaskStatus[]).map((s) => (
                <button
                  type="button"
                  key={s}
                  role="radio"
                  aria-checked={form.status === s}
                  className={form.status === s ? "on" : ""}
                  onClick={() => set("status", s)}
                >
                  {TASK_STATUS_LABELS[s]}
                </button>
              ))}
            </div>
          </div>
          <div className="field">
            <span>Priorité</span>
            <div className="segmented" role="radiogroup" aria-label="Priorité">
              {(Object.keys(PRIORITY_LABELS) as Priority[]).map((p) => (
                <button
                  type="button"
                  key={p}
                  role="radio"
                  aria-checked={form.priority === p}
                  className={form.priority === p ? "on" : ""}
                  onClick={() => set("priority", p)}
                >
                  {PRIORITY_LABELS[p]}
                </button>
              ))}
            </div>
          </div>
          <label className="field">
            <span>Échéance</span>
            <input
              className="input"
              type="date"
              value={form.dueDate ?? ""}
              onChange={(e) => set("dueDate", e.target.value || null)}
            />
          </label>
          <label className="field">
            <span>Début</span>
            <input
              className="input"
              type="date"
              value={form.startDate ?? ""}
              onChange={(e) => set("startDate", e.target.value || null)}
            />
          </label>
          {!task.parentId && (
            <label className="field">
              <span>Répétition</span>
              <select
                className="select"
                value={form.recurrence ?? ""}
                onChange={(e) =>
                  set(
                    "recurrence",
                    (e.target.value || null) as Recurrence | null,
                  )
                }
              >
                <option value="">Aucune</option>
                {(Object.keys(RECURRENCE_LABELS) as Recurrence[]).map((r) => (
                  <option key={r} value={r}>
                    {RECURRENCE_LABELS[r]}
                  </option>
                ))}
              </select>
              {form.recurrence && !form.dueDate && (
                <small className="faint">
                  Sans échéance, la suivante part du jour où vous terminez.
                </small>
              )}
            </label>
          )}
          <label className="field">
            <span>Estimation (minutes)</span>
            <input
              className="input"
              type="number"
              min={0}
              step={5}
              value={form.estimateMin ?? ""}
              onChange={(e) =>
                set(
                  "estimateMin",
                  e.target.value === ""
                    ? null
                    : Math.max(0, Number(e.target.value)),
                )
              }
            />
          </label>
          {!task.parentId && (
            <label className="field">
              <span>Projet</span>
              <select
                className="select"
                value={form.projectId ?? ""}
                onChange={(e) => set("projectId", e.target.value || null)}
              >
                <option value="">Aucun (tâche personnelle)</option>
                {projects.map((p) => (
                  <option key={p.id} value={p.id}>
                    {p.name}
                  </option>
                ))}
              </select>
            </label>
          )}
          {!task.parentId && (
            <label className="field">
              <span>Attend</span>
              <select
                className="select"
                value={form.dependsOn ?? ""}
                onChange={(e) => set("dependsOn", e.target.value || null)}
              >
                <option value="">Ne dépend d'aucune tâche</option>
                {dependencyChoices.map((t) => (
                  <option key={t.id} value={t.id}>
                    {t.title}
                  </option>
                ))}
              </select>
            </label>
          )}
          <label className="field task-detail__wide">
            <span>Étiquettes</span>
            <input
              className="input"
              placeholder="design, client, v2"
              value={tags}
              onChange={(e) => setTags(e.target.value)}
            />
          </label>
        </div>

        <label className="field">
          <span>Notes</span>
          <textarea
            className="textarea"
            rows={4}
            value={form.notes ?? ""}
            onChange={(e) => set("notes", e.target.value || null)}
            placeholder="Détails, liens, contexte…"
          />
        </label>

        <div className="task-timer">
          <div>
            <strong>
              {spent < 60 ? "Aucun temps noté" : formatDuration(spent)}
            </strong>
            {task.estimateMin ? (
              <span className="faint">
                {" "}
                sur {formatDuration(task.estimateMin * 60)} prévues
              </span>
            ) : null}
          </div>
          <Button
            size="sm"
            icon={task.timerStartedAt ? <Pause /> : <Play />}
            onClick={() => actions.timer(task)}
          >
            {task.timerStartedAt ? "Arrêter le chrono" : "Lancer le chrono"}
          </Button>
        </div>

        {!task.parentId && <Checklist task={task} subtasks={subtasks} />}
      </form>
    </Dialog>
  );
}

function Checklist({ task, subtasks }: { task: Task; subtasks: Task[] }) {
  const actions = useTaskActions();
  const [draft, setDraft] = useState("");
  const add = async () => {
    const title = draft.trim();
    if (!title) return;
    const r = await actions.create({
      projectId: task.projectId,
      parentId: task.id,
      title,
      tags: [],
    });
    if (r) setDraft("");
  };
  const done = subtasks.filter((s) => s.status === "done").length;
  return (
    <div className="checklist">
      <div className="checklist__head">
        <span>Sous-tâches</span>
        {subtasks.length > 0 && (
          <span className="faint">
            {done}/{subtasks.length}
          </span>
        )}
      </div>
      {subtasks.length > 0 && (
        <div className="progress" aria-hidden>
          <span style={{ width: `${(done / subtasks.length) * 100}%` }} />
        </div>
      )}
      {subtasks.map((s) => (
        <div
          key={s.id}
          className={`checklist__item ${s.status === "done" ? "checklist__item--done" : ""}`}
        >
          <TaskCheck task={s} onToggle={actions.toggleDone} />
          <span>{s.title}</span>
          <IconButton
            size="sm"
            label={`Supprimer « ${s.title} »`}
            onClick={() => actions.remove(s)}
          >
            <X />
          </IconButton>
        </div>
      ))}
      <div className="checklist__add">
        <Plus />
        <input
          className="input--bare"
          placeholder="Ajouter une sous-tâche"
          value={draft}
          maxLength={300}
          onChange={(e) => setDraft(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "Enter") {
              e.preventDefault();
              add();
            }
          }}
        />
      </div>
    </div>
  );
}
