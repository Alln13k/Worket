// The only module that talks to the Rust backend. Every command is typed here.
import { Channel, invoke } from "@tauri-apps/api/core";
import type * as T from "./types";

async function call<R>(
  cmd: string,
  args?: Record<string, unknown>,
): Promise<R> {
  try {
    return await invoke<R>(cmd, args);
  } catch (e) {
    throw toAppError(e);
  }
}

export function toAppError(e: unknown): T.AppError {
  if (e && typeof e === "object" && "kind" in e && "message" in e)
    return e as T.AppError;
  return {
    kind: "internal",
    message: e instanceof Error ? e.message : String(e),
  };
}

export const ipc = {
  // projects
  projectList: (filter?: T.ProjectFilter) =>
    call<T.Project[]>("project_list", { filter }),
  projectGet: (id: string) => call<T.Project>("project_get", { id }),
  projectCreate: (input: T.ProjectInput) =>
    call<T.Project>("project_create", { input }),
  projectUpdate: (id: string, input: T.ProjectInput) =>
    call<T.Project>("project_update", { id, input }),
  projectRelink: (id: string, rootPath: string) =>
    call<T.Project>("project_relink", { id, rootPath }),
  projectDuplicate: (id: string, rootPath: string) =>
    call<T.Project>("project_duplicate", { id, rootPath }),
  projectArchive: (id: string) => call<T.Project>("project_archive", { id }),
  projectRestore: (id: string) => call<T.Project>("project_restore", { id }),
  projectDelete: (id: string) => call<void>("project_delete", { id }),
  projectSetPinned: (id: string, pinned: boolean) =>
    call<T.Project>("project_set_pinned", { id, pinned }),
  projectSetStatus: (id: string, status: T.ProjectStatus) =>
    call<T.Project>("project_set_status", { id, status }),
  projectCategories: () => call<string[]>("project_categories"),
  projectSetPriority: (id: string, priority: T.Priority) =>
    call<T.Project>("project_set_priority", { id, priority }),
  projectSetDeadline: (id: string, deadline: string | null) =>
    call<T.Project>("project_set_deadline", { id, deadline }),
  projectSetFavorite: (id: string, favorite: boolean) =>
    call<T.Project>("project_set_favorite", { id, favorite }),
  // tasks
  taskList: (filter?: T.TaskFilter) => call<T.Task[]>("task_list", { filter }),
  taskGet: (id: string) => call<T.Task>("task_get", { id }),
  taskCreate: (input: T.TaskInput) => call<T.Task>("task_create", { input }),
  taskUpdate: (id: string, input: T.TaskInput) =>
    call<T.Task>("task_update", { id, input }),
  taskSetStatus: (id: string, status: T.TaskStatus) =>
    call<T.Task>("task_set_status", { id, status }),
  taskMove: (id: string, status: T.TaskStatus, beforeId: string | null) =>
    call<T.Task>("task_move", { id, status, beforeId }),
  taskDelete: (id: string) => call<void>("task_delete", { id }),
  taskTimerStart: (id: string) => call<T.Task>("task_timer_start", { id }),
  taskTimerStop: (id: string) => call<T.Task>("task_timer_stop", { id }),
  taskCounts: () => call<T.TaskCounts>("task_counts"),
  statsWeek: () => call<T.WeekStats>("stats_week"),
  // ideas
  ideaList: (filter?: T.IdeaFilter) => call<T.Idea[]>("idea_list", { filter }),
  ideaGet: (id: string) => call<T.Idea>("idea_get", { id }),
  ideaCreate: (input: T.IdeaInput) => call<T.Idea>("idea_create", { input }),
  ideaUpdate: (id: string, input: T.IdeaInput) =>
    call<T.Idea>("idea_update", { id, input }),
  ideaSetStatus: (id: string, status: Exclude<T.IdeaStatus, "converted">) =>
    call<T.Idea>("idea_set_status", { id, status }),
  ideaSetPinned: (id: string, pinned: boolean) =>
    call<T.Idea>("idea_set_pinned", { id, pinned }),
  ideaDelete: (id: string) => call<void>("idea_delete", { id }),
  ideaToProject: (id: string, rootPath: string) =>
    call<{ idea: T.Idea; project: T.Project }>("idea_to_project", {
      id,
      rootPath,
    }),
  ideaToTask: (id: string, projectId: string | null) =>
    call<{ idea: T.Idea; task: T.Task }>("idea_to_task", { id, projectId }),
  objectiveList: (projectId: string) =>
    call<T.Objective[]>("objective_list", { projectId }),
  objectiveAdd: (projectId: string, title: string) =>
    call<T.Objective>("objective_add", { projectId, title }),
  objectiveToggle: (id: string, done: boolean) =>
    call<T.Objective>("objective_toggle", { id, done }),
  objectiveRename: (id: string, title: string) =>
    call<T.Objective>("objective_rename", { id, title }),
  objectiveRemove: (id: string) => call<void>("objective_remove", { id }),

  // files
  fsList: (projectId: string, relPath: string) =>
    call<T.FsEntry[]>("fs_list", { projectId, relPath }),
  fsCreateFile: (projectId: string, relPath: string) =>
    call<T.FsEntry>("fs_create_file", { projectId, relPath }),
  fsCreateDir: (projectId: string, relPath: string) =>
    call<T.FsEntry>("fs_create_dir", { projectId, relPath }),
  fsRename: (projectId: string, relPath: string, newName: string) =>
    call<T.FsEntry>("fs_rename", { projectId, relPath, newName }),
  fsMove: (projectId: string, relPath: string, destDir: string) =>
    call<T.FsEntry>("fs_move", { projectId, relPath, destDir }),
  fsCopy: (projectId: string, relPath: string, destDir: string) =>
    call<T.FsEntry>("fs_copy", { projectId, relPath, destDir }),
  fsDelete: (projectId: string, relPath: string) =>
    call<void>("fs_delete", { projectId, relPath }),
  fsPreview: (projectId: string, relPath: string) =>
    call<T.Preview>("fs_preview", { projectId, relPath }),
  fsWriteText: (projectId: string, relPath: string, content: string) =>
    call<T.FsEntry>("fs_write_text", { projectId, relPath, content }),
  fsSearch: (projectId: string, query: string, content: boolean) =>
    call<T.SearchHit[]>("fs_search", { projectId, query, content }),
  fsMarkOpened: (
    projectId: string,
    relPath: string,
    sessionId: string | null,
  ) => call<void>("fs_mark_opened", { projectId, relPath, sessionId }),

  // applications
  appsList: () => call<T.AppEntry[]>("apps_list"),
  appsDetect: () => call<T.AppEntry[]>("apps_detect"),
  appsSave: (input: T.AppInput) => call<T.AppEntry>("apps_save", { input }),
  appsSetEnabled: (id: string, enabled: boolean) =>
    call<T.AppEntry>("apps_set_enabled", { id, enabled }),
  appsRemove: (id: string) => call<void>("apps_remove", { id }),
  openInApp: (
    appId: string,
    projectId: string,
    relPath: string | null,
    sessionId: string | null,
  ) => call<void>("open_in_app", { appId, projectId, relPath, sessionId }),
  openWithDefault: (
    projectId: string,
    relPath: string,
    sessionId: string | null,
  ) => call<void>("open_with_default", { projectId, relPath, sessionId }),
  revealInExplorer: (projectId: string, relPath: string | null) =>
    call<void>("reveal_in_explorer", { projectId, relPath }),
  openResource: (id: string) => call<void>("open_resource", { id }),

  // sessions
  sessionStart: (projectId: string) =>
    call<T.Session>("session_start", { projectId }),
  sessionHeartbeat: (sessionId: string) =>
    call<void>("session_heartbeat", { sessionId }),
  sessionEnd: (
    sessionId: string,
    summary: string | null,
    nextAction: string | null,
  ) => call<T.Session>("session_end", { sessionId, summary, nextAction }),
  sessionActive: (projectId: string) =>
    call<T.Session | null>("session_active", { projectId }),
  sessionList: (projectId: string, limit?: number) =>
    call<T.Session[]>("session_list", { projectId, limit }),
  sessionFiles: (sessionId: string) =>
    call<T.SessionFile[]>("session_files", { sessionId }),
  sessionsRecent: (limit?: number) =>
    call<T.RecentSession[]>("sessions_recent", { limit }),
  resumeSummary: (projectId: string) =>
    call<T.ResumeSummary>("resume_summary", { projectId }),
  checkpointCreate: (
    projectId: string,
    sessionId: string | null,
    title: string,
    body: string | null,
  ) =>
    call<T.Checkpoint>("checkpoint_create", {
      projectId,
      sessionId,
      title,
      body,
    }),
  checkpointList: (projectId: string) =>
    call<T.Checkpoint[]>("checkpoint_list", { projectId }),
  checkpointDelete: (id: string) => call<void>("checkpoint_delete", { id }),

  // activity & workspace
  activityList: (projectId: string, before?: number, limit?: number) =>
    call<T.ActivityEvent[]>("activity_list", { projectId, before, limit }),
  workspaceWatch: (projectId: string) =>
    call<void>("workspace_watch", { projectId }),
  workspaceUnwatch: (projectId: string) =>
    call<void>("workspace_unwatch", { projectId }),
  recentFiles: (projectId: string | null, limit?: number) =>
    call<T.RecentFile[]>("recent_files_list", { projectId, limit }),

  // notes & resources
  noteList: (projectId: string | null, limit?: number) =>
    call<T.Note[]>("note_list", { projectId, limit }),
  noteCreate: (input: T.NoteInput) => call<T.Note>("note_create", { input }),
  noteUpdate: (id: string, title: string, body: string) =>
    call<T.Note>("note_update", { id, title, body }),
  noteSetPinned: (id: string, pinned: boolean) =>
    call<T.Note>("note_set_pinned", { id, pinned }),
  noteAttach: (id: string, projectId: string | null) =>
    call<T.Note>("note_attach", { id, projectId }),
  noteDelete: (id: string) => call<void>("note_delete", { id }),
  resourceList: (projectId: string) =>
    call<T.Resource[]>("resource_list", { projectId }),
  resourceAdd: (projectId: string, title: string, url: string) =>
    call<T.Resource>("resource_add", { projectId, title, url }),
  resourceRemove: (id: string) => call<void>("resource_remove", { id }),

  // DNA
  dnaGet: (projectId: string) => call<T.DnaSection[]>("dna_get", { projectId }),
  dnaSave: (projectId: string, key: string, body: string) =>
    call<T.DnaSection>("dna_save", { projectId, key, body }),

  // search & settings
  globalSearch: (query: string, limit?: number) =>
    call<T.GlobalHit[]>("global_search", { query, limit }),
  settingsGet: () => call<T.Settings>("settings_get"),
  settingsSet: (key: string, value: string) =>
    call<T.Settings>("settings_set", { key, value }),
  backupCreate: () => call<T.BackupInfo>("backup_create"),
  backupList: () => call<T.BackupInfo[]>("backup_list"),
  backupRestore: (fileName: string) =>
    call<void>("backup_restore", { fileName }),
  dataDirPath: () => call<string>("data_dir_path"),
  windowMaterial: () => call<"mica" | "acrylic" | "none">("window_material"),

  // developer workspace
  devDetect: (projectId: string, force = false) =>
    call<T.Environment>("devenv_detect", { projectId, force }),
  devSetOverride: (projectId: string, value: T.EnvOverride) =>
    call<T.Environment>("devenv_set_override", { projectId, value }),
  devRuntimes: (projectId: string, programs: string[]) =>
    call<T.InstalledRuntime[]>("devenv_runtimes", { projectId, programs }),
  devLatestVersions: (ecosystem: string, names: string[]) =>
    call<T.LatestVersion[]>("devenv_latest_versions", { ecosystem, names }),
  runStart: (args: {
    projectId: string;
    name: string;
    command: string;
    cwd: string;
    kind: string;
    outputDir?: string | null;
  }) => call<T.ProcessRun>("runner_start", args),
  runStop: (runId: string) => call<void>("runner_stop", { runId }),
  runActive: () => call<T.ProcessRun[]>("runner_active"),
  runHistory: (projectId: string, kind?: string | null, limit?: number) =>
    call<T.ProcessRun[]>("runner_history", {
      projectId,
      kind: kind ?? null,
      limit: limit ?? null,
    }),
  runOutput: (runId: string) => call<T.RunLine[]>("runner_output", { runId }),
  runPort: (port: number) => call<T.PortInfo>("runner_port", { port }),
  runInspect: (command: string) =>
    call<{ destructive: string | null }>("runner_inspect", { command }),
  profileList: (projectId: string) =>
    call<T.LaunchProfile[]>("profile_list", { projectId }),
  profileSave: (projectId: string, id: string | null, input: T.ProfileInput) =>
    call<T.LaunchProfile>("profile_save", { projectId, id, input }),
  profileDelete: (id: string) => call<void>("profile_delete", { id }),
  profileStart: (id: string) => call<T.ProfileRun>("profile_start", { id }),
  profileStop: (id: string) => call<number>("profile_stop", { id }),
  profileActive: () => call<T.ProfileRun[]>("profile_active"),
  gitInfo: (projectId: string) => call<T.GitInfo>("git_info", { projectId }),
  graphData: () => call<T.GraphData>("graph_data"),
  graphLinkAdd: (source: string, target: string, label: string | null) =>
    call<string>("graph_link_add", { source, target, label }),
  graphLinkDelete: (id: string) => call<void>("graph_link_delete", { id }),
  snippetList: (projectId: string | null, query?: string) =>
    call<T.Snippet[]>("snippet_list", { projectId, query: query ?? null }),
  snippetSave: (id: string | null, input: T.SnippetInput) =>
    call<T.Snippet>("snippet_save", { id, input }),
  snippetDelete: (id: string) => call<void>("snippet_delete", { id }),
  snippetUsed: (id: string) => call<void>("snippet_used", { id }),

  // services (tokens go in, never come back)
  serviceList: () => call<T.ServiceInfo[]>("service_list"),
  serviceConnect: (provider: T.ServiceProvider, token: string) =>
    call<T.ServiceInfo>("service_connect", { provider, token }),
  serviceDisconnect: (provider: T.ServiceProvider) =>
    call<void>("service_disconnect", { provider }),
  serviceTargets: (provider: T.ServiceProvider) =>
    call<T.ServiceTarget[]>("service_targets", { provider }),
  serviceLinks: (projectId: string) =>
    call<T.ServiceLink[]>("service_links", { projectId }),
  serviceLink: (
    projectId: string,
    provider: T.ServiceProvider,
    target: T.ServiceTarget,
  ) => call<T.ServiceLink>("service_link", { projectId, provider, target }),
  serviceUnlink: (id: string) => call<void>("service_unlink", { id }),
  serviceDeployments: (projectId: string) =>
    call<T.LinkDeployments[]>("service_deployments", { projectId }),

  // assistant (API keys go in, never come back)
  aiProviders: () => call<T.ProviderInfo[]>("assistant_providers"),
  aiKeySet: (provider: T.ProviderId, key: string) =>
    call<void>("assistant_key_set", { provider, key }),
  aiKeyDelete: (provider: T.ProviderId) =>
    call<void>("assistant_key_delete", { provider }),
  aiModels: (provider: T.ProviderId) =>
    call<string[]>("assistant_models", { provider }),
  aiTest: (provider: T.ProviderId, model: string) =>
    call<string>("assistant_test", { provider, model }),
  aiConversations: (projectId: string | null) =>
    call<T.Conversation[]>("assistant_conversations", { projectId }),
  aiConversation: (id: string) =>
    call<T.ConversationView>("assistant_conversation", { id }),
  aiNew: (projectId: string | null) =>
    call<T.Conversation>("assistant_new", { projectId }),
  aiDelete: (id: string) => call<void>("assistant_delete", { id }),
  aiSend: (
    conversationId: string,
    text: string,
    onEvent: (e: T.AgentEvent) => void,
  ) =>
    call<void>("assistant_send", {
      conversationId,
      text,
      onEvent: channel(onEvent),
    }),
  aiResolve: (
    conversationId: string,
    approve: boolean,
    onEvent: (e: T.AgentEvent) => void,
  ) =>
    call<void>("assistant_resolve", {
      conversationId,
      approve,
      onEvent: channel(onEvent),
    }),
  aiCancel: (conversationId: string) =>
    call<void>("assistant_cancel", { conversationId }),
};

function channel<E>(fn: (e: E) => void): Channel<E> {
  const ch = new Channel<E>();
  ch.onmessage = fn;
  return ch;
}
