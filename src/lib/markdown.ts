// Tiny markdown parser for assistant answers. It returns a tree that the
// React renderer turns into elements: no HTML string is ever injected.

export type Inline =
  | { t: "text"; v: string }
  | { t: "b"; c: Inline[] }
  | { t: "i"; c: Inline[] }
  | { t: "code"; v: string }
  | { t: "link"; href: string; c: Inline[] };

export type Block =
  | { type: "p"; inlines: Inline[] }
  | { type: "h"; level: number; inlines: Inline[] }
  | { type: "code"; lang: string; text: string }
  | { type: "ul"; items: Inline[][] }
  | { type: "ol"; items: Inline[][] }
  | { type: "quote"; inlines: Inline[] };

const UL = /^\s*[-*+]\s+(.*)$/;
const OL = /^\s*\d+[.)]\s+(.*)$/;
const H = /^(#{1,4})\s+(.*)$/;
const FENCE = /^\s*```(.*)$/;

export function parseMarkdown(src: string): Block[] {
  const lines = src.replace(/\r\n?/g, "\n").split("\n");
  const out: Block[] = [];
  let para: string[] = [];
  const flush = () => {
    if (para.length)
      out.push({ type: "p", inlines: parseInline(para.join("\n")) });
    para = [];
  };
  let i = 0;
  while (i < lines.length) {
    const line = lines[i];
    const fence = FENCE.exec(line);
    if (fence) {
      flush();
      const body: string[] = [];
      i++;
      while (i < lines.length && !FENCE.test(lines[i])) body.push(lines[i++]);
      i++; // closing fence (or past the end while streaming)
      out.push({ type: "code", lang: fence[1].trim(), text: body.join("\n") });
      continue;
    }
    if (!line.trim()) {
      flush();
      i++;
      continue;
    }
    const h = H.exec(line);
    if (h) {
      flush();
      out.push({
        type: "h",
        level: h[1].length,
        inlines: parseInline(h[2].trim()),
      });
      i++;
      continue;
    }
    if (UL.test(line) || OL.test(line)) {
      flush();
      const re = UL.test(line) ? UL : OL;
      const items: Inline[][] = [];
      while (i < lines.length && re.test(lines[i]))
        items.push(parseInline(re.exec(lines[i++])![1]));
      out.push({ type: re === UL ? "ul" : "ol", items });
      continue;
    }
    if (line.startsWith(">")) {
      flush();
      const q: string[] = [];
      while (i < lines.length && lines[i].startsWith(">"))
        q.push(lines[i++].replace(/^>\s?/, ""));
      out.push({ type: "quote", inlines: parseInline(q.join("\n")) });
      continue;
    }
    para.push(line);
    i++;
  }
  flush();
  return out;
}

function pushText(out: Inline[], v: string) {
  if (!v) return;
  const last = out[out.length - 1];
  if (last && last.t === "text") last.v += v;
  else out.push({ t: "text", v });
}

export function parseInline(s: string): Inline[] {
  const out: Inline[] = [];
  let i = 0;
  while (i < s.length) {
    const ch = s[i];
    if (ch === "`") {
      const end = s.indexOf("`", i + 1);
      if (end > i) {
        out.push({ t: "code", v: s.slice(i + 1, end) });
        i = end + 1;
        continue;
      }
    }
    if (s.startsWith("**", i)) {
      const end = s.indexOf("**", i + 2);
      if (end > i + 2) {
        out.push({ t: "b", c: parseInline(s.slice(i + 2, end)) });
        i = end + 2;
        continue;
      }
    }
    if (
      (ch === "*" || ch === "_") &&
      s[i + 1] &&
      s[i + 1] !== " " &&
      s[i + 1] !== ch
    ) {
      const end = s.indexOf(ch, i + 1);
      if (end > i + 1 && s[end - 1] !== " ") {
        out.push({ t: "i", c: parseInline(s.slice(i + 1, end)) });
        i = end + 1;
        continue;
      }
    }
    if (ch === "[") {
      const m = /^\[([^\]]+)\]\(((?:[^()\s]|\([^()\s]*\))+)\)/.exec(s.slice(i));
      if (m) {
        const label = parseInline(m[1]);
        if (/^https?:\/\//i.test(m[2]))
          out.push({ t: "link", href: m[2], c: label });
        else
          label.forEach((n) =>
            n.t === "text" ? pushText(out, n.v) : out.push(n),
          );
        i += m[0].length;
        continue;
      }
    }
    pushText(out, ch);
    i++;
  }
  return out;
}
