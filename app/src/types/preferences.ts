export type FissureKind = "normal" | "steelPath" | "voidStorm";
export type ArcanesTabView = "inventory" | "collection" | "packs";
export type Timeframe = "today" | "7" | "30" | "90" | "all";
export interface StatsHistoryItem {
  itemType: string;
  colorSlot: number;
}
export type TimeframeCard =
  | "history"
  | "items"
  | "changes"
  | "relics"
  | "trades"
  | "tradeHistory";
export type Theme = "system" | "dark" | "light" | "custom" | "gtk";
export type ThemeScheme = "dark" | "light";
export type ThemeColour =
  | "background"
  | "foreground"
  | "card"
  | "primary"
  | "secondary"
  | "accent"
  | "muted-foreground"
  | "border"
  | "destructive"
  | "warning"
  | "vaulted";
export type ThemeColours = Record<ThemeColour, string>;
export interface ThemePreferences {
  themeColours: ThemeColours | null;
  gtkThemeColours: ThemeColours | null;
  gtkThemeOverrides: Partial<ThemeColours>;
}
