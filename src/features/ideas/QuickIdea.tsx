// One-line idea capture ("#tag" at the end) and its dialog for the palette.
import { useMemo, useRef, useState } from "react";
import { Lightbulb } from "lucide-react";
import { parseQuickIdea } from "@/lib/ideas";
import type { Idea } from "@/lib/types";
import { Dialog } from "@/components/Dialog";
import { useUi } from "@/app/store";
import { useIdeaActions } from "./useIdeaActions";

export function QuickIdea({
  projectId = null,
  autoFocus,
  onCreated,
}: {
  projectId?: string | null;
  autoFocus?: boolean;
  onCreated?: (i: Idea) => void;
}) {
  const actions = useIdeaActions();
  const [text, setText] = useState("");
  const [busy, setBusy] = useState(false);
  const input = useRef<HTMLInputElement>(null);
  const parsed = useMemo(
    () => (text.trim() ? parseQuickIdea(text) : null),
    [text],
  );

  const submit = async () => {
    if (!parsed?.title || busy) return;
    setBusy(true);
    const i = await actions.create({
      title: parsed.title,
      body: "",
      tags: parsed.tags,
      projectId,
    });
    setBusy(false);
    if (i) {
      setText("");
      onCreated?.(i);
      input.current?.focus();
    }
  };

  return (
    <div className="quick-add quick-add--idea">
      <Lightbulb />
      <input
        ref={input}
        className="input--bare"
        value={text}
        placeholder="Une idée ? Notez-la en une ligne"
        maxLength={300}
        autoFocus={autoFocus}
        aria-label="Nouvelle idée"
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
      {parsed && parsed.tags.length > 0 ? (
        <span className="quick-add__hints">
          {parsed.tags.map((t) => (
            <span key={t}>#{t}</span>
          ))}
        </span>
      ) : (
        <span className="quick-add__help faint">Entrée pour noter · #tag</span>
      )}
    </div>
  );
}

export function QuickIdeaDialog() {
  const open = useUi((s) => s.quickIdea);
  const setOpen = useUi((s) => s.setQuickIdea);
  return (
    <Dialog
      open={open}
      onClose={() => setOpen(false)}
      title="Nouvelle idée"
      description="Notez-la maintenant, vous la trierez plus tard dans Idées."
    >
      <QuickIdea autoFocus onCreated={() => setOpen(false)} />
    </Dialog>
  );
}
