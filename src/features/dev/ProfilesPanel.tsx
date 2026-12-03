import { useEffect, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  MoreHorizontal,
  Play,
  Plus,
  Rocket,
  ShieldAlert,
  Square,
  Star,
  Trash2,
} from "lucide-react";
import { Button, IconButton } from "@/components/Button";
import { Dialog } from "@/components/Dialog";
import { useMenu } from "@/components/Menu";
import { ipc } from "@/lib/ipc";
import { emptyStep, profileTemplates } from "@/lib/devenv";
import { useRunner } from "@/lib/runnerStore";
import type {
  AppError,
  Environment,
  LaunchProfile,
  ProfileInput,
  ProfileStep,
  StepStatus,
} from "@/lib/types";
import { confirm, toast } from "@/app/store";

const STEP_KIND_LABELS = {
  process: "Processus (reste lancé)",
  task: "Tâche (doit réussir)",
  url: "Ouvrir une adresse",
  editor: "Ouvrir l'éditeur",
} as const;
const STEP_STATUS_LABELS: Record<StepStatus, string> = {
  waiting: "En attente",
  starting: "Démarrage",
  ready: "Prête",
  done: "Faite",
  failed: "Échec",
  skipped: "Ignorée",
};

export function ProfilesPanel({
  projectId,
  env,
  onShowRun,
}: {
  projectId: string;
  env: Environment;
  onShowRun: (runId: string) => void;
}) {
  const qc = useQueryClient();
  const menu = useMenu();
  const { data: profiles = [] } = useQuery({
    queryKey: ["profiles", projectId],
    queryFn: () => ipc.profileList(projectId),
  });
  const live = useRunner((s) => s.profiles);
  const [editing, setEditing] = useState<{
    id: string | null;
    input: ProfileInput;
  } | null>(null);
  const [starting, setStarting] = useState<LaunchProfile | null>(null);
  const suggestions = profileTemplates(env).filter(
    (t) => !profiles.some((p) => p.name === t.name),
  );
  const refresh = () =>
    qc.invalidateQueries({ queryKey: ["profiles", projectId] });

  return (
    <div className="dev-profiles">
      {profiles.length === 0 && suggestions.length === 0 && (
        <p className="faint">
          Un profil lance plusieurs commandes dans l'ordre (base de données,
          serveur, navigateur…) et les arrête ensemble.
        </p>
      )}
      {profiles.map((p) => {
        const run = live[p.id];
        const on =
          run && (run.status === "starting" || run.status === "running");
        return (
          <div
            key={p.id}
            className={`profile-card ${on ? "profile-card--on" : ""}`}
          >
            <div className="profile-card__head">
              <Rocket />
              <strong className="truncate">{p.name}</strong>
              {p.isDefault && (
                <Star
                  className="filled profile-card__star"
                  aria-label="Profil par défaut"
                />
              )}
              <span className="faint">
                {p.steps.filter((s) => s.enabled).length} étape
                {p.steps.length > 1 ? "s" : ""}
              </span>
              <span className="grow" />
              {on ? (
                <Button
                  size="sm"
                  icon={<Square />}
                  onClick={() =>
                    ipc
                      .profileStop(p.id)
                      .catch((e) => toast.error(e as AppError))
                  }
                >
                  Tout arrêter
                </Button>
              ) : (
                <Button
                  size="sm"
                  variant="primary"
                  icon={<Play />}
                  onClick={() => setStarting(p)}
                >
                  Lancer
                </Button>
              )}
              <IconButton
                size="sm"
                label="Actions du profil"
                onClick={(e) =>
                  menu.open(e.currentTarget, [
                    {
                      label: "Modifier",
                      onSelect: () =>
                        setEditing({
                          id: p.id,
                          input: {
                            name: p.name,
                            steps: p.steps,
                            isDefault: p.isDefault,
                          },
                        }),
                    },
                    {
                      label: "Supprimer",
                      icon: <Trash2 />,
                      danger: true,
                      onSelect: async () => {
                        const ok = await confirm({
                          title: "Supprimer ce profil ?",
                          message: `Le profil « ${p.name} » sera supprimé. Les commandes elles-mêmes ne changent pas.`,
                          confirmLabel: "Supprimer",
                          danger: true,
                        });
                        if (!ok) return;
                        await ipc
                          .profileDelete(p.id)
                          .catch((e) => toast.error(e as AppError));
                        refresh();
                      },
                    },
                  ])
                }
              >
                <MoreHorizontal />
              </IconButton>
            </div>
            <ol className="profile-steps">
              {p.steps.map((s) => {
                const st = run?.steps.find((x) => x.id === s.id);
                return (
                  <li
                    key={s.id}
                    className={`profile-step ${!s.enabled ? "profile-step--off" : ""}`}
                  >
                    <span
                      className={`step-dot step-dot--${st?.status ?? "idle"}`}
                      title={st ? STEP_STATUS_LABELS[st.status] : ""}
                    />
                    <span className="profile-step__name">{s.name}</span>
                    <code className="truncate">
                      {s.kind === "url"
                        ? s.url
                        : s.kind === "editor"
                          ? "éditeur"
                          : s.command}
                    </code>
                    {st?.message && (
                      <span className="profile-step__msg">{st.message}</span>
                    )}
                    {st?.runId && (
                      <button
                        className="link-btn"
                        onClick={() => onShowRun(st.runId!)}
                      >
                        sortie
                      </button>
                    )}
                  </li>
                );
              })}
            </ol>
          </div>
        );
      })}

      {suggestions.length > 0 && (
        <div className="dev-profiles__suggest">
          <span className="dev-commands__label">
            Suggérés d'après le projet
          </span>
          {suggestions.map((t) => (
            <button
              key={t.name}
              className="suggest-row"
              onClick={() => setEditing({ id: null, input: t })}
            >
              <Plus />
              <span>
                <strong>{t.name}</strong>
                <span className="faint">
                  {" "}
                  · {t.steps.map((s) => s.name).join(" → ")}
                </span>
              </span>
            </button>
          ))}
        </div>
      )}
      <Button
        variant="ghost"
        size="sm"
        icon={<Plus />}
        onClick={() =>
          setEditing({
            id: null,
            input: {
              name: "",
              isDefault: profiles.length === 0,
              steps: [emptyStep([])],
            },
          })
        }
      >
        Nouveau profil
      </Button>

      {editing && (
        <ProfileEditor
          projectId={projectId}
          id={editing.id}
          initial={editing.input}
          onClose={() => setEditing(null)}
          onSaved={() => {
            setEditing(null);
            refresh();
          }}
        />
      )}
      {starting && (
        <StartProfileDialog
          profile={starting}
          onClose={() => setStarting(null)}
        />
      )}
      {menu.element}
    </div>
  );
}

