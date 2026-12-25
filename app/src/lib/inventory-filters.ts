import {
  collator,
  matchesText,
  passesYesNo,
  withinRange,
  type YesNo,
} from "@/lib/filters";
import {
  completion,
  crafted,
  ducats,
  equippedIn,
  hasOrder,
  INVENTORY_TABS,
  type InventoryEntry,
  type InventoryFlags,
  type InventoryTabKey,
  listableCopies,
  OVER_LISTED_LABEL,
  rank,
  refinement,
  saleSafety,
  sellPlat,
  setComplete,
  vault,
} from "@/lib/inventory-entries";
import { REFINEMENTS } from "@/lib/relics";
import { readStoredJson, writeStoredJson } from "@/lib/storage";

export const ORDERINGS = [
  { value: "name", label: "Name" },
  { value: "plat", label: "Platinum" },
  { value: "ducats", label: "Ducats" },
  { value: "count", label: "Count" },
  { value: "ducatsPerPlat", label: "Ducats per plat" },
  { value: "setProgress", label: "Set progress" },
  { value: "refinement", label: "Refinement" },
] as const;

export type Ordering = (typeof ORDERINGS)[number]["value"];

const EVERY_TAB: readonly InventoryTabKey[] = INVENTORY_TABS;
const SET_TABS: readonly InventoryTabKey[] = ["parts", "sets"];
const VAULT_TABS: readonly InventoryTabKey[] = ["parts", "sets", "relics"];
const RANK_TABS: readonly InventoryTabKey[] = ["mods", "arcanes"];
const MOD_TABS: readonly InventoryTabKey[] = ["mods"];
const PRIME_TABS: readonly InventoryTabKey[] = [
  "parts",
  "sets",
  "mods",
  "arcanes",
  "misc",
];

export const YES_NO_FILTERS = [
  {
    key: "itemOwned",
    label: "Item crafted",
    yes: "Built or mastered",
    no: "Neither",
    tabs: SET_TABS,
  },
  {
    key: "duplicates",
    label: "Duplicates",
    yes: "Yes",
    no: "No",
    tabs: EVERY_TAB,
  },
  {
    key: "vaulted",
    label: "Vaulted",
    yes: "Yes",
    no: "No",
    tabs: VAULT_TABS,
  },
  {
    key: "prime",
    label: "Prime",
    yes: "Prime",
    no: "Non-prime",
    tabs: PRIME_TABS,
  },
  {
    key: "fullSet",
    label: "Full set",
    yes: "Yes",
    no: "No",
    tabs: SET_TABS,
  },
  {
    key: "ranked",
    label: "Ranked",
    yes: "Yes",
    no: "No",
    tabs: RANK_TABS,
  },
  {
    key: "equipped",
    label: "Equipped",
    yes: "In a loadout",
    no: "Spare",
    tabs: MOD_TABS,
  },
  {
    key: "orderPlaced",
    label: "Order placed",
    yes: "Yes",
    no: "No",
    tabs: EVERY_TAB,
  },
  {
    key: "safeToList",
    label: "Safe to list",
    yes: "Yes",
    no: "No",
    tabs: SET_TABS,
  },
  {
    key: "overListed",
    label: OVER_LISTED_LABEL,
    yes: "Yes",
    no: "No",
    tabs: SET_TABS,
  },
  {
    key: "favourite",
    label: "Favourite",
    yes: "Favourites",
    no: "Not favourites",
    tabs: EVERY_TAB,
  },
] as const;

export type YesNoGroup = (typeof YES_NO_FILTERS)[number];

export function yesNoFiltersFor(tab: InventoryTabKey): YesNoGroup[] {
  return YES_NO_FILTERS.filter((group) => group.tabs.includes(tab));
}

export function hasDucatFilter(tab: InventoryTabKey): boolean {
  return SET_TABS.includes(tab);
}

const PART_DUCATS: readonly number[] = [15, 25, 45, 65, 100];

export function ducatChoicesFor(
  tab: InventoryTabKey,
): readonly number[] | undefined {
  return tab === "parts" ? PART_DUCATS : undefined;
}

const REFINEMENT_TABS: readonly InventoryTabKey[] = ["relics"];
const REFINEMENT_ORDER: readonly string[] = REFINEMENTS;

export function refinementsFor(tab: InventoryTabKey): readonly string[] {
  return REFINEMENT_TABS.includes(tab) ? REFINEMENT_ORDER : [];
}

export type YesNoKey = YesNoGroup["key"];
export type YesNoFilters = Partial<Record<YesNoKey, YesNo>>;

export interface TabFilters {
  search: string;
  ordering: Ordering;
  preferHighest: boolean;
  yesNo: YesNoFilters;
  minPlat: number | null;
  maxPlat: number | null;
  minDucats: number | null;
  maxDucats: number | null;
  refinement: string | null;
}

const CLEARED_VALUES = {
  minPlat: null,
  maxPlat: null,
  minDucats: null,
  maxDucats: null,
  refinement: null,
} satisfies Partial<TabFilters>;

export const CLEARED_FILTERS = { ...CLEARED_VALUES, yesNo: {} };

const DEFAULT_FILTERS: TabFilters = {
  ...CLEARED_FILTERS,
  search: "",
  ordering: "name",
  preferHighest: true,
};

export function activeFilterCount(filters: TabFilters): number {
  const keys = Object.keys(CLEARED_VALUES) as (keyof typeof CLEARED_VALUES)[];
  const active = keys.filter((key) => filters[key] !== null);
  return Object.keys(filters.yesNo).length + active.length;
}

