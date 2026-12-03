// Every change to an idea goes through here: toasts, confirmations, cache refresh.
import { useNavigate } from "react-router-dom";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import { ipc } from "@/lib/ipc";
import { useInvalidateIdeas } from "@/lib/queries";
import { ideaAnalysisPrompt, IDEA_STATUS_LABELS } from "@/lib/ideas";
import type { AppError, Idea, IdeaInput, IdeaStatus } from "@/lib/types";
import { confirm, toast, useUi } from "@/app/store";

export function useIdeaActions() {
  const invalidate = useInvalidateIdeas();
  const navigate = useNavigate();

  const run = async <T,>(fn: () => Promise<T>): Promise<T | null> => {
    try {
      const r = await fn();
      invalidate();
      return r;
    } catch (e) {
      toast.error(e as AppError);
      return null;
    }
  };

  return {
    create: async (input: IdeaInput) => {
      const i = await run(() => ipc.ideaCreate(input));
      if (i) toast.success(`Idée notée : « ${i.title} »`);
      return i;
    },
    update: (idea: Idea, input: IdeaInput) =>
      run(() => ipc.ideaUpdate(idea.id, input)),
    setStatus: async (idea: Idea, status: Exclude<IdeaStatus, "converted">) => {
      const before = idea.status;
      const i = await run(() => ipc.ideaSetStatus(idea.id, status));
      if (i && status === "dropped" && before !== "converted") {
        toast.info(`« ${idea.title} » est écartée`, {
          label: "Annuler",
          run: () =>
            run(() =>
              ipc.ideaSetStatus(
                idea.id,
                before as Exclude<IdeaStatus, "converted">,
              ),
            ),
        });
      } else if (i) {
        toast.success(`Idée : ${IDEA_STATUS_LABELS[status].toLowerCase()}`);
      }
      return i;
    },
    togglePinned: (idea: Idea) =>
      run(() => ipc.ideaSetPinned(idea.id, !idea.pinned)),
    remove: async (idea: Idea) => {
      const ok = await confirm({
        title: `Supprimer « ${idea.title} » ?`,
        message: idea.convertedKind
          ? "L'idée disparaît de la boîte à idées. Le projet ou la tâche qu'elle est devenue n'est pas touché."
          : "L'idée et son texte seront supprimés. Pour la garder sans l'avoir sous les yeux, écartez-la plutôt.",
        confirmLabel: "Supprimer l'idée",
        danger: true,
      });
      if (!ok) return false;
      const r = await run(() => ipc.ideaDelete(idea.id));
      if (r !== null) toast.success("Idée supprimée");
      return r !== null;
    },
    toProject: async (idea: Idea) => {
      const dir = await openDialog({
        directory: true,
        title: `Dossier du projet « ${idea.title} »`,
      });
      if (typeof dir !== "string") return null;
      const r = await run(() => ipc.ideaToProject(idea.id, dir));
      if (r) {
        toast.success(`Projet créé à partir de l'idée`);
        navigate(`/projects/${r.project.id}`);
      }
      return r?.idea ?? null;
    },
    toTask: async (idea: Idea, projectId: string | null) => {
      const r = await run(() => ipc.ideaToTask(idea.id, projectId));
      if (r) toast.success(`Tâche créée : « ${r.task.title} »`);
      return r?.idea ?? null;
    },
    analyse: (idea: Pick<Idea, "title" | "body" | "tags">) =>
      useUi.getState().askAssistant(ideaAnalysisPrompt(idea)),
  };
}
