// Work session lifecycle for a project: start, heartbeat, end.
import { useCallback, useEffect } from "react";
import { useUi } from "@/app/store";
import { ipc } from "./ipc";
import { useInvalidateProject } from "./queries";

const HEARTBEAT_MS = 60_000;

/** Ends every active session (used before switching project, updating or quitting). */
export async function endAllSessions(
  except?: string,
  summary?: string | null,
  nextAction?: string | null,
) {
  const { sessions, setSession } = useUi.getState();
  for (const [projectId, s] of Object.entries(sessions)) {
    if (projectId === except) continue;
    try {
      await ipc.sessionEnd(s.id, summary ?? null, nextAction ?? null);
    } finally {
      setSession(projectId, null);
    }
  }
}

export function useWorkSession(projectId: string | undefined) {
  const session = useUi((s) => (projectId ? s.sessions[projectId] : undefined));
  const setSession = useUi((s) => s.setSession);
  const invalidate = useInvalidateProject();

  // Pick up a session that is still open (e.g. after navigating away and back).
  useEffect(() => {
    if (!projectId || session) return;
    let alive = true;
    ipc.sessionActive(projectId).then((s) => {
      if (alive && s) setSession(projectId, s);
    });
    return () => {
      alive = false;
    };
  }, [projectId, session, setSession]);

  // Heartbeat while the window is visible.
  useEffect(() => {
    if (!session) return;
    const beat = () => {
      if (document.visibilityState === "visible")
        ipc.sessionHeartbeat(session.id).catch(() => {});
    };
    const t = setInterval(beat, HEARTBEAT_MS);
    return () => clearInterval(t);
  }, [session]);

  const start = useCallback(async () => {
    if (!projectId) return null;
    await endAllSessions(projectId);
    const s = await ipc.sessionStart(projectId);
    setSession(projectId, s);
    invalidate(projectId);
    return s;
  }, [projectId, setSession, invalidate]);

  const end = useCallback(
    async (summary: string | null, nextAction: string | null) => {
      if (!projectId || !session) return;
      await ipc.sessionEnd(session.id, summary, nextAction);
      setSession(projectId, null);
      invalidate(projectId);
    },
    [projectId, session, setSession, invalidate],
  );

  return { session: session ?? null, start, end };
}
