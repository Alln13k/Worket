// Dashboard widgets. Each one is a self-contained panel.
import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { CalendarClock, FileText, History, Lightbulb } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useIdeas, useProjects, useTasks } from "@/lib/queries";
import { dirName, fileName, formatDuration, relativeTime } from "@/lib/format";
import { daysUntil, dueLabel, dueState, groupMyWork } from "@/lib/tasks";
import { IDEA_STATUS_LABELS } from "@/lib/ideas";
import { Button } from "@/components/Button";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { StatusPill } from "@/components/StatusPill";
import { useUi } from "@/app/store";
import { TaskRow } from "@/features/tasks/TaskRow";
import { useTaskActions } from "@/features/tasks/useTaskActions";
import { ProjectHealth } from "@/features/projects/ProjectHealth";
import { QuickNotes } from "./QuickNotes";
import type { WidgetId } from "@/lib/dashboard";

function Head({ title, action }: { title: string; action?: React.ReactNode }) {
  return (
    <div className="section-title">
      <h2>{title}</h2>
      {action}
    </div>
  );
}

function TodayWidget() {
  const navigate = useNavigate();
  const actions = useTaskActions();
  const { data: tasks = [] } = useTasks({});
  const groups = groupMyWork(tasks).filter(
    (g) => g.key === "overdue" || g.key === "today",
  );
  const list = groups.flatMap((g) => g.tasks).slice(0, 6);
  return (
    <section className="panel glass">
      <Head
        title="Aujourd'hui"
        action={
          <Button variant="ghost" size="sm" onClick={() => navigate("/work")}>
            Mon travail
          </Button>
        }
      />
      {list.length === 0 ? (
        <p className="faint">
          Rien d'urgent : aucune tâche en retard ni prévue aujourd'hui.
        </p>
      ) : (
        <div className="task-list">
          {list.map((t) => (
            <TaskRow
              key={t.id}
              task={t}
              compact
              showProject
              onToggle={actions.toggleDone}
              onOpen={(x) => useUi.getState().setOpenTask(x.id)}
            />
          ))}
        </div>
      )}
    </section>
  );
}

function WeekWidget() {
  const { data: w } = useQuery({
    queryKey: ["stats", "week"],
    queryFn: ipc.statsWeek,
    refetchInterval: 120_000,
  });
  const max = Math.max(1, ...(w?.days.map((d) => d.secs) ?? [1]));
  const dayName = (d: string) =>
    new Date(`${d}T12:00:00`).toLocaleDateString("fr-FR", {
      weekday: "narrow",
    });
  return (
    <section className="panel glass week-widget">
      <Head title="Ma semaine" />
      <div className="week-widget__figures">
        <div>
          <strong>{w ? formatDuration(w.sessionSecs) || "0 min" : "…"}</strong>
          <span>
            de travail en {w?.sessions ?? 0} session
            {(w?.sessions ?? 0) > 1 ? "s" : ""}
          </span>
        </div>
        <div>
          <strong>{w?.tasksDone ?? "…"}</strong>
          <span>
            tâche{(w?.tasksDone ?? 0) > 1 ? "s" : ""} terminée
            {(w?.tasksDone ?? 0) > 1 ? "s" : ""}
          </span>
        </div>
        <div>
          <strong>{w?.ideasAdded ?? "…"}</strong>
          <span>
            idée{(w?.ideasAdded ?? 0) > 1 ? "s" : ""} notée
            {(w?.ideasAdded ?? 0) > 1 ? "s" : ""}
          </span>
        </div>
      </div>
      <div className="week-bars" aria-label="Temps de travail par jour">
        {w?.days.map((d, i) => (
          <div
            key={d.day}
            className={`week-bars__day ${i === 6 ? "is-today" : ""}`}
            title={`${d.day} : ${d.secs ? formatDuration(d.secs) : "rien"}`}
          >
            <span
              className="week-bars__bar"
              style={{
                height: `${Math.max(d.secs ? 8 : 3, (d.secs / max) * 100)}%`,
              }}
            />
            <span className="week-bars__label">{dayName(d.day)}</span>
          </div>
        ))}
      </div>
    </section>
  );
}

