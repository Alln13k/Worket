import { describe, expect, it } from "vitest";
import type { GraphData, GraphEdge, GraphNode } from "@/lib/types";
import { discoveries, visible } from "./model";

const n = (id: string, kind: GraphNode["kind"]): GraphNode => ({
  id,
  kind,
  label: id,
  detail: null,
  projectId: null,
  color: null,
});
const e = (source: string, target: string, kind: GraphEdge["kind"]) =>
  ({
    id: `${source}>${target}`,
    source,
    target,
    kind,
    label: null,
    manual: kind === "manual",
  }) as GraphEdge;

const g: GraphData = {
  nodes: [
    n("p:a", "project"),
    n("p:b", "project"),
    n("p:c", "project"),
    n("x:react", "tech"),
    n("x:rust", "tech"),
    n("i:1", "idea"),
  ],
  edges: [
    e("p:a", "x:react", "tech"),
    e("p:b", "x:react", "tech"),
    e("p:c", "x:rust", "tech"),
    e("p:a", "i:1", "item"),
  ],
};
const none = {
  focus: null,
  expanded: new Set<string>(),
  hidden: new Set<string>(),
};

describe("graph model", () => {
  it("finds hubs shared by several projects", () => {
    const d = discoveries(g);
    expect(d).toHaveLength(1);
    expect(d[0].hub.id).toBe("x:react");
    expect(d[0].projects.map((p) => p.id).sort()).toEqual(["p:a", "p:b"]);
  });

  it("global view keeps only shared hubs until a project is expanded", () => {
    const ids = visible(g, "global", none).nodes.map((x) => x.id);
    expect(ids).toContain("x:react");
    expect(ids).not.toContain("x:rust");
    expect(ids).not.toContain("i:1");
    const open = visible(g, "global", { ...none, expanded: new Set(["p:a"]) });
    expect(open.nodes.map((x) => x.id)).toContain("i:1");
  });

  it("project view shows neighbours and projects sharing a hub", () => {
    const ids = visible(g, "project", { ...none, focus: "p:a" }).nodes.map(
      (x) => x.id,
    );
    expect(ids.sort()).toEqual(["i:1", "p:a", "p:b", "x:react"]);
  });
});
