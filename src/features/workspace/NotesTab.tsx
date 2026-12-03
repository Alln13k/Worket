import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Pin, PinOff, Plus, StickyNote, Trash2 } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import { relativeTime } from "@/lib/format";
import { Button, IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import type { AppError, Note } from "@/lib/types";
import { confirm, toast } from "@/app/store";

export function NotesTab({
  projectId,
  sessionId,
}: {
  projectId: string;
  sessionId: string | null;
}) {
  const qc = useQueryClient();
  const { data: notes = [], isLoading } = useQuery({
    queryKey: qk.notes(projectId),
    queryFn: () => ipc.noteList(projectId),
  });
  const [selected, setSelected] = useState<string | null>(null);
  const current = notes.find((n) => n.id === selected) ?? notes[0] ?? null;
  const refresh = () => {
    qc.invalidateQueries({ queryKey: qk.notes(projectId) });
    qc.invalidateQueries({ queryKey: qk.resume(projectId) });
  };

  const create = async () => {
    try {
      const n = await ipc.noteCreate({
        projectId,
        sessionId,
        title: "",
        body: "",
      });
      refresh();
      setSelected(n.id);
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  if (isLoading) return <div className="spinner" />;
  if (notes.length === 0) {
    return (
      <EmptyState
        icon={<StickyNote />}
        title="Aucune note"
        action={
          <Button variant="primary" icon={<Plus />} onClick={create}>
            Nouvelle note
          </Button>
        }
      >
        Idées, décisions, liens à creuser : tout ce qui concerne ce projet,
        rangé avec lui.
      </EmptyState>
    );
  }

  return (
    <div className="notes">
      <div className="notes__list glass glass--thin">
        <Button
          variant="ghost"
          icon={<Plus />}
          onClick={create}
          className="notes__new"
        >
          Nouvelle note
        </Button>
        {notes.map((n) => (
          <button
            key={n.id}
            className={`note-item ${current?.id === n.id ? "note-item--selected" : ""}`}
            onClick={() => setSelected(n.id)}
          >
            <span className="note-item__title truncate">
              {n.pinned && <Pin className="inline-icon" />}{" "}
              {n.title || firstLine(n.body) || "Sans titre"}
            </span>
            <span className="faint">{relativeTime(n.updatedAt)}</span>
          </button>
        ))}
      </div>
      {current && (
        <NoteEditor
          key={current.id}
          note={current}
          onChanged={refresh}
          onDeleted={() => setSelected(null)}
        />
      )}
    </div>
  );
}

function firstLine(s: string) {
  return (
    s
      .split("\n")
      .find((l) => l.trim())
      ?.slice(0, 60) ?? ""
  );
}

/** Autosaving editor (debounced). */
export function NoteEditor({
  note,
  onChanged,
  onDeleted,
}: {
  note: Note;
  onChanged: () => void;
  onDeleted: () => void;
}) {
  const [title, setTitle] = useState(note.title);
  const [body, setBody] = useState(note.body);
  const [state, setState] = useState<"saved" | "dirty" | "saving">("saved");
  const latest = useRef({ title, body });
  const persisted = useRef({ title: note.title, body: note.body });
  latest.current = { title, body };

  useEffect(() => {
    if (title === persisted.current.title && body === persisted.current.body)
      return;
    setState("dirty");
    const t = setTimeout(async () => {
      setState("saving");
      try {
        const value = { ...latest.current };
        await ipc.noteUpdate(note.id, value.title, value.body);
        persisted.current = value;
        setState("saved");
        onChanged();
      } catch (e) {
        toast.error(e as AppError);
        setState("dirty");
      }
    }, 600);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [title, body]);

  // Flush on unmount so switching notes never loses text.
  useEffect(
    () => () => {
      const { title: t, body: b } = latest.current;
      if (t !== persisted.current.title || b !== persisted.current.body)
        ipc
          .noteUpdate(note.id, t, b)
          .then(onChanged)
          .catch(() => {});
    },
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [],
  );

  const remove = async () => {
    const ok = await confirm({
      title: "Supprimer cette note ?",
      message: "La note sera supprimée de Worket.",
      confirmLabel: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    try {
      await ipc.noteDelete(note.id);
      onDeleted();
      onChanged();
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <div className="note-editor glass glass--thin">
      <div className="note-editor__bar">
        <span className="faint">
          {state === "saved"
            ? "Enregistré"
            : state === "saving"
              ? "Enregistrement…"
              : "Modifié"}
        </span>
        <IconButton
          size="sm"
          label={note.pinned ? "Désépingler" : "Épingler"}
          onClick={() =>
            ipc.noteSetPinned(note.id, !note.pinned).then(onChanged)
          }
        >
          {note.pinned ? <PinOff /> : <Pin />}
        </IconButton>
        <IconButton size="sm" label="Supprimer la note" onClick={remove}>
          <Trash2 />
        </IconButton>
      </div>
      <input
        className="note-editor__title input--bare"
        placeholder="Titre"
        value={title}
        onChange={(e) => setTitle(e.target.value)}
      />
      <textarea
        className="note-editor__body input--bare"
        placeholder="Écrivez…"
        autoFocus={!note.body}
        value={body}
        onChange={(e) => setBody(e.target.value)}
      />
    </div>
  );
}
