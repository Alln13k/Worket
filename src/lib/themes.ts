// App themes: preset palettes and a user-built custom theme, turned into CSS variables.
// Pure functions (tested in themes.test.ts); applied to <html> by useAppearance.

export type Mode = "light" | "dark";
export type PresetId =
  | "graphite"
  | "horizon"
  | "ocean"
  | "foret"
  | "aurore"
  | "sable"
  | "minuit"
  | "cerise";
export type ThemeId = PresetId | "custom";
export type TextSize = "compact" | "normal" | "large";

export interface Palette {
  /** Main accent: primary buttons, resume cues, session. */
  primary: string;
  /** Second accent: files, links, selection. */
  secondary: string;
  /** Window background. */
  canvas: string;
  /** Ambient light low on the left. */
  glow: string;
  /** Ambient light high on the right. */
  cool: string;
  /** Faint haze mixed into the right light. */
  sky: string;
}

export interface Preset {
  id: PresetId;
  name: string;
  light: Palette;
  dark: Palette;
}

export interface CustomTheme {
  primary: string;
  secondary: string;
  tint: string;
  /** 0 = very clear glass, 100 = opaque. */
  glass: number;
  /** 0 = sharp corners, 100 = very round. */
  radius: number;
  textSize: TextSize;
}

export const PRESETS: Preset[] = [
  {
    id: "graphite",
    name: "Graphite",
    light: {
      primary: "#0a7cff",
      secondary: "#5e6673",
      canvas: "#ececef",
      glow: "#9cc3ff",
      cool: "#c3c9d4",
      sky: "#a8b0c0",
    },
    dark: {
      primary: "#3d9bff",
      secondary: "#9aa3b2",
      canvas: "#1b1c20",
      glow: "#3d6db3",
      cool: "#4a505c",
      sky: "#5a6070",
    },
  },
  {
    id: "horizon",
    name: "Horizon",
    light: {
      primary: "#e2802a",
      secondary: "#2b7786",
      canvas: "#e6eaf0",
      glow: "#f29a3b",
      cool: "#2b7786",
      sky: "#7a68d8",
    },
    dark: {
      primary: "#f0a04f",
      secondary: "#5fb3c2",
      canvas: "#0c0f15",
      glow: "#f08c32",
      cool: "#4696aa",
      sky: "#7864dc",
    },
  },
  {
    id: "ocean",
    name: "Océan",
    light: {
      primary: "#1f6feb",
      secondary: "#0e8f9c",
      canvas: "#e3ebf4",
      glow: "#3d8bfd",
      cool: "#12b5c9",
      sky: "#3a4fd8",
    },
    dark: {
      primary: "#4c9bff",
      secondary: "#3cc6cf",
      canvas: "#08111d",
      glow: "#1f5fbf",
      cool: "#0f8fa0",
      sky: "#2f3fb0",
    },
  },
  {
    id: "foret",
    name: "Forêt",
    light: {
      primary: "#3f8a4f",
      secondary: "#8a7a3c",
      canvas: "#e6ebe3",
      glow: "#7fbf6a",
      cool: "#3f8a6f",
      sky: "#b0a35a",
    },
    dark: {
      primary: "#6cc184",
      secondary: "#c9b46a",
      canvas: "#0d130e",
      glow: "#3f7f4a",
      cool: "#2f6f5a",
      sky: "#7a7040",
    },
  },
  {
    id: "aurore",
    name: "Aurore",
    light: {
      primary: "#c0508f",
      secondary: "#7a5bd6",
      canvas: "#f1e9f1",
      glow: "#f08ab9",
      cool: "#9b7cf0",
      sky: "#f5b38a",
    },
    dark: {
      primary: "#ee8cc4",
      secondary: "#a996f5",
      canvas: "#130e18",
      glow: "#b04a85",
      cool: "#6a4fc0",
      sky: "#b0704a",
    },
  },
  {
    id: "sable",
    name: "Sable",
    light: {
      primary: "#b0702a",
      secondary: "#7c6a4f",
      canvas: "#efe8dc",
      glow: "#e8b56a",
      cool: "#c9a77a",
      sky: "#d98a5a",
    },
    dark: {
      primary: "#e0a55e",
      secondary: "#b8a17c",
      canvas: "#15120d",
      glow: "#a8743a",
      cool: "#7a6448",
      sky: "#8a5a3a",
    },
  },
  {
    id: "minuit",
    name: "Minuit",
    light: {
      primary: "#0a95a8",
      secondary: "#5361e6",
      canvas: "#e8ecef",
      glow: "#1fb6c9",
      cool: "#4b5bff",
      sky: "#7a3cff",
    },
    dark: {
      primary: "#2fd3e6",
      secondary: "#8c97ff",
      canvas: "#000000",
      glow: "#0e7f8f",
      cool: "#2a35b0",
      sky: "#4a1fb0",
    },
  },
  {
    id: "cerise",
    name: "Cerise",
    light: {
      primary: "#c2264b",
      secondary: "#7d3c6b",
      canvas: "#f3e8ea",
      glow: "#ff6b8a",
      cool: "#9c4d82",
      sky: "#f2a2a2",
    },
    dark: {
      primary: "#ff5d7d",
      secondary: "#c47aa9",
      canvas: "#140a0d",
      glow: "#b0304f",
      cool: "#6a2f58",
      sky: "#8a4a4a",
    },
  },
];

export const DEFAULT_CUSTOM: CustomTheme = {
  primary: "#7a5bd6",
  secondary: "#1f8a9c",
  tint: "#8a94a8",
  glass: 50,
  radius: 50,
  textSize: "normal",
};

