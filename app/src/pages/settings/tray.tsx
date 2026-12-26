import { SelectField } from "@/components/option-select";
import { Section } from "@/components/page";
import { Hint } from "@/components/ui/hint";
import { useAsyncData } from "@/hooks/use-async-data";
import { api } from "@/lib/bridge";
import type { Settings, TrayIconStyle, WindowCloseBehavior } from "@/types";
import type { Patch } from "./row";

const CLOSE_BEHAVIORS: { value: WindowCloseBehavior; label: string }[] = [
  { value: "ask", label: "Ask" },
  { value: "minimize_to_tray", label: "Minimize to tray" },
  { value: "quit", label: "Quit" },
];

const ICON_STYLES: { value: TrayIconStyle; label: string }[] = [
  { value: "color", label: "Color" },
  { value: "white", label: "White" },
  { value: "black", label: "Black" },
];

export function TraySetting({
  draft,
  patch,
}: {
  draft: Settings;
  patch: Patch;
}) {
  const { data: trayAvailable } = useAsyncData(
    "tray-available",
    api.trayAvailable,
  );

  return (
    <Section
      title="Tray"
      description="How Merframe decides when to hide in the tray bar. Through the tray icon you can choose to show Merframe again, or fully close the app."
    >
      <div className="grid gap-3 @sm:grid-cols-2">
        <SelectField
          id="window-close-behavior"
          label="When you close the window"
          value={draft.window_close_behavior}
          options={CLOSE_BEHAVIORS}
          onChange={(value) => patch({ window_close_behavior: value })}
          disabled={trayAvailable === false}
          className="w-full"
        />
        <SelectField
          id="tray-icon-style"
          label="Tray icon"
          value={draft.tray_icon_style}
          options={ICON_STYLES}
          onChange={(value) => patch({ tray_icon_style: value })}
          disabled={trayAvailable === false}
          className="w-full"
        />
      </div>
      {trayAvailable === false && (
        <Hint>
          There's no tray available for your desktop, closing the window
          automatically quits Merframe. Refer to your window manager's
          instructions on how to get a tray bar.
        </Hint>
      )}
    </Section>
  );
}
