import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  FolderInput,
  MoreHorizontal,
  Pin,
  PinOff,
  StickyNote,
  Trash2,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useProjects } from "@/lib/queries";
import { relativeTime } from "@/lib/format";
import { IconButton } from "@/components/Button";
import { useMenu, type MenuEntry } from "@/components/Menu";
import type { AppError, Note } from "@/lib/types";
import { toast } from "@/app/store";

/** Notes not tied to a project yet: a place to catch ideas quickly. */
export function QuickNotes() {
  const qc = useQueryClient();
  const { data: notes = [] } = useQuery({
    queryKey: qk.notes(null),
    queryFn: () => ipc.noteList(null, 20),
  });
  const { data: projects = [] } = useProjects();
  const [draft, setDraft] = useState("");
  const menu = useMenu();
  const refresh = () => qc.invalidateQueries({ queryKey: ["notes"] });

  async function add() {
    const body = draft.trim();
    if (!body) return;
    try {
      await ipc.noteCreate({
        projectId: null,
        sessionId: null,
        title: "",
        body,
      });
      setDraft("");
      refresh();
    } catch (e) {
      toast.error(e as AppError);
    }
  }

  const items = (n: Note): MenuEntry[] => [
    {
      label: n.pinned ? "Désépingler" : "Épingler",
      icon: n.pinned ? <PinOff /> : <Pin />,
      onSelect: () => ipc.noteSetPinned(n.id, !n.pinned).then(refresh),
    },
    ...(projects.length
      ? ([
          "separator",
          { label: "Déplacer vers un projet", heading: true },
          ...projects.slice(0, 8).map((p) => ({
            label: p.name,
            icon: <FolderInput />,
            onSelect: () =>
              ipc.noteAttach(n.id, p.id).then(() => {
                refresh();
                toast.success(`Note déplacée dans « ${p.name} »`);
              }),
          })),
        ] as MenuEntry[])
      : []),
    "separator",
    {
      label: "Supprimer",
      icon: <Trash2 />,
      danger: true,
      onSelect: () =>
        ipc.noteDelete(n.id).then(() => {
          refresh();
          toast.info("Note supprimée", {
            label: "Annuler",
            run: () =>
              ipc
                .noteCreate({
                  projectId: null,
                  sessionId: null,
                  title: n.title,
                  body: n.body,
                })
                .then(refresh),
          });
        }),
    },
  ];

  return (
    <section className="panel glass quick-notes">
      <div className="section-title">
        <h2>Notes rapides</h2>
      </div>
      <textarea
        className="textarea quick-notes__input"
        rows={2}
        value={draft}
        placeholder="Une idée, une chose à ne pas oublier… (Ctrl + Entrée pour garder)"
        onChange={(e) => setDraft(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter" && e.ctrlKey) {
            e.preventDefault();
            add();
          }
        }}
      />
      {notes.length === 0 ? (
        <p className="faint quick-notes__empty">
          <StickyNote /> Rien pour l'instant. Ce que vous notez ici peut ensuite
          rejoindre un projet.
        </p>
      ) : (
        <ul className="quick-notes__list">
          {notes.map((n) => (
            <li
              key={n.id}
              onContextMenu={(e) => (
                e.preventDefault(),
                menu.open(e, items(n))
              )}
            >
              <div className="quick-notes__body">
                {n.pinned && <Pin className="quick-notes__pin" />}
                {n.title && <strong>{n.title} </strong>}
                {n.body}
              </div>
              <div className="quick-notes__meta">
                <span className="faint">{relativeTime(n.updatedAt)}</span>
                <IconButton
                  size="sm"
                  label="Actions"
                  onClick={(e) => menu.open(e.currentTarget, items(n))}
                >
                  <MoreHorizontal />
                </IconButton>
              </div>
            </li>
          ))}
        </ul>
      )}
      {menu.element}
    </section>
  );
}
