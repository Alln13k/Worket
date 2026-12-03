import { describe, expect, it } from "vitest";
import {
  DEFAULT_CUSTOM,
  PRESETS,
  mix,
  parseCustomTheme,
  themeVars,
  toRgba,
} from "./themes";

const HEX = /^#[0-9a-f]{6}$/i;

describe("presets", () => {
  it("offers eight named themes, each with light and dark palettes of valid colours", () => {
    expect(PRESETS.map((p) => p.id)).toEqual([
      "graphite",
      "horizon",
      "ocean",
      "foret",
      "aurore",
      "sable",
      "minuit",
      "cerise",
    ]);
    for (const p of PRESETS) {
      expect(p.name.length).toBeGreaterThan(0);
      for (const pal of [p.light, p.dark]) {
        for (const v of Object.values(pal)) expect(v).toMatch(HEX);
      }
    }
  });
});

describe("colour helpers", () => {
  it("converts hex to rgba", () => {
    expect(toRgba("#ff8000", 0.5)).toBe("rgba(255, 128, 0, 0.5)");
  });
  it("mixes two colours", () => {
    expect(mix("#000000", "#ffffff", 0.5)).toBe("#808080");
    expect(mix("#ff0000", "#0000ff", 0)).toBe("#ff0000");
  });
});

describe("themeVars", () => {
  it("maps a preset's primary and secondary onto the accent tokens", () => {
    const ocean = PRESETS.find((p) => p.id === "ocean")!;
    const v = themeVars("ocean", "light", null);
    expect(v["--ember"]).toBe(ocean.light.primary);
    expect(v["--lagoon"]).toBe(ocean.light.secondary);
    expect(v["--ember-soft"]).toBe(toRgba(ocean.light.primary, 0.14));
    expect(v["--canvas"]).toBe(ocean.light.canvas);
  });

  it("uses the dark palette in dark mode", () => {
    const ocean = PRESETS.find((p) => p.id === "ocean")!;
    expect(themeVars("ocean", "dark", null)["--ember"]).toBe(
      ocean.dark.primary,
    );
  });

  it("does not touch glass, radii or type for presets", () => {
    const v = themeVars("graphite", "light", null);
    expect(v["--glass-thin"]).toBeUndefined();
    expect(v["--r-panel"]).toBeUndefined();
    expect(v["--fs-md"]).toBeUndefined();
  });

  it("applies a custom theme's colours, glass, radius and text size", () => {
    const v = themeVars("custom", "light", {
      ...DEFAULT_CUSTOM,
      primary: "#ff0000",
      secondary: "#00ff00",
      glass: 100,
      radius: 0,
      textSize: "large",
    });
    expect(v["--ember"]).toBe("#ff0000");
    expect(v["--lagoon"]).toBe("#00ff00");
    expect(v["--glass-thick"]).toBe("rgba(255, 255, 255, 1)");
    expect(v["--r-panel"]).toBe("6px");
    expect(v["--fs-md"]).toBe("15px");
  });

  it("matches today's look at the custom defaults (glass 50, radius 50, normal text)", () => {
    const v = themeVars("custom", "light", DEFAULT_CUSTOM);
    expect(v["--glass-thin"]).toBe("rgba(255, 255, 255, 0.43)");
    expect(v["--r-window"]).toBe("20px");
    expect(v["--r-panel"]).toBe("16px");
    expect(v["--fs-md"]).toBeUndefined();
  });

  it("falls back to the default custom theme when none is saved", () => {
    expect(themeVars("custom", "light", null)["--ember"]).toBe(
      DEFAULT_CUSTOM.primary,
    );
  });
});

describe("parseCustomTheme", () => {
  it("returns defaults for missing or broken input", () => {
    expect(parseCustomTheme(null)).toEqual(DEFAULT_CUSTOM);
    expect(parseCustomTheme("{oops")).toEqual(DEFAULT_CUSTOM);
  });
  it("keeps valid fields, drops invalid ones and clamps numbers", () => {
    const t = parseCustomTheme(
      JSON.stringify({
        primary: "#112233",
        secondary: "red",
        glass: 250,
        radius: -4,
        textSize: "huge",
      }),
    );
    expect(t.primary).toBe("#112233");
    expect(t.secondary).toBe(DEFAULT_CUSTOM.secondary);
    expect(t.glass).toBe(100);
    expect(t.radius).toBe(0);
    expect(t.textSize).toBe("normal");
  });
});
