import { itemAt } from "@/lib/arrays";
import { counted } from "@/lib/format";
import type {
  ArcaneCollectionRow,
  InventoryTab,
  ItemSummary,
  MiscRow,
  ModHolder,
  ModRow,
  PartRow,
  RelicRow,
  SaleSafety,
  SetComponent,
  SetRow,
  VaultStatus,
} from "@/types";

export const INVENTORY_TABS = [
  "parts",
  "relics",
  "mods",
  "arcanes",
  "misc",
  "sets",
] as const;

export type InventoryTabKey = (typeof INVENTORY_TABS)[number];

export interface SetPart {
  component: SetComponent;
  item: ItemSummary;
}

export interface SetEntry {
  kind: "set";
  row: SetRow;
  item: ItemSummary;
  parts: SetPart[];
}

export type InventoryEntry =
  | { kind: "part"; row: PartRow; item: ItemSummary; set: ItemSummary }
  | SetEntry
  | {
      kind: "upgrade";
      row: ModRow;
      item: ItemSummary;
      holders: ModHolder[];
      moreThanOne: boolean;
    }
  | { kind: "relic"; row: RelicRow; item: ItemSummary }
  | { kind: "misc"; row: MiscRow; item: ItemSummary };

export interface InventoryFlags {
  favourites: ReadonlySet<number>;
  selling: ReadonlySet<number>;
  buying: ReadonlySet<number>;
}

export function inventoryFlags(data: InventoryTab | null): InventoryFlags {
  return {
    favourites: new Set(data?.favourites),
    selling: new Set(data?.selling),
    buying: new Set(data?.buying),
  };
}

function upgradeEntries(
  rows: ModRow[],
  { items, holders }: InventoryTab,
): InventoryEntry[] {
  const copies = new Map<number, number>();
  for (const row of rows) {
    copies.set(row.item, (copies.get(row.item) ?? 0) + row.count);
  }
  return rows.map((row) => ({
    kind: "upgrade",
    row,
    item: itemAt(items, row.item),
    holders: row.equipped_in.map((holder) => itemAt(holders, holder)),
    moreThanOne: (copies.get(row.item) ?? row.count) > 1,
  }));
}

export function entriesFor(
  tab: InventoryTabKey,
  data: InventoryTab | null,
): InventoryEntry[] {
  if (!data) {
    return [];
  }
  const { items } = data;
  switch (tab) {
    case "parts":
      return data.parts.map((row) => ({
        kind: "part",
        row,
        item: itemAt(items, row.item),
        set: itemAt(items, row.set.item),
      }));
    case "sets":
      return data.sets.map((row) => ({
        kind: "set",
        row,
        item: itemAt(items, row.item),
        parts: row.components.map((component) => ({
          component,
          item: itemAt(items, component.item),
        })),
      }));
    case "mods":
      return upgradeEntries(data.mods, data);
    case "arcanes":
      return upgradeEntries(data.arcanes, data);
    case "relics":
      return data.relics.map((row) => ({
        kind: "relic",
        row,
        item: itemAt(items, row.item),
      }));
    case "misc":
      return data.misc.map((row) => ({
        kind: "misc",
        row,
        item: itemAt(items, row.item),
      }));
  }
}

export interface ArcaneCollectionEntry {
  row: ArcaneCollectionRow;
  item: ItemSummary;
  favourite: boolean;
}

export function arcaneCollectionEntries(
  data: InventoryTab,
): ArcaneCollectionEntry[] {
  const favourites = new Set(data.favourites);
  return data.arcane_collection.map((row) => ({
    row,
    item: itemAt(data.items, row.item),
    favourite: favourites.has(row.item),
  }));
}

export function missingCopies(row: ArcaneCollectionRow): string {
  return `${counted(row.remaining, "copy", "copies")} missing`;
}

export function entryKey(entry: InventoryEntry): string {
  switch (entry.kind) {
    case "upgrade":
      return `${entry.item.unique_name}-${entry.row.rank ?? "u"}`;
    case "misc":
      return entry.row.stars
        ? `${entry.item.unique_name}-${entry.row.stars.amber_filled}-${entry.row.stars.cyan_filled}`
        : entry.item.unique_name;
    default:
      return entry.item.unique_name;
  }
}

