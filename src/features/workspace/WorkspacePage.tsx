import { useEffect, useState } from "react";
import { useNavigate, useParams, useSearchParams } from "react-router-dom";
import { useQueryClient } from "@tanstack/react-query";
import { listen } from "@tauri-apps/api/event";
import {
  Activity,
  Bookmark,
  Code2,
  CheckSquare,
  ChevronDown,
  Dna,
  FolderTree,
  History,
  LayoutGrid,
  Link2,
  MoreHorizontal,
  Square,
  StickyNote,
} from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useInvalidateProject, useProject } from "@/lib/queries";
import { useWorkSession } from "@/lib/useWorkSession";
import { formatDuration, STATUS_LABELS } from "@/lib/format";
import { Button, IconButton } from "@/components/Button";
import { Tabs, type TabDef } from "@/components/Tabs";
import { ProjectGlyph } from "@/components/ProjectGlyph";
import { StatusPill } from "@/components/StatusPill";
import { EmptyState } from "@/components/EmptyState";
import { useMenu } from "@/components/Menu";
import type { AppError, ProjectStatus } from "@/lib/types";
import { toast } from "@/app/store";
import { useProjectMenu } from "@/features/projects/useProjectMenu";
import { ProjectDialog } from "@/features/projects/ProjectDialog";
import { EndSessionDialog } from "@/features/sessions/EndSessionDialog";
import { CheckpointDialog } from "@/features/sessions/CheckpointDialog";
import { ResumeScreen } from "./ResumeScreen";
import { OpenInButton } from "./OpenInButton";
import { FilesTab } from "./FilesTab";
import { OverviewTab } from "./OverviewTab";
import { NotesTab } from "./NotesTab";
import { ResourcesTab } from "./ResourcesTab";
import { ActivityTab } from "./ActivityTab";
import { DnaTab } from "./DnaTab";
import { AssistantToggle } from "@/features/assistant/AssistantPanel";
import { SessionsTab } from "./SessionsTab";
import { TasksTab } from "@/features/tasks/TasksTab";
import { DevTab } from "@/features/dev/DevTab";

type TabKey =
  | "overview"
  | "tasks"
  | "dev"
  | "files"
  | "notes"
  | "resources"
  | "activity"
  | "dna"
  | "sessions";
const TABS: TabDef<TabKey>[] = [
  { key: "overview", label: "Aperçu", icon: <LayoutGrid /> },
  { key: "tasks", label: "Tâches", icon: <CheckSquare /> },
  { key: "dev", label: "Développement", icon: <Code2 /> },
  { key: "files", label: "Fichiers", icon: <FolderTree /> },
  { key: "notes", label: "Notes", icon: <StickyNote /> },
  { key: "resources", label: "Ressources", icon: <Link2 /> },
  { key: "activity", label: "Activité", icon: <Activity /> },
  { key: "dna", label: "DNA", icon: <Dna /> },
  { key: "sessions", label: "Sessions", icon: <History /> },
];

