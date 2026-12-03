import { useEffect, useState } from "react";
import { useQuery } from "@tanstack/react-query";
import { Dialog } from "@/components/Dialog";
import { Button } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import { formatDuration } from "@/lib/format";
import type { Session } from "@/lib/types";

interface Props {
  open: boolean;
  session: Session | null;
  projectName: string;
  /** Wording for when the window is closing. */
  closing?: boolean;
  onClose: () => void;
  onEnd: (summary: string | null, nextAction: string | null) => Promise<void>;
}

/** Asks what was done and what comes next — the two lines the resume screen will show. */
export function EndSessionDialog({
  open,
  session,
  projectName,
  closing,
  onClose,
  onEnd,
}: Props) {
  const [summary, setSummary] = useState("");
  const [next, setNext] = useState("");
  const [busy, setBusy] = useState(false);
  const projectId = session?.projectId ?? "";
  const { data: objectives = [], refetch } = useQuery({
    queryKey: qk.objectives(projectId),
    queryFn: () => ipc.objectiveList(projectId),
    enabled: open && !!projectId,
  });

  useEffect(() => {
    if (open) {
      setSummary("");
      setNext("");
    }
  }, [open]);

  const elapsed = session
    ? Math.max(0, (Date.now() - new Date(session.startedAt).getTime()) / 1000)
    : 0;
  const finish = async (withNotes: boolean) => {
    setBusy(true);
    try {
      await onEnd(
        withNotes ? summary.trim() || null : null,
        withNotes ? next.trim() || null : null,
      );
    } finally {
      setBusy(false);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title={
        closing ? `Avant de fermer : ${projectName}` : "Terminer la session"
      }
      description={`Durée : ${formatDuration(elapsed)}. Deux lignes suffisent pour retrouver le fil la prochaine fois.`}
      footer={
        <>
          <Button variant="ghost" disabled={busy} onClick={() => finish(false)}>
            {closing ? "Fermer sans noter" : "Terminer sans noter"}
          </Button>
          <Button
            variant="primary"
            disabled={busy}
            onClick={() => finish(true)}
          >
            {closing ? "Enregistrer et fermer" : "Terminer la session"}
          </Button>
        </>
      }
    >
      <div className="stack">
        <label className="field">
          <span>Ce que vous avez fait</span>
          <textarea
            className="textarea"
            rows={2}
            autoFocus
            value={summary}
            onChange={(e) => setSummary(e.target.value)}
            placeholder="Par exemple : écran de connexion terminé, reste la validation"
          />
        </label>
        <label className="field">
          <span>Prochaine étape</span>
          <input
            className="input"
            value={next}
            onChange={(e) => setNext(e.target.value)}
            placeholder="La première chose à faire en revenant"
            onKeyDown={(e) => e.key === "Enter" && e.ctrlKey && finish(true)}
          />
        </label>
        {objectives.some((o) => !o.done) && (
          <div className="field">
            <span>Objectifs atteints pendant cette session</span>
            <div className="check-list">
              {objectives
                .filter(
                  (o) =>
                    !o.done || o.completedAt! >= (session?.startedAt ?? ""),
                )
                .map((o) => (
                  <label key={o.id} className="check-row">
                    <input
                      type="checkbox"
                      className="check"
                      checked={o.done}
                      onChange={(e) =>
                        ipc
                          .objectiveToggle(o.id, e.target.checked)
                          .then(() => refetch())
                      }
                    />
                    <span>{o.title}</span>
                  </label>
                ))}
            </div>
          </div>
        )}
      </div>
    </Dialog>
  );
}
