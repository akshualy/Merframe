import { X } from "lucide-react";
import { ItemImage } from "@/components/item-image";
import { ItemSearch } from "@/components/item-search";
import { Section } from "@/components/page";
import { useAsyncData } from "@/hooks/use-async-data";
import { api } from "@/lib/bridge";
import type { BountyAlertOption, Settings } from "@/types";
import { FilterColumn, FilterRows, type PatchAlerts, SwitchRow } from "./row";

function BountyAlertPick({
  label,
  placeholder,
  value,
  options,
  onChange,
}: {
  label: string;
  placeholder: string;
  value: string | null;
  options: BountyAlertOption[];
  onChange: (value: string | null) => void;
}) {
  const picked = options.find((option) => option.value === value);
  return (
    <FilterColumn label={label}>
      {value === null ? (
        <ItemSearch
          items={options}
          placeholder={placeholder}
          listOnFocus
          onPick={(option) => onChange(option.value)}
        />
      ) : (
        <div className="border-input bg-background flex h-9 items-center gap-2 rounded-md border pr-1 pl-3 text-sm">
          {picked?.image_name && (
            <ItemImage imageName={picked.image_name} size={24} />
          )}
          <span className="min-w-0 flex-1 truncate font-semibold">
            {picked?.name}
          </span>
          <button
            type="button"
            aria-label={`Clear ${label.toLowerCase()}`}
            title="Clear"
            onClick={() => onChange(null)}
            className="text-muted-foreground hover:text-foreground cursor-pointer rounded-sm p-1"
          >
            <X className="size-4" />
          </button>
        </div>
      )}
    </FilterColumn>
  );
}

export function BountyAlertSettings({
  draft,
  patchAlerts,
}: {
  draft: Settings;
  patchAlerts: PatchAlerts;
}) {
  const { data: options } = useAsyncData(
    "bounty-alert-options",
    api.bountyAlertOptions,
  );

  return (
    <Section
      title="Bounty Alerts"
      description="A Cetus, Fortuna or Necralisk bounty notifies once per rotation if it matches any one of these rows."
    >
      <div className="flex flex-col gap-4">
        <SwitchRow
          checked={draft.alerts.bounty_notifications_enabled}
          onChange={(checked) =>
            patchAlerts({ bounty_notifications_enabled: checked })
          }
        >
          Notify about bounties
        </SwitchRow>

        <FilterRows
          rows={draft.alerts.bounty_filters}
          blank={{ bounty: null, reward: null }}
          addDisabled={!draft.alerts.bounty_notifications_enabled}
          columns="@sm:grid-cols-[1fr_1fr_auto]"
          onChange={(bounty_filters) => patchAlerts({ bounty_filters })}
        >
          {(row, patch) => (
            <>
              <BountyAlertPick
                label="Bounty"
                placeholder="Any bounty"
                value={row.bounty}
                options={options?.bounties ?? []}
                onChange={(bounty) => patch({ bounty })}
              />
              <BountyAlertPick
                label="Reward"
                placeholder="Any reward"
                value={row.reward}
                options={options?.rewards ?? []}
                onChange={(reward) => patch({ reward })}
              />
            </>
          )}
        </FilterRows>
      </div>
    </Section>
  );
}
