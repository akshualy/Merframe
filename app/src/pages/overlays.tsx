import { type ReactNode, useEffect, useRef } from "react";
import { useShallow } from "zustand/react/shallow";
import { DucateringFilters } from "@/components/ducatering-filters";
import { SelectField } from "@/components/option-select";
import { OverlayMonitorSelect } from "@/components/overlay-monitor";
import {
  ArbitrationLiveSlot,
  DucateringSlot,
  LarvlingSlot,
  PortauSlot,
  RecommendationSlot,
  RewardSlot,
  RivenSlot,
} from "@/components/overlay-slots";
import { Page, Section, WarningNote } from "@/components/page";
import { RivenOverlayOptions } from "@/components/riven-overlay-options";
import { Button } from "@/components/ui/button";
import { PositionPicker } from "@/components/ui/position-picker";
import { CommittedSlider } from "@/components/ui/slider";
import { SwitchField } from "@/components/ui/switch";
import { api, reportError } from "@/lib/bridge";
import { counted } from "@/lib/format";
import { useAppStore, useSettings } from "@/stores/app-store";
import { useOverlayStore } from "@/stores/overlay-store";
import type {
  OverlayKind,
  OverlayMode,
  OverlayPlacement,
  OverlaySupport,
  RecommendationRefinement,
} from "@/types";

const OFF = "Turned off.";

const OVERLAY_MODES: { value: OverlayMode; label: string }[] = [
  { value: "auto", label: "Over game if possible" },
  { value: "windows", label: "Always over the game" },
  { value: "tab", label: "Only the Overlays tab" },
];

const PLACEMENTS: { value: OverlayPlacement; label: string }[] = [
  { value: "top_left", label: "Top left" },
  { value: "top_right", label: "Top right" },
  { value: "bottom_left", label: "Bottom left" },
  { value: "bottom_right", label: "Bottom right" },
  { value: "centre", label: "Centre" },
];

type PlacementSetting =
  | "overlay_relic_reward_placement"
  | "overlay_relic_recommendation_placement"
  | "overlay_riven_placement"
  | "overlay_ducatering_placement"
  | "overlay_arbitration_placement"
  | "overlay_portau_placement"
  | "overlay_larvling_placement";

const REFINEMENTS: { value: RecommendationRefinement; label: string }[] = [
  { value: "radiant", label: "Always Radiant" },
  { value: "owned", label: "Owned refinement" },
];

function renderNote(mode: OverlayMode, support: OverlaySupport | undefined) {
  if (mode === "tab") {
    return "Overlays render in this tab only.";
  }
  if (mode === "windows") {
    return "Overlays render as windows over the game and here.";
  }
  return support?.windows_possible
    ? "Overlays render as windows over the game and here."
    : "Overlay windows are unavailable in this session. Overlays render in this tab only.";
}

function rivenNote(split: boolean) {
  return split
    ? "Shown while you inspect or cycle a riven. Split fixes the placement: your current roll on the left, the offered roll on the right."
    : "Shown while you inspect or cycle a riven.";
}

function Focused({
  trigger,
  children,
}: {
  trigger: unknown;
  children: ReactNode;
}) {
  const ref = useRef<HTMLDivElement>(null);

  useEffect(() => {
    const node = ref.current;
    if (!trigger || !node) {
      return;
    }
    const reveal = () =>
      node.scrollIntoView({ behavior: "smooth", block: "nearest" });
    reveal();
    const observer = new ResizeObserver(reveal);
    observer.observe(node);
    return () => observer.disconnect();
  }, [trigger]);

  return <div ref={ref}>{children}</div>;
}

function CardControls({
  name,
  enabled,
  disabled,
  broken = false,
  onEnabled,
  children,
}: {
  name: string;
  enabled: boolean;
  disabled: boolean;
  broken?: boolean;
  onEnabled: (enabled: boolean) => void;
  children?: ReactNode;
}) {
  return (
    <>
      {broken && <WarningNote>Broken due to a game update.</WarningNote>}
      <div className="mt-2 flex flex-wrap items-center gap-x-6 gap-y-2">
        <SwitchField
          id={`${name}-enabled`}
          label="Enabled"
          checked={enabled}
          disabled={disabled}
          onChange={onEnabled}
        />
        {children}
      </div>
    </>
  );
}

