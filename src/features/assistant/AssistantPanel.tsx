// The assistant, docked on the right of the stage. Opened by the robot buttons or Ctrl+J.
import {
  useEffect,
  useMemo,
  useRef,
  useState,
  type KeyboardEvent,
} from "react";
import { useMatch, useNavigate } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowUp,
  Bot,
  Check,
  History,
  Square,
  SquarePen,
  Trash2,
  X,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useProject, useSettings } from "@/lib/queries";
import { relativeTime } from "@/lib/format";
import { Button, IconButton } from "@/components/Button";
import { Markdown } from "@/components/Markdown";
import { useMenu } from "@/components/Menu";
import type { AppError, PendingAction, Settings } from "@/lib/types";
import { confirm, toast, useUi } from "@/app/store";
import { useAssistant } from "./useAssistant";

export const aiProvidersKey = ["ai-providers"] as const;

export function useAiProviders() {
  return useQuery({
    queryKey: aiProvidersKey,
    queryFn: ipc.aiProviders,
    staleTime: 60_000,
  });
}

/** True when a provider, a model and (if needed) a key are set. */
export function useAiReady() {
  const { data: s } = useSettings();
  const { data: providers = [] } = useAiProviders();
  const p = providers.find((x) => x.id === s?.aiProvider);
  const ready = !!(
    s?.aiProvider &&
    s.aiModel &&
    p &&
    (!p.needsKey || p.hasKey)
  );
  return { ready, provider: p, model: s?.aiModel ?? null };
}

const PROJECT_ACTIONS: [string, string][] = [
  [
    "Résume ce projet",
    "Résume ce projet : ce que c'est, où il en est, ce qui a changé récemment.",
  ],
  [
    "Que faire ensuite ?",
    "D'après l'état du projet (prochaine étape, objectifs, notes, activité récente), que devrais-je faire ensuite ? Donne 3 actions concrètes, la plus importante d'abord.",
  ],
  [
    "Travail inachevé",
    "Trouve le travail inachevé et les idées oubliées dans ce projet : objectifs ouverts, notes qui annoncent quelque chose, TODO dans le code.",
  ],
  [
    "Fais le point",
    "Fais le point sur mes progrès dans ce projet depuis les dernières sessions.",
  ],
  [
    "Feuille de route",
    "Propose une feuille de route réaliste pour ce projet, en étapes courtes, à partir de ses objectifs et de son DNA.",
  ],
  [
    "Architecture",
    "Explique l'architecture de ce projet à partir de ses fichiers (structure, rôles des dossiers principaux, technologies).",
  ],
  [
    "Problèmes potentiels",
    "Cherche les problèmes potentiels de ce projet : risques, blocages, incohérences entre le DNA, les objectifs et le code.",
  ],
];

const GLOBAL_ACTIONS: [string, string][] = [
  [
    "Quel projet mérite mon attention ?",
    "Parmi mes projets, lequel mérite mon attention en ce moment, et pourquoi ?",
  ],
  [
    "Projets en pause",
    "Liste mes projets en pause ou oubliés, avec la dernière chose faite sur chacun.",
  ],
  [
    "Organise ma semaine",
    "Aide-moi à organiser ma semaine à partir de mes projets actifs et de leurs prochaines étapes.",
  ],
];

