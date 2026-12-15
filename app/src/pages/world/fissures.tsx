import { ClearFilters, FilterGrid } from "@/components/filter-grid";
import { FilterSelect, FilterSingleSelect } from "@/components/filter-select";
import { RelicTierIcon } from "@/components/game-icon";
import { EmptyNote, FramedList, Section } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Hint } from "@/components/ui/hint";
import { useFilters } from "@/hooks/use-filters";
import { collator, type FilterOption, plainOptions } from "@/lib/filters";
import { counted, secondsUntil } from "@/lib/format";
import { isRelicTier, RELIC_TIERS, type RelicTier } from "@/lib/relics";
import { cn } from "@/lib/utils";
import {
  countdownTone,
  FISSURE_SUBTYPES,
  nodeLabel,
  splitNode,
  timeLeft,
} from "@/lib/world";
import { usePreferencesStore } from "@/stores/preferences-store";
import type { Fissure, FissureSubtype } from "@/types";

const SUBTYPE_OPTIONS: FilterOption<FissureSubtype>[] = [
  { value: "all", label: "Any" },
  ...FISSURE_SUBTYPES,
];

function hasSubtype(fissure: Fissure, subtype: FissureSubtype): boolean {
  switch (subtype) {
    case "all":
      return true;
    case "normalOrSteelPath":
      return !fissure.is_storm;
    case "normal":
      return !fissure.is_storm && !fissure.steel_path;
    case "steelPath":
      return fissure.steel_path;
    case "voidStorm":
      return fissure.is_storm;
  }
}

function fissurePlanet(fissure: Fissure): string {
  return splitNode(fissure.node_name, fissure.node_id).planet;
}

function activeOptions(
  values: string[],
  chosen: string | null,
): FilterOption[] {
  const active = new Set(values.filter((value) => value !== ""));
  if (chosen !== null) {
    active.add(chosen);
  }

  return plainOptions([...active].sort(collator.compare));
}

function FissureRow({ fissure, now }: { fissure: Fissure; now: number }) {
  const remaining = secondsUntil(fissure.expiry, now);
  return (
    <li className="flex items-center gap-3 px-3 py-2">
      <span className="min-w-0 flex-1 truncate text-sm">
        <span className="font-semibold">{fissure.mission_name}</span>
        <span className="text-muted-foreground">
          {" "}
          ({nodeLabel(fissure.node_name, fissure.node_id)})
        </span>
      </span>
      {fissure.steel_path && <Badge variant="secondary">Steel Path</Badge>}
      {fissure.is_storm && <Badge variant="secondary">Void Storm</Badge>}
      <span
        className={cn(
          "w-20 shrink-0 text-right text-sm",
          countdownTone(remaining),
        )}
      >
        {timeLeft(remaining)}
      </span>
    </li>
  );
}

function FissuresByTier({
  fissures,
  now,
}: {
  fissures: Fissure[];
  now: number;
}) {
  const tiers: string[] = [...RELIC_TIERS];
  for (const fissure of fissures) {
    if (!tiers.includes(fissure.tier)) {
      tiers.push(fissure.tier);
    }
  }
  const grouped = tiers
    .map(
      (tier) =>
        [tier, fissures.filter((fissure) => fissure.tier === tier)] as const,
    )
    .filter(([, list]) => list.length > 0);

  if (grouped.length === 0) {
    return <EmptyNote>No fissures match this filter right now.</EmptyNote>;
  }
  return (
    <div className="grid items-start gap-3 @5xl:grid-cols-2">
      {grouped.map(([tier, list]) => (
        <FramedList
          key={tier}
          header={
            <>
              <RelicTierIcon tier={tier} size={22} />
              {isRelicTier(tier) && <Badge variant="secondary">{tier}</Badge>}
              <Hint as="span">{counted(list.length, "fissure")}</Hint>
            </>
          }
        >
          {list.map((fissure) => (
            <FissureRow
              key={`${fissure.node_id}-${fissure.expiry}-${fissure.steel_path}`}
              fissure={fissure}
              now={now}
            />
          ))}
        </FramedList>
      ))}
    </div>
  );
}

export function FissuresSection({
  fissures,
  now,
}: {
  fissures: Fissure[];
  now: number;
}) {
  const subtype = usePreferencesStore((state) => state.fissureSubtype);
  const setSubtype = usePreferencesStore((state) => state.setFissureSubtype);
  const filters = useFilters<{
    tier: RelicTier | null;
    mission: string | null;
    planet: string | null;
  }>({ tier: null, mission: null, planet: null });
  const { tier, mission, planet } = filters.values;

  const active = fissures.filter(
    (fissure) => secondsUntil(fissure.expiry, now) > 0,
  );

  const shown = active
    .filter(
      (fissure) =>
        hasSubtype(fissure, subtype) &&
        (tier === null || fissure.tier === tier) &&
        (mission === null || fissure.mission_name === mission) &&
        (planet === null || fissurePlanet(fissure) === planet),
    )
    .sort(
      (left, right) =>
        new Date(left.expiry).getTime() - new Date(right.expiry).getTime(),
    );

  return (
    <Section
      title="Void Fissures"
      description={`${shown.length} active`}
      action={
        filters.active > 0 && (
          <ClearFilters count={filters.active} onClear={filters.clear} />
        )
      }
    >
      <div className="flex flex-col gap-3">
        <FilterGrid>
          <FilterSingleSelect
            label="Subtype"
            value={subtype}
            options={SUBTYPE_OPTIONS}
            onChange={setSubtype}
          />
          <FilterSelect
            label="Tier"
            value={tier}
            options={plainOptions(RELIC_TIERS)}
            onChange={(value) => filters.set("tier", value)}
          />
          <FilterSelect
            label="Mission"
            value={mission}
            options={activeOptions(
              active.map((fissure) => fissure.mission_name),
              mission,
            )}
            onChange={(value) => filters.set("mission", value)}
          />
          <FilterSelect
            label="Planet"
            value={planet}
            options={activeOptions(active.map(fissurePlanet), planet)}
            onChange={(value) => filters.set("planet", value)}
          />
        </FilterGrid>

        <FissuresByTier fissures={shown} now={now} />
      </div>
    </Section>
  );
}
