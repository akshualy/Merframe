import { api } from "@/lib/bridge";
import type {
  GtkThemeColours,
  Theme,
  ThemeColour,
  ThemeColours,
  ThemePreferences,
  ThemeScheme,
} from "@/types";

declare global {
  const darkSystem: MediaQueryList;
  function isDark(hex: string): boolean;
  function applyTheme(theme: Theme, colours: ThemeColours | null): ThemeScheme;
  function themeColoursOf(theme: Theme, tokens: ThemeColour[]): ThemeColours;
  function themeColoursFor(
    theme: Theme,
    preferences: ThemePreferences,
  ): ThemeColours | null;
  function completedThemeColours(
    partial: GtkThemeColours,
    tokens: ThemeColour[],
  ): ThemeColours;
}

export const THEME_COLOURS: { token: ThemeColour; label: string }[] = [
  { token: "background", label: "Background" },
  { token: "foreground", label: "Text" },
  { token: "card", label: "Cards" },
  { token: "border", label: "Borders" },
  { token: "muted-foreground", label: "Secondary text" },
  { token: "primary", label: "Headings" },
  { token: "secondary", label: "Selection" },
  { token: "accent", label: "Highlights" },
  { token: "destructive", label: "Errors and deletes" },
  { token: "warning", label: "Warnings" },
  { token: "vaulted", label: "Vaulted" },
];

const TOKENS = THEME_COLOURS.map(({ token }) => token);

export function coloursOf(theme: Theme): ThemeColours {
  return themeColoursOf(theme, TOKENS);
}

export async function readGtkThemeColours(): Promise<ThemeColours> {
  return completedThemeColours(await api.gtkThemeColours(), TOKENS);
}
