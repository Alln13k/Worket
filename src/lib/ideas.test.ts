import { describe, expect, it } from "vitest";
import { ideaAnalysisPrompt, ideaExcerpt, parseQuickIdea } from "./ideas";
import type { Idea } from "./types";

describe("parseQuickIdea", () => {
  it("takes trailing tags off the title", () => {
    expect(parseQuickIdea("Appli de recettes #cuisine #mobile")).toEqual({
      title: "Appli de recettes",
      tags: ["cuisine", "mobile"],
    });
  });
  it("keeps a hash inside the sentence", () => {
    expect(parseQuickIdea("Refaire le #1 du classement")).toEqual({
      title: "Refaire le #1 du classement",
      tags: [],
    });
  });
  it("keeps the text when it is only tags", () => {
    expect(parseQuickIdea("#seul")).toEqual({ title: "#seul", tags: [] });
  });
  it("trims and dedupes", () => {
    expect(parseQuickIdea("  Podcast   #audio #audio ")).toEqual({
      title: "Podcast",
      tags: ["audio"],
    });
  });
});

describe("ideaExcerpt", () => {
  it("flattens markdown into one short line", () => {
    expect(
      ideaExcerpt("# Titre\n\n- **un** point\n- [lien](http://x)", 80),
    ).toBe("Titre un point lien");
  });
  it("cuts on a word with an ellipsis", () => {
    expect(ideaExcerpt("alpha beta gamma delta", 12)).toBe("alpha beta…");
  });
  it("is empty for an empty body", () => {
    expect(ideaExcerpt("   ", 40)).toBe("");
  });
});

describe("ideaAnalysisPrompt", () => {
  it("includes the idea and asks for a verdict", () => {
    const idea = {
      title: "Mode hors ligne",
      body: "Synchroniser plus tard",
      tags: ["sync"],
    } as Idea;
    const p = ideaAnalysisPrompt(idea);
    expect(p).toContain("Mode hors ligne");
    expect(p).toContain("Synchroniser plus tard");
    expect(p).toContain("sync");
    expect(p.toLowerCase()).toContain("risques");
  });
});
