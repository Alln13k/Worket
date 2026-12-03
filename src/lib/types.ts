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
  kind: "project" | "task" | "idea" | "note" | "dna" | "resource" | "session" | "file";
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

export type ProviderId = "openai" | "groq" | "anthropic" | "gemini" | "mistral" | "openrouter" | "ollama" | "custom";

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

export type IdeaStatus = "new" | "exploring" | "promising" | "dropped" | "converted";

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
