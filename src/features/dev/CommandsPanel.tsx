import {
  Download,
  Hammer,
  Play,
  Plus,
  ScanSearch,
  Square,
  TestTube2,
  Eye,
  Terminal,
} from "lucide-react";
import { Button, IconButton } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import { COMPONENT_LABELS, SCRIPT_KIND_LABELS } from "@/lib/devenv";
import type {
  AppError,
  DevScript,
  EnvComponent,
  Environment,
  ProcessRun,
} from "@/lib/types";
import { toast } from "@/app/store";
import type { RunRequest } from "./RunDialog";

const KIND_ICON: Record<string, React.ReactNode> = {
  dev: <Play />,
  build: <Hammer />,
  test: <TestTube2 />,
  lint: <ScanSearch />,
  preview: <Eye />,
  install: <Download />,
  other: <Terminal />,
};
const KIND_ORDER = ["dev", "build", "test", "lint", "preview", "other"];

function request(c: EnvComponent, s: DevScript): RunRequest {
  return {
    name: s.name,
    command: s.command,
    cwd: c.path,
    kind: s.kind,
    port: s.kind === "dev" && s.name !== "tauri dev" ? c.defaultPort : null,
    outputDir: s.kind === "build" ? c.outputDir : null,
    source: s.source,
  };
}

export function CommandsPanel({
  env,
  active,
  onRun,
  onSelect,
}: {
  env: Environment;
  active: ProcessRun[];
  onRun: (r: RunRequest) => void;
  onSelect: (run: ProcessRun) => void;
}) {
  const runningFor = (c: EnvComponent, command: string) =>
    active.find((r) => r.command === command && r.cwd === c.path);
  const withCommands = env.components.filter(
    (c) => c.scripts.length > 0 || c.install,
  );

  return (
    <div className="dev-commands">
      {withCommands.length === 0 && (
        <p className="faint">
          Aucune commande déclarée par les fichiers du projet.
        </p>
      )}
      {withCommands.map((c) => (
        <div key={`${c.id}-${c.path}`} className="dev-commands__group">
          {(withCommands.length > 1 || c.path) && (
            <h3 className="dev-commands__head">
              {COMPONENT_LABELS[c.id] ?? c.id}
              {c.path && <span className="mono faint"> · {c.path}</span>}
              {c.packageManager && (
                <span className="tag">{c.packageManager}</span>
              )}
            </h3>
          )}
          {KIND_ORDER.map((kind) => {
            const scripts = c.scripts.filter((s) => s.kind === kind);
            if (scripts.length === 0) return null;
            return (
              <div key={kind} className="dev-commands__kind">
                <span className="dev-commands__label">
                  {SCRIPT_KIND_LABELS[kind]}
                </span>
                {scripts.map((s) => {
                  const live = runningFor(c, s.command);
                  return (
                    <div
                      key={s.name}
                      className={`cmd-row ${live ? "cmd-row--live" : ""}`}
                    >
                      <span className="cmd-row__icon">{KIND_ICON[s.kind]}</span>
                      <button
                        className="cmd-row__main"
                        onClick={() =>
                          live ? onSelect(live) : onRun(request(c, s))
                        }
                      >
                        <span className="cmd-row__name">{s.name}</span>
                        <code className="cmd-row__cmd truncate">
                          {s.command}
                        </code>
                      </button>
                      {live ? (
                        <IconButton
                          size="sm"
                          label="Arrêter"
                          onClick={() =>
                            ipc
                              .runStop(live.id)
                              .catch((e) => toast.error(e as AppError))
                          }
                        >
                          <Square />
                        </IconButton>
                      ) : (
                        <IconButton
                          size="sm"
                          label={`Lancer ${s.name}`}
                          onClick={() => onRun(request(c, s))}
                        >
                          <Play />
                        </IconButton>
                      )}
                    </div>
                  );
                })}
              </div>
            );
          })}
          {c.install && (
            <div className="dev-commands__kind">
              <span className="dev-commands__label">Dépendances</span>
              <div className="cmd-row">
                <span className="cmd-row__icon">{KIND_ICON.install}</span>
                <button
                  className="cmd-row__main"
                  onClick={() =>
                    onRun({
                      name: "Installer les dépendances",
                      command: c.install!,
                      cwd: c.path,
                      kind: "install",
                      source: c.packageManager
                        ? `gestionnaire détecté : ${c.packageManager}`
                        : undefined,
                    })
                  }
                >
                  <span className="cmd-row__name">Installer</span>
                  <code className="cmd-row__cmd truncate">{c.install}</code>
                </button>
              </div>
            </div>
          )}
        </div>
      ))}
      <Button
        variant="ghost"
        size="sm"
        icon={<Plus />}
        onClick={() =>
          onRun({ name: "", command: "", cwd: "", kind: "other", custom: true })
        }
      >
        Autre commande…
      </Button>
    </div>
  );
}
