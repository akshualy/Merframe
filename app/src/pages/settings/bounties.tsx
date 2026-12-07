import { X } from "lucide-react";
import { ItemImage } from "@/components/item-image";
import { ItemSearch } from "@/components/item-search";
import { Section } from "@/components/page";
import { Hint } from "@/components/ui/hint";
import { useAsyncData } from "@/hooks/use-async-data";
import { api } from "@/lib/bridge";
import type {
  BountyAlertOption,
  BountyRotationAlertFilter,
  Settings,
} from "@/types";
import {
  CheckboxRow,
  FilterColumn,
  FilterRows,
  type PatchAlerts,
  SwitchRow,
} from "./row";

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

function isSameRotation(
  a: BountyRotationAlertFilter,
  b: BountyRotationAlertFilter,
) {
  return (
    a.syndicate === b.syndicate &&
    a.isolation_vaults === b.isolation_vaults &&
    a.rotation === b.rotation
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
  const rotationFilters = draft.alerts.bounty_rotation_filters;
  const setRotation = (wanted: BountyRotationAlertFilter, checked: boolean) => {
    const others = rotationFilters.filter(
      (filter) => !isSameRotation(filter, wanted),
    );
    patchAlerts({
      bounty_rotation_filters: checked ? [...others, wanted] : others,
    });
  };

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

        <div className="flex flex-col gap-2">
          <Hint>
            Also notify when a syndicate's bounties are on one of these reward
            rotations.
          </Hint>
          <div className="flex flex-wrap gap-x-8 gap-y-3">
            {options?.rotation_groups.map(({ name, ...group }) => (
              <FilterColumn key={name} label={name}>
                <div className="flex gap-4">
                  {options.rotations.map((rotation) => {
                    const wanted = { ...group, rotation };
                    return (
                      <CheckboxRow
                        key={rotation}
                        checked={rotationFilters.some((filter) =>
                          isSameRotation(filter, wanted),
                        )}
                        disabled={!draft.alerts.bounty_notifications_enabled}
                        onChange={(checked) => setRotation(wanted, checked)}
                      >
                        {rotation}
                      </CheckboxRow>
                    );
                  })}
                </div>
              </FilterColumn>
            ))}
          </div>
        </div>
      </div>
    </Section>
  );
}
