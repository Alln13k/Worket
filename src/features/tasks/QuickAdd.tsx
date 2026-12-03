// One-line task entry. Understands "!haute", "demain", "lundi", "15/01" and "#tag" at the end.
import { useMemo, useRef, useState } from "react";
import { Plus } from "lucide-react";
import {
  dueLabel,
  parseQuickTask,
  PRIORITY_LABELS,
  quickTaskInput,
} from "@/lib/tasks";
import type { Task } from "@/lib/types";
import { useTaskActions } from "./useTaskActions";

export function QuickAdd({
  projectId,
  placeholder = "Ajouter une tâche",
  autoFocus,
  onCreated,
}: {
  projectId: string | null;
  placeholder?: string;
  autoFocus?: boolean;
  onCreated?: (t: Task) => void;
}) {
  const actions = useTaskActions();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const parsed = useMemo(
    () => (text.trim() ? parseQuickTask(text) : null),
    [text],
  );
  const hints = parsed
    ? [
        parsed.priority && parsed.priority !== "normal"
          ? PRIORITY_LABELS[parsed.priority]
          : null,
        parsed.dueDate ? dueLabel(parsed.dueDate) : null,
        ...parsed.tags.map((t) => `#${t}`),
      ].filter(Boolean)
    : [];

  const submit = async () => {
    if (!text.trim() || busy) return;
    setBusy(true);
    const t = await actions.create(quickTaskInput(text, projectId));
    setBusy(false);
    if (t) {
      setText("");
      onCreated?.(t);
      input.current?.focus();
    }
  };

  return (
    <div className="quick-add">
      <Plus />
      <input
        ref={input}
        className="input--bare"
        value={text}
        placeholder={placeholder}
        maxLength={400}
        autoFocus={autoFocus}
        aria-label={placeholder}
        onChange={(e) => setText(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            e.preventDefault();
            submit();
          } else if (e.key === "Escape") {
            setText("");
          }
        }}
      />
      {hints.length > 0 ? (
        <span className="quick-add__hints">
          {hints.map((h) => (
            <span key={h}>{h}</span>
          ))}
        </span>
      ) : (
        <span className="quick-add__help faint">!haute · demain · #tag</span>
      )}
    </div>
  );
}
