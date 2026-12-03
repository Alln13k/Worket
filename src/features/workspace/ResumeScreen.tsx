import { useQuery, useQueryClient } from "@tanstack/react-query";
import { open as openDialog } from "@tauri-apps/plugin-dialog";
import {
  AlertTriangle,
  ArrowRight,
  Bookmark,
  Eye,
  FileText,
  Flag,
  StickyNote,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useInvalidateProject } from "@/lib/queries";
import {
  activityLabel,
  dayPhrase,
  dirName,
  fileName,
  formatDuration,
  relativeTime,
  timeOfDay,
} from "@/lib/format";
import { Button } from "@/components/Button";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import type { AppError, Project } from "@/lib/types";
import { toast } from "@/app/store";
import { OpenInButton } from "./OpenInButton";

interface Props {
  project: Project;
  onResume: () => void;
  onBrowse: () => void;
  onOpenFile: (path: string) => void;
}

/** The first thing shown when coming back to a project. Built only from recorded data. */
export function ResumeScreen({
  project,
  onResume,
  onBrowse,
  onOpenFile,
}: Props) {
  const qc = useQueryClient();
  const invalidate = useInvalidateProject();
  const { data: r } = useQuery({
    queryKey: qk.resume(project.id),
    queryFn: () => ipc.resumeSummary(project.id),
  });
  if (!r) return null;
  const last = r.lastSession;
  const when = last ? (last.endedAt ?? last.startedAt) : null;

  const relink = async () => {
    const dir = await openDialog({
      directory: true,
      title: `Nouvel emplacement de « ${project.name} »`,
    });
    if (typeof dir !== "string") return;
    try {
      await ipc.projectRelink(project.id, dir);
      invalidate(project.id);
      toast.success("Dossier relié");
    } catch (e) {
      toast.error(e as AppError);
    }
  };

  return (
    <div className="resume">
      <section className="resume__hero glass glass--thick glass--sheen">
        <div className="resume__glow" aria-hidden="true" />
        <ProjectGlyph project={project} size="lg" />
        <div className="resume__intro">
          {last && when ? (
            <>
              <p className="resume__hello">Bon retour.</p>
              <h1>
                Vous avez travaillé sur {project.name} {dayPhrase(when)}
                {dayPhrase(when) === "aujourd'hui"
                  ? ` à ${timeOfDay(when)}`
                  : ""}
                .
              </h1>
              <p className="muted">
                Dernière session : {formatDuration(last.durationSecs)}
                {last.filesCount > 0 &&
                  ` · ${last.filesCount} fichier${last.filesCount > 1 ? "s" : ""} ouvert${last.filesCount > 1 ? "s" : ""}`}
                {r.totalSessions > 1 &&
                  ` · ${r.totalSessions} sessions au total`}
              </p>
            </>
          ) : (
            <>
              <p className="resume__hello">Première session.</p>
              <h1>{project.name} vous attend.</h1>
              <p className="muted">
                Worket va retenir ce que vous ouvrez, notez et terminez, pour
                vous le rappeler la prochaine fois.
              </p>
            </>
          )}
        </div>

        {r.nextAction && (
          <div className="resume__next">
            <Flag />
            <div>
              <span>Prochaine étape notée la dernière fois</span>
              <p>{r.nextAction}</p>
            </div>
          </div>
        )}
        {last?.summary && !r.nextAction && (
          <div className="resume__next resume__next--plain">
            <StickyNote />
            <div>
              <span>Où vous en étiez</span>
              <p>{last.summary}</p>
            </div>
          </div>
        )}

        {!project.rootExists ? (
          <div className="resume__warn">
            <AlertTriangle />
            <p>
              Le dossier <span className="mono">{project.rootPath}</span> est
              introuvable. Il a peut-être été déplacé ou renommé.
            </p>
            <Button onClick={relink}>Relier le dossier</Button>
          </div>
        ) : (
          <div className="resume__actions">
            <Button
              variant="primary"
              size="lg"
              icon={<ArrowRight />}
              onClick={onResume}
            >
              {last ? "Reprendre le projet" : "Commencer la session"}
            </Button>
            <OpenInButton projectId={project.id} />
            <Button variant="ghost" icon={<Eye />} onClick={onBrowse}>
              Consulter sans session
            </Button>
          </div>
        )}
      </section>

      <div className="resume__grid">
        {last && last.summary && r.nextAction && (
          <ResumeCard title="Où vous en étiez">
            <p>{last.summary}</p>
          </ResumeCard>
        )}
        {r.lastSessionFiles.length > 0 && (
          <ResumeCard title="Fichiers de la dernière session">
            {r.lastSessionFiles.slice(0, 6).map((f) => (
              <FileRow
                key={f.path}
                path={f.path}
                meta={f.count > 1 ? `${f.count} fois` : relativeTime(f.lastAt)}
                onOpen={onOpenFile}
              />
            ))}
          </ResumeCard>
        )}
        {r.lastSessionFiles.length === 0 && r.recentFiles.length > 0 && (
          <ResumeCard title="Fichiers récents">
            {r.recentFiles.slice(0, 6).map((f) => (
              <FileRow
                key={f.path}
                path={f.path}
                meta={relativeTime(f.openedAt)}
                onOpen={onOpenFile}
              />
            ))}
          </ResumeCard>
        )}
        {r.changes.length > 0 && (
          <ResumeCard title="Changements récents">
            {r.changes.slice(0, 7).map((e) => (
              <div key={e.id} className="resume-line">
                <span className="truncate">{activityLabel(e)}</span>
                <span className="faint">{relativeTime(e.createdAt)}</span>
              </div>
            ))}
          </ResumeCard>
        )}
        {r.openObjectives.length > 0 && (
          <ResumeCard title="Objectifs ouverts">
            {r.openObjectives.slice(0, 6).map((o) => (
              <label key={o.id} className="check-row">
                <input
                  type="checkbox"
                  className="check"
                  onChange={(e) =>
                    ipc
                      .objectiveToggle(o.id, e.target.checked)
                      .then(() =>
                        qc.invalidateQueries({
                          queryKey: qk.resume(project.id),
                        }),
                      )
                  }
                />
                <span>{o.title}</span>
              </label>
            ))}
          </ResumeCard>
        )}
        {r.lastNotes.length > 0 && (
          <ResumeCard title="Dernières notes">
            {r.lastNotes.map((n) => (
              <div key={n.id} className="resume-note">
                {n.title && <strong>{n.title}</strong>}
                <p>{n.body.slice(0, 220)}</p>
              </div>
            ))}
          </ResumeCard>
        )}
        {r.checkpoints.length > 0 && (
          <ResumeCard title="Points d'étape">
            {r.checkpoints.map((c) => (
              <div key={c.id} className="resume-line">
                <span className="truncate">
                  <Bookmark className="inline-icon" /> {c.title}
                </span>
                <span className="faint">{relativeTime(c.createdAt)}</span>
              </div>
            ))}
          </ResumeCard>
        )}
      </div>
      {last && (
        <p className="resume__honesty faint">
          Résumé construit uniquement à partir de ce que Worket a enregistré.
        </p>
      )}
    </div>
  );
}

function ResumeCard({
  title,
  children,
}: {
  title: string;
  children: React.ReactNode;
}) {
  return (
    <section className="panel glass resume-card">
      <h3>{title}</h3>
      <div className="resume-card__body">{children}</div>
    </section>
  );
}

function FileRow({
  path,
  meta,
  onOpen,
}: {
  path: string;
  meta: string;
  onOpen: (p: string) => void;
}) {
  return (
    <button className="resume-file" onClick={() => onOpen(path)}>
      <FileText />
      <span className="resume-file__name truncate">{fileName(path)}</span>
      <span className="resume-file__dir mono truncate">{dirName(path)}</span>
      <span className="faint">{meta}</span>
    </button>
  );
}
