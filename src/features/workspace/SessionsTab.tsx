import { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Bookmark, ChevronRight, History, Trash2 } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk } from "@/lib/queries";
import {
  dayPhrase,
  fileName,
  formatDuration,
  relativeTime,
  timeOfDay,
} from "@/lib/format";
import { IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import type { Session } from "@/lib/types";

export function SessionsTab({ projectId }: { projectId: string }) {
  const qc = useQueryClient();
  const { data: sessions = [] } = useQuery({
    queryKey: qk.sessions(projectId),
    queryFn: () => ipc.sessionList(projectId, 100),
  });
  const { data: checkpoints = [] } = useQuery({
    queryKey: qk.checkpoints(projectId),
    queryFn: () => ipc.checkpointList(projectId),
  });
  const total = sessions.reduce((n, s) => n + s.durationSecs, 0);

  if (sessions.length === 0 && checkpoints.length === 0) {
    return (
      <EmptyState icon={<History />} title="Aucune session">
        Chaque fois que vous reprenez ce projet, une session note sa durée, les
        fichiers ouverts et ce que vous avez fait.
      </EmptyState>
    );
  }

  return (
    <div className="sessions">
      <div className="sessions__list">
        <p className="muted">
          {sessions.length} session{sessions.length > 1 ? "s" : ""} ·{" "}
          {formatDuration(total)} au total
        </p>
        {sessions.map((s) => (
          <SessionRow key={s.id} s={s} />
        ))}
      </div>
      <aside className="panel glass sessions__checkpoints">
        <h3>Points d'étape</h3>
        {checkpoints.length === 0 && (
          <p className="faint">
            Marquez une étape depuis la barre de session (icône signet).
          </p>
        )}
        {checkpoints.map((c) => (
          <div key={c.id} className="checkpoint">
            <Bookmark />
            <div>
              <strong>{c.title}</strong>
              {c.body && <p>{c.body}</p>}
              <span className="faint">{relativeTime(c.createdAt)}</span>
            </div>
            <IconButton
              size="sm"
              label="Supprimer le point d'étape"
              onClick={() =>
                ipc
                  .checkpointDelete(c.id)
                  .then(() =>
                    qc.invalidateQueries({
                      queryKey: qk.checkpoints(projectId),
                    }),
                  )
              }
            >
              <Trash2 />
            </IconButton>
          </div>
        ))}
      </aside>
    </div>
  );
}

function SessionRow({ s }: { s: Session }) {
  const [open, setOpen] = useState(false);
  const { data: files = [] } = useQuery({
    queryKey: ["session-files", s.id],
    queryFn: () => ipc.sessionFiles(s.id),
    enabled: open,
  });
  const day = dayPhrase(s.startedAt);
  return (
    <div
      className={`session-row glass glass--thin ${open ? "session-row--open" : ""}`}
    >
      <button
        className="session-row__head"
        onClick={() => setOpen(!open)}
        aria-expanded={open}
      >
        <ChevronRight className={`tree__chev ${open ? "open" : ""}`} />
        <span className="session-row__when">
          {day.charAt(0).toUpperCase() + day.slice(1)}, {timeOfDay(s.startedAt)}
        </span>
        <span className="session-row__summary truncate">
          {s.summary ?? (s.endedAt ? "" : "En cours")}
        </span>
        <span className="faint">{formatDuration(s.durationSecs)}</span>
      </button>
      {open && (
        <div className="session-row__body">
          {s.nextAction && (
            <p>
              <strong>Prochaine étape notée :</strong> {s.nextAction}
            </p>
          )}
          {files.length > 0 ? (
            <ul className="session-row__files">
              {files.map((f) => (
                <li key={f.path} className="mono truncate" title={f.path}>
                  {fileName(f.path)} <span className="faint">{f.path}</span>
                </li>
              ))}
            </ul>
          ) : (
            <p className="faint">
              Aucun fichier ouvert depuis Worket pendant cette session.
            </p>
          )}
        </div>
      )}
    </div>
  );
}
