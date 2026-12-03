// Applies the light/dark mode, the app theme and the window material to <html>.
import { useEffect, useState } from "react";
import { ipc } from "@/lib/ipc";
import { useSettings } from "@/lib/queries";
import {
  parseCustomTheme,
  THEME_VAR_NAMES,
  themeVars,
  type Mode,
} from "@/lib/themes";

const GLASS_VARS = ["--glass-thin", "--glass-regular", "--glass-thick"];

/** The mode actually shown: the user's choice, or the system's when set to "system". */
export function useResolvedMode(): Mode {
  const { data: settings } = useSettings();
  const query = "(prefers-color-scheme: dark)";
  const [systemDark, setSystemDark] = useState(
    () => window.matchMedia?.(query).matches ?? false,
  );
  useEffect(() => {
    const mq = window.matchMedia?.(query);
    if (!mq) return;
    const onChange = (e: MediaQueryListEvent) => setSystemDark(e.matches);
    mq.addEventListener("change", onChange);
    return () => mq.removeEventListener("change", onChange);
  }, []);
  const theme = settings?.theme ?? "system";
  if (theme === "system") return systemDark ? "dark" : "light";
  return theme;
}

export function useAppearance() {
  const { data: settings } = useSettings();
  const mode = useResolvedMode();

  useEffect(() => {
    const root = document.documentElement;
    if (!settings || settings.theme === "system")
      root.removeAttribute("data-theme");
    else root.setAttribute("data-theme", settings.theme);
    root.setAttribute(
      "data-transparency",
      settings?.reduceTransparency ? "reduced" : "normal",
    );
    root.setAttribute("data-controls", settings?.windowControls ?? "mac");

    const id = settings?.appTheme ?? "graphite";
    const vars = themeVars(
      id,
      mode,
      id === "custom" ? parseCustomTheme(settings?.customTheme) : null,
    );
    // Inline styles beat the stylesheet, so leave glass alone when transparency is reduced.
    if (settings?.reduceTransparency)
      for (const v of GLASS_VARS) delete vars[v];
    for (const name of THEME_VAR_NAMES)
      if (!(name in vars)) root.style.removeProperty(name);
    for (const [name, value] of Object.entries(vars))
      root.style.setProperty(name, value);
    root.setAttribute("data-app-theme", id);
  }, [settings, mode]);

  useEffect(() => {
    ipc
      .windowMaterial()
      .then((m) => document.documentElement.setAttribute("data-material", m))
      .catch(() =>
        document.documentElement.setAttribute("data-material", "none"),
      );
  }, []);
}
