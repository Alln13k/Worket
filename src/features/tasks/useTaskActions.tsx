// Task mutations shared by the list, the board, the detail and "Mon travail".
import { ipc } from "@/lib/ipc";
import { useInvalidateTasks } from "@/lib/queries";
import { dueLabel } from "@/lib/tasks";
import type { AppError, Task, TaskStatus } from "@/lib/types";
import { confirm, toast } from "@/app/store";

export function useTaskActions() {
  const invalidate = useInvalidateTasks();

  const run = async <R,>(
    fn: () => Promise<R>,
    projectId: string | null,
  ): Promise<R | null> => {
    try {
      const r = await fn();
      invalidate(projectId);
      return r;
    } catch (e) {
      toast.error(e as AppError);
      return null;
    }
  };

  const setStatus = async (t: Task, status: TaskStatus) => {
    const before = t.status;
    const r = await run(() => ipc.taskSetStatus(t.id, status), t.projectId);
    if (r && status === "done" && !t.parentId) {
      const next = t.recurrence
        ? t.dueDate
          ? " La suivante est prévue."
          : ""
        : "";
      toast.info(`« ${t.title} » terminée.${next}`, {
        label: "Annuler",
        run: () => void run(() => ipc.taskSetStatus(t.id, before), t.projectId),
      });
    }
    return r;
  };

  return {
    setStatus,
    toggleDone: (t: Task) =>
      setStatus(t, t.status === "done" ? "todo" : "done"),
    move: (t: Task, status: TaskStatus, beforeId: string | null) =>
      run(() => ipc.taskMove(t.id, status, beforeId), t.projectId),
    timer: (t: Task) =>
      run(
        () =>
          t.timerStartedAt ? ipc.taskTimerStop(t.id) : ipc.taskTimerStart(t.id),
        t.projectId,
      ),
    remove: async (t: Task) => {
      const sub =
        t.subtasksTotal > 0 ? ` et ses ${t.subtasksTotal} sous-tâches` : "";
      const ok = await confirm({
        title: "Supprimer la tâche ?",
        message: `« ${t.title} »${sub} seront supprimées définitivement.`,
        confirmLabel: "Supprimer",
        danger: true,
      });
      if (!ok) return false;
      return (await run(() => ipc.taskDelete(t.id), t.projectId)) !== null;
    },
    create: (input: Parameters<typeof ipc.taskCreate>[0]) =>
      run(() => ipc.taskCreate(input), input.projectId ?? null),
    update: (t: Task, input: Parameters<typeof ipc.taskUpdate>[1]) =>
      run(() => ipc.taskUpdate(t.id, input), input.projectId ?? t.projectId),
    createdToast: (t: Task) =>
      toast.success(
        `Tâche ajoutée${t.projectName ? ` à ${t.projectName}` : ""}${t.dueDate ? ` · ${dueLabel(t.dueDate)}` : ""}`,
      ),
  };
}
