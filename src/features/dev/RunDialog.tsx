import { useEffect, useState } from "react";
import { Play, ShieldAlert, TriangleAlert } from "lucide-react";
import { Dialog } from "@/components/Dialog";
import { Button } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import { useRunner } from "@/lib/runnerStore";
import type { AppError, PortInfo, ProcessRun } from "@/lib/types";
import { toast } from "@/app/store";

export interface RunRequest {
  name: string;
  command: string;
  cwd: string;
  kind: string;
  port?: number | null;
  outputDir?: string | null;
  /** Free command typed by the user. */
  custom?: boolean;
  /** Where the command comes from, shown to the user ("package.json", "Assistant"…). */
  source?: string;
}

/** Shows the exact command before anything runs. Nothing starts without this click. */
export function RunDialog({
  projectId,
  request,
  onClose,
  onStarted,
}: {
  projectId: string;
  request: RunRequest | null;
  onClose: () => void;
  onStarted: (run: ProcessRun) => void;
}) {
  const [command, setCommand] = useState("");
  const [cwd, setCwd] = useState("");
  const [danger, setDanger] = useState<string | null>(null);
  const [ack, setAck] = useState(false);
  const [port, setPort] = useState<PortInfo | null>(null);
  const [busy, setBusy] = useState(false);

  useEffect(() => {
    if (!request) return;
    setCommand(request.command);
    setCwd(request.cwd);
    setAck(false);
    setPort(null);
    setBusy(false);
    if (request.port)
      ipc
        .runPort(request.port)
        .then(setPort)
        .catch(() => {});
  }, [request]);

  useEffect(() => {
    if (!request) return;
    const t = setTimeout(() => {
      ipc
        .runInspect(command)
        .then((r) => setDanger(r.destructive))
        .catch(() => setDanger(null));
    }, 200);
    return () => clearTimeout(t);
  }, [command, request]);

  if (!request) return null;
  const run = async () => {
    setBusy(true);
    try {
      const r = await ipc.runStart({
        projectId,
        name: request.custom ? command.trim() : request.name,
        command: command.trim(),
        cwd: cwd.trim(),
        kind: request.kind,
        outputDir: request.outputDir ?? null,
      });
      useRunner.getState().upsert(r);
      onStarted(r);
      onClose();
    } catch (e) {
      toast.error(e as AppError);
      setBusy(false);
    }
  };
  const blocked = !command.trim() || (!!danger && !ack);

  return (
    <Dialog
      open
      onClose={onClose}
      title={
        request.custom ? "Lancer une commande" : `Lancer « ${request.name} »`
      }
      description="Worket exécute exactement la commande ci-dessous dans le dossier indiqué. Vous pourrez l'arrêter à tout moment."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button
            variant={danger ? "danger" : "primary"}
            icon={<Play />}
            disabled={blocked || busy}
            onClick={run}
          >
            {danger ? "Lancer quand même" : "Lancer"}
          </Button>
        </>
      }
    >
      <div className="run-dialog">
        <label className="field">
          <span>Commande</span>
          {request.custom ? (
            <input
              className="input mono"
              autoFocus
              value={command}
              placeholder="npm run dev"
              onChange={(e) => setCommand(e.target.value)}
              onKeyDown={(e) => e.key === "Enter" && !blocked && run()}
            />
          ) : (
            <code className="run-dialog__cmd">{command}</code>
          )}
          {request.source && <small>Source : {request.source}</small>}
        </label>
        <label className="field">
          <span>Dossier</span>
          {request.custom ? (
            <input
              className="input mono"
              value={cwd}
              placeholder="Racine du projet"
              onChange={(e) => setCwd(e.target.value)}
            />
          ) : (
            <code className="run-dialog__cwd">{cwd || "Racine du projet"}</code>
          )}
        </label>
        {port?.inUse && (
          <div className="callout callout--warn">
            <TriangleAlert />
            <p>
              Le port {port.port} est déjà utilisé
              {port.processName ? ` par ${port.processName}` : ""}
              {port.pid ? ` (PID ${port.pid})` : ""}. Worket n'arrêtera pas ce
              programme : le serveur choisira peut-être un autre port, ou
              échouera.
            </p>
          </div>
        )}
        {danger && (
          <div className="callout callout--danger">
            <ShieldAlert />
            <div>
              <p>Cette commande {danger}. Vérifiez-la avant de continuer.</p>
              <label className="check-row">
                <input
                  type="checkbox"
                  className="check"
                  checked={ack}
                  onChange={(e) => setAck(e.target.checked)}
                />
                J'ai relu la commande et je veux la lancer
              </label>
            </div>
          </div>
        )}
      </div>
    </Dialog>
  );
}
