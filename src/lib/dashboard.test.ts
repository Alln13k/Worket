import { describe, expect, it } from "vitest";
import {
  DEFAULT_LAYOUT,
  moveWidget,
  parseLayout,
  WIDGET_IDS,
} from "./dashboard";

describe("parseLayout", () => {
  it("falls back to the default layout", () => {
    expect(parseLayout(null)).toEqual(DEFAULT_LAYOUT);
    expect(parseLayout("not json")).toEqual(DEFAULT_LAYOUT);
  });
  it("keeps the saved order and adds widgets that appeared since", () => {
    const saved = JSON.stringify([
      { id: "ideas", visible: true, wide: true },
      { id: "today", visible: false, wide: false },
    ]);
    const l = parseLayout(saved);
    expect(l[0]).toEqual({ id: "ideas", visible: true, wide: true });
    expect(l[1]).toEqual({ id: "today", visible: false, wide: false });
    expect(l.map((w) => w.id).sort()).toEqual([...WIDGET_IDS].sort());
  });
  it("drops unknown and duplicate entries", () => {
    const l = parseLayout(
      JSON.stringify([
        { id: "bogus" },
        { id: "today" },
        { id: "today", visible: false },
      ]),
    );
    expect(l.filter((w) => w.id === "today")).toHaveLength(1);
    expect(l.find((w) => w.id === "today")!.visible).toBe(true);
    expect(l.some((w) => (w.id as string) === "bogus")).toBe(false);
  });
});

describe("moveWidget", () => {
  it("moves a widget before another", () => {
    const ids = moveWidget(
      DEFAULT_LAYOUT,
      DEFAULT_LAYOUT[3].id,
      DEFAULT_LAYOUT[0].id,
    ).map((w) => w.id);
    expect(ids[0]).toBe(DEFAULT_LAYOUT[3].id);
    expect(ids).toHaveLength(DEFAULT_LAYOUT.length);
  });
  it("moves to the end when there is no target", () => {
    const ids = moveWidget(DEFAULT_LAYOUT, DEFAULT_LAYOUT[0].id, null).map(
      (w) => w.id,
    );
    expect(ids[ids.length - 1]).toBe(DEFAULT_LAYOUT[0].id);
  });
});
