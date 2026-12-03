import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useNavigate } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Activity,
  Code2,
  Bot,
  CheckSquare,
  Dna,
  FileText,
  FolderKanban,
  History,
  Home,
  Lightbulb,
  Link2,
  Play,
  Plus,
  Search,
  Settings,
  StickyNote,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { useProjects } from "@/lib/queries";
import { endAllSessions } from "@/lib/useWorkSession";
import type { AppError, GlobalHit } from "@/lib/types";
import { toast, useUi } from "@/app/store";

interface Item {
  id: string;
  group: string;
  icon: React.ReactNode;
  title: string;
  hint?: string | null;
  keywords?: string;
  run: () => void;
}

const KIND_ICON: Record<GlobalHit["kind"], React.ReactNode> = {
  project: <FolderKanban />,
  task: <CheckSquare />,
  idea: <Lightbulb />,
  note: <StickyNote />,
  dna: <Dna />,
  resource: <Link2 />,
  session: <History />,
  file: <FileText />,
};

const KIND_GROUP: Record<GlobalHit["kind"], string> = {
  project: "Projets",
  task: "Tâches",
  idea: "Idées",
  note: "Notes",
  dna: "DNA",
  resource: "Ressources",
  session: "Sessions",
  file: "Fichiers récents",
};

/** Lowercase without accents, for matching "tache" against "Tâche". */
function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

function currentProjectId(): string | null {
  const m = /^#\/projects\/([^/?]+)/.exec(window.location.hash);
  return m ? decodeURIComponent(m[1]) : null;
}

