// Theme gallery, custom theme editor and window-controls style.
import { useEffect, useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { Check, RotateCcw } from "lucide-react";
import { ipc } from "@/lib/ipc";
import { qk, useSettings } from "@/lib/queries";
import {
  DEFAULT_CUSTOM,
  mix,
  parseCustomTheme,
  PRESETS,
  toRgba,
  type CustomTheme,
  type Palette,
  type TextSize,
  type ThemeId,
} from "@/lib/themes";
import type { AppError, Settings } from "@/lib/types";
import { Button } from "@/components/Button";
import { toast } from "@/app/store";
import { useResolvedMode } from "@/app/useAppearance";

function previewBackground(p: Palette, dark: boolean) {
  return [
    `radial-gradient(circle at 8% 115%, ${toRgba(p.glow, dark ? 0.55 : 0.6)}, transparent 62%)`,
    `radial-gradient(circle at 100% 0%, ${toRgba(p.cool, dark ? 0.45 : 0.4)}, ${toRgba(p.sky, 0.15)} 35%, transparent 60%)`,
    p.canvas,
  ].join(", ");
}

function ThemeCard({
  id,
  name,
  palette,
  dark,
  selected,
  onSelect,
}: {
  id: ThemeId;
  name: string;
  palette: Palette;
  dark: boolean;
  selected: boolean;
  onSelect: (id: ThemeId) => void;
}) {
  return (
    <button
      className={`theme-card ${selected ? "theme-card--on" : ""}`}
      aria-pressed={selected}
      onClick={() => onSelect(id)}
    >
      <span
        className={`theme-card__preview ${dark ? "is-dark" : ""}`}
        style={{ background: previewBackground(palette, dark) }}
      >
        <span className="tp-side">
          <span className="tp-dot" />
          <span className="tp-nav" />
          <span
            className="tp-nav tp-nav--on"
            style={{ background: toRgba(palette.secondary, 0.22) }}
          />
          <span className="tp-nav" />
        </span>
        <span className="tp-main">
          <span className="tp-title" />
          <span className="tp-card">
            <span
              className="tp-accent"
              style={{ background: palette.primary }}
            />
            <span
              className="tp-line"
              style={{ background: palette.secondary }}
            />
          </span>
        </span>
        {selected && (
          <span
            className="theme-card__check"
            style={{ background: palette.primary }}
          >
            <Check />
          </span>
        )}
      </span>
      <span className="theme-card__name">{name}</span>
    </button>
  );
}

export function ThemeGallery() {
  const { data: s } = useSettings();
  const qc = useQueryClient();
  const mode = useResolvedMode();
  if (!s) return null;
  const dark = mode === "dark";
  const custom = parseCustomTheme(s.customTheme);
  const choose = async (id: ThemeId) => {
    qc.setQueryData<Settings>(qk.settings, { ...s, appTheme: id });
    try {
      qc.setQueryData<Settings>(
        qk.settings,
        await ipc.settingsSet("appTheme", id),
      );
    } catch (e) {
      toast.error(e as AppError);
      qc.invalidateQueries({ queryKey: qk.settings });
    }
  };
  const customPalette: Palette = {
    primary: custom.primary,
    secondary: custom.secondary,
    canvas: dark
      ? mix(custom.tint, "#000000", 0.88)
      : mix(custom.tint, "#ffffff", 0.84),
    glow: custom.primary,
    cool: custom.secondary,
    sky: custom.tint,
  };
  return (
    <div
      className="theme-gallery"
      role="radiogroup"
      aria-label="Thème de l'application"
    >
      {PRESETS.map((p) => (
        <ThemeCard
          key={p.id}
          id={p.id}
          name={p.name}
          palette={p[mode]}
          dark={dark}
          selected={s.appTheme === p.id}
          onSelect={choose}
        />
      ))}
      <ThemeCard
        id="custom"
        name="Mon thème"
        palette={customPalette}
        dark={dark}
        selected={s.appTheme === "custom"}
        onSelect={choose}
      />
    </div>
  );
}

const TEXT_SIZES: [TextSize, string][] = [
  ["compact", "Compacte"],
  ["normal", "Normale"],
  ["large", "Large"],
];

export function CustomThemeEditor() {
  const { data: s } = useSettings();
  const qc = useQueryClient();
  const [draft, setDraft] = useState<CustomTheme>(() =>
    parseCustomTheme(s?.customTheme),
  );
  const timer = useRef<number | undefined>(undefined);
  useEffect(() => () => window.clearTimeout(timer.current), []);
  if (!s) return null;

  const update = (patch: Partial<CustomTheme>) => {
    const next = { ...draft, ...patch };
    setDraft(next);
    const json = JSON.stringify(next);
    // Live preview straight away; persisted once the user pauses.
    qc.setQueryData<Settings>(qk.settings, (old) =>
      old ? { ...old, appTheme: "custom", customTheme: json } : old,
    );
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(async () => {
      try {
        await ipc.settingsSet("customTheme", json);
        await ipc.settingsSet("appTheme", "custom");
      } catch (e) {
        toast.error(e as AppError);
        qc.invalidateQueries({ queryKey: qk.settings });
      }
    }, 300);
  };

  return (
    <div className="theme-editor">
      <div className="theme-editor__head">
        <h3>Mon thème</h3>
        <div className="theme-editor__actions">
          <label className="faint" htmlFor="theme-base">
            Partir de
          </label>
          <select
            id="theme-base"
            className="select input--sm"
            value=""
            onChange={(e) => {
              const p = PRESETS.find((x) => x.id === e.target.value);
              if (p)
                update({
                  primary: p.light.primary,
                  secondary: p.light.secondary,
                  tint: p.light.secondary,
                });
            }}
          >
            <option value="" disabled>
              Choisir un thème…
            </option>
            {PRESETS.map((p) => (
              <option key={p.id} value={p.id}>
                {p.name}
              </option>
            ))}
          </select>
          <Button
            size="sm"
            variant="ghost"
            icon={<RotateCcw />}
            onClick={() => update(DEFAULT_CUSTOM)}
          >
            Réinitialiser
          </Button>
        </div>
      </div>

      <div className="theme-editor__grid">
        <ColorField
          label="Principale"
          hint="Boutons, reprise, session en cours"
          value={draft.primary}
          onChange={(primary) => update({ primary })}
        />
        <ColorField
          label="Secondaire"
          hint="Fichiers, liens, sélection"
          value={draft.secondary}
          onChange={(secondary) => update({ secondary })}
        />
        <ColorField
          label="Teinte du fond"
          hint="Colore légèrement la fenêtre"
          value={draft.tint}
          onChange={(tint) => update({ tint })}
        />
      </div>

      <RangeField
        label="Verre"
        left="Transparent"
        right="Opaque"
        value={draft.glass}
        onChange={(glass) => update({ glass })}
      />
      <RangeField
        label="Arrondis"
        left="Droits"
        right="Très ronds"
        value={draft.radius}
        onChange={(radius) => update({ radius })}
      />

      <div className="setting-row">
        <span>Taille du texte</span>
        <div
          className="segmented"
          role="radiogroup"
          aria-label="Taille du texte"
        >
          {TEXT_SIZES.map(([v, l]) => (
            <button
              key={v}
              role="radio"
              aria-checked={draft.textSize === v}
              className={draft.textSize === v ? "on" : ""}
              onClick={() => update({ textSize: v })}
            >
              {l}
            </button>
          ))}
        </div>
      </div>
    </div>
  );
}

function ColorField({
  label,
  hint,
  value,
  onChange,
}: {
  label: string;
  hint: string;
  value: string;
  onChange: (v: string) => void;
}) {
  return (
    <label className="color-field" title={hint}>
      <span className="color-field__swatch" style={{ background: value }}>
        <input
          type="color"
          value={value}
          onChange={(e) => onChange(e.target.value)}
        />
      </span>
      <span className="color-field__text">
        <span className="truncate">{label}</span>
        <small className="faint mono">{value.toUpperCase()}</small>
      </span>
    </label>
  );
}

function RangeField({
  label,
  left,
  right,
  value,
  onChange,
}: {
  label: string;
  left: string;
  right: string;
  value: number;
  onChange: (v: number) => void;
}) {
  return (
    <label className="range-field">
      <span>{label}</span>
      <span className="range-field__track">
        <small className="faint">{left}</small>
        <input
          type="range"
          min={0}
          max={100}
          value={value}
          onChange={(e) => onChange(Number(e.target.value))}
        />
        <small className="faint">{right}</small>
      </span>
    </label>
  );
}

export function WindowControlsSetting() {
  const { data: s } = useSettings();
  const qc = useQueryClient();
  if (!s) return null;
  const choose = async (v: "mac" | "windows") => {
    try {
      qc.setQueryData<Settings>(
        qk.settings,
        await ipc.settingsSet("windowControls", v),
      );
      await getCurrentWindow().setDecorations(v === "windows");
    } catch (e) {
      toast.error(e as AppError);
    }
  };
  return (
    <div className="setting-row">
      <span>
        Boutons de la fenêtre
        <small className="faint">
          Pastilles façon macOS en haut à gauche, ou barre de titre Windows
          classique.
        </small>
      </span>
      <div
        className="segmented"
        role="radiogroup"
        aria-label="Boutons de la fenêtre"
      >
        {(
          [
            ["mac", "macOS"],
            ["windows", "Windows"],
          ] as const
        ).map(([v, l]) => (
          <button
            key={v}
            role="radio"
            aria-checked={s.windowControls === v}
            className={s.windowControls === v ? "on" : ""}
            onClick={() => choose(v)}
          >
            {l}
          </button>
        ))}
      </div>
    </div>
  );
}
