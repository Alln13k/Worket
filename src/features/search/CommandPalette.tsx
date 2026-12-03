import { useEffect, useMemo, useRef, useState } from "react";
import { createPortal } from "react-dom";
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  Dna,
  FileText,
  FolderKanban,
  Home,
  Plus,
  Search,
  Settings,
  StickyNote,
  CheckSquare,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { useProjects } from "@/lib/queries";
import type { GlobalHit } from "@/lib/types";
import { useUi } from "@/app/store";

interface Item {
  id: string;
  icon: React.ReactNode;
  title: string;
  hint?: string | null;
  run: () => void;
}

const KIND_ICON: Record<GlobalHit["kind"], React.ReactNode> = {
  project: <FolderKanban />,
  note: <StickyNote />,
  dna: <Dna />,
  file: <FileText />,
};

/** Ctrl+K: jump to a project, note, DNA section or recent file. */
/** Lowercase without accents, for matching "tache" against "Tâche". */
function fold(s: string): string {
  return s.normalize("NFD").replace(/\p{M}/gu, "").toLowerCase();
}

export function CommandPalette() {
  const open = useUi((s) => s.paletteOpen);
  const setOpen = useUi((s) => s.setPaletteOpen);
  const setCreateOpen = useUi((s) => s.setCreateOpen);
  const navigate = useNavigate();
  const [q, setQ] = useState("");
  const [debounced, setDebounced] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const { data: projects = [] } = useProjects();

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

  const { data: hits = [] } = useQuery({
    queryKey: ["global-search", debounced],
    queryFn: () => ipc.globalSearch(debounced, 30),
    enabled: open && debounced.trim().length > 0,
  });

  const close = () => setOpen(false);
  const go = (path: string) => {
    close();
    navigate(path);
  };

  const items: Item[] = useMemo(() => {
    const actions: Item[] = [
      {
        id: "new",
        icon: <Plus />,
        title: "Nouveau projet",
        hint: "Ctrl+N",
        run: () => (close(), setCreateOpen(true)),
      },
      {
        id: "new-task",
        icon: <CheckSquare />,
        title: "Nouvelle tâche",
        hint: "Ctrl+Maj+N",
        run: () => {
          close();
          const m = /^#\/projects\/([^/?]+)/.exec(window.location.hash);
          useUi
            .getState()
            .setQuickTask({ projectId: m ? decodeURIComponent(m[1]) : null });
        },
      },
      { id: "home", icon: <Home />, title: "Accueil", run: () => go("/") },
      {
        id: "work",
        icon: <CheckSquare />,
        title: "Mon travail",
        run: () => go("/work"),
      },
      {
        id: "projects",
        icon: <FolderKanban />,
        title: "Tous les projets",
        run: () => go("/projects"),
      },
      {
        id: "settings",
        icon: <Settings />,
        title: "Réglages",
        hint: "Ctrl+,",
        run: () => go("/settings"),
      },
    ];
    if (!q.trim()) {
      return [
        ...actions,
        ...projects.slice(0, 6).map((p) => ({
          id: `p-${p.id}`,
          icon: <span className="palette__emoji">{p.icon ?? "◆"}</span>,
          title: p.name,
          hint: p.category,
          run: () => go(`/projects/${p.id}`),
        })),
      ];
    }
    const needle = fold(q.trim());
    const matching = actions.filter((a) => fold(a.title).includes(needle));
    return [
      ...matching,
      ...hits.map((h) => ({
        id: `${h.kind}-${h.refId}`,
        icon: KIND_ICON[h.kind],
        title: h.title,
        hint:
          h.kind === "project"
            ? h.snippet
            : [h.projectName, h.snippet].filter(Boolean).join(" · "),
        run: () => {
          if (h.kind === "project") go(`/projects/${h.refId}`);
          else if (h.kind === "note")
            go(h.projectId ? `/projects/${h.projectId}?tab=notes` : "/");
          else if (h.kind === "dna") go(`/projects/${h.projectId}?tab=dna`);
          else
            go(
              `/projects/${h.projectId}?tab=files&file=${encodeURIComponent(h.refId)}`,
            );
        },
      })),
    ];
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [q, hits, projects]);

  useEffect(() => setActive(0), [items.length]);

  if (!open) return null;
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
            placeholder="Projets, notes, DNA, fichiers récents…"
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
          <kbd>Échap</kbd>
        </div>
        <div className="palette__list" role="listbox">
          {q.trim() && items.length === 0 && (
            <p className="faint palette__empty">Rien trouvé pour « {q} ».</p>
          )}
          {items.map((it, i) => (
            <button
              key={it.id}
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
          ))}
        </div>
      </div>
    </div>,
    document.body,
  );
}
