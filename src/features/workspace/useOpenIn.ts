// Launching configured applications, with helpful errors.
import { useNavigate } from "react-router-dom";
import { ipc } from "@/lib/ipc";
import { useApps, useInvalidateProject, useSettings } from "@/lib/queries";
import type { AppEntry, AppError } from "@/lib/types";
import { toast, useUi } from "@/app/store";

export function useOpenIn(projectId: string) {
  const { data: apps = [] } = useApps();
  const { data: settings } = useSettings();
  const navigate = useNavigate();
  const invalidate = useInvalidateProject();
  const enabled = apps.filter((a) => a.enabled);
  const preferred =
    enabled.find((a) => a.id === settings?.defaultAppId && a.available) ??
    enabled.find((a) => a.available) ??
    null;

  const openIn = async (app: AppEntry, relPath: string | null = null) => {
    const session = useUi.getState().sessions[projectId];
    try {
      await ipc.openInApp(app.id, projectId, relPath, session?.id ?? null);
      invalidate(projectId);
    } catch (e) {
      const err = e as AppError;
      toast.error(
        err.kind === "appNotFound"
          ? `${app.name} est introuvable à l'emplacement enregistré. Il a peut-être été désinstallé ou déplacé.`
          : err,
        { label: "Ouvrir les réglages", run: () => navigate("/settings#apps") },
      );
    }
  };

  const openDefault = async (relPath: string) => {
    const session = useUi.getState().sessions[projectId];
    try {
      await ipc.openWithDefault(projectId, relPath, session?.id ?? null);
      invalidate(projectId);
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return { apps: enabled, preferred, openIn, openDefault };
}