/** Lists every command the profile will run, then starts it on click. */
function StartProfileDialog({
  profile,
  onClose,
}: {
  profile: LaunchProfile;
  onClose: () => void;
}) {
  const steps = profile.steps.filter((s) => s.enabled);
  const [dangers, setDangers] = useState<Record<string, string>>({});
  const [ack, setAck] = useState(false);
  useEffect(() => {
    Promise.all(
      steps
        .filter((s) => s.kind === "process" || s.kind === "task")
        .map(
          async (s) =>
            [s.id, (await ipc.runInspect(s.command)).destructive] as const,
        ),
    )
      .then((pairs) =>
        setDangers(
          Object.fromEntries(pairs.filter(([, d]) => d) as [string, string][]),
        ),
      )
      .catch(() => {});
  }, [profile.id]); // eslint-disable-line react-hooks/exhaustive-deps
  const risky = Object.keys(dangers).length > 0;

  const start = async () => {
    try {
      useRunner.getState().setProfile(await ipc.profileStart(profile.id));
      onClose();
    } catch (e) {
      toast.error(e as AppError);
    }
  };
  return (
    <Dialog
      open
      onClose={onClose}
      title={`Lancer « ${profile.name} »`}
      description="Ces étapes vont s'exécuter dans l'ordre de leurs dépendances. « Tout arrêter » stoppe uniquement ce que ce profil a lancé."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button
            variant={risky ? "danger" : "primary"}
            icon={<Play />}
            disabled={risky && !ack}
            onClick={start}
          >
            Lancer le profil
          </Button>
        </>
      }
    >
      <ol className="start-steps">
        {steps.map((s) => (
          <li key={s.id}>
            <strong>{s.name}</strong>
            {s.dependsOn.length > 0 && (
              <span className="faint">
                {" "}
                après{" "}
                {s.dependsOn
                  .map((d) => profile.steps.find((x) => x.id === d)?.name ?? d)
                  .join(", ")}
              </span>
            )}
            <code className="run-dialog__cmd">
              {s.kind === "url"
                ? `Ouvrir ${s.url}`
                : s.kind === "editor"
                  ? "Ouvrir le projet dans l'éditeur"
                  : s.command}
            </code>
            {s.cwd && <span className="faint mono">dans {s.cwd}</span>}
            {dangers[s.id] && (
              <span className="danger-text">
                Attention : cette commande {dangers[s.id]}.
              </span>
            )}
          </li>
        ))}
      </ol>
      {risky && (
        <label className="check-row callout callout--danger">
          <ShieldAlert />
          <input
            type="checkbox"
            className="check"
            checked={ack}
            onChange={(e) => setAck(e.target.checked)}
          />
          J'ai relu les commandes signalées et je veux lancer ce profil
        </label>
      )}
    </Dialog>
  );
}