/** Ctrl+K: actions, pages, and search across everything Worket stores. */
export function CommandPalette() {
  const open = useUi((s) => s.paletteOpen);
  const setOpen = useUi((s) => s.setPaletteOpen);
  const navigate = useNavigate();
  const qc = useQueryClient();
  const [q, setQ] = useState("");
  const [debounced, setDebounced] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const listRef = useRef<HTMLDivElement>(null);
  const { data: projects = [] } = useProjects();
  const sessions = useUi((s) => s.sessions);

  useEffect(() => {
    if (open) {
      setQ("");
      setActive(0);
      requestAnimationFrame(() => inputRef.current?.focus());
    }
  }, [open]);
  useEffect(() => {
    const t = setTimeout(() => setDebounced(q), 150);
    return () => clearTimeout(t);
  }, [q]);

  const { data: hits = [], isFetching } = useQuery({
    queryKey: ["global-search", debounced],
    queryFn: () => ipc.globalSearch(debounced, 40),
    enabled: open && debounced.trim().length > 0,
  });

  const close = () => setOpen(false);
  const go = (path: string) => {
    close();
    navigate(path);
  };

  const items: Item[] = useMemo(() => {
    const ui = useUi.getState();
    const here = currentProjectId();
    const hereProject = here ? projects.find((p) => p.id === here) : undefined;
    const actions: Item[] = [
      {
        id: "new-task",
        group: "Actions",
        icon: <CheckSquare />,
        title: "Nouvelle tâche",
        hint: "Ctrl+Maj+N",
        keywords: "ajouter todo",
        run: () => (close(), ui.setQuickTask({ projectId: here })),
      },
      {
        id: "new-idea",
        group: "Actions",
        icon: <Lightbulb />,
        title: "Nouvelle idée",
        keywords: "noter capturer",
        run: () => (close(), ui.setQuickIdea(true)),
      },
      {
        id: "new-project",
        group: "Actions",
        icon: <Plus />,
        title: "Nouveau projet",
        hint: "Ctrl+N",
        keywords: "creer dossier",
        run: () => (close(), ui.setCreateOpen(true)),
      },
      ...(hereProject && !sessions[hereProject.id] && !hereProject.archivedAt
        ? [
            {
              id: "start-session",
              group: "Actions",
              icon: <Play />,
              title: `Démarrer une session sur ${hereProject.name}`,
              keywords: "travailler commencer",
              run: async () => {
                close();
                try {
                  await endAllSessions(hereProject.id);
                  const s = await ipc.sessionStart(hereProject.id);
                  useUi.getState().setSession(hereProject.id, s);
                  qc.invalidateQueries({
                    queryKey: ["project", hereProject.id],
                  });
                  toast.success("Session démarrée");
                } catch (e) {
                  toast.error(e as AppError);
                }
              },
            },
          ]
        : []),
      {
        id: "assistant",
        group: "Actions",
        icon: <Bot />,
        title: "Ouvrir l'assistant",
        hint: "Ctrl+J",
        keywords: "ia ai chat",
        run: () => (close(), ui.setAssistantOpen(true)),
      },
    ];
    if (hereProject) {
      actions.push({
        id: "dev-tab",
        group: "Actions",
        icon: <Code2 />,
        title: `Commandes et profils de ${hereProject.name}`,
        keywords: "developpement lancer dev build test serveur",
        run: () => go(`/projects/${hereProject.id}?tab=dev`),
      });
    }
    const pages: Item[] = [
      {
        id: "home",
        group: "Aller à",
        icon: <Home />,
        title: "Accueil",
        run: () => go("/"),
      },
      {
        id: "work",
        group: "Aller à",
        icon: <CheckSquare />,
        title: "Mon travail",
        keywords: "taches",
        run: () => go("/work"),
      },
      {
        id: "ideas",
        group: "Aller à",
        icon: <Lightbulb />,
        title: "Idées",
        run: () => go("/ideas"),
      },
      {
        id: "projects",
        group: "Aller à",
        icon: <FolderKanban />,
        title: "Tous les projets",
        run: () => go("/projects"),
      },
      {
        id: "snippets",
        group: "Aller à",
        icon: <Code2 />,
        title: "Snippets",
        keywords: "code commandes bouts reutilisables",
        run: () => go("/snippets"),
      },
      {
        id: "processes",
        group: "Aller à",
        icon: <Activity />,
        title: "Processus en cours",
        keywords: "commandes serveurs arreter",
        run: () => go("/processes"),
      },
      {
        id: "settings",
        group: "Aller à",
        icon: <Settings />,
        title: "Réglages",
        hint: "Ctrl+,",
        keywords: "preferences theme",
        run: () => go("/settings"),
      },
    ];

    const text = q.trim();
    if (!text) {
      return [
        ...actions,
        ...pages,
        ...projects.slice(0, 6).map((p) => ({
          id: `p-${p.id}`,
          group: "Projets récents",
          icon: <span className="palette__emoji">{p.icon ?? "◆"}</span>,
          title: p.name,
          hint: p.category,
          run: () => go(`/projects/${p.id}`),
        })),
      ];
    }

    const needle = fold(text);
    const matching = [...actions, ...pages].filter((a) =>
      fold(`${a.title} ${a.keywords ?? ""}`).includes(needle),
    );
    const order = Object.keys(KIND_GROUP) as GlobalHit["kind"][];
    const sorted = [...hits].sort(
      (a, b) => order.indexOf(a.kind) - order.indexOf(b.kind),
    );
    const results: Item[] = sorted.map((h) => ({
      id: `${h.kind}-${h.refId}-${h.projectId ?? ""}`,
      group: KIND_GROUP[h.kind],
      icon: KIND_ICON[h.kind],
      title: h.title,
      hint:
        h.kind === "project"
          ? h.snippet
          : [h.projectName, h.snippet].filter(Boolean).join(" · "),
      run: () => {
        switch (h.kind) {
          case "project":
            return go(`/projects/${h.refId}`);
          case "task":
            close();
            return useUi.getState().setOpenTask(h.refId);
          case "idea":
            return go(`/ideas?open=${encodeURIComponent(h.refId)}`);
          case "note":
            return go(h.projectId ? `/projects/${h.projectId}?tab=notes` : "/");
          case "dna":
            return go(`/projects/${h.projectId}?tab=dna`);
          case "resource":
            close();
            return ipc
              .openResource(h.refId)
              .catch((e) => toast.error(e as AppError));
          case "session":
            return go(`/projects/${h.projectId}?tab=sessions`);
          default:
            return go(
              `/projects/${h.projectId}?tab=files&file=${encodeURIComponent(h.refId)}`,
            );
        }
      },
    }));
    return [
      ...matching,
      ...results,
      {
        id: "ask",
        group: "Assistant",
        icon: <Bot />,
        title: `Demander à l'assistant : « ${text} »`,
        run: () => (close(), useUi.getState().askAssistant(text)),
      },
    ];
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [q, hits, projects, sessions]);

  useEffect(() => setActive(0), [items.length]);
  useEffect(() => {
    listRef.current
      ?.querySelector(".palette__item--active")
      ?.scrollIntoView({ block: "nearest" });
  }, [active]);

  if (!open) return null;
  const searching = q.trim() !== "" && (q !== debounced || isFetching);
  return createPortal(
    <div
      className="scrim scrim--top"
      onMouseDown={(e) => e.target === e.currentTarget && close()}
    >
      <div
        className="palette glass glass--thick glass--sheen"
        role="dialog"
        aria-label="Recherche globale"
      >
        <div className="palette__input">
          <Search />
          <input
            ref={inputRef}
            className="input--bare"
            placeholder="Chercher ou lancer une action : tâches, idées, notes, projets…"
            value={q}
            onChange={(e) => setQ(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Escape") close();
              if (e.key === "ArrowDown") {
                e.preventDefault();
                setActive((a) => Math.min(a + 1, items.length - 1));
              }
              if (e.key === "ArrowUp") {
                e.preventDefault();
                setActive((a) => Math.max(a - 1, 0));
              }
              if (e.key === "Enter") items[active]?.run();
            }}
            aria-activedescendant={items[active]?.id}
          />
          {searching ? (
            <span className="palette__spin" aria-label="Recherche…" />
          ) : (
            <kbd>Échap</kbd>
          )}
        </div>
        <div className="palette__list" role="listbox" ref={listRef}>
          {items.map((it, i) => (
            <div key={it.id} role="presentation">
              {(i === 0 || items[i - 1].group !== it.group) && (
                <div className="palette__group">{it.group}</div>
              )}
              <button
                id={it.id}
                role="option"
                aria-selected={i === active}
                className={`palette__item ${i === active ? "palette__item--active" : ""}`}
                onMouseMove={() => setActive(i)}
                onClick={it.run}
              >
                {it.icon}
                <span className="palette__title truncate">{it.title}</span>
                {it.hint && (
                  <span className="palette__hint truncate">{it.hint}</span>
                )}
              </button>
            </div>
          ))}
        </div>
        <div className="palette__foot faint">
          <span>
            <kbd>↑</kbd>
            <kbd>↓</kbd> naviguer
          </span>
          <span>
            <kbd>Entrée</kbd> ouvrir
          </span>
        </div>
      </div>
    </div>,
    document.body,
  );
}
