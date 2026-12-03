import { describe, expect, test } from "vitest";
import { parseMarkdown } from "./markdown";

describe("parseMarkdown", () => {
  test("paragraphs and inline styles", () => {
    expect(
      parseMarkdown("Bonjour **toi**, *ça* va `ok` ?\nSuite.\n\nAutre"),
    ).toEqual([
      {
        type: "p",
        inlines: [
          { t: "text", v: "Bonjour " },
          { t: "b", c: [{ t: "text", v: "toi" }] },
          { t: "text", v: ", " },
          { t: "i", c: [{ t: "text", v: "ça" }] },
          { t: "text", v: " va " },
          { t: "code", v: "ok" },
          { t: "text", v: " ?\nSuite." },
        ],
      },
      { type: "p", inlines: [{ t: "text", v: "Autre" }] },
    ]);
  });

  test("fenced code keeps its content raw", () => {
    expect(
      parseMarkdown("Avant\n```rust\nfn main() { **x** }\n```\nAprès"),
    ).toEqual([
      { type: "p", inlines: [{ t: "text", v: "Avant" }] },
      { type: "code", lang: "rust", text: "fn main() { **x** }" },
      { type: "p", inlines: [{ t: "text", v: "Après" }] },
    ]);
  });

  test("unclosed fence runs to the end (streaming)", () => {
    expect(parseMarkdown("```\nlet a = 1;")).toEqual([
      { type: "code", lang: "", text: "let a = 1;" },
    ]);
  });

  test("lists and headings", () => {
    expect(parseMarkdown("## Plan\n- un\n- **deux**\n\n1. a\n2) b")).toEqual([
      { type: "h", level: 2, inlines: [{ t: "text", v: "Plan" }] },
      {
        type: "ul",
        items: [
          [{ t: "text", v: "un" }],
          [{ t: "b", c: [{ t: "text", v: "deux" }] }],
        ],
      },
      { type: "ol", items: [[{ t: "text", v: "a" }], [{ t: "text", v: "b" }]] },
    ]);
  });

  test("only http(s) links become links", () => {
    expect(
      parseMarkdown("[site](https://a.fr) [x](javascript:alert(1))"),
    ).toEqual([
      {
        type: "p",
        inlines: [
          { t: "link", href: "https://a.fr", c: [{ t: "text", v: "site" }] },
          { t: "text", v: " x" },
        ],
      },
    ]);
  });

  test("html is plain text, unmatched markers stay literal", () => {
    expect(parseMarkdown("<img src=x onerror=alert(1)> 2 * 3 **a")).toEqual([
      {
        type: "p",
        inlines: [{ t: "text", v: "<img src=x onerror=alert(1)> 2 * 3 **a" }],
      },
    ]);
  });

  test("blockquote", () => {
    expect(parseMarkdown("> note\n> suite")).toEqual([
      { type: "quote", inlines: [{ t: "text", v: "note\nsuite" }] },
    ]);
  });
});