export function WorkspacePage() {
  const { id = "" } = useParams();
  const [params, setParams] = useSearchParams();
  const navigate = useNavigate();
  const qc = useQueryClient();
  const invalidate = useInvalidateProject();
  const { data: project, error } = useProject(id);
  const { session, start, end } = useWorkSession(id);
  const [browsing, setBrowsing] = useState(false);
  const [ending, setEnding] = useState(false);
  const [checkpoint, setCheckpoint] = useState(false);
  const actions = useProjectMenu();
  const menu = useMenu();
  const tab = (params.get("tab") as TabKey) || "overview";
  const file = params.get("file");

  const setTab = (t: TabKey, extra?: Record<string, string>) =>
    setParams({ tab: t, ...extra }, { replace: true });

  // Reset per-project view state when switching project.
  useEffect(() => setBrowsing(false), [id]);

  // Watch the folder while the workspace is open.
  const rootExists = project?.rootExists ?? false;
  useEffect(() => {
    if (!id || !rootExists) return;
    ipc.workspaceWatch(id).catch(() => {});
    const un = listen<{ projectId: string }>("fs-changed", (e) => {
      if (e.payload.projectId !== id) return;
      qc.invalidateQueries({ queryKey: ["fs", id] });
      qc.invalidateQueries({ queryKey: qk.activity(id) });
      qc.invalidateQueries({ queryKey: qk.resume(id) });
    });
    return () => {
      ipc.workspaceUnwatch(id).catch(() => {});
      un.then((f) => f());
    };
  }, [id, rootExists, qc]);

  // Live elapsed time for the session chip.
  const [, tick] = useState(0);
  useEffect(() => {
    if (!session) return;
    const t = setInterval(() => tick((n) => n + 1), 30_000);
    return () => clearInterval(t);
  }, [session]);

  if (error) {
    return (
      <EmptyState
        title="Projet introuvable"
        action={
          <Button onClick={() => navigate("/projects")}>
            Voir les projets
          </Button>
        }
      >
        {(error as unknown as AppError).message}
      </EmptyState>
    );
  }
  if (!project) return <div className="spinner spinner--page" />;

  const resume = async () => {
    try {
      await start();
    } catch (e) {
      toast.error(e as AppError);
    }
  };
  const openFile = (path: string) => setTab("files", { file: path });

  if (!session && !browsing && !project.archivedAt) {
    return (
      <ResumeScreen
        project={project}
        onResume={async () => {
          await resume();
        }}
        onBrowse={() => setBrowsing(true)}
        onOpenFile={async (p) => {
          await resume();
          openFile(p);
        }}
      />
    );
  }

  const setStatus = (s: ProjectStatus) =>
    ipc
      .projectSetStatus(project.id, s)
      .then(() => invalidate(project.id))
      .catch((e) => toast.error(e as AppError));

  const elapsed = session
    ? (Date.now() - new Date(session.startedAt).getTime()) / 1000
    : 0;

  return (
    <div className="workspace">
      <header className="ws-head">
        <ProjectGlyph project={project} size="md" />
        <div className="ws-head__title">
          <div className="ws-head__line">
            <h1 className="truncate">{project.name}</h1>
            <button
              className="pill-btn"
              aria-label="Changer le statut"
              onClick={(e) =>
                menu.open(
                  e.currentTarget,
                  (Object.keys(STATUS_LABELS) as ProjectStatus[]).map((s) => ({
                    label: STATUS_LABELS[s],
                    onSelect: () => setStatus(s),
                  })),
                )
              }
            >
              <StatusPill status={project.status} />
              <ChevronDown />
            </button>
            {project.archivedAt && (
              <span className="pill pill--archived">Archivé</span>
            )}
          </div>
          <button
            className="ws-head__path mono truncate"
            title="Afficher dans l'Explorateur"
            onClick={() =>
              ipc
                .revealInExplorer(project.id, null)
                .catch((e) => toast.error(e as AppError))
            }
          >
            {project.rootPath}
          </button>
        </div>
        <div className="ws-head__actions">
          {session ? (
            <div className="session-chip" title="Session en cours">
              <span className="session-chip__dot" />
              <span>Session · {formatDuration(elapsed)}</span>
              <IconButton
                size="sm"
                label="Point d'étape"
                onClick={() => setCheckpoint(true)}
              >
                <Bookmark />
              </IconButton>
              <Button
                size="sm"
                variant="ghost"
                icon={<Square />}
                onClick={() => setEnding(true)}
              >
                Terminer
              </Button>
            </div>
          ) : (
            !project.archivedAt && (
              <Button variant="ghost" onClick={resume}>
                Démarrer une session
              </Button>
            )
          )}
          {project.rootExists && (
            <OpenInButton projectId={project.id} primary />
          )}
          <AssistantToggle />
          <IconButton
            label="Actions du projet"
            onClick={(e) => menu.open(e.currentTarget, actions.items(project))}
          >
            <MoreHorizontal />
          </IconButton>
        </div>
      </header>

      <Tabs
        tabs={TABS}
        value={tab}
        onChange={(t) => setTab(t)}
        label="Sections du projet"
      />

      <div className="ws-body" key={tab}>
        {tab === "overview" && (
          <OverviewTab project={project} onOpenFile={openFile} onTab={setTab} />
        )}
        {tab === "tasks" && <TasksTab project={project} />}
        {tab === "dev" && <DevTab project={project} />}
        {tab === "files" &&
          (project.rootExists ? (
            <FilesTab project={project} initialFile={file} />
          ) : (
            <EmptyState title="Dossier introuvable">
              <span className="mono">{project.rootPath}</span> n'existe plus.
              Reliez le projet à son nouvel emplacement depuis « Modifier ».
            </EmptyState>
          ))}
        {tab === "notes" && (
          <NotesTab projectId={project.id} sessionId={session?.id ?? null} />
        )}
        {tab === "resources" && <ResourcesTab projectId={project.id} />}
        {tab === "activity" && <ActivityTab projectId={project.id} />}
        {tab === "dna" && <DnaTab projectId={project.id} />}
        {tab === "sessions" && <SessionsTab projectId={project.id} />}
      </div>

      {menu.element}
      <ProjectDialog
        open={!!actions.editing}
        project={actions.editing ?? undefined}
        onClose={actions.closeEditor}
      />
      <EndSessionDialog
        open={ending}
        session={session}
        projectName={project.name}
        onClose={() => setEnding(false)}
        onEnd={async (summary, next) => {
          try {
            await end(summary, next);
            setEnding(false);
            setBrowsing(false);
            toast.success("Session terminée. À la prochaine !");
          } catch (e) {
            toast.error(e as AppError);
          }
        }}
      />
      <CheckpointDialog
        open={checkpoint}
        projectId={project.id}
        sessionId={session?.id ?? null}
        onClose={() => setCheckpoint(false)}
      />
    </div>
  );
}
