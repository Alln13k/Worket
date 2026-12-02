import { useNavigate } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import { ArrowRight, FileText, FolderPlus, History } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useProjects } from "@/lib/queries";
import { dayPhrase, dirName, fileName, formatDuration, greeting, relativeTime, timeOfDay } from "@/lib/format";
import { Button } from "@/components/Button";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { StatusPill } from "@/components/StatusPill";

import { useUi } from "@/app/store";
import type { Project, RecentSession } from "@/lib/types";
import { QuickNotes } from "./QuickNotes";

export function Dashboard() {
  const navigate = useNavigate();
  const { data: projects = [], isLoading } = useProjects();
  const { data: recentSessions = [] } = useQuery({ queryKey: qk.recentSessions, queryFn: () => ipc.sessionsRecent(6) });
  const { data: recentFiles = [] } = useQuery({ queryKey: qk.recentFiles(null), queryFn: () => ipc.recentFiles(null, 8) });
  const setCreateOpen = useUi((s) => s.setCreateOpen);
  const liveSessions = useUi((s) => s.sessions);

  const pinned = projects.filter((p) => p.pinned);
  const active = projects.filter((p) => !p.pinned && p.status === "active").slice(0, 6);
  const last = recentSessions[0];
  const lastProject = last && projects.find((p) => p.id === last.session.projectId);
  const liveProject = projects.find((p) => liveSessions[p.id]);

  if (!isLoading && projects.length === 0) {
    return (
      <div className="page">
        <section className="hero hero--welcome glass glass--sheen">
          <div className="hero__text">
            <p className="hero__greeting">{greeting()}.</p>
            <h1 className="hero__title">Tout commence ici.</h1>
            <p className="hero__lede">
              Reliez le dossier d'un projet. WORKET garde ses notes, ses objectifs et le fil de vos sessions, pour que
              vous sachiez toujours où vous en étiez.
            </p>
            <Button variant="primary" size="lg" icon={<FolderPlus />} onClick={() => setCreateOpen(true)}>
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

      {pinned.length > 0 && (
        <section className="dash-section">
          <div className="section-title">
            <h2>Épinglés</h2>
          </div>
          <div className="pinned-strip">
            {pinned.map((p) => (
              <button key={p.id} className="pinned-tile glass glass--sheen" onClick={() => navigate(`/projects/${p.id}`)}>
                <ProjectGlyph project={p} />
                <span className="pinned-tile__name truncate">{p.name}</span>
                <span className="pinned-tile__meta">
                  <StatusPill status={p.status} />
                  <span className="faint">{p.lastOpenedAt ? relativeTime(p.lastOpenedAt) : "nouveau"}</span>
                </span>
              </button>
            ))}
          </div>
        </section>
      )}

      <div className="dash-grid">
        <section className="panel glass">
          <div className="section-title">
            <h2>Projets en cours</h2>
            <Button variant="ghost" size="sm" onClick={() => navigate("/projects")}>
              Tous les projets
            </Button>
          </div>
          {active.length === 0 ? (
            <p className="faint">Aucun autre projet marqué « En cours ».</p>
          ) : (
            <div className="row-list">
              {active.map((p) => (
                <div key={p.id} className="row" onClick={() => navigate(`/projects/${p.id}`)}>
                  <ProjectGlyph project={p} size="sm" />
                  <div className="row__main">
                    <div className="row__title">{p.name}</div>
                    <div className="row__sub">
                      {p.openObjectives > 0
                        ? `${p.openObjectives} objectif${p.openObjectives > 1 ? "s" : ""} ouvert${p.openObjectives > 1 ? "s" : ""}`
                        : p.description || "Pas d'objectif ouvert"}
                    </div>
                  </div>
                  <span className="faint">{p.lastOpenedAt ? relativeTime(p.lastOpenedAt) : ""}</span>
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="panel glass">
          <div className="section-title">
            <h2>Sessions récentes</h2>
          </div>
          {recentSessions.length === 0 ? (
            <p className="faint">
              <History className="inline-icon" /> Vos sessions apparaîtront ici dès que vous travaillerez sur un projet.
            </p>
          ) : (
            <div className="row-list">
              {recentSessions.map((r) => (
                <div key={r.session.id} className="row" onClick={() => navigate(`/projects/${r.session.projectId}`)}>
                  <ProjectGlyph project={{ id: r.session.projectId, name: r.projectName, icon: r.projectIcon, color: r.projectColor }} size="sm" />
                  <div className="row__main">
                    <div className="row__title">{r.projectName}</div>
                    <div className="row__sub">
                      {r.session.summary || r.session.nextAction || `${formatDuration(r.session.durationSecs)} de travail`}
                    </div>
                  </div>
                  <span className="faint">{relativeTime(r.session.endedAt ?? r.session.startedAt)}</span>
                </div>
              ))}
            </div>
          )}
        </section>

        <section className="panel glass">
          <div className="section-title">
            <h2>Fichiers récents</h2>
          </div>
          {recentFiles.length === 0 ? (
            <p className="faint">Les fichiers que vous ouvrez depuis WORKET apparaîtront ici.</p>
          ) : (
            <div className="row-list">
              {recentFiles.map((f) => (
                <div
                  key={f.projectId + f.path}
                  className="row"
                  onClick={() => navigate(`/projects/${f.projectId}?tab=files&file=${encodeURIComponent(f.path)}`)}
                >
                  <FileText className="row-icon" />
                  <div className="row__main">
                    <div className="row__title">{fileName(f.path)}</div>
                    <div className="row__sub">
                      {f.projectName}
                      {dirName(f.path) && <span className="mono"> · {dirName(f.path)}</span>}
                    </div>
                  </div>
                  <span className="faint">{relativeTime(f.openedAt)}</span>
                </div>
              ))}
            </div>
          )}
        </section>

        <QuickNotes />
      </div>
    </div>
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
          <h1 className="hero__title">Vous êtes en pleine session sur {live.name}.</h1>
          <Button variant="primary" size="lg" icon={<ArrowRight />} onClick={() => onOpen(live.id)}>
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
          <h1 className="hero__title">Sur quoi travaillez-vous aujourd'hui ?</h1>
          <p className="hero__lede">Ouvrez un projet pour commencer une session. WORKET s'en souviendra la prochaine fois.</p>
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
            {last.session.filesCount > 0 ? `, ${last.session.filesCount} fichier${last.session.filesCount > 1 ? "s" : ""} ouvert${last.session.filesCount > 1 ? "s" : ""}` : ""}.
          </p>
        )}
        <Button variant="primary" size="lg" icon={<ArrowRight />} onClick={() => onOpen(lastProject.id)}>
          Reprendre {lastProject.name}
        </Button>
      </div>
      <ProjectGlyph project={lastProject} size="lg" />
    </section>
  );
}

