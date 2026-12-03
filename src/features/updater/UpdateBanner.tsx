import { useEffect } from "react";
import { Download } from "lucide-react";
import { Button } from "@/components/Button";
import { useSettings } from "@/lib/queries";
import { useUpdater } from "./useUpdater";

const SIX_HOURS = 6 * 60 * 60 * 1000;

export function UpdateBanner() {
  const { data: settings } = useSettings();
  const { phase, version, progress, checkNow, install } = useUpdater();

  useEffect(() => {
    if (!import.meta.env.PROD || !settings?.checkUpdates) return;
    const t0 = setTimeout(() => checkNow(true), 4000);
    const t = setInterval(() => checkNow(true), SIX_HOURS);
    return () => {
      clearTimeout(t0);
      clearInterval(t);
    };
  }, [settings?.checkUpdates, checkNow]);

  if (phase !== "available" && phase !== "downloading" && phase !== "ready")
    return null;
  return (
    <div className="update-banner" role="status">
      <div>
        <strong>Worket {version}</strong> est disponible.
      </div>
      {phase === "available" ? (
        <Button
          size="sm"
          variant="primary"
          icon={<Download />}
          onClick={install}
        >
          Mettre à jour et redémarrer
        </Button>
      ) : (
        <>
          <div
            className="progress"
            aria-label="Téléchargement de la mise à jour"
          >
            <span style={{ width: `${Math.round(progress * 100)}%` }} />
          </div>
          <span className="faint">
            {phase === "ready" ? "Redémarrage…" : "Téléchargement…"}
          </span>
        </>
      )}
    </div>
  );
}
