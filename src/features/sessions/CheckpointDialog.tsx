import { useEffect, useState } from "react";
import { Dialog } from "@/components/Dialog";
import { Button } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import { useInvalidateProject } from "@/lib/queries";
import type { AppError } from "@/lib/types";
import { toast } from "@/app/store";

export function CheckpointDialog({
  open,
  projectId,
  sessionId,
  onClose,
}: {
  open: boolean;
  projectId: string;
  sessionId: string | null;
  onClose: () => void;
}) {
  const [title, setTitle] = useState("");
  const [body, setBody] = useState("");
  const invalidate = useInvalidateProject();
  useEffect(() => {
    if (open) {
      setTitle("");
      setBody("");
    }
  }, [open]);

  const save = async () => {
    try {
      await ipc.checkpointCreate(projectId, sessionId, title, body || null);
      invalidate(projectId);
      toast.success("Point d'étape enregistré");
      onClose();
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Point d'étape"
      description="Un repère daté dans l'histoire du projet : une version qui marche, une décision, un cap franchi."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button variant="primary" disabled={!title.trim()} onClick={save}>
            Enregistrer le point d'étape
          </Button>
        </>
      }
    >
      <div className="stack">
        <label className="field">
          <span>Titre</span>
          <input
            className="input"
            autoFocus
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            placeholder="Prototype jouable"
          />
        </label>
        <label className="field">
          <span>Détails (facultatif)</span>
          <textarea
            className="textarea"
            rows={3}
            value={body}
            onChange={(e) => setBody(e.target.value)}
          />
        </label>
      </div>
    </Dialog>
  );
}