export function OverlaysPage() {
  const settings = useSettings();
  const { status, saveSettings } = useAppStore(
    useShallow((state) => ({
      status: state.status,
      saveSettings: state.saveSettings,
    })),
  );
  const overlays = useOverlayStore((state) => state.overlays);

  const master = settings.overlays_enabled;
  const reward = master && settings.overlay_relic_reward;
  const recommendation = master && settings.overlay_relic_recommendation;
  const riven = master && settings.overlay_riven;
  const ducatering = master && settings.overlay_ducatering;
  const arbitration = master && settings.overlay_arbitration;
  const portau = master && settings.overlay_portau;
  const larvling = master && settings.overlay_larvling;

  const actions = (
    kind: OverlayKind,
    setting: PlacementSetting,
    enabled: boolean,
    placed = true,
  ) => (
    <div className="flex shrink-0 items-start gap-3">
      <Button
        variant="outline"
        size="sm"
        disabled={!enabled}
        onClick={() => api.overlayTest(kind).catch(reportError)}
      >
        {overlays.preview === kind ? "Stop" : "Test"}
      </Button>
      <PositionPicker
        id={`${kind}-placement`}
        label="Placement"
        value={settings[setting]}
        options={PLACEMENTS}
        disabled={!master || !placed}
        onChange={(value) => saveSettings({ [setting]: value })}
      />
    </div>
  );

  return (
    <Page title="Overlays" quote="overlays">
      {overlays.broken.length > 0 && (
        <WarningNote>
          {`${counted(overlays.broken.length, "overlay is", "overlays are")} broken due to a game update. The next Merframe update will contain fixes.`}
        </WarningNote>
      )}
      <Section
        title="Overlay Settings"
        description={renderNote(settings.overlay_mode, status?.overlay_support)}
      >
        <div className="flex flex-col gap-4">
          <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
            <SwitchField
              id="overlays-enabled"
              label="Enable overlays"
              checked={master}
              onChange={(checked) =>
                saveSettings({ overlays_enabled: checked })
              }
            />
            <SwitchField
              id="overlays-game-active"
              label="Only while the game is active"
              checked={settings.overlay_only_while_game_active}
              disabled={!master}
              onChange={(checked) =>
                saveSettings({ overlay_only_while_game_active: checked })
              }
            />
          </div>
          <div className="flex flex-wrap items-center gap-x-6 gap-y-3">
            <SelectField
              id="overlay-mode"
              label="Where an overlay renders"
              inline
              value={settings.overlay_mode}
              options={OVERLAY_MODES}
              onChange={(value) => saveSettings({ overlay_mode: value })}
              size="sm"
              className="w-64"
            />
            <OverlayMonitorSelect
              monitors={overlays.monitors}
              chosen={settings.overlay_monitor}
              disabled={!master}
              onChange={(chosen) => saveSettings({ overlay_monitor: chosen })}
            />
            <CommittedSlider
              id="overlay-opacity"
              label="Overlay opacity"
              value={settings.overlay_opacity}
              min={50}
              max={100}
              step={5}
              unit="%"
              disabled={!master}
              className="w-40"
              readoutClassName="w-10"
              onCommit={(value) => saveSettings({ overlay_opacity: value })}
            />
          </div>
          <div className="text-muted-foreground flex flex-col gap-1 text-sm">
            <p>
              {status?.overlay_support.detail ??
                "The overlay support of this session is not known yet."}
            </p>
          </div>
        </div>
      </Section>

      <Section
        title="Relic Rewards"
        controls={
          <CardControls
            name="reward"
            broken={overlays.broken.includes("relic_reward")}
            enabled={settings.overlay_relic_reward}
            disabled={!master}
            onEnabled={(enabled) =>
              saveSettings({ overlay_relic_reward: enabled })
            }
          >
            <SwitchField
              id="reward-balance"
              label="Show your Platinum and Ducats"
              checked={settings.overlay_account_balance}
              disabled={!master}
              onChange={(checked) =>
                saveSettings({ overlay_account_balance: checked })
              }
            />
            <SwitchField
              id="reward-copy"
              label="Copy the rewards to the clipboard"
              checked={settings.copy_relic_rewards}
              onChange={(checked) =>
                saveSettings({ copy_relic_rewards: checked })
              }
            />
          </CardControls>
        }
        action={actions(
          "relic_reward",
          "overlay_relic_reward_placement",
          reward,
        )}
        description={
          reward ? "Shown while the reward screen is on display." : OFF
        }
      >
        <Focused trigger={reward ? overlays.reward : null}>
          <RewardSlot trigger={reward ? overlays.reward : null} />
        </Focused>
      </Section>

      <Section
        title="Relic Recommendation"
        controls={
          <CardControls
            name="recommendation"
            broken={overlays.broken.includes("relic_recommendation")}
            enabled={settings.overlay_relic_recommendation}
            disabled={!master}
            onEnabled={(enabled) =>
              saveSettings({ overlay_relic_recommendation: enabled })
            }
          >
            <SelectField
              id="recommendation-refinement"
              label="Values"
              inline
              value={settings.overlay_recommendation_refinement}
              options={REFINEMENTS}
              disabled={!master}
              onChange={(value) =>
                saveSettings({ overlay_recommendation_refinement: value })
              }
              size="sm"
              className="w-48"
            />
            <CommittedSlider
              id="recommendation-count"
              label="Relics shown"
              value={settings.overlay_recommendation_count}
              min={3}
              max={10}
              step={1}
              disabled={!master}
              className="w-28"
              readoutClassName="w-5"
              onCommit={(value) =>
                saveSettings({ overlay_recommendation_count: value })
              }
            />
          </CardControls>
        }
        action={actions(
          "relic_recommendation",
          "overlay_relic_recommendation_placement",
          recommendation,
        )}
        description={
          recommendation
            ? "Shown while the relic select screen is on display. Always Radiant ranks every relic as if you refined it first."
            : OFF
        }
      >
        <Focused trigger={recommendation ? overlays.recommendation : null}>
          <RecommendationSlot
            trigger={recommendation ? overlays.recommendation : null}
            refinement={overlays.overlay_recommendation_refinement}
            limit={overlays.overlay_recommendation_count}
          />
        </Focused>
      </Section>

      <Section
        title="Riven"
        controls={
          <CardControls
            name="riven"
            broken={overlays.broken.includes("riven")}
            enabled={settings.overlay_riven}
            disabled={!master}
            onEnabled={(enabled) => saveSettings({ overlay_riven: enabled })}
          >
            <RivenOverlayOptions
              settings={settings}
              disabled={!master}
              update={saveSettings}
            />
          </CardControls>
        }
        action={actions(
          "riven",
          "overlay_riven_placement",
          riven,
          !settings.overlay_riven_split,
        )}
        description={riven ? rivenNote(settings.overlay_riven_split) : OFF}
      >
        <Focused trigger={riven ? overlays.riven : null}>
          <RivenSlot
            trigger={riven ? overlays.riven : null}
            options={settings}
          />
        </Focused>
      </Section>

      <Section
        title="Ducatering"
        controls={
          <>
            <CardControls
              name="ducatering"
              broken={overlays.broken.includes("ducatering")}
              enabled={settings.overlay_ducatering}
              disabled={!master}
              onEnabled={(enabled) =>
                saveSettings({ overlay_ducatering: enabled })
              }
            >
              <SwitchField
                id="ducatering-clipboard"
                label="Copy names to the clipboard"
                checked={settings.ducatering_clipboard}
                disabled={!master}
                onChange={(checked) =>
                  saveSettings({ ducatering_clipboard: checked })
                }
              />
            </CardControls>
            <DucateringFilters
              settings={settings}
              disabled={!master}
              update={saveSettings}
            />
          </>
        }
        action={actions(
          "ducatering",
          "overlay_ducatering_placement",
          ducatering,
        )}
        description={
          ducatering
            ? "Shown while the Ducat Kiosk is open. Filter changes only apply on new Kiosk screens."
            : OFF
        }
      >
        <Focused trigger={ducatering ? overlays.ducatering : null}>
          <DucateringSlot
            trigger={ducatering ? overlays.ducatering : null}
            clipboard={settings.ducatering_clipboard}
          />
        </Focused>
      </Section>

      <Section
        title="Live Arbitration"
        controls={
          <CardControls
            name="arbitration"
            enabled={settings.overlay_arbitration}
            disabled={!master}
            onEnabled={(enabled) =>
              saveSettings({ overlay_arbitration: enabled })
            }
          />
        }
        action={actions(
          "arbitration_live",
          "overlay_arbitration_placement",
          arbitration,
        )}
        description={
          arbitration
            ? "Shown while an Arbitration runs and for a moment after it ends, with the drone pace."
            : OFF
        }
      >
        <Focused trigger={arbitration ? overlays.arbitration : null}>
          <ArbitrationLiveSlot
            trigger={arbitration ? overlays.arbitration : null}
          />
        </Focused>
      </Section>

      <Section
        title="Portau"
        controls={
          <CardControls
            name="portau"
            broken={overlays.broken.includes("portau")}
            enabled={settings.overlay_portau}
            disabled={!master}
            onEnabled={(enabled) => saveSettings({ overlay_portau: enabled })}
          />
        }
        action={actions("portau", "overlay_portau_placement", portau)}
        description={
          portau
            ? "Shown during a Portau match against the House: the best move on your turn and your chance to win. Never shown in matches against other players."
            : OFF
        }
      >
        <Focused trigger={portau ? overlays.portau : null}>
          <PortauSlot trigger={portau ? overlays.portau : null} />
        </Focused>
      </Section>

      <Section
        title="Kuva Larvlings and Sister Candidates"
        controls={
          <CardControls
            name="larvling"
            enabled={settings.overlay_larvling}
            disabled={!master}
            onEnabled={(enabled) => saveSettings({ overlay_larvling: enabled })}
          />
        }
        action={actions(
          "larvling_weapon",
          "overlay_larvling_placement",
          larvling,
        )}
        description={
          larvling
            ? "Shown when a downed Kuva Larvling or Sister Candidate displays its weapon."
            : OFF
        }
      >
        <Focused trigger={larvling ? overlays.larvling : null}>
          <LarvlingSlot trigger={larvling ? overlays.larvling : null} />
        </Focused>
      </Section>
    </Page>
  );
}
