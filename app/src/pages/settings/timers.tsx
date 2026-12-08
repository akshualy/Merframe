import { Section } from "@/components/page";
import { toggled } from "@/lib/filters";
import type { CyclePhase, Settings, WorldCycle } from "@/types";
import { CheckboxRow, type PatchAlerts, SliderRow } from "./row";

export const WORLD_CYCLES: {
  cycle: WorldCycle;
  world: string;
  phases: { value: CyclePhase; label: string }[];
}[] = [
  {
    cycle: "earth_and_cetus",
    world: "Earth and Cetus",
    phases: [
      { value: "cetus_day", label: "Day" },
      { value: "cetus_night", label: "Night" },
    ],
  },
  {
    cycle: "orb_vallis",
    world: "Orb Vallis",
    phases: [
      { value: "vallis_warm", label: "Warm" },
      { value: "vallis_cold", label: "Cold" },
    ],
  },
  {
    cycle: "cambion_drift",
    world: "Cambion Drift",
    phases: [
      { value: "cambion_fass", label: "Fass" },
      { value: "cambion_vome", label: "Vome" },
    ],
  },
  {
    cycle: "duviri",
    world: "Duviri",
    phases: [
      { value: "duviri_sorrow", label: "Sorrow" },
      { value: "duviri_fear", label: "Fear" },
      { value: "duviri_joy", label: "Joy" },
      { value: "duviri_anger", label: "Anger" },
      { value: "duviri_envy", label: "Envy" },
    ],
  },
  {
    cycle: "zariman",
    world: "Zariman",
    phases: [
      { value: "zariman_corpus", label: "Corpus" },
      { value: "zariman_grineer", label: "Grineer" },
    ],
  },
];

export function CycleTimers({
  draft,
  patchAlerts,
}: {
  draft: Settings;
  patchAlerts: PatchAlerts;
}) {
  return (
    <Section
      title="Cycle Timers"
      description="Notifies once per cycle, before the phase you pick begins."
    >
      <div className="flex flex-col gap-6">
        <div className="grid gap-x-8 gap-y-4 @sm:grid-cols-2">
          {WORLD_CYCLES.map(({ world, phases }) => (
            <div key={world} className="flex flex-col gap-2">
              <span className="text-sm font-semibold">{world}</span>
              <div className="flex flex-wrap gap-x-6 gap-y-2">
                {phases.map(({ value, label }) => (
                  <CheckboxRow
                    key={value}
                    checked={draft.alerts.timers.includes(value)}
                    onChange={(checked) =>
                      patchAlerts({
                        timers: toggled(draft.alerts.timers, value, checked),
                      })
                    }
                  >
                    {label}
                  </CheckboxRow>
                ))}
              </div>
            </div>
          ))}
        </div>
        <SliderRow
          className="max-w-64"
          id="lead"
          label="Notify ahead of the phase"
          value={Math.round(draft.alerts.timer_lead_secs / 60)}
          unit="min"
          min={1}
          max={30}
          step={1}
          onChange={(minutes) => patchAlerts({ timer_lead_secs: minutes * 60 })}
        />
      </div>
    </Section>
  );
}