function PinnedWidget() {
  const navigate = useNavigate();
  const { data: projects = [] } = useProjects();
  const pinned = projects.filter((p) => p.pinned);
  return (
    <section className="panel glass">
      <Head title="Épinglés" />
      {pinned.length === 0 ? (
        <p className="faint">
          Épinglez un projet depuis son menu pour le garder sous la main.
        </p>
      ) : (
        <div className="pinned-strip">
          {pinned.map((p) => (
            <button
              key={p.id}
              className="pinned-tile"
              onClick={() => navigate(`/projects/${p.id}`)}
            >
              <ProjectGlyph project={p} />
              <span className="pinned-tile__name truncate">{p.name}</span>
              <span className="pinned-tile__meta">
                <StatusPill status={p.status} />
                <span className="faint">
                  {p.lastOpenedAt ? relativeTime(p.lastOpenedAt) : "nouveau"}
                </span>
              </span>
            </button>
          ))}
        </div>
      )}
    </section>
  );
}

function ActiveWidget() {
  const navigate = useNavigate();
  const { data: projects = [] } = useProjects();
  const active = projects.filter((p) => p.status === "active").slice(0, 6);
  return (
    <section className="panel glass">
      <Head
        title="Projets en cours"
        action={
          <Button
            variant="ghost"
            size="sm"
            onClick={() => navigate("/projects")}
          >
            Tous les projets
          </Button>
        }
      />
      {active.length === 0 ? (
        <p className="faint">Aucun projet marqué « En cours ».</p>
      ) : (
        <div className="row-list">
          {active.map((p) => (
            <div
              key={p.id}
              className="row"
              onClick={() => navigate(`/projects/${p.id}`)}
            >
              <ProjectGlyph project={p} size="sm" />
              <div className="row__main">
                <div className="row__title">{p.name}</div>
                <div className="row__sub">
                  {p.tasksTotal > 0
                    ? `${p.tasksDone}/${p.tasksTotal} tâches`
                    : p.description || "Pas encore de tâche"}
                </div>
              </div>
              <ProjectHealth project={p} />
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function DeadlinesWidget() {
  const navigate = useNavigate();
  const { data: projects = [] } = useProjects();
  const { data: tasks = [] } = useTasks({});
  const items = [
    ...projects
      .filter((p) => p.deadline && p.status !== "done")
      .map((p) => ({
        key: `p-${p.id}`,
        date: p.deadline!,
        title: p.name,
        sub: "Échéance du projet",
        open: () => navigate(`/projects/${p.id}`),
      })),
    ...tasks
      .filter((t) => t.dueDate && daysUntil(t.dueDate) <= 14)
      .map((t) => ({
        key: `t-${t.id}`,
        date: t.dueDate!,
        title: t.title,
        sub: t.projectName ?? "Tâche personnelle",
        open: () => useUi.getState().setOpenTask(t.id),
      })),
  ]
    .sort((a, b) => a.date.localeCompare(b.date))
    .slice(0, 7);
  return (
    <section className="panel glass">
      <Head title="Échéances" />
      {items.length === 0 ? (
        <p className="faint">
          <CalendarClock className="inline-icon" /> Aucune échéance dans les
          deux prochaines semaines.
        </p>
      ) : (
        <div className="row-list">
          {items.map((i) => (
            <div key={i.key} className="row" onClick={i.open}>
              <span
                className={`task-meta__item task-due task-due--${dueState(i.date)} deadline-chip`}
              >
                {dueLabel(i.date)}
              </span>
              <div className="row__main">
                <div className="row__title truncate">{i.title}</div>
                <div className="row__sub">{i.sub}</div>
              </div>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function SessionsWidget() {
  const navigate = useNavigate();
  const { data: recent = [] } = useQuery({
    queryKey: qk.recentSessions,
    queryFn: () => ipc.sessionsRecent(6),
  });
  return (
    <section className="panel glass">
      <Head title="Sessions récentes" />
      {recent.length === 0 ? (
        <p className="faint">
          <History className="inline-icon" /> Vos sessions apparaîtront ici dès
          que vous travaillerez sur un projet.
        </p>
      ) : (
        <div className="row-list">
          {recent.map((r) => (
            <div
              key={r.session.id}
              className="row"
              onClick={() => navigate(`/projects/${r.session.projectId}`)}
            >
              <ProjectGlyph
                project={{
                  id: r.session.projectId,
                  name: r.projectName,
                  icon: r.projectIcon,
                  color: r.projectColor,
                }}
                size="sm"
              />
              <div className="row__main">
                <div className="row__title">{r.projectName}</div>
                <div className="row__sub">
                  {r.session.summary ||
                    r.session.nextAction ||
                    `${formatDuration(r.session.durationSecs)} de travail`}
                </div>
              </div>
              <span className="faint">
                {relativeTime(r.session.endedAt ?? r.session.startedAt)}
              </span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function IdeasWidget() {
  const navigate = useNavigate();
  const { data: ideas = [] } = useIdeas({ limit: 5 });
  return (
    <section className="panel glass">
      <Head
        title="Dernières idées"
        action={
          <Button
            variant="ghost"
            size="sm"
            onClick={() => useUi.getState().setQuickIdea(true)}
          >
            Noter une idée
          </Button>
        }
      />
      {ideas.length === 0 ? (
        <p className="faint">
          <Lightbulb className="inline-icon" /> Les idées que vous notez
          apparaissent ici.
        </p>
      ) : (
        <div className="row-list">
          {ideas.map((i) => (
            <div
              key={i.id}
              className="row"
              onClick={() => navigate(`/ideas?open=${i.id}`)}
            >
              <Lightbulb className="row-icon" />
              <div className="row__main">
                <div className="row__title truncate">{i.title}</div>
                <div className="row__sub">
                  {IDEA_STATUS_LABELS[i.status]}
                  {i.projectName ? ` · ${i.projectName}` : ""}
                </div>
              </div>
              <span className="faint">{relativeTime(i.updatedAt)}</span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

function FilesWidget() {
  const navigate = useNavigate();
  const { data: files = [] } = useQuery({
    queryKey: qk.recentFiles(null),
    queryFn: () => ipc.recentFiles(null, 8),
  });
  return (
    <section className="panel glass">
      <Head title="Fichiers récents" />
      {files.length === 0 ? (
        <p className="faint">
          Les fichiers que vous ouvrez depuis Worket apparaîtront ici.
        </p>
      ) : (
        <div className="row-list">
          {files.map((f) => (
            <div
              key={f.projectId + f.path}
              className="row"
              onClick={() =>
                navigate(
                  `/projects/${f.projectId}?tab=files&file=${encodeURIComponent(f.path)}`,
                )
              }
            >
              <FileText className="row-icon" />
              <div className="row__main">
                <div className="row__title">{fileName(f.path)}</div>
                <div className="row__sub">
                  {f.projectName}
                  {dirName(f.path) && (
                    <span className="mono"> · {dirName(f.path)}</span>
                  )}
                </div>
              </div>
              <span className="faint">{relativeTime(f.openedAt)}</span>
            </div>
          ))}
        </div>
      )}
    </section>
  );
}

export const WIDGETS: Record<WidgetId, () => React.ReactElement> = {
  today: TodayWidget,
  week: WeekWidget,
  pinned: PinnedWidget,
  active: ActiveWidget,
  deadlines: DeadlinesWidget,
  sessions: SessionsWidget,
  ideas: IdeasWidget,
  files: FilesWidget,
  notes: QuickNotes,
};
