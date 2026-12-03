// Mirrors the Rust DTOs (serde camelCase). Keep in sync with src-tauri/src/**.

export type ProjectStatus = "idea" | "active" | "paused" | "done";

export interface Project {
  id: string;
  name: string;
  description: string | null;
  icon: string | null;
  color: string | null;
  coverPath: string | null;
  category: string | null;
  rootPath: string;
  status: ProjectStatus;
  pinned: boolean;
  archivedAt: string | null;
  createdAt: string;
  updatedAt: string;
  lastOpenedAt: string | null;
  tags: string[];
  rootExists: boolean;
  openObjectives: number;
  priority: Priority;
  deadline: string | null;
  favorite: boolean;
  /** Top-level tasks only. */
  tasksTotal: number;
  tasksDone: number;
  tasksOverdue: number;
}

export interface ProjectInput {
  name: string;
  description?: string | null;
  icon?: string | null;
  color?: string | null;
  coverPath?: string | null;
  category?: string | null;
  rootPath: string;
  status?: ProjectStatus | null;
  tags: string[];
}

export interface ProjectFilter {
  status?: ProjectStatus;
  archived?: boolean;
  pinned?: boolean;
  query?: string;
}

export interface Objective {
  id: string;
  projectId: string;
  title: string;
  done: boolean;
  position: number;
  createdAt: string;
  completedAt: string | null;
}

export interface FsEntry {
  name: string;
  relPath: string;
  isDir: boolean;
  size: number;
  modified: string | null;
  ext: string | null;
}

export type Preview =
  | { type: "text"; content: string; language: string; truncated: boolean }
  | { type: "image"; dataUrl: string }
  | { type: "binary"; size: number };

export interface SearchHit {
  relPath: string;
  name: string;
  isDir: boolean;
  line: number | null;
  snippet: string | null;
}

export interface AppEntry {
  id: string;
  name: string;
  kind: string;
  exePath: string;
  args: string[];
  detected: boolean;
  enabled: boolean;
  position: number;
  available: boolean;
}

export interface AppInput {
  id?: string | null;
  name: string;
  exePath: string;
  args?: string[] | null;
}

export interface Session {
  id: string;
  projectId: string;
  startedAt: string;
  endedAt: string | null;
  lastActiveAt: string;
  summary: string | null;
  nextAction: string | null;
  durationSecs: number;
  filesCount: number;
}

export interface SessionFile {
  path: string;
  firstAt: string;
  lastAt: string;
  count: number;
}

export interface Checkpoint {
  id: string;
  projectId: string;
  sessionId: string | null;
  title: string;
  body: string | null;
  createdAt: string;
}

export interface RecentSession {
  session: Session;
  projectName: string;
  projectIcon: string | null;
  projectColor: string | null;
}

export interface ActivityEvent {
  id: number;
  projectId: string;
  kind: string;
  path: string | null;
  detail: string | null;
  createdAt: string;
}

export interface RecentFile {
  projectId: string;
  projectName: string;
  path: string;
  openedAt: string;
}

export interface Note {
  id: string;
  projectId: string | null;
  sessionId: string | null;
  title: string;
  body: string;
  pinned: boolean;
  createdAt: string;
  updatedAt: string;
}

export interface NoteInput {
  projectId: string | null;
  sessionId: string | null;
  title: string;
  body: string;
}

export interface Resource {
  id: string;
  projectId: string;
  title: string;
  url: string;
  kind: "link" | "file" | "folder";
  createdAt: string;
}

export interface DnaSection {
  key: string;
  title: string;
  prompt: string;
  body: string;
  updatedAt: string | null;
}

export interface ResumeSummary {
  project: Project;
  activeSession: Session | null;
  lastSession: Session | null;
  lastSessionFiles: SessionFile[];
  recentFiles: RecentFile[];
  changes: ActivityEvent[];
  openObjectives: Objective[];
  lastNotes: Note[];
  nextAction: string | null;
  checkpoints: Checkpoint[];
  totalSessions: number;
}

export interface GlobalHit {
  kind:
    | "project"
    | "task"
    | "idea"
    | "note"
    | "dna"
    | "resource"
    | "session"
    | "file";
  refId: string;
  projectId: string | null;
  projectName: string | null;
  title: string;
  snippet: string | null;
}

export interface Settings {
  theme: "system" | "light" | "dark";
  ignore: string[];
  backupKeep: number;
  checkUpdates: boolean;
  defaultAppId: string | null;
  reduceTransparency: boolean;
  appTheme: import("./themes").ThemeId;
  /** JSON of a CustomTheme, or null before the user builds one. */
  customTheme: string | null;
  windowControls: "mac" | "windows";
  aiProvider: string | null;
  aiModel: string | null;
  aiBaseUrl: string | null;
  aiNoticeSeen: boolean;
  /** JSON layout of the dashboard widgets, null for the default. */
  dashboardLayout: string | null;
}

export interface WeekStats {
  sessions: number;
  sessionSecs: number;
  tasksDone: number;
  ideasAdded: number;
  days: { day: string; secs: number }[];
}

