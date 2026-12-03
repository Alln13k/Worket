// Server-state hooks (TanStack Query). Query keys are centralised in `qk`.
import {
  useMutation,
  useQuery,
  useQueryClient,
  type QueryKey,
} from "@tanstack/react-query";
import { ipc } from "./ipc";
import type { AppError, IdeaFilter, ProjectFilter, TaskFilter } from "./types";
import { toast } from "@/app/store";

export const qk = {
  projects: (f?: ProjectFilter) => ["projects", f ?? {}] as const,
  project: (id: string) => ["project", id] as const,
  objectives: (id: string) => ["objectives", id] as const,
  resume: (id: string) => ["resume", id] as const,
  fs: (id: string, rel: string) => ["fs", id, rel] as const,
  activity: (id: string) => ["activity", id] as const,
  notes: (id: string | null) => ["notes", id ?? "quick"] as const,
  resources: (id: string) => ["resources", id] as const,
  dna: (id: string) => ["dna", id] as const,
  sessions: (id: string) => ["sessions", id] as const,
  checkpoints: (id: string) => ["checkpoints", id] as const,
  recentSessions: ["recent-sessions"] as const,
  recentFiles: (id: string | null) => ["recent-files", id ?? "all"] as const,
  apps: ["apps"] as const,
  settings: ["settings"] as const,
  backups: ["backups"] as const,
  categories: ["categories"] as const,
  tasks: (f?: TaskFilter) => ["tasks", f ?? {}] as const,
  taskCounts: ["tasks", "counts"] as const,
  ideas: (f?: IdeaFilter) => ["ideas", f ?? {}] as const,
};

export function useIdeas(filter?: IdeaFilter) {
  return useQuery({
    queryKey: qk.ideas(filter),
    queryFn: () => ipc.ideaList(filter),
  });
}
export function useInvalidateIdeas() {
  const qc = useQueryClient();
  return () => {
    qc.invalidateQueries({ queryKey: ["ideas"] });
    qc.invalidateQueries({ queryKey: ["tasks"] });
    qc.invalidateQueries({ queryKey: ["projects"] });
  };
}

export function useTasks(filter?: TaskFilter, enabled = true) {
  return useQuery({
    queryKey: qk.tasks(filter),
    queryFn: () => ipc.taskList(filter),
    enabled,
  });
}
export function useTaskCounts() {
  return useQuery({
    queryKey: qk.taskCounts,
    queryFn: ipc.taskCounts,
    refetchInterval: 60_000,
  });
}

/** Tasks feed projects (progress, health) and activity: refresh all of them. */
export function useInvalidateTasks() {
  const qc = useQueryClient();
  return (projectId?: string | null) => {
    qc.invalidateQueries({ queryKey: ["tasks"] });
    qc.invalidateQueries({ queryKey: ["projects"] });
    if (projectId) {
      qc.invalidateQueries({ queryKey: qk.project(projectId) });
      qc.invalidateQueries({ queryKey: qk.activity(projectId) });
      qc.invalidateQueries({ queryKey: qk.resume(projectId) });
    }
  };
}

export function useProjects(filter?: ProjectFilter) {
  return useQuery({
    queryKey: qk.projects(filter),
    queryFn: () => ipc.projectList(filter),
  });
}
export function useProject(id: string | undefined) {
  return useQuery({
    queryKey: qk.project(id ?? ""),
    queryFn: () => ipc.projectGet(id!),
    enabled: !!id,
  });
}
export function useSettings() {
  return useQuery({
    queryKey: qk.settings,
    queryFn: ipc.settingsGet,
    staleTime: Infinity,
  });
}
export function useApps() {
  return useQuery({ queryKey: qk.apps, queryFn: ipc.appsList });
}

/** Invalidates everything derived from a project (cheap: local IPC). */
export function useInvalidateProject() {
  const qc = useQueryClient();
  return (projectId?: string) => {
    const keys: QueryKey[] = [
      ["projects"],
      qk.recentSessions,
      ["recent-files"],
      qk.categories,
    ];
    if (projectId) {
      keys.push(
        qk.project(projectId),
        qk.objectives(projectId),
        qk.resume(projectId),
        qk.activity(projectId),
        qk.sessions(projectId),
        qk.checkpoints(projectId),
      );
    }
    keys.forEach((queryKey) => qc.invalidateQueries({ queryKey }));
  };
}

/** Mutation wrapper that reports errors as toasts. */
export function useAction<A, R>(
  fn: (args: A) => Promise<R>,
  opts?: { onSuccess?: (r: R, a: A) => void },
) {
  return useMutation<R, AppError, A>({
    mutationFn: fn,
    onSuccess: opts?.onSuccess,
    onError: (e) => toast.error(e),
  });
}
