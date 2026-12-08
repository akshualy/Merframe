import { SelectField } from "@/components/option-select";
import { Section } from "@/components/page";
import { Button } from "@/components/ui/button";
import { ColourPicker } from "@/components/ui/colour-picker";
import { Field } from "@/components/ui/field";
import { useThemeColours } from "@/hooks/use-applied-theme";
import { useAsyncData } from "@/hooks/use-async-data";
import { api } from "@/lib/bridge";
import { coloursOf, THEME_COLOURS } from "@/lib/theme";
import { usePreferencesStore } from "@/stores/preferences-store";
import type {
  Motion,
  Settings,
  TextSize,
  Theme,
  ThemeColour,
  ThemeColours,
} from "@/types";
import { type Patch, SwitchRow } from "./row";

const THEMES: { value: Theme; label: string }[] = [
  { value: "system", label: "Follow the system" },
  { value: "dark", label: "Dark" },
  { value: "light", label: "Light" },
  { value: "custom", label: "Custom" },
];

const GTK_THEME: { value: Theme; label: string } = {
  value: "gtk",
  label: "GTK theme",
};

const TEXT_SIZES: { value: TextSize; label: string }[] = [
  { value: "small", label: "Small" },
  { value: "medium", label: "Medium" },
  { value: "large", label: "Large" },
];

const MOTION: { value: Motion; label: string }[] = [
  { value: "system", label: "Follow the system" },
  { value: "reduced", label: "Reduced" },
  { value: "full", label: "Full" },
];

function ThemeColourFields({
  theme,
  colours,
}: {
  theme: Theme;
  colours: ThemeColours;
}) {
  const setThemeColours = usePreferencesStore((state) => state.setThemeColours);
  const gtkThemeColours = usePreferencesStore((state) => state.gtkThemeColours);
  const gtkThemeOverrides = usePreferencesStore(
    (state) => state.gtkThemeOverrides,
  );
  const setGtkThemeOverrides = usePreferencesStore(
    (state) => state.setGtkThemeOverrides,
  );

  const editing =
    theme === "gtk"
      ? {
          change: (token: ThemeColour, colour: string) => {
            const { [token]: _, ...others } = gtkThemeOverrides;
            setGtkThemeOverrides(
              colour === gtkThemeColours?.[token]
                ? others
                : { ...others, [token]: colour },
            );
          },
          reset: () => setGtkThemeOverrides({}),
        }
      : {
          change: (token: ThemeColour, colour: string) =>
            setThemeColours({ ...colours, [token]: colour }),
          reset: () =>
            setThemeColours(
              coloursOf(isDark(colours.background) ? "dark" : "light"),
            ),
        };

  return (
    <div className="flex flex-col items-start gap-3">
      <div className="grid w-full grid-cols-2 gap-3 @sm:grid-cols-4">
        {THEME_COLOURS.map(({ token, label }) => (
          <Field key={token} id={`theme-${token}`} label={label}>
            <ColourPicker
              id={`theme-${token}`}
              value={colours[token]}
              onChange={(colour) => editing.change(token, colour)}
            />
          </Field>
        ))}
      </div>
      <Button variant="outline" onClick={editing.reset}>
        Reset Colours
      </Button>
    </div>
  );
}

export function DisplaySetting({
  draft,
  patch,
}: {
  draft: Settings;
  patch: Patch;
}) {
  const theme = usePreferencesStore((state) => state.theme);
  const themeColours = usePreferencesStore((state) => state.themeColours);
  const setTheme = usePreferencesStore((state) => state.setTheme);
  const setThemeColours = usePreferencesStore((state) => state.setThemeColours);
  const overlaysUseTheme = usePreferencesStore(
    (state) => state.overlaysUseTheme,
  );
  const setOverlaysUseTheme = usePreferencesStore(
    (state) => state.setOverlaysUseTheme,
  );
  const gtkSupported =
    useAsyncData("gtk-theme-supported", api.gtkThemeSupported).data === true ||
    theme === "gtk";

  const shownColours = useThemeColours();

  const chooseTheme = (next: Theme) => {
    if (next === "custom" && !themeColours) {
      setThemeColours(shownColours ?? coloursOf(theme));
    }

    setTheme(next);
  };

  return (
    <Section
      title="Display"
      description="Text size and Animations apply to the overlays."
    >
      <div className="flex flex-col gap-4">
        <div className="grid gap-3 @sm:grid-cols-3">
          <SelectField
            id="theme"
            label="Theme"
            value={theme}
            options={gtkSupported ? [...THEMES, GTK_THEME] : THEMES}
            onChange={chooseTheme}
            className="w-full"
          />
          <SelectField
            id="text-size"
            label="Text size"
            value={draft.text_size}
            options={TEXT_SIZES}
            onChange={(value) => patch({ text_size: value })}
            className="w-full"
          />
          <SelectField
            id="motion"
            label="Animations"
            value={draft.motion}
            options={MOTION}
            onChange={(value) => patch({ motion: value })}
            className="w-full"
          />
        </div>
        {shownColours && (
          <>
            <SwitchRow
              checked={overlaysUseTheme}
              onChange={setOverlaysUseTheme}
            >
              Also apply the theme to overlays
            </SwitchRow>
            <ThemeColourFields theme={theme} colours={shownColours} />
          </>
        )}
      </div>
    </Section>
  );
}
