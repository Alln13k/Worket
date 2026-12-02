// Intercepts window close while a session is running to capture its summary.
import { useEffect, useState } from "react";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useUi } from "@/app/store";
import { useProjects } from "@/lib/queries";
import { endAllSessions } from "@/lib/useWorkSession";
import { EndSessionDialog } from "./EndSessionDialog";

export function CloseGuard() {
  const [open, setOpen] = useState(false);
  const sessions = useUi((s) => s.sessions);
  const { data: projects = [] } = useProjects();
  const [first] = Object.values(sessions);
  const project = first && projects.find((p) => p.id === first.projectId);

  useEffect(() => {
    let unlisten: (() => void) | undefined;
    const win = getCurrentWindow();
    win
      .onCloseRequested((event) => {
        if (Object.keys(useUi.getState().sessions).length === 0) return;
        event.preventDefault();
        setOpen(true);
      })
      .then((u) => (unlisten = u))
      .catch(() => {});
    return () => unlisten?.();
  }, []);

  return (
    <EndSessionDialog
      open={open}
      closing
      session={first ?? null}
      projectName={project?.name ?? "votre projet"}
      onClose={() => setOpen(false)}
      onEnd={async (summary, next) => {
        try {
          await endAllSessions(undefined, summary, next);
        } finally {
          await getCurrentWindow().destroy();
        }
      }}
    />
  );
}
