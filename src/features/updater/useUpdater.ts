// In-app updates from GitHub Releases (tauri-plugin-updater).
import { create } from "zustand";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { endAllSessions } from "@/lib/useWorkSession";

type Phase =
  | "idle"
  | "checking"
  | "available"
  | "downloading"
  | "ready"
  | "upToDate"
  | "error";

interface UpdaterState {
  phase: Phase;
  version: string | null;
  notes: string | null;
  progress: number; // 0..1
  error: string | null;
  update: Update | null;
  checkNow: (silent?: boolean) => Promise<void>;
  install: () => Promise<void>;
}

export const useUpdater = create<UpdaterState>((set, get) => ({
  phase: "idle",
  version: null,
  notes: null,
  progress: 0,
  error: null,
  update: null,
  checkNow: async (silent = false) => {
    if (get().phase === "downloading") return;
    set({ phase: "checking", error: null });
    try {
      const update = await check();
      if (update) {
        set({
          phase: "available",
          update,
          version: update.version,
          notes: update.body ?? null,
        });
      } else {
        set({ phase: "upToDate", update: null });
      }
    } catch (e) {
      // Offline or no release published yet: stay quiet on automatic checks.
      set({ phase: silent ? "idle" : "error", error: String(e) });
    }
  },
  install: async () => {
    const update = get().update;
    if (!update) return;
    set({ phase: "downloading", progress: 0 });
    try {
      // Save the user's sessions before the installer closes the app.
      await endAllSessions();
      let total = 0;
      let received = 0;
      await update.downloadAndInstall((ev) => {
        if (ev.event === "Started") total = ev.data.contentLength ?? 0;
        if (ev.event === "Progress") {
          received += ev.data.chunkLength;
          set({ progress: total ? received / total : 0 });
        }
        if (ev.event === "Finished") set({ phase: "ready", progress: 1 });
      });
      set({ phase: "ready" });
      await relaunch();
    } catch (e) {
      set({ phase: "error", error: String(e) });
    }
  },
}));