export interface BackupInfo {
  fileName: string;
  path: string;
  size: number;
  createdAt: string | null;
}

export interface AppError {
  kind:
    | "db"
    | "io"
    | "notFound"
    | "pathOutsideProject"
    | "invalidInput"
    | "appNotFound"
    | "conflict"
    | "internal";
  message: string;
}

// ---------- assistant ----------

export type ProviderId =
  | "openai"
  | "groq"
  | "anthropic"
  | "gemini"
  | "mistral"
  | "openrouter"
  | "ollama"
  | "custom";

export interface ProviderInfo {
  id: ProviderId;
  label: string;
  baseUrl: string;
  needsKey: boolean;
  editableUrl: boolean;
  defaultModel: string | null;
  keyHint: string;
  hasKey: boolean;
}

export interface PendingAction {
  id: string;
  toolCallId: string;
  name: string;
  args: Record<string, unknown>;
  projectId: string | null;
  title: string;
  details: string[];
}

export interface Conversation {
  id: string;
  projectId: string | null;
  provider: ProviderId;
  model: string;
  title: string;
  pending: { action: PendingAction } | null;
  createdAt: string;
  updatedAt: string;
}

export interface ChatMessage {
  role: "user" | "assistant" | "tool";
  text: string;
  error: boolean;
}

export interface ConversationView {
  conversation: Conversation;
  messages: ChatMessage[];
}

export type AgentEvent =
  | { type: "text"; delta: string }
  | { type: "tool"; name: string; label: string }
  | { type: "pending"; action: PendingAction }
  | { type: "done" }
  | { type: "error"; message: string };

// ---------- tasks ----------

export type TaskStatus = "todo" | "doing" | "done";
export type Priority = "low" | "normal" | "high" | "critical";
export type Recurrence = "daily" | "weekly" | "monthly";

export interface Task {
  id: string;
  projectId: string | null;
  projectName: string | null;
  parentId: string | null;
  title: string;
  notes: string | null;
  status: TaskStatus;
  priority: Priority;
  /** YYYY-MM-DD */
  dueDate: string | null;
  startDate: string | null;
  recurrence: Recurrence | null;
  estimateMin: number | null;
  spentSecs: number;
  timerStartedAt: string | null;
  dependsOn: string | null;
  blocked: boolean;
  tags: string[];
  position: number;
  subtasksTotal: number;
  subtasksDone: number;
  createdAt: string;
  updatedAt: string;
  completedAt: string | null;
}

export interface TaskInput {
  projectId?: string | null;
  parentId?: string | null;
  title: string;
  notes?: string | null;
  status?: TaskStatus | null;
  priority?: Priority | null;
  dueDate?: string | null;
  startDate?: string | null;
  recurrence?: Recurrence | null;
  estimateMin?: number | null;
  dependsOn?: string | null;
  tags: string[];
}

export interface TaskFilter {
  projectId?: string | null;
  parentId?: string | null;
  includeDone?: boolean;
  dueBefore?: string | null;
  query?: string | null;
  limit?: number;
}

export interface TaskCounts {
  overdue: number;
  today: number;
  doing: number;
  open: number;
}

export type IdeaStatus =
  | "new"
  | "exploring"
  | "promising"
  | "dropped"
  | "converted";

export interface Idea {
  id: string;
  title: string;
  body: string;
  status: IdeaStatus;
  /** 0 (not rated) to 3. */
  potential: number;
  projectId: string | null;
  projectName: string | null;
  convertedKind: "project" | "task" | null;
  convertedId: string | null;
  /** Name of what the idea became, if it still exists. */
  convertedName: string | null;
  pinned: boolean;
  tags: string[];
  createdAt: string;
  updatedAt: string;
}

export interface IdeaInput {
  title: string;
  body: string;
  status?: Exclude<IdeaStatus, "converted"> | null;
  potential?: number | null;
  projectId?: string | null;
  tags: string[];
}

export interface IdeaFilter {
  status?: IdeaStatus;
  projectId?: string;
  includeClosed?: boolean;
  query?: string;
  limit?: number;
}

// ---------------------------------------------------------------- developer workspace

export interface Framework {
  id: string;
  name: string;
  version: string | null;
  docs: string | null;
}
export type ScriptKind =
  | "dev"
  | "build"
  | "test"
  | "lint"
  | "preview"
  | "install"
  | "other";
export interface DevScript {
  name: string;
  command: string;
  kind: ScriptKind;
  source: string;
}
export interface DevRuntime {
  name: string;
  requirement: string | null;
  program: string;
}
export interface Dependency {
  name: string;
  version: string;
  dev: boolean;
}
export interface EnvComponent {
  id: string;
  path: string;
  name: string;
  frameworks: Framework[];
  languages: string[];
  packageManager: string | null;
  install: string | null;
  scripts: DevScript[];
  runtimes: DevRuntime[];
  configFiles: string[];
  buildTools: string[];
  dependencies: Dependency[];
  defaultPort: number | null;
  services: string[];
  outputDir: string | null;
}
export type EnvKind =
  | "desktop"
  | "web"
  | "mobile"
  | "backend"
  | "library"
  | "cli"
  | "game"
  | "static"
  | "container"
  | "unknown";