const UNPRICED_PLAT = 0.0001;

export function descending(filters: TabFilters): boolean {
  return filters.ordering === "name"
    ? !filters.preferHighest
    : filters.preferHighest;
}

const STORAGE_KEY = "merframe.inventory.view";

function knownYesNo(stored: YesNoFilters, tab: InventoryTabKey): YesNoFilters {
  const kept: YesNoFilters = {};
  for (const group of yesNoFiltersFor(tab)) {
    const choice = stored[group.key];
    if (choice === "yes" || choice === "no") {
      kept[group.key] = choice;
    }
  }
  return kept;
}

function knownOrdering(stored: Ordering | undefined): Ordering {
  const known = ORDERINGS.find((option) => option.value === stored);
  return known ? known.value : DEFAULT_FILTERS.ordering;
}

function knownRefinement(
  stored: string | null | undefined,
  tab: InventoryTabKey,
): string | null {
  return stored && refinementsFor(tab).includes(stored) ? stored : null;
}

export function loadFilters(tab: InventoryTabKey): TabFilters {
  const parsed = readStoredJson<Partial<TabFilters>>(`${STORAGE_KEY}.${tab}`);
  if (!parsed) {
    return { ...DEFAULT_FILTERS };
  }
  return {
    ...DEFAULT_FILTERS,
    ...parsed,
    ordering: knownOrdering(parsed.ordering),
    yesNo: knownYesNo(parsed.yesNo ?? {}, tab),
    refinement: knownRefinement(parsed.refinement, tab),
  };
}

export function saveFilters(tab: InventoryTabKey, filters: TabFilters) {
  writeStoredJson(`${STORAGE_KEY}.${tab}`, filters);
}

const TRAITS: Record<
  YesNoKey,
  (entry: InventoryEntry, flags: InventoryFlags) => boolean
> = {
  itemOwned: crafted,
  duplicates: (entry) =>
    entry.kind === "upgrade" ? entry.moreThanOne : entry.row.count > 1,
  vaulted: (entry) => vault(entry) === "vaulted",
  prime: (entry) => entry.item.prime,
  fullSet: (entry) => setComplete(entry) === true,
  ranked: (entry) => Boolean(rank(entry)),
  equipped: (entry) => equippedIn(entry).length > 0,
  orderPlaced: hasOrder,
  safeToList: (entry) => listableCopies(entry) > 0,
  overListed: (entry) => saleSafety(entry)?.state.kind === "over_listed",
  favourite: (entry, flags) => flags.favourites.has(entry.row.item),
};

function matchesSearch(entry: InventoryEntry, search: string): boolean {
  const setName = entry.kind === "part" ? entry.set.name : "";
  return matchesText(
    `${entry.item.name} ${setName} ${refinement(entry) ?? ""}`,
    search,
  );
}

function shownPlat(entry: InventoryEntry): number | null {
  const plat = sellPlat(entry);
  return plat === null ? null : Math.round(plat);
}

export function keeps(
  entry: InventoryEntry,
  filters: TabFilters,
  flags: InventoryFlags,
): boolean {
  if (!matchesSearch(entry, filters.search)) {
    return false;
  }

  if (filters.refinement !== null && refinement(entry) !== filters.refinement) {
    return false;
  }

  if (!passesYesNo(filters.yesNo, (key) => TRAITS[key](entry, flags))) {
    return false;
  }

  return (
    withinRange(shownPlat(entry), filters.minPlat, filters.maxPlat) &&
    withinRange(ducats(entry), filters.minDucats, filters.maxDucats)
  );
}

function orderValue(
  entry: InventoryEntry,
  ordering: Ordering,
  tab: InventoryTabKey,
  listable: boolean,
): number | string {
  switch (ordering) {
    case "plat":
      return sellPlat(entry) ?? 0;
    case "ducats":
      return ducats(entry) ?? 0;
    case "count":
      return listable ? listableCopies(entry) : entry.row.count;
    case "ducatsPerPlat": {
      if (tab === "sets") {
        return (sellPlat(entry) ?? 0) / (ducats(entry) ?? 0);
      }
      const plat = sellPlat(entry) ?? 0;
      return (ducats(entry) ?? 0) / (plat > 0 ? plat : UNPRICED_PLAT);
    }
    case "setProgress":
      return tab === "sets" ? completion(entry) : entry.item.name;
    case "refinement": {
      const value = refinement(entry);
      return value === null ? entry.item.name : REFINEMENT_ORDER.indexOf(value);
    }
    default:
      return entry.item.name;
  }
}

export function compareEntries(
  left: InventoryEntry,
  right: InventoryEntry,
  ordering: Ordering,
  desc: boolean,
  tab: InventoryTabKey,
  listable: boolean,
): number {
  const a = orderValue(left, ordering, tab, listable);
  const b = orderValue(right, ordering, tab, listable);
  let primary = 0;
  if (typeof a === "string" || typeof b === "string") {
    primary = collator.compare(String(a), String(b));
  } else if (Number.isFinite(a - b)) {
    primary = a - b;
  } else {
    primary = a === b ? 0 : a < b ? -1 : 1;
  }
  if (desc) {
    primary = -primary;
  }
  if (primary !== 0) {
    return primary;
  }
  return collator.compare(left.item.name, right.item.name);
}

export function sortEntries(
  entries: InventoryEntry[],
  ordering: Ordering,
  desc: boolean,
  tab: InventoryTabKey,
  listable: boolean,
): InventoryEntry[] {
  return [...entries].sort((left, right) =>
    compareEntries(left, right, ordering, desc, tab, listable),
  );
}
