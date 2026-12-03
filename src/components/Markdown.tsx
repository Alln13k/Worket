// Renders the safe markdown tree from lib/markdown. Links open in the browser.
import { Fragment, type ReactNode } from "react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { parseMarkdown, type Inline } from "@/lib/markdown";

function inlines(nodes: Inline[]): ReactNode[] {
  return nodes.map((n, i) => {
    switch (n.t) {
      case "text":
        return <Fragment key={i}>{n.v}</Fragment>;
      case "b":
        return <strong key={i}>{inlines(n.c)}</strong>;
      case "i":
        return <em key={i}>{inlines(n.c)}</em>;
      case "code":
        return <code key={i}>{n.v}</code>;
      case "link":
        return (
          <a
            key={i}
            href={n.href}
            title={n.href}
            onClick={(e) => {
              e.preventDefault();
              openUrl(n.href).catch(() => {});
            }}
          >
            {inlines(n.c)}
          </a>
        );
    }
  });
}

export function Markdown({ text, className = "" }: { text: string; className?: string }) {
  const blocks = parseMarkdown(text);
  return (
    <div className={`md ${className}`}>
      {blocks.map((b, i) => {
        switch (b.type) {
          case "p":
            return <p key={i}>{inlines(b.inlines)}</p>;
          case "h":
            return b.level <= 2 ? <h3 key={i}>{inlines(b.inlines)}</h3> : <h4 key={i}>{inlines(b.inlines)}</h4>;
          case "code":
            return (
              <pre key={i} data-lang={b.lang || undefined}>
                <code>{b.text}</code>
              </pre>
            );
          case "ul":
            return (
              <ul key={i}>
                {b.items.map((it, j) => (
                  <li key={j}>{inlines(it)}</li>
                ))}
              </ul>
            );
          case "ol":
            return (
              <ol key={i}>
                {b.items.map((it, j) => (
                  <li key={j}>{inlines(it)}</li>
                ))}
              </ol>
            );
          case "quote":
            return <blockquote key={i}>{inlines(b.inlines)}</blockquote>;
        }
      })}
    </div>
  );
}
