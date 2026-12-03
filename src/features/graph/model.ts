import type {
  GraphData,
  GraphEdge,
  GraphNode,
  GraphNodeKind,
} from "@/lib/types";

export type GraphView = "global" | "project" | "tech" | "knowledge" | "deps";

export const HUB_KINDS: GraphNodeKind[] = ["tech", "tag", "service", "repo"];
const KNOWLEDGE: GraphNodeKind[] = ["idea", "note", "resource", "snippet"];

export const KIND_LABELS: Record<GraphNodeKind, string> = {
  project: "Projets",
  idea: "Idées",
  task: "Tâches",
  note: "Notes",
  resource: "Ressources",
  snippet: "Snippets",
  tech: "Technologies",
  tag: "Étiquettes",
  service: "Services",
  repo: "Dépôts GitHub",
};

export const EDGE_LABELS: Record<GraphEdge["kind"], string> = {
  tech: "Technologie commune",
  tag: "Étiquette ou catégorie",
  service: "Service",
  repo: "Dépôt GitHub",
  item: "Rattaché au projet",
  depends: "Dépend de",
  manual: "Lien créé par vous",
};

export interface Discovery {
  hub: GraphNode;
  projects: GraphNode[];
}

/** Hubs (technology, tag, service, repo) shared by at least two projects. */
export function discoveries(g: GraphData): Discovery[] {
  const byId = new Map(g.nodes.map((n) => [n.id, n]));
  const shared = new Map<string, Set<string>>();
  for (const e of g.edges) {
    const hub = byId.get(e.target);
    if (!hub || !HUB_KINDS.includes(hub.kind)) continue;
    if (byId.get(e.source)?.kind !== "project") continue;
    if (!shared.has(hub.id)) shared.set(hub.id, new Set());
    shared.get(hub.id)!.add(e.source);
  }
  return [...shared]
    .filter(([, ps]) => ps.size >= 2)
    .map(([h, ps]) => ({
      hub: byId.get(h)!,
      projects: [...ps].map((p) => byId.get(p)!),
    }))
    .sort(
      (a, b) =>
        b.projects.length - a.projects.length ||
        a.hub.label.localeCompare(b.hub.label),
    );
}

export interface Shown {
  nodes: GraphNode[];
  edges: GraphEdge[];
}

/**
 * What a view shows. Hubs appear in the global view only when they connect
 * two projects or more, so the graph stays readable; expanding a project
 * reveals everything attached to it.
 */
export function visible(
  g: GraphData,
  view: GraphView,
  opts: { focus: string | null; expanded: Set<string>; hidden: Set<string> },
): Shown {
  const byId = new Map(g.nodes.map((n) => [n.id, n]));
  const sharedHubs = new Set(discoveries(g).map((d) => d.hub.id));
  const keep = new Set<string>();
  const projects = g.nodes.filter((n) => n.kind === "project");
  const neighbors = (id: string) =>
    g.edges.flatMap((e) =>
      e.source === id ? [e.target] : e.target === id ? [e.source] : [],
    );

  if (view === "project" && opts.focus && byId.has(opts.focus)) {
    keep.add(opts.focus);
    for (const n of neighbors(opts.focus)) {
      keep.add(n);
      const node = byId.get(n)!;
      // Projects that share this hub with the focused element.
      if (HUB_KINDS.includes(node.kind))
        for (const m of neighbors(n))
          if (byId.get(m)?.kind === "project") keep.add(m);
    }
  } else {
    projects.forEach((p) => keep.add(p.id));
    for (const n of g.nodes) {
      const k = n.kind;
      if (view === "global" && sharedHubs.has(n.id)) keep.add(n.id);
      if (view === "tech" && k === "tech") keep.add(n.id);
      if (view === "knowledge" && KNOWLEDGE.includes(k)) keep.add(n.id);
      if (view === "deps" && k === "repo") keep.add(n.id);
    }
    for (const id of opts.expanded) {
      if (!byId.has(id)) continue;
      keep.add(id);
      neighbors(id).forEach((n) => keep.add(n));
    }
  }
  if (view === "global" || view === "deps")
    for (const e of g.edges)
      if (e.manual) {
        keep.add(e.source);
        keep.add(e.target);
      }

  const nodes = g.nodes.filter(
    (n) => keep.has(n.id) && (!opts.hidden.has(n.kind) || n.id === opts.focus),
  );
  const ids = new Set(nodes.map((n) => n.id));
  const edges = g.edges.filter((e) => {
    if (!ids.has(e.source) || !ids.has(e.target)) return false;
    if (view === "deps")
      return e.kind === "depends" || e.kind === "manual" || e.kind === "repo";
    if (view === "tech") return e.kind === "tech" || e.kind === "depends";
    return true;
  });
  return { nodes, edges };
}

export interface Pos {
  x: number;
  y: number;
  vx: number;
  vy: number;
  pinned?: boolean;
}

/** One step of a small force layout: repulsion, springs, gentle centering. */
export function tick(pos: Map<string, Pos>, shown: Shown, alpha: number): void {
  const ns = shown.nodes.map((n) => [n, pos.get(n.id)!] as const);
  for (let i = 0; i < ns.length; i++)
    for (let j = i + 1; j < ns.length; j++) {
      const a = ns[i][1];
      const b = ns[j][1];
      let dx = b.x - a.x;
      let dy = b.y - a.y;
      let d2 = dx * dx + dy * dy;
      if (d2 < 1) {
        dx = Math.random() - 0.5;
        dy = Math.random() - 0.5;
        d2 = 1;
      }
      const big = ns[i][0].kind === "project" || ns[j][0].kind === "project";
      const f = ((big ? 5200 : 2400) * alpha) / d2;
      const d = Math.sqrt(d2);
      a.vx -= (dx / d) * f;
      a.vy -= (dy / d) * f;
      b.vx += (dx / d) * f;
      b.vy += (dy / d) * f;
    }
  for (const e of shown.edges) {
    const a = pos.get(e.source);
    const b = pos.get(e.target);
    if (!a || !b) continue;
    const dx = b.x - a.x;
    const dy = b.y - a.y;
    const d = Math.sqrt(dx * dx + dy * dy) || 1;
    const rest = e.kind === "item" ? 70 : e.kind === "manual" ? 150 : 120;
    const f = (d - rest) * 0.04 * alpha;
    a.vx += (dx / d) * f;
    a.vy += (dy / d) * f;
    b.vx -= (dx / d) * f;
    b.vy -= (dy / d) * f;
  }
  for (const [, p] of ns) {
    p.vx -= p.x * 0.004 * alpha;
    p.vy -= p.y * 0.004 * alpha;
    if (p.pinned) {
      p.vx = p.vy = 0;
      continue;
    }
    p.vx *= 0.6;
    p.vy *= 0.6;
    p.x += p.vx;
    p.y += p.vy;
  }
}
