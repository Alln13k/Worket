import { useEffect, useMemo, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "react-router-dom";
import {
  Crosshair,
  ExternalLink,
  Link2,
  Maximize2,
  Minus,
  Network,
  Plus,
  Search,
  Trash2,
  X,
} from "lucide-react";
import { openUrl } from "@tauri-apps/plugin-opener";
import { Button, IconButton } from "@/components/Button";
import { EmptyState } from "@/components/EmptyState";
import { Tabs } from "@/components/Tabs";
import { ipc } from "@/lib/ipc";
import type { AppError, GraphNodeKind } from "@/lib/types";
import { confirm, toast } from "@/app/store";
import {
  discoveries,
  EDGE_LABELS,
  KIND_LABELS,
  tick,
  visible,
  type GraphView,
  type Pos,
} from "./model";

const RADIUS: Record<GraphNodeKind, number> = {
  project: 22,
  tech: 11,
  tag: 10,
  service: 11,
  repo: 11,
  idea: 7,
  task: 6,
  note: 7,
  resource: 6,
  snippet: 6,
};
const FILTERABLE: GraphNodeKind[] = [
  "tech",
  "tag",
  "service",
  "repo",
  "idea",
  "task",
  "note",
  "resource",
  "snippet",
];

export function GraphPage() {
  const qc = useQueryClient();
  const navigate = useNavigate();
  const { data } = useQuery({ queryKey: ["graph"], queryFn: ipc.graphData });
  const [view, setView] = useState<GraphView>("global");
  const [focus, setFocus] = useState<string | null>(null);
  const [selected, setSelected] = useState<string | null>(null);
  const [expanded, setExpanded] = useState<Set<string>>(new Set());
  const [hidden, setHidden] = useState<Set<string>>(new Set(["task"]));
  const [query, setQuery] = useState("");
  const [linkFrom, setLinkFrom] = useState<string | null>(null);
  const [hoverEdge, setHoverEdge] = useState<string | null>(null);
  const [cam, setCam] = useState({ x: -150, y: 0, k: 1 });
  const [, setFrame] = useState(0);
  const pos = useRef(new Map<string, Pos>());
  const lastClick = useRef<{ id: string; at: number } | null>(null);
  const alpha = useRef(1);
  const svg = useRef<SVGSVGElement>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useEffect(() => {
    const el = svg.current;
    if (!el) return;
    const ro = new ResizeObserver(() => {
      const r = el.getBoundingClientRect();
      setSize({ w: r.width, h: r.height });
    });
    ro.observe(el);
    return () => ro.disconnect();
  }, [data]);
  const drag = useRef<{
    id?: string;
    sx: number;
    sy: number;
    moved: boolean;
  } | null>(null);

  const graph = data ?? { nodes: [], edges: [] };
  const shown = useMemo(
    () => visible(graph, view, { focus, expanded, hidden }),
    [graph, view, focus, expanded, hidden],
  );
  const found = useMemo(() => discoveries(graph), [graph]);
  const byId = useMemo(
    () => new Map(graph.nodes.map((n) => [n.id, n])),
    [graph],
  );
  const q = query.trim().toLowerCase();
  const matches = q
    ? shown.nodes.filter((n) => n.label.toLowerCase().includes(q))
    : [];

  // Place new nodes near a neighbour, then let the layout settle.
  useEffect(() => {
    const p = pos.current;
    for (const n of shown.nodes) {
      if (p.has(n.id)) continue;
      const near = shown.edges.find(
        (e) =>
          (e.source === n.id && p.has(e.target)) ||
          (e.target === n.id && p.has(e.source)),
      );
      const o = near
        ? p.get(near.source === n.id ? near.target : near.source)!
        : { x: 0, y: 0 };
      const i = p.size;
      const a = near ? Math.random() * Math.PI * 2 : i * 2.39996;
      const r = near ? 60 : 40 + 45 * Math.sqrt(i);
      p.set(n.id, {
        x: o.x + Math.cos(a) * r,
        y: o.y + Math.sin(a) * r,
        vx: 0,
        vy: 0,
      });
    }
    alpha.current = 1;
    let raf = 0;
    const run = () => {
      if (alpha.current < 0.02) return;
      tick(p, shown, alpha.current);
      alpha.current *= 0.97;
      setFrame((f) => f + 1);
      raf = requestAnimationFrame(run);
    };
    raf = requestAnimationFrame(run);
    return () => cancelAnimationFrame(raf);
  }, [shown]);

  const toWorld = (cx: number, cy: number) => {
    const r = svg.current!.getBoundingClientRect();
    return {
      x: (cx - r.left - r.width / 2 - cam.x) / cam.k,
      y: (cy - r.top - r.height / 2 - cam.y) / cam.k,
    };
  };

  const center = (id: string) => {
    const p = pos.current.get(id);
    if (p) setCam((c) => ({ ...c, x: -150 - p.x * c.k, y: -p.y * c.k }));
  };

  const pick = async (id: string) => {
    if (linkFrom && linkFrom !== id) {
      const label = window.prompt("Nom du lien (facultatif)", "") ?? null;
      try {
        await ipc.graphLinkAdd(linkFrom, id, label);
        toast.success("Lien créé");
        qc.invalidateQueries({ queryKey: ["graph"] });
      } catch (e) {
        toast.error(e as AppError);
      }
      setLinkFrom(null);
    }
    setSelected(id);
  };

  const focusOn = (id: string) => {
    setFocus(id);
    setView("project");
    setSelected(id);
    setTimeout(() => center(id), 50);
  };

  const toggleExpand = (id: string) =>
    setExpanded((s) => {
      const next = new Set(s);
      if (next.has(id)) next.delete(id);
      else next.add(id);
      return next;
    });

  const removeLink = async (id: string) => {
    const ok = await confirm({
      title: "Supprimer ce lien ?",
      message: "Seul le lien est retiré ; les éléments ne sont pas touchés.",
      confirmLabel: "Supprimer",
      danger: true,
    });
    if (!ok) return;
    await ipc.graphLinkDelete(id).catch((e) => toast.error(e as AppError));
    qc.invalidateQueries({ queryKey: ["graph"] });
  };

  const sel = selected ? byId.get(selected) : undefined;
  const selEdges = sel
    ? graph.edges.filter((e) => e.source === sel.id || e.target === sel.id)
    : [];
  const lit = new Set<string>();
  if (selected) {
    lit.add(selected);
    for (const e of shown.edges)
      if (e.source === selected) lit.add(e.target);
      else if (e.target === selected) lit.add(e.source);
  }

  if (data && graph.nodes.length === 0)
    return (
      <div className="page">
        <EmptyState icon={<Network />} title="Rien à relier pour l'instant">
          Ajoutez un projet : ses technologies, ses étiquettes, son dépôt et ses
          idées apparaîtront ici.
        </EmptyState>
      </div>
    );

  return (
    <div className="graph-page">
      <div className="graph-bar glass">
        <Tabs<GraphView>
          label="Vue du graphe"
          value={view}
          onChange={(v) => {
            setView(v);
            if (v === "project" && !focus) {
              const first = graph.nodes.find((n) => n.kind === "project");
              if (first) setFocus(first.id);
            }
          }}
          tabs={[
            { key: "global", label: "Écosystème" },
            { key: "project", label: "Projet" },
            { key: "tech", label: "Technologies" },
            { key: "knowledge", label: "Connaissances" },
            { key: "deps", label: "Dépendances" },
          ]}
        />
        <label className="search-field graph-search">
          <Search />
          <input
            className="input--bare"
            placeholder="Chercher un élément"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onKeyDown={(e) => {
              if (e.key === "Enter" && matches[0]) {
                setSelected(matches[0].id);
                center(matches[0].id);
              }
            }}
          />
        </label>
      </div>

      <div className="graph-stage">
        <svg
          ref={svg}
          className={`graph-svg${linkFrom ? " graph-svg--linking" : ""}`}
          onWheel={(e) => {
            const k = Math.min(
              3,
              Math.max(0.25, cam.k * (e.deltaY < 0 ? 1.12 : 0.89)),
            );
            setCam((c) => ({ ...c, k }));
          }}
          onPointerDown={(e) => {
            drag.current = { sx: e.clientX, sy: e.clientY, moved: false };
            (e.target as Element).setPointerCapture?.(e.pointerId);
          }}
          onPointerMove={(e) => {
            const d = drag.current;
            if (!d) return;
            const dx = e.clientX - d.sx;
            const dy = e.clientY - d.sy;
            if (Math.abs(dx) + Math.abs(dy) > 3) d.moved = true;
            if (d.id) {
              const p = pos.current.get(d.id);
              if (p) {
                const w = toWorld(e.clientX, e.clientY);
                p.x = w.x;
                p.y = w.y;
                p.pinned = true;
                alpha.current = Math.max(alpha.current, 0.3);
                tick(pos.current, shown, 0.3);
                setFrame((f) => f + 1);
              }
            } else {
              setCam((c) => ({ ...c, x: c.x + dx, y: c.y + dy }));
              d.sx = e.clientX;
              d.sy = e.clientY;
            }
          }}
          onPointerUp={() => {
            const d = drag.current;
            drag.current = null;
            if (d && !d.moved && !d.id) setSelected(null);
            if (d?.id && !d.moved) {
              const now = Date.now();
              const last = lastClick.current;
              lastClick.current = { id: d.id, at: now };
              if (last && last.id === d.id && now - last.at < 400) {
                const n = byId.get(d.id);
                if (n?.kind === "project") toggleExpand(d.id);
                else focusOn(d.id);
              } else pick(d.id);
            }
          }}
        >
          <g
            transform={`translate(${size.w / 2 + cam.x} ${size.h / 2 + cam.y}) scale(${cam.k})`}
            className="graph-world"
          >
            {shown.edges.map((e) => {
              const a = pos.current.get(e.source);
              const b = pos.current.get(e.target);
              if (!a || !b) return null;
              const dim = selected && !(lit.has(e.source) && lit.has(e.target));
              return (
                <g key={e.id}>
                  <line
                    x1={a.x}
                    y1={a.y}
                    x2={b.x}
                    y2={b.y}
                    className={`gedge gedge--${e.kind}${dim ? " is-dim" : ""}`}
                    markerEnd={
                      e.kind === "depends" ? "url(#garrow)" : undefined
                    }
                  />
                  <line
                    x1={a.x}
                    y1={a.y}
                    x2={b.x}
                    y2={b.y}
                    className="gedge-hit"
                    onPointerEnter={() => setHoverEdge(e.id)}
                    onPointerLeave={() => setHoverEdge(null)}
                  >
                    <title>
                      {EDGE_LABELS[e.kind]}
                      {e.label ? ` : ${e.label}` : ""}
                    </title>
                  </line>
                  {(hoverEdge === e.id || (e.manual && e.label)) && (
                    <text
                      x={(a.x + b.x) / 2}
                      y={(a.y + b.y) / 2 - 4}
                      className="gedge-label"
                    >
                      {e.label ?? EDGE_LABELS[e.kind]}
                    </text>
                  )}
                </g>
              );
            })}
            {shown.nodes.map((n) => {
              const p = pos.current.get(n.id);
              if (!p) return null;
              const r = RADIUS[n.kind];
              const dim = selected
                ? !lit.has(n.id)
                : q
                  ? !n.label.toLowerCase().includes(q)
                  : false;
              return (
                <g
                  key={n.id}
                  transform={`translate(${p.x} ${p.y})`}
                  className={`gnode gnode--${n.kind}${dim ? " is-dim" : ""}${selected === n.id ? " is-sel" : ""}`}
                  onPointerDown={(e) => {
                    e.stopPropagation();
                    drag.current = {
                      id: n.id,
                      sx: e.clientX,
                      sy: e.clientY,
                      moved: false,
                    };
                    svg.current?.setPointerCapture(e.pointerId);
                  }}
                >
                  <circle
                    r={r}
                    style={
                      n.kind === "project" && n.color
                        ? { fill: n.color }
                        : undefined
                    }
                  />
                  {n.kind === "project" && expanded.has(n.id) && (
                    <circle r={r + 5} className="gnode-ring" />
                  )}
                  {(n.kind === "project" ||
                    HUBS.has(n.kind) ||
                    selected === n.id ||
                    lit.has(n.id)) && (
                    <text y={r + 13} className="gnode-label">
                      {n.label.length > 28
                        ? `${n.label.slice(0, 27)}…`
                        : n.label}
                    </text>
                  )}
                </g>
              );
            })}
          </g>
          <defs>
            <marker
              id="garrow"
              viewBox="0 0 10 10"
              refX="22"
              refY="5"
              markerWidth="7"
              markerHeight="7"
              orient="auto"
            >
              <path d="M0 0L10 5L0 10z" className="garrow" />
            </marker>
          </defs>
        </svg>

        <div className="graph-zoom glass">
          <IconButton
            label="Zoom avant"
            onClick={() => setCam((c) => ({ ...c, k: Math.min(3, c.k * 1.2) }))}
          >
            <Plus />
          </IconButton>
          <IconButton
            label="Zoom arrière"
            onClick={() =>
              setCam((c) => ({ ...c, k: Math.max(0.25, c.k / 1.2) }))
            }
          >
            <Minus />
          </IconButton>
          <IconButton
            label="Recentrer"
            onClick={() => setCam({ x: -150, y: 0, k: 1 })}
          >
            <Maximize2 />
          </IconButton>
        </div>

        {linkFrom && (
          <div className="graph-hint glass">
            Cliquez l'élément à relier à « {byId.get(linkFrom)?.label} »
            <IconButton label="Annuler" onClick={() => setLinkFrom(null)}>
              <X />
            </IconButton>
          </div>
        )}

        <aside className="graph-side glass">
          {sel ? (
            <>
              <header className="graph-side__head">
                <span className={`gdot gdot--${sel.kind}`} />
                <div>
                  <strong>{sel.label}</strong>
                  <small className="faint">{KIND_LABELS[sel.kind]}</small>
                </div>
              </header>
              {sel.detail && (
                <p className="faint graph-side__detail">{sel.detail}</p>
              )}
              <div className="graph-side__actions">
                <Button
                  size="sm"
                  icon={<Crosshair />}
                  onClick={() => focusOn(sel.id)}
                >
                  Centrer la vue
                </Button>
                {sel.kind === "project" && (
                  <Button
                    size="sm"
                    variant="ghost"
                    onClick={() => toggleExpand(sel.id)}
                  >
                    {expanded.has(sel.id) ? "Replier" : "Déplier"}
                  </Button>
                )}
                {sel.projectId && (
                  <Button
                    size="sm"
                    variant="ghost"
                    icon={<ExternalLink />}
                    onClick={() => navigate(`/projects/${sel.projectId}`)}
                  >
                    Ouvrir le projet
                  </Button>
                )}
                {sel.kind === "repo" && sel.detail?.startsWith("https://") && (
                  <Button
                    size="sm"
                    variant="ghost"
                    icon={<ExternalLink />}
                    onClick={() => openUrl(sel.detail!).catch(() => {})}
                  >
                    GitHub
                  </Button>
                )}
                <Button
                  size="sm"
                  variant="ghost"
                  icon={<Link2 />}
                  onClick={() => setLinkFrom(sel.id)}
                >
                  Relier à…
                </Button>
              </div>
              <h4>Connexions ({selEdges.length})</h4>
              <ul className="graph-links">
                {selEdges.map((e) => {
                  const other = byId.get(
                    e.source === sel.id ? e.target : e.source,
                  );
                  if (!other) return null;
                  return (
                    <li key={e.id}>
                      <button
                        onClick={() => {
                          setSelected(other.id);
                          center(other.id);
                        }}
                      >
                        <span className={`gdot gdot--${other.kind}`} />
                        <span className="truncate">{other.label}</span>
                        <small className="faint">
                          {e.manual
                            ? (e.label ?? "lien manuel")
                            : EDGE_LABELS[e.kind]}
                          {e.manual ? "" : " · détecté"}
                        </small>
                      </button>
                      {e.manual && (
                        <IconButton
                          label="Supprimer le lien"
                          onClick={() => removeLink(e.id)}
                        >
                          <Trash2 />
                        </IconButton>
                      )}
                    </li>
                  );
                })}
              </ul>
            </>
          ) : (
            <>
              <h4>Découvertes</h4>
              {found.length === 0 ? (
                <p className="faint">
                  Aucun point commun détecté entre vos projets pour l'instant.
                  Ouvrez l'onglet Développement d'un projet pour détecter ses
                  technologies.
                </p>
              ) : (
                <ul className="graph-links">
                  {found.slice(0, 12).map((d) => (
                    <li key={d.hub.id}>
                      <button onClick={() => focusOn(d.hub.id)}>
                        <span className={`gdot gdot--${d.hub.kind}`} />
                        <span>
                          <strong>{d.hub.label}</strong> relie{" "}
                          {d.projects.length} projets
                          <small className="faint truncate">
                            {d.projects.map((p) => p.label).join(", ")}
                          </small>
                        </span>
                      </button>
                    </li>
                  ))}
                </ul>
              )}
              <h4>Afficher</h4>
              <div className="graph-filters">
                {FILTERABLE.map((k) => (
                  <label key={k}>
                    <input
                      type="checkbox"
                      checked={!hidden.has(k)}
                      onChange={() =>
                        setHidden((s) => {
                          const next = new Set(s);
                          if (next.has(k)) next.delete(k);
                          else next.add(k);
                          return next;
                        })
                      }
                    />
                    <span className={`gdot gdot--${k}`} /> {KIND_LABELS[k]}
                  </label>
                ))}
              </div>
              <h4>Liens</h4>
              <ul className="graph-legend">
                {(
                  [
                    "tech",
                    "tag",
                    "service",
                    "repo",
                    "depends",
                    "item",
                    "manual",
                  ] as const
                ).map((k) => (
                  <li key={k}>
                    <svg width="28" height="8">
                      <line
                        x1="0"
                        y1="4"
                        x2="28"
                        y2="4"
                        className={`gedge gedge--${k}`}
                      />
                    </svg>
                    {EDGE_LABELS[k]}
                  </li>
                ))}
              </ul>
              <p className="faint graph-side__tip">
                Les liens détectés viennent de vos données ; seuls les liens
                épais en pointillés ont été créés à la main. Double-cliquez un
                projet pour le déplier.
              </p>
            </>
          )}
        </aside>
      </div>
    </div>
  );
}

const HUBS = new Set<GraphNodeKind>(["tech", "tag", "service", "repo"]);
