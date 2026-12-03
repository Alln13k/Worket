import { useMemo, useState } from "react";
import { useNavigate } from "react-router-dom";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  ArrowRight,
  Check,
  EyeOff,
  FolderPlus,
  GripVertical,
  LayoutGrid,
  Maximize2,
  Minimize2,
  Plus,
  RotateCcw,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useProjects, useSettings } from "@/lib/queries";
import { dayPhrase, formatDuration, greeting, timeOfDay } from "@/lib/format";
import {
  DEFAULT_LAYOUT,
  moveWidget,
  parseLayout,
  WIDGET_LABELS,
  type WidgetId,
  type WidgetSlot,
} from "@/lib/dashboard";
import { Button } from "@/components/Button";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { toast, useUi } from "@/app/store";
import type { AppError, Project, RecentSession, Settings } from "@/lib/types";
import { WIDGETS } from "./widgets";

export function Dashboard() {
  const navigate = useNavigate();
  const { data: projects = [], isLoading } = useProjects();
  const { data: recentSessions = [] } = useQuery({
    queryKey: qk.recentSessions,
    queryFn: () => ipc.sessionsRecent(6),
  });
  const setCreateOpen = useUi((s) => s.setCreateOpen);
  const liveSessions = useUi((s) => s.sessions);

  const last = recentSessions[0];
  const lastProject =
    last && projects.find((p) => p.id === last.session.projectId);
  const liveProject = projects.find((p) => liveSessions[p.id]);

  if (!isLoading && projects.length === 0) {
    return (
      <div className="page">
        <section className="hero hero--welcome glass glass--sheen">
          <div className="hero__text">
            <p className="hero__greeting">{greeting()}.</p>
            <h1 className="hero__title">Tout commence ici.</h1>
            <p className="hero__lede">
              Reliez le dossier d'un projet. Worket garde ses notes, ses
              objectifs et le fil de vos sessions, pour que vous sachiez
              toujours où vous en étiez.
            </p>
            <Button
              variant="primary"
              size="lg"
              icon={<FolderPlus />}
              onClick={() => setCreateOpen(true)}
            >
              Relier un premier dossier
            </Button>
          </div>
        </section>
      </div>
    );
  }

  return (
    <div className="page">
      <Hero
        greetingText={greeting()}
        live={liveProject}
        last={last}
        lastProject={lastProject}
        onOpen={(id) => navigate(`/projects/${id}`)}
      />
      <WidgetGrid />
    </div>
  );
}

function WidgetGrid() {
  const qc = useQueryClient();
  const { data: settings } = useSettings();
  const [editing, setEditing] = useState(false);
  const [dragging, setDragging] = useState<WidgetId | null>(null);
  const layout = useMemo(
    () => parseLayout(settings?.dashboardLayout),
    [settings?.dashboardLayout],
  );

  const save = async (next: WidgetSlot[]) => {
    // Optimistic: the grid follows at once, the setting is written behind.
    qc.setQueryData<Settings>(qk.settings, (s) =>
      s ? { ...s, dashboardLayout: JSON.stringify(next) } : s,
    );
    try {
      qc.setQueryData<Settings>(
        qk.settings,
        await ipc.settingsSet("dashboardLayout", JSON.stringify(next)),
      );
    } catch (e) {
      toast.error(e as AppError);
      qc.invalidateQueries({ queryKey: qk.settings });
    }
  };
  const patch = (id: WidgetId, p: Partial<WidgetSlot>) =>
    save(layout.map((w) => (w.id === id ? { ...w, ...p } : w)));
  const hidden = layout.filter((w) => !w.visible);

  return (
    <>
      <div className="dash-toolbar">
        {editing && (
          <span className="faint">
            Glissez les blocs pour les réordonner. Les blocs masqués restent
            disponibles ci-dessous.
          </span>
        )}
        {editing && (
          <Button
            variant="ghost"
            size="sm"
            icon={<RotateCcw />}
            onClick={() => save(DEFAULT_LAYOUT)}
          >
            Disposition d'origine
          </Button>
        )}
        <Button
          size="sm"
          variant={editing ? "primary" : "ghost"}
          icon={editing ? <Check /> : <LayoutGrid />}
          onClick={() => setEditing(!editing)}
        >
          {editing ? "Terminé" : "Personnaliser"}
        </Button>
      </div>
      <div className={`dash-grid ${editing ? "dash-grid--editing" : ""}`}>
        {layout
          .filter((w) => w.visible)
          .map((w) => {
            const Widget = WIDGETS[w.id];
            return (
              <div
                key={w.id}
                className={`widget ${w.wide ? "widget--wide" : ""} ${dragging === w.id ? "widget--dragging" : ""}`}
                draggable={editing}
                onDragStart={(e) => {
                  e.dataTransfer.setData("application/x-worket-widget", w.id);
                  e.dataTransfer.effectAllowed = "move";
                  setDragging(w.id);
                }}
                onDragEnd={() => setDragging(null)}
                onDragOver={(e) => editing && dragging && e.preventDefault()}
                onDrop={(e) => {
                  e.preventDefault();
                  const id = e.dataTransfer.getData(
                    "application/x-worket-widget",
                  ) as WidgetId;
                  if (id) save(moveWidget(layout, id, w.id));
                  setDragging(null);
                }}
              >
                {editing && (
                  <div className="widget__bar">
                    <GripVertical className="widget__grip" />
                    <span>{WIDGET_LABELS[w.id]}</span>
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={w.wide ? <Minimize2 /> : <Maximize2 />}
                      onClick={() => patch(w.id, { wide: !w.wide })}
                    >
                      {w.wide ? "Normal" : "Large"}
                    </Button>
                    <Button
                      size="sm"
                      variant="ghost"
                      icon={<EyeOff />}
                      onClick={() => patch(w.id, { visible: false })}
                    >
                      Masquer
                    </Button>
                  </div>
                )}
                <div
                  className="widget__body"
                  inert={editing ? true : undefined}
                >
                  <Widget />
                </div>
              </div>
            );
          })}
      </div>
      {editing && hidden.length > 0 && (
        <div className="dash-hidden">
          <span className="faint">Blocs masqués :</span>
          {hidden.map((w) => (
            <Button
              key={w.id}
              size="sm"
              icon={<Plus />}
              onClick={() => patch(w.id, { visible: true })}
            >
              {WIDGET_LABELS[w.id]}
            </Button>
          ))}
        </div>
      )}
    </>
  );
}