export function AssistantPanel() {
  const open = useUi((s) => s.assistantOpen);
  const setOpen = useUi((s) => s.setAssistantOpen);
  const match = useMatch("/projects/:id");
  const projectId = match?.params.id ?? null;
  const { data: project } = useProject(projectId ?? undefined);
  const { ready, provider, model } = useAiReady();
  const { data: settings } = useSettings();
  const a = useAssistant(projectId, open && ready);
  const navigate = useNavigate();
  const menu = useMenu();
  const qc = useQueryClient();
  const [draft, setDraft] = useState("");
  const scroller = useRef<HTMLDivElement>(null);
  const input = useRef<HTMLTextAreaElement>(null);

  // Keep the newest message in view while streaming.
  useEffect(() => {
    const el = scroller.current;
    if (el) el.scrollTop = el.scrollHeight;
  }, [a.messages, a.pending, a.running]);

  useEffect(() => {
    if (open && ready) input.current?.focus();
  }, [open, ready, projectId]);

  // A contextual action asked from elsewhere (workspace, dashboard).
  const queued = useUi((s) => s.assistantPrompt);
  useEffect(() => {
    if (!open || !ready || !queued || a.running || a.pending) return;
    const p = useUi.getState().takeAssistantPrompt();
    if (p) submit(p);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, ready, queued, a.running, a.pending]);

  const actions = projectId ? PROJECT_ACTIONS : GLOBAL_ACTIONS;
  const scopeLabel = projectId
    ? (project?.name ?? "Projet")
    : "Tous les projets";

  async function submit(text: string) {
    const err = await a.send(text);
    if (err) toast.error(err);
    else setDraft("");
  }

  const onKey = (e: KeyboardEvent<HTMLTextAreaElement>) => {
    if (e.key === "Enter" && !e.shiftKey) {
      e.preventDefault();
      submit(draft);
    } else if (e.key === "Escape") {
      setOpen(false);
    }
  };

  const showHistory = (el: HTMLElement) =>
    menu.open(el, [
      { label: "Conversations", heading: true },
      ...(a.history.length
        ? a.history.map((c) => ({
            label: `${c.title} · ${relativeTime(c.updatedAt)}`,
            icon: c.id === a.conv?.id ? <Check /> : undefined,
            onSelect: () => a.open(c.id),
          }))
        : [
            {
              label: "Aucune pour l'instant",
              disabled: true,
              onSelect: () => {},
            },
          ]),
      "separator",
      {
        label: "Supprimer cette conversation",
        icon: <Trash2 />,
        danger: true,
        disabled: !a.conv,
        onSelect: async () => {
          if (
            await confirm({
              title: "Supprimer la conversation ?",
              message:
                "Les messages seront effacés. Les actions déjà appliquées restent.",
              confirmLabel: "Supprimer",
              danger: true,
            })
          ) {
            a.remove().catch((e) => toast.error(e as AppError));
          }
        },
      },
    ]);

  const noticeSeen = settings?.aiNoticeSeen ?? true;
  const acceptNotice = async () => {
    try {
      qc.setQueryData<Settings>(
        qk.settings,
        await ipc.settingsSet("aiNoticeSeen", "true"),
      );
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  const thinking = useMemo(() => {
    const last = a.messages[a.messages.length - 1];
    return a.running && (!last || last.role !== "assistant");
  }, [a.running, a.messages]);

  if (!open) return null;

  return (
    <aside className="assistant glass glass--thin" aria-label="Assistant IA">
      <header className="assistant__head">
        <span className="assistant__mark">
          <Bot />
        </span>
        <div className="assistant__title">
          <strong>Assistant</strong>
          <span className="truncate" title={scopeLabel}>
            {scopeLabel}
          </span>
        </div>
        {ready && (
          <>
            <IconButton
              size="sm"
              label="Historique"
              onClick={(e) => {
                a.loadHistory();
                showHistory(e.currentTarget);
              }}
            >
              <History />
            </IconButton>
            <IconButton
              size="sm"
              label="Nouvelle conversation"
              onClick={() => a.open(null)}
              disabled={a.running}
            >
              <SquarePen />
            </IconButton>
          </>
        )}
        <IconButton
          size="sm"
          label="Fermer (Ctrl+J)"
          onClick={() => setOpen(false)}
        >
          <X />
        </IconButton>
      </header>

      {!ready ? (
        <div className="assistant__setup">
          <Bot />
          <h3>Choisissez une IA</h3>
          <p>
            Groq, OpenAI, Claude, Gemini, Mistral, OpenRouter ou Ollama sur
            votre PC. Vous utilisez votre propre clé ; elle reste dans Windows.
          </p>
          <Button
            variant="primary"
            onClick={() => navigate("/settings#assistant")}
          >
            Configurer l'assistant
          </Button>
        </div>
      ) : (
        <>
          <div className="assistant__scroll" ref={scroller}>
            {a.messages.length === 0 && !a.pending && (
              <div className="assistant__intro">
                <p>
                  {projectId
                    ? "Je peux lire ce projet (fichiers, notes, DNA, sessions) et proposer des actions. Rien n'est modifié sans votre accord."
                    : "Je vois tous vos projets. Ouvrez-en un pour que je travaille dedans."}
                </p>
                <div className="assistant__chips">
                  {actions.map(([label, prompt]) => (
                    <button
                      key={label}
                      className="chip-btn"
                      onClick={() => submit(prompt)}
                    >
                      {label}
                    </button>
                  ))}
                </div>
              </div>
            )}
            {a.messages.map((m, i) =>
              m.role === "tool" ? (
                <div
                  key={i}
                  className={`msg-tool ${m.error ? "msg-tool--error" : ""}`}
                >
                  {m.text}
                </div>
              ) : m.role === "user" ? (
                <div key={i} className="msg msg--user">
                  {m.text}
                </div>
              ) : (
                <div
                  key={i}
                  className={`msg msg--ai ${m.error ? "msg--error" : ""}`}
                >
                  {m.error ? m.text : <Markdown text={m.text} />}
                </div>
              ),
            )}
            {thinking && (
              <div className="msg-typing" aria-label="L'assistant réfléchit">
                <span />
                <span />
                <span />
              </div>
            )}
            {a.pending && (
              <ActionCard
                action={a.pending}
                onResolve={async (ok) => {
                  const e = await a.resolve(ok);
                  if (e) toast.error(e);
                }}
              />
            )}
          </div>

          {!noticeSeen && (
            <div className="assistant__notice">
              <p>
                {provider?.id === "ollama"
                  ? "Ollama tourne sur votre PC : la conversation ne quitte pas l'ordinateur."
                  : `Vos messages et ce que l'assistant lit dans vos projets sont envoyés à ${provider?.label ?? "votre fournisseur"}.`}
              </p>
              <Button size="sm" onClick={acceptNotice}>
                Compris
              </Button>
            </div>
          )}

          <div className="assistant__composer">
            <textarea
              ref={input}
              rows={1}
              value={draft}
              placeholder={
                a.pending
                  ? "Répondez d'abord à l'action proposée"
                  : projectId
                    ? "Demandez quelque chose sur ce projet…"
                    : "Demandez quelque chose…"
              }
              disabled={!!a.pending}
              onChange={(e) => setDraft(e.target.value)}
              onKeyDown={onKey}
              aria-label="Message pour l'assistant"
            />
            {a.running ? (
              <IconButton
                label="Arrêter"
                className="assistant__send"
                onClick={a.stop}
              >
                <Square />
              </IconButton>
            ) : (
              <IconButton
                label="Envoyer (Entrée)"
                className="assistant__send"
                disabled={!draft.trim() || !!a.pending}
                onClick={() => submit(draft)}
              >
                <ArrowUp />
              </IconButton>
            )}
          </div>
          <div className="assistant__foot faint">
            {a.conv
              ? `${a.conv.model}`
              : `${provider?.label ?? ""} · ${model ?? ""}`}
          </div>
        </>
      )}
      {menu.element}
    </aside>
  );
}

function ActionCard({
  action,
  onResolve,
}: {
  action: PendingAction;
  onResolve: (approve: boolean) => void;
}) {
  const [busy, setBusy] = useState(false);
  const act = (ok: boolean) => {
    setBusy(true);
    onResolve(ok);
  };
  const danger = action.name === "delete_path";
  return (
    <div
      className={`action-card glass glass--thick ${danger ? "action-card--danger" : ""}`}
      role="group"
      aria-label="Action proposée"
    >
      <div className="action-card__label">L'assistant propose</div>
      <strong>{action.title}</strong>
      {action.details.length > 0 && (
        <div className="action-card__details">
          {action.details.map((d, i) => (
            <p key={i} className={i === 0 ? "faint" : ""}>
              {d}
            </p>
          ))}
        </div>
      )}
      <div className="action-card__buttons">
        <Button
          size="sm"
          variant={danger ? "danger" : "primary"}
          disabled={busy}
          onClick={() => act(true)}
        >
          Appliquer
        </Button>
        <Button
          size="sm"
          variant="ghost"
          disabled={busy}
          onClick={() => act(false)}
        >
          Refuser
        </Button>
      </div>
    </div>
  );
}

/** Robot button for headers. */
export function AssistantToggle() {
  const open = useUi((s) => s.assistantOpen);
  const setOpen = useUi((s) => s.setAssistantOpen);
  return (
    <IconButton
      label="Assistant IA (Ctrl+J)"
      className={open ? "icon-btn--on" : ""}
      aria-pressed={open}
      onClick={() => setOpen(!open)}
    >
      <Bot />
    </IconButton>
  );
}
