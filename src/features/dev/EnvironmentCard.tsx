import { useEffect, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { PencilLine, RefreshCw } from "lucide-react";
import { Button } from "@/components/Button";
import { Dialog } from "@/components/Dialog";
import { ipc } from "@/lib/ipc";
import { COMPONENT_LABELS, CONFIDENCE_LABELS, KIND_LABELS } from "@/lib/devenv";
import { relativeTime } from "@/lib/format";
import type { AppError, EnvKind, Environment } from "@/lib/types";
import { toast } from "@/app/store";

export function EnvironmentCard({
  projectId,
  env,
}: {
  projectId: string;
  env: Environment;
}) {
  const qc = useQueryClient();
  const [editing, setEditing] = useState(false);
  const [busy, setBusy] = useState(false);

  const redetect = async () => {
    setBusy(true);
    try {
      qc.setQueryData(
        ["devenv", projectId],
        await ipc.devDetect(projectId, true),
      );
      toast.success("Environnement analysé à nouveau");
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setBusy(false);
    }
  };

  const frameworks = Array.from(
    new Map(
      env.components.flatMap((c) => c.frameworks).map((f) => [f.id, f]),
    ).values(),
  );
  const managers = Array.from(
    new Set(env.components.map((c) => c.packageManager).filter(Boolean)),
  );

  return (
    <section className="env-card glass">
      <div className="env-card__main">
        <div className="env-card__title">
          <h2>{env.summary}</h2>
          <span className={`env-conf env-conf--${env.confidence}`}>
            {CONFIDENCE_LABELS[env.confidence]}
          </span>
          {env.corrected && <span className="pill">Corrigé à la main</span>}
        </div>
        <div className="env-card__facts">
          {env.languages.length > 0 && (
            <span>
              <em>Langages</em> {env.languages.join(", ")}
            </span>
          )}
          {frameworks.length > 0 && (
            <span>
              <em>Frameworks</em>{" "}
              {frameworks
                .map((f) => (f.version ? `${f.name} ${f.version}` : f.name))
                .join(", ")}
            </span>
          )}
          {managers.length > 0 && (
            <span>
              <em>Paquets</em> {managers.join(", ")}
            </span>
          )}
          {env.components.length > 1 && (
            <span>
              <em>Parties</em>{" "}
              {env.components
                .map(
                  (c) =>
                    `${COMPONENT_LABELS[c.id] ?? c.id}${c.path ? ` (${c.path})` : ""}`,
                )
                .join(", ")}
            </span>
          )}
        </div>
        {env.confidence === "low" && (
          <p className="faint">
            Aucun fichier de projet reconnu (package.json, Cargo.toml,
            pyproject.toml…). Worket ne propose aucune commande tant qu'il ne
            sait pas comment ce projet se lance ; vous pouvez en lancer une
            vous-même.
          </p>
        )}
      </div>
      <div className="env-card__side">
        <span className="faint" title={env.detectedAt}>
          Analysé {relativeTime(env.detectedAt)}
        </span>
        <div className="env-card__actions">
          <Button
            size="sm"
            variant="ghost"
            icon={<PencilLine />}
            onClick={() => setEditing(true)}
          >
            Corriger
          </Button>
          <Button
            size="sm"
            variant="ghost"
            icon={<RefreshCw className={busy ? "spin" : ""} />}
            onClick={redetect}
            disabled={busy}
          >
            Analyser
          </Button>
        </div>
      </div>
      <CorrectDialog
        open={editing}
        projectId={projectId}
        env={env}
        onClose={() => setEditing(false)}
      />
    </section>
  );
}

function CorrectDialog({
  open,
  projectId,
  env,
  onClose,
}: {
  open: boolean;
  projectId: string;
  env: Environment;
  onClose: () => void;
}) {
  const qc = useQueryClient();
  const [summary, setSummary] = useState("");
  const [kind, setKind] = useState<EnvKind | "">("");
  useEffect(() => {
    if (!open) return;
    setSummary(env.corrected ? env.summary : "");
    setKind(env.corrected ? env.kind : "");
  }, [open, env]);

  const save = async (reset = false) => {
    try {
      const next = await ipc.devSetOverride(projectId, {
        summary: reset ? null : summary.trim() || null,
        kind: reset ? null : kind || null,
      });
      qc.setQueryData(
        ["devenv", projectId],
        reset ? await ipc.devDetect(projectId, true) : next,
      );
      onClose();
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <Dialog
      open={open}
      onClose={onClose}
      title="Corriger la détection"
      description="Votre correction remplace ce que Worket a déduit et reste en place quand le projet change."
      footer={
        <>
          {env.corrected && (
            <Button variant="ghost" onClick={() => save(true)}>
              Revenir à la détection
            </Button>
          )}
          <Button variant="primary" onClick={() => save()}>
            Enregistrer
          </Button>
        </>
      }
    >
      <div className="form-grid">
        <label className="field">
          <span>Description</span>
          <input
            className="input"
            value={summary}
            maxLength={200}
            placeholder={env.summary}
            onChange={(e) => setSummary(e.target.value)}
          />
        </label>
        <label className="field">
          <span>Type de projet</span>
          <select
            className="select"
            value={kind}
            onChange={(e) => setKind(e.target.value as EnvKind | "")}
          >
            <option value="">Détecté : {KIND_LABELS[env.kind]}</option>
            {(Object.keys(KIND_LABELS) as EnvKind[]).map((k) => (
              <option key={k} value={k}>
                {KIND_LABELS[k]}
              </option>
            ))}
          </select>
        </label>
      </div>
    </Dialog>
  );
}
