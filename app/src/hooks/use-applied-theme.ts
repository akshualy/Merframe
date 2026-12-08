import { useCallback, useEffect, useMemo, useState } from "react";
import { useListen } from "@/hooks/use-listen";
import { logError } from "@/lib/bridge";
import { readGtkThemeColours } from "@/lib/theme";
import { usePreferencesStore } from "@/stores/preferences-store";
import type { ThemeColours, ThemeScheme } from "@/types";

function appliedScheme(): ThemeScheme {
  return document.documentElement.classList.contains("dark") ? "dark" : "light";
}

export function useThemeColours(): ThemeColours | null {
  const theme = usePreferencesStore((state) => state.theme);
  const themeColours = usePreferencesStore((state) => state.themeColours);
  const gtkThemeColours = usePreferencesStore((state) => state.gtkThemeColours);
  const gtkThemeOverrides = usePreferencesStore(
    (state) => state.gtkThemeOverrides,
  );

  return useMemo(
    () =>
      themeColoursFor(theme, {
        themeColours,
        gtkThemeColours,
        gtkThemeOverrides,
      }),
    [theme, themeColours, gtkThemeColours, gtkThemeOverrides],
  );
}

export function useAppliedTheme(): ThemeScheme {
  const theme = usePreferencesStore((state) => state.theme);
  const setGtkThemeColours = usePreferencesStore(
    (state) => state.setGtkThemeColours,
  );
  const colours = useThemeColours();
  const [scheme, setScheme] = useState(appliedScheme);

  const refreshGtkTheme = useCallback(() => {
    if (theme !== "gtk") {
      return;
    }

    readGtkThemeColours().then(setGtkThemeColours, (error) =>
      logError("Reading the GTK theme", error),
    );
  }, [theme, setGtkThemeColours]);

  useListen("gtkThemeChanged", refreshGtkTheme);
  useEffect(refreshGtkTheme, [refreshGtkTheme]);

  useEffect(() => {
    const apply = () => setScheme(applyTheme(theme, colours));

    apply();
    darkSystem.addEventListener("change", apply);
    return () => darkSystem.removeEventListener("change", apply);
  }, [theme, colours]);

  return scheme;
}