function Hero({
  greetingText,
  live,
  last,
  lastProject,
  onOpen,
}: {
  greetingText: string;
  live?: Project;
  last?: RecentSession;
  lastProject?: Project;
  onOpen: (id: string) => void;
}) {
  if (live) {
    return (
      <section className="hero glass glass--sheen">
        <div className="hero__text">
          <p className="hero__greeting">{greetingText}.</p>
          <h1 className="hero__title">
            Vous êtes en pleine session sur {live.name}.
          </h1>
          <Button
            variant="primary"
            size="lg"
            icon={<ArrowRight />}
            onClick={() => onOpen(live.id)}
          >
            Revenir à {live.name}
          </Button>
        </div>
        <ProjectGlyph project={live} size="lg" />
      </section>
    );
  }
  if (!last || !lastProject) {
    return (
      <section className="hero glass glass--sheen">
        <div className="hero__text">
          <p className="hero__greeting">{greetingText}.</p>
          <h1 className="hero__title">
            Sur quoi travaillez-vous aujourd'hui ?
          </h1>
          <p className="hero__lede">
            Ouvrez un projet pour commencer une session. Worket s'en souviendra
            la prochaine fois.
          </p>
        </div>
      </section>
    );
  }
  const when = last.session.endedAt ?? last.session.startedAt;
  return (
    <section className="hero glass glass--sheen">
      <div className="hero__text">
        <p className="hero__greeting">{greetingText}. Bon retour.</p>
        <h1 className="hero__title">
          Vous travailliez sur {lastProject.name} {dayPhrase(when)}
          {dayPhrase(when) === "aujourd'hui" ? ` à ${timeOfDay(when)}` : ""}.
        </h1>
        {last.session.nextAction ? (
          <p className="hero__next">
            <span>Prochaine étape notée</span>
            {last.session.nextAction}
          </p>
        ) : last.session.summary ? (
          <p className="hero__lede">{last.session.summary}</p>
        ) : (
          <p className="hero__lede">
            {formatDuration(last.session.durationSecs)} de travail
            {last.session.filesCount > 0
              ? `, ${last.session.filesCount} fichier${last.session.filesCount > 1 ? "s" : ""} ouvert${last.session.filesCount > 1 ? "s" : ""}`
              : ""}
            .
          </p>
        )}
        <Button
          variant="primary"
          size="lg"
          icon={<ArrowRight />}
          onClick={() => onOpen(lastProject.id)}
        >
          Reprendre {lastProject.name}
        </Button>
      </div>
      <ProjectGlyph project={lastProject} size="lg" />
    </section>
  );
}
