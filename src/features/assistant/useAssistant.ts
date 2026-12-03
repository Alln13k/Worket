// Conversation state for the assistant panel. The Rust side owns the truth
// (messages + pending action); this hook mirrors it and adds live streaming.
import { useCallback, useEffect, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { ipc } from "@/lib/ipc";
import type {
  AgentEvent,
  AppError,
  ChatMessage,
  Conversation,
  PendingAction,
} from "@/lib/types";

/** Last conversation shown per scope ("global" or a project id), for this app run. */
const lastByScope = new Map<string, string | null>();

export function useAssistant(projectId: string | null, enabled: boolean) {
  const qc = useQueryClient();
  const scope = projectId ?? "global";
  const [conv, setConv] = useState<Conversation | null>(null);
  const [messages, setMessages] = useState<ChatMessage[]>([]);
  const [pending, setPending] = useState<PendingAction | null>(null);
  const [running, setRunning] = useState(false);
  const [history, setHistory] = useState<Conversation[]>([]);
  const convRef = useRef<Conversation | null>(null);
  convRef.current = conv;

  const refreshData = useCallback(() => {
    // Tools may have changed notes, files, DNA, objectives…: local IPC, cheap.
    qc.invalidateQueries({ predicate: (q) => q.queryKey[0] !== "settings" });
  }, [qc]);

  const open = useCallback(
    async (id: string | null) => {
      lastByScope.set(scope, id);
      if (!id) {
        setConv(null);
        setMessages([]);
        setPending(null);
        return;
      }
      try {
        const v = await ipc.aiConversation(id);
        setConv(v.conversation);
        setMessages(v.messages);
        setPending(v.conversation.pending?.action ?? null);
      } catch {
        lastByScope.set(scope, null);
        setConv(null);
        setMessages([]);
        setPending(null);
      }
    },
    [scope],
  );

  const loadHistory = useCallback(async () => {
    try {
      const list = await ipc.aiConversations(projectId);
      setHistory(list);
      return list;
    } catch {
      return [];
    }
  }, [projectId]);

  // Scope changed (or panel opened): show the last conversation of that scope.
  useEffect(() => {
    if (!enabled) return;
    let cancelled = false;
    (async () => {
      const list = await loadHistory();
      if (cancelled) return;
      const remembered = lastByScope.get(scope);
      if (remembered !== undefined) await open(remembered);
      else await open(list[0]?.id ?? null);
    })();
    return () => {
      cancelled = true;
    };
  }, [scope, enabled, loadHistory, open]);

  const onEvent = useCallback(
    (id: string) => (e: AgentEvent) => {
      if (convRef.current?.id !== id) return;
      switch (e.type) {
        case "text":
          setMessages((m) => {
            const last = m[m.length - 1];
            if (last && last.role === "assistant" && !last.error) {
              return [
                ...m.slice(0, -1),
                { ...last, text: last.text + e.delta },
              ];
            }
            return [...m, { role: "assistant", text: e.delta, error: false }];
          });
          break;
        case "tool":
          setMessages((m) => [
            ...m,
            { role: "tool", text: e.label, error: false },
          ]);
          refreshData();
          break;
        case "pending":
          setPending(e.action);
          setRunning(false);
          break;
        case "done":
          setRunning(false);
          refreshData();
          open(id);
          loadHistory();
          break;
        case "error":
          setRunning(false);
          setMessages((m) => [
            ...m,
            { role: "assistant", text: e.message, error: true },
          ]);
          break;
      }
    },
    [open, loadHistory, refreshData],
  );

  const send = useCallback(
    async (text: string): Promise<AppError | null> => {
      const t = text.trim();
      if (!t || running) return null;
      let c = convRef.current;
      try {
        if (!c) {
          c = await ipc.aiNew(projectId);
          lastByScope.set(scope, c.id);
          setConv(c);
          convRef.current = c;
          setMessages([]);
        }
        setMessages((m) => [...m, { role: "user", text: t, error: false }]);
        setRunning(true);
        await ipc.aiSend(c.id, t, onEvent(c.id));
        return null;
      } catch (e) {
        setRunning(false);
        return e as AppError;
      }
    },
    [running, projectId, scope, onEvent],
  );

  const resolve = useCallback(
    async (approve: boolean): Promise<AppError | null> => {
      const c = convRef.current;
      if (!c || !pending) return null;
      setPending(null);
      setRunning(true);
      try {
        await ipc.aiResolve(c.id, approve, onEvent(c.id));
        return null;
      } catch (e) {
        setRunning(false);
        open(c.id);
        return e as AppError;
      }
    },
    [pending, onEvent, open],
  );

  const stop = useCallback(() => {
    if (convRef.current) ipc.aiCancel(convRef.current.id).catch(() => {});
  }, []);

  const remove = useCallback(async () => {
    const c = convRef.current;
    if (!c) return;
    await ipc.aiDelete(c.id);
    await open(null);
    loadHistory();
  }, [open, loadHistory]);

  return {
    conv,
    messages,
    pending,
    running,
    history,
    send,
    resolve,
    stop,
    open,
    remove,
    loadHistory,
  };
}