export function sellPlat(entry: InventoryEntry): number | null {
  switch (entry.kind) {
    case "relic":
    case "misc":
      return entry.row.plat;
    default:
      return entry.row.prices.sell;
  }
}

export function buyPlat(entry: InventoryEntry): number | null {
  switch (entry.kind) {
    case "relic":
    case "misc":
      return null;
    default:
      return entry.row.prices.buy;
  }
}

export function ducats(entry: InventoryEntry): number | null {
  switch (entry.kind) {
    case "part":
    case "misc":
      return entry.item.ducats;
    case "set":
      return entry.row.ducats;
    default:
      return null;
  }
}

export function rank(entry: InventoryEntry): number | null {
  return entry.kind === "upgrade" ? entry.row.rank : null;
}

export function refinement(entry: InventoryEntry): string | null {
  return entry.kind === "relic" ? entry.row.refinement : null;
}

export function completion(entry: InventoryEntry): number {
  switch (entry.kind) {
    case "part":
      return entry.row.set.complete ? 1 : 0;
    case "set":
      return entry.row.owned_parts / Math.max(entry.row.total_parts, 1);
    default:
      return 0;
  }
}

export function setComplete(entry: InventoryEntry): boolean | null {
  switch (entry.kind) {
    case "part":
      return entry.row.set.complete;
    case "set":
      return entry.row.complete;
    default:
      return null;
  }
}

export function crafted(entry: InventoryEntry): boolean {
  return (
    (entry.kind === "part" || entry.kind === "set") &&
    (entry.row.status.built || entry.row.status.mastered)
  );
}

export function vault(entry: InventoryEntry): VaultStatus | null {
  return entry.kind === "upgrade" || entry.kind === "misc"
    ? null
    : entry.item.vault;
}

function saleRow(entry: InventoryEntry): PartRow | SetRow | null {
  return entry.kind === "part" || entry.kind === "set" ? entry.row : null;
}

export const OVER_LISTED_LABEL = "Too many listed";

export function saleSafety(entry: InventoryEntry): SaleSafety | null {
  return saleRow(entry)?.sale ?? null;
}

export function listableCopies(entry: InventoryEntry): number {
  const state = saleSafety(entry)?.state;
  return state?.kind === "more_to_list" ? state.more : 0;
}

export function equippedIn(entry: InventoryEntry): ModHolder[] {
  return entry.kind === "upgrade" ? entry.holders : [];
}

export interface InventoryTotals {
  liquidationValue: number;
  ducats: number;
  unpriced: number;
}

function totals(
  entries: InventoryEntry[],
  value: (entry: InventoryEntry) => number | null,
  copies: (entry: InventoryEntry) => number,
): InventoryTotals {
  return entries.reduce(
    (total, entry) => {
      const worth = value(entry);
      return {
        liquidationValue: total.liquidationValue + (worth ?? 0),
        ducats: total.ducats + (ducats(entry) ?? 0) * copies(entry),
        unpriced: total.unpriced + (worth === null ? 1 : 0),
      };
    },
    { liquidationValue: 0, ducats: 0, unpriced: 0 },
  );
}

export function inventoryTotals(entries: InventoryEntry[]): InventoryTotals {
  return totals(
    entries,
    (entry) => entry.row.liquidation_value,
    (entry) => entry.row.count,
  );
}

export function listableTotals(entries: InventoryEntry[]): InventoryTotals {
  return totals(
    entries,
    (entry) => saleRow(entry)?.listable_value ?? null,
    listableCopies,
  );
}

export function entriesExceptSets(data: InventoryTab): InventoryEntry[] {
  return INVENTORY_TABS.filter((tab) => tab !== "sets").flatMap((tab) =>
    entriesFor(tab, data),
  );
}

export function hasOrder(
  entry: InventoryEntry,
  flags: InventoryFlags,
): boolean {
  const listed = (item: number) =>
    flags.selling.has(item) || flags.buying.has(item);
  return (
    listed(entry.row.item) ||
    (entry.kind === "part" && listed(entry.row.set.item))
  );
}

export function equippedLabel(holders: ModHolder[]): string | null {
  if (holders.length === 0) {
    return null;
  }
  const names = [...new Set(holders.map((holder) => holder.name))];
  const listedFirst = names.slice(0, 5);
  const rest = names.length - listedFirst.length;
  const listed = listedFirst.join(", ");
  return rest > 0 ? `${listed} and ${rest} more` : listed;
}