function ProfileEditor({
  projectId,
  id,
  initial,
  onClose,
  onSaved,
}: {
  projectId: string;
  id: string | null;
  initial: ProfileInput;
  onClose: () => void;
  onSaved: () => void;
}) {
  const [name, setName] = useState(initial.name);
  const [isDefault, setIsDefault] = useState(initial.isDefault);
  const [steps, setSteps] = useState<ProfileStep[]>(initial.steps);
  const patch = (sid: string, p: Partial<ProfileStep>) =>
    setSteps((list) => list.map((s) => (s.id === sid ? { ...s, ...p } : s)));
  const remove = (sid: string) =>
    setSteps((list) =>
      list
        .filter((s) => s.id !== sid)
        .map((s) => ({
          ...s,
          dependsOn: s.dependsOn.filter((d) => d !== sid),
        })),
    );

  const save = async () => {
    try {
      await ipc.profileSave(projectId, id, { name, isDefault, steps });
      toast.success("Profil enregistré");
      onSaved();
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <Dialog
      open
      wide
      onClose={onClose}
      title={id ? "Modifier le profil" : "Nouveau profil de lancement"}
      description="Chaque commande est enregistrée telle quelle et ne s'exécute que lorsque vous lancez le profil."
      footer={
        <>
          <Button variant="ghost" onClick={onClose}>
            Annuler
          </Button>
          <Button
            variant="primary"
            onClick={save}
            disabled={!name.trim() || steps.length === 0}
          >
            Enregistrer
          </Button>
        </>
      }
    >
      <div className="profile-editor">
        <div className="profile-editor__top">
          <label className="field grow">
            <span>Nom</span>
            <input
              className="input"
              autoFocus
              value={name}
              maxLength={80}
              onChange={(e) => setName(e.target.value)}
              placeholder="Développement"
            />
          </label>
          <label className="check-row">
            <input
              type="checkbox"
              className="check"
              checked={isDefault}
              onChange={(e) => setIsDefault(e.target.checked)}
            />
            Profil par défaut
          </label>
        </div>
        {steps.map((s, i) => (
          <fieldset
            key={s.id}
            className={`step-edit ${!s.enabled ? "step-edit--off" : ""}`}
          >
            <div className="step-edit__row">
              <span className="step-edit__num">{i + 1}</span>
              <input
                className="input input--sm grow"
                value={s.name}
                onChange={(e) => patch(s.id, { name: e.target.value })}
                aria-label="Nom de l'étape"
              />
              <select
                className="select input--sm"
                value={s.kind}
                onChange={(e) =>
                  patch(s.id, { kind: e.target.value as ProfileStep["kind"] })
                }
                aria-label="Type d'étape"
              >
                {Object.entries(STEP_KIND_LABELS).map(([k, l]) => (
                  <option key={k} value={k}>
                    {l}
                  </option>
                ))}
              </select>
              <label className="check-row" title="Désactiver sans supprimer">
                <input
                  type="checkbox"
                  className="check"
                  checked={s.enabled}
                  onChange={(e) => patch(s.id, { enabled: e.target.checked })}
                />
                Active
              </label>
              <IconButton
                size="sm"
                label="Supprimer l'étape"
                onClick={() => remove(s.id)}
              >
                <Trash2 />
              </IconButton>
            </div>
            {(s.kind === "process" || s.kind === "task") && (
              <div className="step-edit__row">
                <input
                  className="input input--sm mono grow"
                  placeholder="Commande, ex. npm run dev"
                  value={s.command}
                  onChange={(e) => patch(s.id, { command: e.target.value })}
                  aria-label="Commande"
                />
                <input
                  className="input input--sm mono step-edit__cwd"
                  placeholder="Dossier (racine)"
                  value={s.cwd}
                  onChange={(e) => patch(s.id, { cwd: e.target.value })}
                  aria-label="Dossier"
                />
              </div>
            )}
            {s.kind === "url" && (
              <input
                className="input input--sm mono"
                placeholder="http://localhost:5173"
                value={s.url}
                onChange={(e) => patch(s.id, { url: e.target.value })}
                aria-label="Adresse"
              />
            )}
            {s.kind === "process" && (
              <div className="step-edit__row">
                <span className="faint">Prête quand</span>
                <select
                  className="select input--sm"
                  value={s.ready?.kind ?? "none"}
                  onChange={(e) =>
                    patch(s.id, {
                      ready:
                        e.target.value === "none"
                          ? null
                          : {
                              kind: e.target.value as "port",
                              value: s.ready?.value ?? "",
                            },
                    })
                  }
                  aria-label="Condition de disponibilité"
                >
                  <option value="none">dès le démarrage</option>
                  <option value="port">un port répond</option>
                  <option value="text">la sortie contient</option>
                  <option value="url">une adresse répond</option>
                </select>
                {s.ready && (
                  <input
                    className="input input--sm mono grow"
                    value={s.ready.value}
                    placeholder={
                      s.ready.kind === "port"
                        ? "5173"
                        : s.ready.kind === "url"
                          ? "http://localhost:8000/health"
                          : "ready in"
                    }
                    onChange={(e) =>
                      patch(s.id, {
                        ready: { ...s.ready!, value: e.target.value },
                      })
                    }
                    aria-label="Valeur"
                  />
                )}
                <label className="check-row">
                  <input
                    type="checkbox"
                    className="check"
                    checked={s.restartOnFailure}
                    onChange={(e) =>
                      patch(s.id, { restartOnFailure: e.target.checked })
                    }
                  />
                  Relancer en cas d'échec
                </label>
              </div>
            )}
            {steps.length > 1 && (
              <div className="step-edit__row step-edit__deps">
                <span className="faint">Après</span>
                {steps
                  .filter((o) => o.id !== s.id)
                  .map((o) => (
                    <label key={o.id} className="dep-chip">
                      <input
                        type="checkbox"
                        checked={s.dependsOn.includes(o.id)}
                        onChange={(e) =>
                          patch(s.id, {
                            dependsOn: e.target.checked
                              ? [...s.dependsOn, o.id]
                              : s.dependsOn.filter((d) => d !== o.id),
                          })
                        }
                      />
                      {o.name || o.id}
                    </label>
                  ))}
              </div>
            )}
          </fieldset>
        ))}
        {steps.length < 20 && (
          <Button
            variant="ghost"
            size="sm"
            icon={<Plus />}
            onClick={() => setSteps((l) => [...l, emptyStep(l)])}
          >
            Ajouter une étape
          </Button>
        )}
      </div>
    </Dialog>
  );
}
