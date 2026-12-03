import { useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import {
  AlertTriangle,
  FolderKanban,
  MoreHorizontal,
  Plus,
  Search,
  Star,
} from "lucide-react";
import { useProjects } from "@/lib/queries";
import { relativeTime, STATUS_LABELS } from "@/lib/format";
import type { ProjectStatus } from "@/lib/types";
import { Button, IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { StatusPill } from "@/components/StatusPill";
import { Tabs } from "@/components/Tabs";
import { useMenu } from "@/components/Menu";
import { useUi } from "@/app/store";
import { useProjectMenu } from "./useProjectMenu";
import { ProjectDialog } from "./ProjectDialog";
import { ProjectHealth } from "./ProjectHealth";

type View = "all" | "favorites" | ProjectStatus | "archived";

export function ProjectsPage() {
  const [view, setView] = useState<View>("all");
  const [query, setQuery] = useState("");
  const archived = view === "archived";
  const { data: projects = [], isLoading } = useProjects({
    archived,
    query: query || undefined,
  });
  const navigate = useNavigate();
  const menu = useMenu();
  const actions = useProjectMenu();
  const sessions = useUi((s) => s.sessions);
  const setCreateOpen = useUi((s) => s.setCreateOpen);

  const shown = useMemo(
    () =>
      view === "all" || view === "archived"
        ? projects
        : view === "favorites"
          ? projects.filter((p) => p.favorite)
          : projects.filter((p) => p.status === view),
    [projects, view],
  );

  return (
    <div className="page">
      <div className="page-head">
        <div>
          <h1>Projets</h1>
          <p>Tous les dossiers reliés à Worket.</p>
        </div>
        <Button
          variant="primary"
          icon={<Plus />}
          onClick={() => setCreateOpen(true)}
        >
          Nouveau projet
        </Button>
      </div>

      <div className="toolbar">
        <Tabs<View>
          label="Filtrer les projets"
          value={view}
          onChange={setView}
          tabs={[
            { key: "all", label: "Tous" },
            { key: "favorites", label: "Favoris" },
            ...(["active", "idea", "paused", "done"] as ProjectStatus[]).map(
              (s) => ({ key: s, label: STATUS_LABELS[s] }),
            ),
            { key: "archived", label: "Archivés" },
          ]}
        />
        <label className="search-field">
          <Search />
          <input
            className="input--bare"
            placeholder="Filtrer par nom, catégorie…"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
          />
        </label>
      </div>

      <section className="panel glass project-table">
        {!isLoading && shown.length === 0 ? (
          <EmptyState
            icon={<FolderKanban />}
            title={
              archived
                ? "Aucun projet archivé"
                : query
                  ? "Aucun projet ne correspond"
                  : "Aucun projet ici"
            }
            action={
              !archived && !query ? (
                <Button
                  variant="primary"
                  icon={<Plus />}
                  onClick={() => setCreateOpen(true)}
                >
                  Relier un dossier
                </Button>
              ) : undefined
            }
          >
            {archived
              ? "Les projets archivés quittent l'accueil mais gardent toute leur mémoire."
              : "Un projet, c'est un dossier de votre disque avec sa mémoire : notes, objectifs, sessions."}
          </EmptyState>
        ) : (
          <div role="table" aria-label="Projets">
            {shown.map((p) => (
              <div
                key={p.id}
                role="row"
                tabIndex={0}
                className="project-row"
                onClick={() => navigate(`/projects/${p.id}`)}
                onKeyDown={(e) =>
                  e.key === "Enter" && navigate(`/projects/${p.id}`)
                }
                onContextMenu={(e) => {
                  e.preventDefault();
                  menu.open(e, actions.items(p));
                }}
              >
                <ProjectGlyph project={p} />
                <div className="project-row__main">
                  <div className="project-row__name">
                    <span className="truncate">{p.name}</span>
                    {p.favorite && (
                      <Star className="fav-star" aria-label="Favori" />
                    )}
                    {sessions[p.id] && (
                      <span className="live-dot" title="Session en cours" />
                    )}
                  </div>
                  <div className="project-row__sub truncate">
                    {!p.rootExists ? (
                      <span className="warn">
                        <AlertTriangle /> Dossier introuvable
                      </span>
                    ) : (
                      p.description || (
                        <span className="mono">{p.rootPath}</span>
                      )
                    )}
                  </div>
                </div>
                <div className="project-row__tags">
                  {p.category && <span className="tag">{p.category}</span>}
                  {p.tags.slice(0, 2).map((t) => (
                    <span key={t} className="tag">
                      {t}
                    </span>
                  ))}
                </div>
                <ProjectHealth project={p} />
                <StatusPill status={p.status} />
                <span className="project-row__when faint">
                  {p.lastOpenedAt
                    ? relativeTime(p.lastOpenedAt)
                    : "jamais ouvert"}
                </span>
                <IconButton
                  label="Actions"
                  onClick={(e) => {
                    e.stopPropagation();
                    menu.open(e.currentTarget, actions.items(p));
                  }}
                >
                  <MoreHorizontal />
                </IconButton>
              </div>
            ))}
          </div>
        )}
      </section>
      {menu.element}
      <ProjectDialog
        open={!!actions.editing}
        project={actions.editing ?? undefined}
        onClose={actions.closeEditor}
      />
    </div>
  );
}
