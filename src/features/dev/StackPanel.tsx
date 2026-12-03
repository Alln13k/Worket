import { useState } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { BookOpen, CircleCheck, RefreshCw, Search } from "lucide-react";
import { Button } from "@/components/Button";
import { ipc } from "@/lib/ipc";
import { COMPONENT_LABELS, compareVersion, ecosystemOf } from "@/lib/devenv";
import type {
  AppError,
  EnvComponent,
  Environment,
  InstalledRuntime,
} from "@/lib/types";
import { toast } from "@/app/store";

const GAP_LABEL = {
  major: "Majeure",
  minor: "Mineure",
  patch: "Correctif",
} as const;

/** Dependencies, versions, docs and installed runtimes. Read-only: nothing is upgraded. */
export function StackPanel({
  projectId,
  env,
}: {
  projectId: string;
  env: Environment;
}) {
  const [installed, setInstalled] = useState<InstalledRuntime[] | null>(null);
  const [checking, setChecking] = useState(false);
  const runtimes = Array.from(
    new Map(
      env.components.flatMap((c) => c.runtimes).map((r) => [r.program, r]),
    ).values(),
  );
  const frameworks = Array.from(
    new Map(
      env.components.flatMap((c) => c.frameworks).map((f) => [f.id, f]),
    ).values(),
  );

  const checkRuntimes = async () => {
    setChecking(true);
    try {
      setInstalled(
        await ipc.devRuntimes(
          projectId,
          runtimes.map((r) => r.program),
        ),
      );
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="dev-stack">
      {frameworks.length > 0 && (
        <div className="dev-stack__docs">
          {frameworks.map((f) => (
            <button
              key={f.id}
              className="doc-chip"
              onClick={() => f.docs && openUrl(f.docs).catch(() => {})}
            >
              <BookOpen />
              {f.name}
              {f.version && <span className="faint">{f.version}</span>}
            </button>
          ))}
        </div>
      )}

      {runtimes.length > 0 && (
        <div className="dev-stack__block">
          <div className="section-title">
            <h3>Environnements d'exécution</h3>
            <Button
              size="sm"
              variant="ghost"
              icon={<RefreshCw className={checking ? "spin" : ""} />}
              onClick={checkRuntimes}
              disabled={checking}
            >
              Vérifier les versions installées
            </Button>
          </div>
          <div className="kv-list">
            {runtimes.map((r) => {
              const found = installed?.find((i) => i.program === r.program);
              return (
                <div key={r.program} className="kv">
                  <span>{r.name}</span>
                  <span className="faint">
                    {r.requirement
                      ? `requis : ${r.requirement}`
                      : "sans contrainte déclarée"}
                  </span>
                  <span
                    className={found && !found.version ? "danger-text" : "mono"}
                  >
                    {installed
                      ? (found?.version ?? "introuvable sur ce PC")
                      : ""}
                  </span>
                </div>
              );
            })}
          </div>
        </div>
      )}

      {env.components
        .filter((c) => c.dependencies.length > 0)
        .map((c) => (
          <DependencyTable key={`${c.id}-${c.path}`} component={c} />
        ))}
    </div>
  );
}

function DependencyTable({ component: c }: { component: EnvComponent }) {
  const [filter, setFilter] = useState("");
  const [latest, setLatest] = useState<Record<string, string | null> | null>(
    null,
  );
  const [busy, setBusy] = useState(false);
  const eco = ecosystemOf(c.id);
  const deps = c.dependencies.filter((d) =>
    d.name.toLowerCase().includes(filter.toLowerCase()),
  );

  const check = async () => {
    if (!eco) return;
    setBusy(true);
    try {
      const res = await ipc.devLatestVersions(
        eco,
        c.dependencies.map((d) => d.name),
      );
      setLatest(Object.fromEntries(res.map((r) => [r.name, r.latest])));
    } catch (e) {
      toast.error(e as AppError);
    } finally {
      setBusy(false);
    }
  };
  const behind = latest
    ? c.dependencies.filter((d) => {
        const l = latest[d.name];
        const g = l ? compareVersion(d.version, l) : null;
        return g && g !== "current";
      }).length
    : 0;

  return (
    <div className="dev-stack__block">
      <div className="section-title">
        <h3>
          Dépendances {COMPONENT_LABELS[c.id] ?? c.id}
          {c.path && <span className="mono faint"> · {c.path}</span>}
          <span className="faint"> · {c.dependencies.length}</span>
        </h3>
        <div className="dev-stack__tools">
          <label className="search-field">
            <Search />
            <input
              className="input--bare"
              placeholder="Filtrer"
              value={filter}
              onChange={(e) => setFilter(e.target.value)}
            />
          </label>
          {eco && (
            <Button
              size="sm"
              variant="ghost"
              icon={<RefreshCw className={busy ? "spin" : ""} />}
              onClick={check}
              disabled={busy}
            >
              {latest ? "Revérifier" : "Chercher les mises à jour"}
            </Button>
          )}
        </div>
      </div>
      {latest && (
        <p className="faint">
          {behind === 0
            ? "Toutes les dépendances suivent la dernière version publiée."
            : `${behind} dépendance${behind > 1 ? "s ont" : " a"} une version plus récente. Rien n'est modifié : la mise à jour reste votre décision.`}
        </p>
      )}
      <table className="dep-table">
        <thead>
          <tr>
            <th>Paquet</th>
            <th>Déclaré</th>
            {latest && <th>Dernière</th>}
          </tr>
        </thead>
        <tbody>
          {deps.map((d) => {
            const l = latest?.[d.name] ?? null;
            const gap = l ? compareVersion(d.version, l) : null;
            return (
              <tr key={`${d.name}-${d.dev}`}>
                <td>
                  <span className="mono">{d.name}</span>
                  {d.dev && <span className="tag">dev</span>}
                </td>
                <td className="mono">{d.version || "—"}</td>
                {latest && (
                  <td>
                    {l ? (
                      <span className="dep-latest">
                        <span className="mono">{l}</span>
                        {gap === "current" ? (
                          <CircleCheck
                            className="ok-icon"
                            aria-label="À jour"
                          />
                        ) : (
                          gap && (
                            <span className={`gap gap--${gap}`}>
                              {GAP_LABEL[gap]}
                            </span>
                          )
                        )}
                      </span>
                    ) : (
                      <span className="faint">inconnue</span>
                    )}
                  </td>
                )}
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
