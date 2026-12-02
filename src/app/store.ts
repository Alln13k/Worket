// UI state that is not server data: toasts, confirmations, palette, active sessions.
import { create } from "zustand";
import type { AppError, Session } from "@/lib/types";

export type ToastKind = "info" | "success" | "error";
export interface Toast {
  id: number;
  kind: ToastKind;
  message: string;
  action?: { label: string; run: () => void };
}

interface ConfirmRequest {
  title: string;
  message: string;
  confirmLabel: string;
  danger?: boolean;
  resolve: (ok: boolean) => void;
}

interface UiState {
  toasts: Toast[];
  confirm: ConfirmRequest | null;
  paletteOpen: boolean;
  createOpen: boolean;
  /** Active work session per project id. */
  sessions: Record<string, Session>;
  pushToast: (t: Omit<Toast, "id">) => void;
  dismissToast: (id: number) => void;
  setConfirm: (c: ConfirmRequest | null) => void;
  setPaletteOpen: (open: boolean) => void;
  setCreateOpen: (open: boolean) => void;
  setSession: (projectId: string, s: Session | null) => void;
}

let nextId = 1;

export const useUi = create<UiState>((set) => ({
  toasts: [],
  confirm: null,
  paletteOpen: false,
  createOpen: false,
  sessions: {},
  pushToast: (t) => {
    const id = nextId++;
    set((s) => ({ toasts: [...s.toasts.slice(-3), { ...t, id }] }));
    setTimeout(() => useUi.getState().dismissToast(id), t.kind === "error" ? 7000 : 4000);
  },
  dismissToast: (id) => set((s) => ({ toasts: s.toasts.filter((t) => t.id !== id) })),
  setConfirm: (confirm) => set({ confirm }),
  setPaletteOpen: (paletteOpen) => set({ paletteOpen }),
  setCreateOpen: (createOpen) => set({ createOpen }),
  setSession: (projectId, session) =>
    set((s) => {
      const sessions = { ...s.sessions };
      if (session) sessions[projectId] = session;
      else delete sessions[projectId];
      return { sessions };
    }),
}));

export const toast = {
  info: (message: string, action?: Toast["action"]) => useUi.getState().pushToast({ kind: "info", message, action }),
  success: (message: string) => useUi.getState().pushToast({ kind: "success", message }),
  error: (e: AppError | string, action?: Toast["action"]) =>
    useUi.getState().pushToast({ kind: "error", message: typeof e === "string" ? e : e.message, action }),
};

export function confirm(opts: Omit<ConfirmRequest, "resolve">): Promise<boolean> {
  return new Promise((resolve) => useUi.getState().setConfirm({ ...opts, resolve }));
}