const HEX = /^#[0-9a-f]{6}$/i;

function rgb(hex: string): [number, number, number] {
  const n = parseInt(hex.slice(1), 16);
  return [(n >> 16) & 255, (n >> 8) & 255, n & 255];
}

export function toRgba(hex: string, alpha: number): string {
  const [r, g, b] = rgb(hex);
  return `rgba(${r}, ${g}, ${b}, ${alpha})`;
}

/** Mixes `a` towards `b` by `t` (0 = a, 1 = b). */
export function mix(a: string, b: string, t: number): string {
  const ca = rgb(a);
  const cb = rgb(b);
  return (
    "#" +
    ca
      .map((v, i) => Math.round(v + (cb[i] - v) * t))
      .map((v) => v.toString(16).padStart(2, "0"))
      .join("")
  );
}

const clamp = (n: number, lo: number, hi: number) =>
  Math.min(hi, Math.max(lo, n));
const round2 = (n: number) => Math.round(n * 100) / 100;

export function parseCustomTheme(raw: string | null | undefined): CustomTheme {
  let data: Record<string, unknown> = {};
  try {
    const v = raw ? JSON.parse(raw) : null;
    if (v && typeof v === "object" && !Array.isArray(v))
      data = v as Record<string, unknown>;
  } catch {
    /* fall back to defaults */
  }
  const color = (k: keyof CustomTheme) =>
    typeof data[k] === "string" && HEX.test(data[k] as string)
      ? (data[k] as string)
      : (DEFAULT_CUSTOM[k] as string);
  const num = (k: "glass" | "radius") =>
    typeof data[k] === "number" && Number.isFinite(data[k])
      ? clamp(Math.round(data[k] as number), 0, 100)
      : DEFAULT_CUSTOM[k];
  const sizes: TextSize[] = ["compact", "normal", "large"];
  return {
    primary: color("primary"),
    secondary: color("secondary"),
    tint: color("tint"),
    glass: num("glass"),
    radius: num("radius"),
    textSize: sizes.includes(data.textSize as TextSize)
      ? (data.textSize as TextSize)
      : "normal",
  };
}

function customPalette(t: CustomTheme, mode: Mode): Palette {
  const canvas =
    mode === "light"
      ? mix(t.tint, "#ffffff", 0.84)
      : mix(t.tint, "#000000", 0.88);
  return {
    primary: t.primary,
    secondary: t.secondary,
    canvas,
    glow: t.primary,
    cool: t.secondary,
    sky: t.tint,
  };
}

const FONT_SIZES = {
  xs: 12,
  sm: 13,
  md: 14,
  lg: 16,
  xl: 20,
  "2xl": 24,
  "3xl": 34,
  "4xl": 46,
};

/** CSS variables for a theme in a given mode. Only accents, canvas and ambient light change for presets. */
export function themeVars(
  id: ThemeId,
  mode: Mode,
  custom: CustomTheme | null,
): Record<string, string> {
  const t = custom ?? DEFAULT_CUSTOM;
  const p =
    id === "custom"
      ? customPalette(t, mode)
      : (PRESETS.find((x) => x.id === id) ?? PRESETS[0])[mode];
  const light = mode === "light";
  const vars: Record<string, string> = {
    "--ember": p.primary,
    "--ember-ink": light
      ? mix(p.primary, "#000000", 0.32)
      : mix(p.primary, "#ffffff", 0.3),
    "--ember-soft": toRgba(p.primary, 0.14),
    "--lagoon": p.secondary,
    "--lagoon-soft": toRgba(p.secondary, light ? 0.12 : 0.13),
    "--selected": toRgba(p.secondary, light ? 0.12 : 0.16),
    "--canvas": p.canvas,
    "--canvas-2": mix(p.canvas, light ? "#000000" : "#ffffff", 0.03),
    "--horizon-glow": toRgba(p.glow, light ? 0.28 : 0.2),
    "--horizon-cool": toRgba(p.cool, light ? 0.18 : 0.14),
    "--horizon-sky": toRgba(p.sky, light ? 0.08 : 0.1),
  };
  if (id !== "custom") return vars;

  // Glass: 50 reproduces the default materials, 100 is opaque.
  const g = t.glass;
  const base = light ? "#ffffff" : "#1e232e";
  vars["--glass-thin"] = toRgba(base, round2(clamp(0.2 + 0.0045 * g, 0, 1)));
  vars["--glass-regular"] = toRgba(base, round2(clamp(0.4 + 0.0045 * g, 0, 1)));
  vars["--glass-thick"] = toRgba(base, round2(clamp(0.58 + 0.0044 * g, 0, 1)));

  // Radii: 50 reproduces the default hierarchy.
  const r = t.radius;
  vars["--r-window"] = `${Math.round(8 + 0.24 * r)}px`;
  vars["--r-panel"] = `${Math.round(6 + 0.2 * r)}px`;
  vars["--r-card"] = `${Math.round(4 + 0.16 * r)}px`;
  vars["--r-control"] = `${Math.round(3 + 0.12 * r)}px`;

  if (t.textSize !== "normal") {
    const k = t.textSize === "large" ? 15 / 14 : 13 / 14;
    for (const [name, px] of Object.entries(FONT_SIZES))
      vars[`--fs-${name}`] = `${Math.round(px * k)}px`;
  }
  return vars;
}

/** Every variable any theme may set, so switching theme can clear the previous one. */
export const THEME_VAR_NAMES = Object.keys(
  themeVars("custom", "light", { ...DEFAULT_CUSTOM, textSize: "large" }),
);
