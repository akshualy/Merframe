import { SelectField } from "@/components/option-select";
import { Section } from "@/components/page";
import type { Settings } from "@/types";
import { type Patch, SwitchRow } from "./row";
import { WORLD_CYCLES } from "./timers";

const CYCLE_OPTIONS = WORLD_CYCLES.map(({ cycle, world }) => ({
  value: cycle,
  label: world,
}));

export function StatusBarSetting({
  draft,
  patch,
}: {
  draft: Settings;
  patch: Patch;
}) {
  return (
    <Section
      title="Top Bar"
      description="What the right side of the top bar shows on wide windows."
    >
      <div className="flex flex-col gap-4">
        <SwitchRow
          checked={draft.status_bar_fissures}
          onChange={(checked) => patch({ status_bar_fissures: checked })}
        >
          Show the fissure count
        </SwitchRow>
        <SelectField
          id="status-bar-cycle"
          label="Cycle"
          value={draft.status_bar_cycle}
          anyLabel="None"
          options={CYCLE_OPTIONS}
          onChange={(cycle) => patch({ status_bar_cycle: cycle })}
          className="w-64"
        />
      </div>
    </Section>
  );
}