export interface Environment {
  kind: EnvKind;
  summary: string;
  confidence: "high" | "medium" | "low";
  languages: string[];
  components: EnvComponent[];
  detectedAt: string;
  corrected: boolean;
}
export interface EnvOverride {
  summary: string | null;
  kind: EnvKind | null;
}
export interface InstalledRuntime {
  program: string;
  version: string | null;
}
export interface LatestVersion {
  name: string;
  latest: string | null;
}

export type RunStatus = "running" | "exited" | "failed" | "stopped";
export interface ProcessRun {
  id: string;
  projectId: string;
  profileId: string | null;
  name: string;
  command: string;
  cwd: string;
  kind: string;
  pid: number | null;
  status: RunStatus;
  exitCode: number | null;
  port: number | null;
  outputDir: string | null;
  startedAt: string;
  endedAt: string | null;
  restarts: number;
}
export interface RunLine {
  err: boolean;
  text: string;
}
export interface PortInfo {
  port: number;
  inUse: boolean;
  pid: number | null;
  processName: string | null;
}

export type StepKind = "process" | "task" | "url" | "editor";
export interface ProfileStep {
  id: string;
  name: string;
  kind: StepKind;
  command: string;
  cwd: string;
  url: string;
  dependsOn: string[];
  ready: { kind: "none" | "port" | "text" | "url"; value: string } | null;
  restartOnFailure: boolean;
  enabled: boolean;
}
export interface LaunchProfile {
  id: string;
  projectId: string;
  name: string;
  steps: ProfileStep[];
  isDefault: boolean;
  createdAt: string;
  updatedAt: string;
}
export interface ProfileInput {
  name: string;
  steps: ProfileStep[];
  isDefault: boolean;
}
export type StepStatus =
  | "waiting"
  | "starting"
  | "ready"
  | "done"
  | "failed"
  | "skipped";
export interface ProfileRun {
  profileId: string;
  projectId: string;
  name: string;
  status: "starting" | "running" | "failed" | "stopped";
  steps: {
    id: string;
    status: StepStatus;
    runId: string | null;
    message: string | null;
  }[];
  startedAt: string;
}

export interface GitChange {
  path: string;
  kind: "added" | "modified" | "deleted" | "renamed" | "untracked" | "conflict";
  staged: boolean;
}
export interface GitCommit {
  hash: string;
  short: string;
  author: string;
  date: string;
  subject: string;
}
export interface GitInfo {
  isRepo: boolean;
  gitFound: boolean;
  branch: string | null;
  upstream: string | null;
  ahead: number;
  behind: number;
  changes: GitChange[];
  commits: GitCommit[];
  remote: string | null;
}

export interface Snippet {
  id: string;
  projectId: string | null;
  projectName: string | null;
  title: string;
  language: string;
  body: string;
  description: string;
  uses: number;
  createdAt: string;
  updatedAt: string;
}
export interface SnippetInput {
  title: string;
  language: string;
  body: string;
  description: string;
  projectId: string | null;
}

export type ServiceProvider = "vercel" | "netlify" | "github";
export interface ServiceInfo {
  provider: ServiceProvider;
  label: string;
  connected: boolean;
  account: string | null;
}
export interface ServiceTarget {
  id: string;
  name: string;
  url: string | null;
}
export interface ServiceLink {
  id: string;
  projectId: string;
  provider: ServiceProvider;
  targetId: string;
  targetName: string;
  targetUrl: string | null;
  createdAt: string;
}
export type DeployState =
  | "ready"
  | "error"
  | "building"
  | "queued"
  | "canceled"
  | "unknown";
export interface Deployment {
  provider: ServiceProvider;
  linkId: string;
  id: string;
  state: DeployState;
  rawState: string;
  url: string | null;
  dashboardUrl: string | null;
  createdAt: string;
  message: string | null;
  branch: string | null;
  environment: string | null;
  error: string | null;
}
export interface LinkDeployments {
  link: ServiceLink;
  deployments: Deployment[];
  error: string | null;
}

export type GraphNodeKind =
  | "project"
  | "idea"
  | "task"
  | "note"
  | "resource"
  | "snippet"
  | "tech"
  | "tag"
  | "service"
  | "repo";
export type GraphEdgeKind =
  | "tech"
  | "tag"
  | "service"
  | "repo"
  | "item"
  | "depends"
  | "manual";

export interface GraphNode {
  id: string;
  kind: GraphNodeKind;
  label: string;
  detail: string | null;
  projectId: string | null;
  color: string | null;
}

export interface GraphEdge {
  id: string;
  source: string;
  target: string;
  kind: GraphEdgeKind;
  label: string | null;
  manual: boolean;
}

export interface GraphData {
  nodes: GraphNode[];
  edges: GraphEdge[];
}
