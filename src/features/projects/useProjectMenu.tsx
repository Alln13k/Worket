// Actions available on a project, shared by the list, dashboard and workspace.
import { useState } from "react";
import { useNavigate } from "react-router-dom";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  Archive,
  ArchiveRestore,
  Copy,
  FolderSearch,
  Pencil,
  Pin,
  PinOff,
  Star,
  StarOff,
  Trash2,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { useInvalidateProject } from "@/lib/queries";
import type { MenuEntry } from "@/components/Menu";
import type { AppError, Project } from "@/lib/types";
import { confirm, toast, useUi } from "@/app/store";

export function useProjectMenu() {
  const invalidate = useInvalidateProject();
  const navigate = useNavigate();
  const [editing, setEditing] = useState<Project | null>(null);

  const run = async (fn: () => Promise<unknown>, done?: string) => {
    try {
      await fn();
      if (done) toast.success(done);
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const items = (p: Project): MenuEntry[] => [
    {
      label: p.pinned ? "Retirer des épinglés" : "Épingler",
      icon: p.pinned ? <PinOff /> : <Pin />,
      onSelect: () =>
        run(() =>
          ipc.projectSetPinned(p.id, !p.pinned).then(() => invalidate(p.id)),
        ),
    },
    {
      label: p.favorite ? "Retirer des favoris" : "Ajouter aux favoris",
      icon: p.favorite ? <StarOff /> : <Star />,
      onSelect: () =>
        run(() =>
          ipc
            .projectSetFavorite(p.id, !p.favorite)
            .then(() => invalidate(p.id)),
        ),
    },
    { label: "Modifier", icon: <Pencil />, onSelect: () => setEditing(p) },
    {
      label: "Afficher dans l'Explorateur",
      icon: <FolderSearch />,
      disabled: !p.rootExists,
      onSelect: () => run(() => ipc.revealInExplorer(p.id, null)),
    },
    {
      label: "Dupliquer…",
      icon: <Copy />,
      onSelect: async () => {
        const dir = await openDialog({
          directory: true,
          title: "Dossier de la copie",
        });
        if (typeof dir !== "string") return;
        run(async () => {
          const copy = await ipc.projectDuplicate(p.id, dir);
          invalidate(copy.id);
          navigate(`/projects/${copy.id}`);
        }, "Projet dupliqué (notes, objectifs et DNA copiés)");
      },
    },
    "separator",
    p.archivedAt
      ? {
          label: "Restaurer",
          icon: <ArchiveRestore />,
          onSelect: () =>
            run(
              () => ipc.projectRestore(p.id).then(() => invalidate(p.id)),
              "Projet restauré",
            ),
        }
      : {
          label: "Archiver",
          icon: <Archive />,
          onSelect: () =>
            run(async () => {
              const s = useUi.getState().sessions[p.id];
              if (s) {
                await ipc.sessionEnd(s.id, null, null);
                useUi.getState().setSession(p.id, null);
              }
              await ipc.projectArchive(p.id);
              invalidate(p.id);
              toast.info(`« ${p.name} » est archivé`, {
                label: "Annuler",
                run: () =>
                  ipc.projectRestore(p.id).then(() => invalidate(p.id)),
              });
            }),
        },
    {
      label: "Retirer de Worket…",
      icon: <Trash2 />,
      danger: true,
      onSelect: async () => {
        const ok = await confirm({
          title: `Retirer « ${p.name} » ?`,
          message:
            "Les notes, tâches, objectifs, sessions et le DNA de ce projet seront supprimés de Worket. Le dossier et ses fichiers ne sont pas touchés. Une sauvegarde quotidienne permet de revenir en arrière depuis les réglages.",
          confirmLabel: "Retirer le projet",
          danger: true,
        });
        if (!ok) return;
        run(async () => {
          useUi.getState().setSession(p.id, null);
          await ipc.projectDelete(p.id);
          invalidate();
          navigate("/projects");
        }, "Projet retiré de Worket");
      },
    },
  ];

  return { items, editing, closeEditor: () => setEditing(null) };
}
