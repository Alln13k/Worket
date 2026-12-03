// Ideas inbox: capture in one line, sort later, turn the good ones into work.
import { useEffect, useState } from "react";
import { useSearchParams } from "react-router-dom";
import {
  Lightbulb,
  MoreHorizontal,
  Pin,
  PinOff,
  Search,
  Sparkles,
  Trash2,
} from "lucide-react";
import { useIdeas } from "@/lib/queries";
import {
  ideaExcerpt,
  IDEA_STATUS_LABELS,
  PICKABLE_IDEA_STATUSES,
} from "@/lib/ideas";
import { relativeTime } from "@/lib/format";
import type { Idea, IdeaFilter, IdeaStatus } from "@/lib/types";
import { EmptyState } from "@/components/EmptyState";
import { IconButton } from "@/components/Button";
import { Tabs } from "@/components/Tabs";
import { useMenu, type MenuEntry } from "@/components/Menu";
import { QuickIdea } from "./QuickIdea";
import { IdeaDetail } from "./IdeaDetail";
import { Potential } from "./Potential";
import { useIdeaActions } from "./useIdeaActions";

type View = "open" | IdeaStatus;

const EMPTY: Record<View, string> = {
  open: "Notez ici tout ce qui vous traverse l'esprit. Rien à décider tout de suite : triez quand vous avez le temps, puis transformez les meilleures en projet ou en tâche.",
  new: "Aucune idée en attente de tri.",
  exploring: "Aucune idée à creuser pour le moment.",
  promising: "Aucune idée prometteuse pour le moment.",
  dropped: "Les idées écartées restent ici, au cas où.",
  converted: "Les idées devenues projets ou tâches s'affichent ici.",
};

export function IdeasPage() {
  const [view, setView] = useState<View>("open");
  const [query, setQuery] = useState("");
  const [debounced, setDebounced] = useState("");
  const [params, setParams] = useSearchParams();
  const [open, setOpen] = useState<string | null>(params.get("open"));
  const menu = useMenu();
  const actions = useIdeaActions();

  useEffect(() => {
    const t = setTimeout(() => setDebounced(query.trim()), 150);
    return () => clearTimeout(t);
  }, [query]);
  useEffect(() => {
    const id = params.get("open");
    if (id) {
      setOpen(id);
      setParams({}, { replace: true });
    }
  }, [params, setParams]);

  const filter: IdeaFilter = {
    ...(view === "open" ? {} : { status: view }),
    ...(debounced ? { query: debounced, includeClosed: true } : {}),
  };
  const { data: ideas = [], isLoading } = useIdeas(filter);

  const items = (i: Idea): MenuEntry[] => [
    {
      label: i.pinned ? "Détacher" : "Garder en haut",
      icon: i.pinned ? <PinOff /> : <Pin />,
      onSelect: () => actions.togglePinned(i),
    },
    {
      label: "Analyser avec l'IA",
      icon: <Sparkles />,
      onSelect: () => actions.analyse(i),
    },
    ...(i.status === "converted"
      ? []
      : ([
          "separator",
          { label: "Classer comme", heading: true },
          ...PICKABLE_IDEA_STATUSES.filter((s) => s !== i.status).map((s) => ({
            label: IDEA_STATUS_LABELS[s],
            onSelect: () => actions.setStatus(i, s),
          })),
        ] as MenuEntry[])),
    "separator",
    {
      label: "Supprimer…",
      icon: <Trash2 />,
      danger: true,
      onSelect: () => actions.remove(i),
    },
  ];

  return (
    <div className="page ideas-page">
      <div className="page-head">
        <div>
          <h1>Idées</h1>
          <p>Notez vite, triez plus tard, lancez les meilleures.</p>
        </div>
      </div>

      <QuickIdea
        onCreated={() => {
          // Show the new idea if the current filter would hide it.
          if (view !== "open" && view !== "new") setView("open");
        }}
      />

      <div className="toolbar">
        <Tabs<View>
          label="Filtrer les idées"
          value={view}
          onChange={setView}
          tabs={[
            { key: "open", label: "Ouvertes" },
            ...PICKABLE_IDEA_STATUSES.map((s) => ({
              key: s as View,
              label: IDEA_STATUS_LABELS[s],
            })),
            { key: "converted", label: IDEA_STATUS_LABELS.converted },
          ]}
        />
        <label className="search-field">
          <Search />
          <input
            className="input--bare"
            placeholder="Chercher dans les idées…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
      </div>

      {isLoading ? (
        <div className="spinner" />
      ) : ideas.length === 0 ? (
        <EmptyState
          icon={<Lightbulb />}
          title={
            debounced
              ? "Aucune idée ne correspond"
              : view === "open"
                ? "La boîte à idées est vide"
                : "Rien ici"
          }
        >
          {debounced ? "Essayez d'autres mots." : EMPTY[view]}
        </EmptyState>
      ) : (
        <div className="idea-grid">
          {ideas.map((i) => (
            <article
              key={i.id}
              className={`idea-card glass glass--thin idea-card--${i.status}`}
              tabIndex={0}
              onClick={() => setOpen(i.id)}
              onKeyDown={(e) => e.key === "Enter" && setOpen(i.id)}
              onContextMenu={(e) => {
                e.preventDefault();
                menu.open(e, items(i));
              }}
            >
              <header>
                <span className={`idea-status idea-status--${i.status}`}>
                  {IDEA_STATUS_LABELS[i.status]}
                </span>
                {i.pinned && (
                  <Pin className="idea-card__pin" aria-label="Gardée en haut" />
                )}
                <span className="idea-card__when faint">
                  {relativeTime(i.updatedAt)}
                </span>
                <IconButton
                  size="sm"
                  label="Actions"
                  onClick={(e) => {
                    e.stopPropagation();
                    menu.open(e.currentTarget, items(i));
                  }}
                >
                  <MoreHorizontal />
                </IconButton>
              </header>
              <h3>{i.title}</h3>
              {i.body.trim() && (
                <p className="idea-card__body">{ideaExcerpt(i.body, 160)}</p>
              )}
              {i.convertedName && (
                <p className="idea-card__became">
                  {i.convertedKind === "project" ? "Projet" : "Tâche"} :{" "}
                  {i.convertedName}
                </p>
              )}
              <footer>
                <Potential value={i.potential} />
                {i.projectName && <span className="tag">{i.projectName}</span>}
                {i.tags.slice(0, 3).map((t) => (
                  <span key={t} className="tag">
                    #{t}
                  </span>
                ))}
              </footer>
            </article>
          ))}
        </div>
      )}
      {menu.element}
      <IdeaDetail ideaId={open} onClose={() => setOpen(null)} />
    </div>
  );
}
