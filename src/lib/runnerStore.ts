// Live state of processes and launch profiles, fed by backend events.
import { create } from "zustand";
import { listen } from "@tauri-apps/api/event";
import { ipc } from "./ipc";
import type { ProcessRun, ProfileRun, RunLine } from "./types";

const MAX_LINES = 3000;

interface RunnerState {
  runs: Record<string, ProcessRun>;
  lines: Record<string, RunLine[]>;
  profiles: Record<string, ProfileRun>;
  upsert: (run: ProcessRun) => void;
  append: (runId: string, lines: RunLine[]) => void;
  setProfile: (p: ProfileRun) => void;
  /** Loads saved output for a run opened after it started or ended. */
  loadOutput: (runId: string) => Promise<void>;
}

export const useRunner = create<RunnerState>((set, get) => ({
  runs: {},
  lines: {},
  profiles: {},
  upsert: (run) => set((s) => ({ runs: { ...s.runs, [run.id]: run } })),
  append: (runId, add) =>
    set((s) => {
      const cur = s.lines[runId] ?? [];
      const next =
        cur.length + add.length > MAX_LINES
          ? [...cur, ...add].slice(-MAX_LINES)
          : [...cur, ...add];
      return { lines: { ...s.lines, [runId]: next } };
    }),
  setProfile: (p) =>
    set((s) => ({ profiles: { ...s.profiles, [p.profileId]: p } })),
  loadOutput: async (runId) => {
    if (get().lines[runId]?.length) return;
    try {
      const lines = await ipc.runOutput(runId);
      set((s) => ({
        lines: {
          ...s.lines,
          [runId]: s.lines[runId]?.length ? s.lines[runId] : lines,
        },
      }));
    } catch {
      /* run pruned from history */
    }
  },
}));

let started = false;

/** Subscribes once to runner events and loads what is already running. */
export function startRunnerSync(onChange: (run: ProcessRun) => void) {
  if (started) return;
  started = true;
  const st = useRunner.getState();
  listen<{ runId: string; lines: RunLine[] }>("runner://output", (e) =>
    useRunner.getState().append(e.payload.runId, e.payload.lines),
  );
  listen<ProcessRun>("runner://status", (e) => {
    useRunner.getState().upsert(e.payload);
    onChange(e.payload);
  });
  listen<ProfileRun>("runner://profile", (e) =>
    useRunner.getState().setProfile(e.payload),
  );
  ipc
    .runActive()
    .then((runs) => runs.forEach(st.upsert))
    .catch(() => {});
  ipc
    .profileActive()
    .then((ps) => ps.forEach(st.setProfile))
    .catch(() => {});
}

export function useActiveRuns(projectId?: string): ProcessRun[] {
  const runs = useRunner((s) => s.runs);
  return Object.values(runs)
    .filter(
      (r) =>
        r.status === "running" && (!projectId || r.projectId === projectId),
    )
    .sort((a, b) => a.startedAt.localeCompare(b.startedAt));
}
