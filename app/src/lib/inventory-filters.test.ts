import { describe, expect, it } from "vitest";
import {
  entriesExceptSets,
  entriesFor,
  equippedLabel,
  type InventoryEntry,
  inventoryFlags,
  inventoryTotals,
  vault,
} from "@/lib/inventory-entries";
import {
  compareEntries,
  descending,
  keeps,
  refinementsFor,
  sortEntries,
  type TabFilters,
  yesNoFiltersFor,
} from "@/lib/inventory-filters";
import type {
  InventoryTab,
  ItemSummary,
  MiscRow,
  ModHolder,
  ModRow,
  PartRow,
  RelicRow,
  SaleSafety,
} from "@/types";

const unreserved: SaleSafety = {
  reserved: 0,
  reserved_for: [],
  listed: null,
  listed_as_parts: 0,
  state: { kind: "more_to_list", more: 1 },
};

const filters: TabFilters = {
  search: "",
  ordering: "name",
  preferHighest: true,
  yesNo: {},
  minPlat: null,
  maxPlat: null,
  minDucats: null,
  maxDucats: null,
  refinement: null,
};

function summary(name: string, extra: Partial<ItemSummary> = {}): ItemSummary {
  return {
    unique_name: `/Lotus/${name.replaceAll(" ", "")}`,
    name,
    image_name: null,
    market_slug: name.toLowerCase().replaceAll(" ", "_"),
    prime: name.includes("Prime"),
    vault: null,
    ducats: null,
    ...extra,
  };
}

function part(
  name: string,
  extra: {
    plat?: number | null;
    ducats?: number | null;
    count?: number;
    safe?: number;
  } = {},
): InventoryEntry {
  const row: PartRow = {
    item: 0,
    count: extra.count ?? 1,
    prices: { sell: extra.plat ?? null, buy: null },
    liquidation_value: extra.plat ?? null,
    set: { item: 1, complete: false },
    status: { built: false, mastered: false },
    sale: {
      ...unreserved,
      state: { kind: "more_to_list", more: extra.safe ?? 1 },
    },
    listable_value: null,
  };
  return {
    kind: "part",
    row,
    item: summary(name, { ducats: extra.ducats ?? null }),
    set: summary("Set"),
  };
}

function set(name: string, owned: number, total: number): InventoryEntry {
  return {
    kind: "set",
    row: {
      item: 0,
      owned_parts: owned,
      total_parts: total,
      count: 0,
      complete: owned === total,
      status: { built: false, mastered: false },
      prices: { sell: null, buy: null },
      liquidation_value: null,
      ducats: null,
      components: [],
      sale: null,
      listable_value: null,
    },
    item: summary(name),
    parts: [],
  };
}

function relic(
  name: string,
  refinement: RelicRow["refinement"],
  count = 1,
): InventoryEntry {
  const row: RelicRow = {
    item: 0,
    tier: "Lith",
    refinement,
    count,
    plat: null,
    liquidation_value: null,
  };
  return { kind: "relic", row, item: summary(name, { vault: "vaulted" }) };
}

function holder(item_id: string, name: string): ModHolder {
  return {
    item_id,
    name,
    custom_name: null,
    image_name: null,
    rank: 30,
    takes_orokin_reactor: true,
    orokin_upgrade: false,
    exilus_adapter: false,
    configs: [0],
    forma: 0,
    archon_shards: 0,
  };
}

function modRow(
  item: number,
  rank: number | null,
  count: number,
  equipped_in: number[] = [],
): ModRow {
  return {
    item,
    count,
    rank,
    max_rank: 10,
    prices: { sell: 20, sell_max_rank: 90, is_floor: false, buy: null },
    liquidation_value: 20 * count,
    rarity: null,
    equipped_in,
  };
}

const misc: MiscRow = {
  item: 4,
  count: 1,
  plat: 3,
  liquidation_value: 3,
  market_subtype: null,
  stars: null,
};

const tab: InventoryTab = {
  items: [
    summary("Braton Prime Barrel", { vault: "available" }),
    summary("Braton Prime"),
    summary("Serration"),
    summary("Arcane Energize"),
    summary("Kavasa Prime Band", { vault: "vaulted" }),
  ],
  holders: [holder("a", "Trinity Prime"), holder("b", "Rhino")],
  favourites: [2],
  selling: [1],
  buying: [],
  parts: [
    {
      item: 0,
      count: 2,
      prices: { sell: 8, buy: 5 },
      liquidation_value: 16,
      set: { item: 1, complete: true },
      status: { built: true, mastered: false },
      sale: unreserved,
      listable_value: null,
    },
  ],
  mods: [modRow(2, 0, 1), modRow(2, 10, 1, [1, 0])],
  arcanes: [modRow(3, 0, 1)],
  arcane_collection: [],
  vosfor_packs: [],
  relics: [],
  misc: [misc],
  sets: [],
};

describe("yesNoFiltersFor", () => {
  it("set filters only on parts and sets", () => {
    const keys = (tab: "parts" | "relics") =>
      yesNoFiltersFor(tab).map((group) => group.key);
    expect(keys("parts")).toContain("fullSet");
    expect(keys("relics")).not.toContain("fullSet");
  });

  it("vaulted on relics, ranked on mods", () => {
    expect(yesNoFiltersFor("relics").map((g) => g.key)).toContain("vaulted");
    expect(yesNoFiltersFor("mods").map((g) => g.key)).toContain("ranked");
    expect(yesNoFiltersFor("misc").map((g) => g.key)).not.toContain("ranked");
  });
});

describe("refinementsFor", () => {
  it("relics list the four refinements", () => {
    expect(refinementsFor("relics")).toEqual([
      "Intact",
      "Exceptional",
      "Flawless",
      "Radiant",
    ]);
  });

  it("nothing on other tabs", () => {
    expect(refinementsFor("parts")).toEqual([]);
  });
});

describe("descending", () => {
  it("name prefers A to Z", () => {
    expect(descending(filters)).toBe(false);
  });

  it("values prefer highest first", () => {
    expect(descending({ ...filters, ordering: "plat" })).toBe(true);
    expect(
      descending({ ...filters, ordering: "plat", preferHighest: false }),
    ).toBe(false);
  });
});

describe("entriesFor", () => {
  it("joins each row with its item and its set", () => {
    const [barrel] = entriesFor("parts", tab);
    expect(barrel?.item.name).toBe("Braton Prime Barrel");
    expect(barrel?.kind === "part" && barrel.set.name).toBe("Braton Prime");
  });

  it("counts a mod across its ranks", () => {
    const mods = entriesFor("mods", tab);
    expect(mods).toHaveLength(2);
    expect(mods.every((entry) => entry.kind === "upgrade")).toBe(true);
    expect(
      mods.map((entry) => entry.kind === "upgrade" && entry.moreThanOne),
    ).toEqual([true, true]);
    const [arcane] = entriesFor("arcanes", tab);
    expect(arcane?.kind === "upgrade" && arcane.moreThanOne).toBe(false);
  });

  it("nothing without data", () => {
    expect(entriesFor("misc", null)).toEqual([]);
  });
});

describe("keeps", () => {
  const flags = inventoryFlags(tab);

  it("searches the set name of a part", () => {
    const [barrel] = entriesFor("parts", tab);
    if (!barrel) {
      throw new Error("no part");
    }
    expect(keeps(barrel, { ...filters, search: "braton prime" }, flags)).toBe(
      true,
    );
    expect(keeps(barrel, { ...filters, search: "lato" }, flags)).toBe(false);
  });

  it("reads favourites and orders from the item sets", () => {
    const [serration] = entriesFor("mods", tab);
    const [barrel] = entriesFor("parts", tab);
    if (!serration || !barrel) {
      throw new Error("no rows");
    }
    const favourite = { ...filters, yesNo: { favourite: "yes" as const } };
    expect(keeps(serration, favourite, flags)).toBe(true);
    expect(keeps(barrel, favourite, flags)).toBe(false);
    const ordered = { ...filters, yesNo: { orderPlaced: "yes" as const } };
    expect(keeps(barrel, ordered, flags)).toBe(true);
    const unordered = { ...filters, yesNo: { orderPlaced: "no" as const } };
    expect(keeps(barrel, unordered, flags)).toBe(false);
    expect(keeps(serration, unordered, flags)).toBe(true);
  });

  it("bounds are inclusive on the price the card shows", () => {
    const barrel = part("Braton Prime Barrel", { plat: 9.6, ducats: 45 });
    const kept = (bounds: Partial<TabFilters>) =>
      keeps(barrel, { ...filters, ...bounds }, flags);

    expect(kept({ minPlat: 10, maxPlat: 10 })).toBe(true);
    expect(kept({ minPlat: 11 })).toBe(false);
    expect(kept({ maxPlat: 9 })).toBe(false);
    expect(kept({ minDucats: 45, maxDucats: 45 })).toBe(true);
    expect(kept({ minPlat: 10, maxDucats: 44 })).toBe(false);
  });

  it("a bound drops items without a price or Ducats", () => {
    const unpriced = part("Forma Blueprint");
    const noDucats = set("Braton Set", 1, 2);

    expect(keeps(unpriced, filters, flags)).toBe(true);
    expect(keeps(unpriced, { ...filters, maxPlat: 10 }, flags)).toBe(false);
    expect(keeps(noDucats, { ...filters, maxDucats: 50 }, flags)).toBe(false);
  });

  it("filters crafted parts and full sets", () => {
    const [barrel] = entriesFor("parts", tab);
    if (!barrel) {
      throw new Error("no part");
    }
    const yes = { itemOwned: "yes" as const, fullSet: "yes" as const };
    expect(keeps(barrel, { ...filters, yesNo: yes }, flags)).toBe(true);
  });
});

describe("inventoryTotals", () => {
  it("sums liquidation value without Sets", () => {
    const priced: InventoryTab = {
      ...tab,
      items: tab.items.map((item, index) =>
        index === 0 ? { ...item, ducats: 45 } : item,
      ),
      relics: [
        {
          item: 0,
          tier: "Lith",
          refinement: "Intact",
          count: 1,
          plat: null,
          liquidation_value: null,
        },
      ],
      sets: [
        {
          item: 1,
          owned_parts: 1,
          total_parts: 1,
          count: 1,
          complete: true,
          status: { built: false, mastered: false },
          prices: { sell: 100, buy: null },
          liquidation_value: 100,
          ducats: 45,
          components: [],
          sale: null,
          listable_value: null,
        },
      ],
    };
    expect(inventoryTotals(entriesExceptSets(priced))).toEqual({
      liquidationValue: 79,
      ducats: 90,
      unpriced: 1,
    });
  });
});

describe("vault", () => {
  it("only parts, sets and relics show a vault state", () => {
    const [kavasa] = entriesFor("misc", tab);
    const [barrel] = entriesFor("parts", tab);
    if (!kavasa || !barrel) {
      throw new Error("no rows");
    }
    expect(vault(kavasa)).toBeNull();
    expect(vault(barrel)).toBe("available");
  });
});

describe("sortEntries", () => {
  it("orders names like localeCompare", () => {
    const names = [
      "zeta",
      "\u00c1mbar",
      "alpha",
      "Alpha",
      "beta",
      "\u00c9clair",
      "Beta",
    ];
    const sorted = sortEntries(
      names.map((name) => part(name, { plat: 1, ducats: 1 })),
      "name",
      false,
      "parts",
      false,
    ).map((entry) => entry.item.name);
    expect(sorted).toEqual([...names].sort((a, b) => a.localeCompare(b)));
  });
});

describe("compareEntries", () => {
  const alternox = part("Alternox Prime Blueprint", {
    plat: 168.25,
    ducats: 100,
  });
  const kompressa = part("Kompressa Prime Receiver", { plat: 25, ducats: 45 });
  const unpriced = part("Forma Blueprint", { plat: null, ducats: 15 });

  it("name ascending", () => {
    expect(
      compareEntries(alternox, kompressa, "name", false, "parts", false),
    ).toBeLessThan(0);
  });

  it("plat descending", () => {
    expect(
      compareEntries(alternox, kompressa, "plat", true, "parts", false),
    ).toBeLessThan(0);
  });

  it("ducats per plat treats unpriced parts as nearly free", () => {
    expect(
      compareEntries(unpriced, alternox, "ducatsPerPlat", true, "parts", false),
    ).toBeLessThan(0);
  });

  it("set progress sorts sets by completion and parts by name", () => {
    const half = set("Kompressa Prime Set", 1, 2);
    const full = set("Alternox Prime Set", 2, 2);
    expect(
      compareEntries(half, full, "setProgress", true, "sets", false),
    ).toBeGreaterThan(0);
    expect(
      compareEntries(half, full, "setProgress", false, "parts", false),
    ).toBeGreaterThan(0);
  });

  it("refinement follows the refinement order", () => {
    const intact = relic("Lith G12", "Intact");
    const radiant = relic("Lith G12", "Radiant");
    expect(
      compareEntries(intact, radiant, "refinement", false, "relics", false),
    ).toBeLessThan(0);
  });

  it("ties break on the name", () => {
    const a = relic("Axi A20", "Intact", 6);
    const b = relic("Lith B11", "Intact", 6);
    expect(compareEntries(a, b, "count", true, "relics", false)).toBeLessThan(
      0,
    );
  });

  it("count under the safe to list filter", () => {
    const many = part("Alternox Prime Blueprint", { count: 5, safe: 1 });
    const few = part("Kompressa Prime Receiver", { count: 2, safe: 2 });
    expect(
      compareEntries(many, few, "count", true, "parts", false),
    ).toBeLessThan(0);
    expect(
      compareEntries(few, many, "count", true, "parts", true),
    ).toBeLessThan(0);
  });
});

describe("equipped holders", () => {
  it("joins holders and filters on them", () => {
    const [spare, equipped] = entriesFor("mods", tab);
    if (!spare || !equipped) {
      throw new Error("no mods");
    }
    const flags = inventoryFlags(tab);
    const inLoadout = { ...filters, yesNo: { equipped: "yes" as const } };
    expect(keeps(spare, inLoadout, flags)).toBe(false);
    expect(keeps(equipped, inLoadout, flags)).toBe(true);
    expect(equipped.kind === "upgrade" && equippedLabel(equipped.holders)).toBe(
      "Rhino, Trinity Prime",
    );
  });

  it("lists five names and counts the rest", () => {
    const many = ["A", "B", "C", "D", "E", "F", "G"].map((name) =>
      holder(name, name),
    );
    expect(equippedLabel(many)).toBe("A, B, C, D, E and 2 more");
    expect(equippedLabel([])).toBeNull();
  });
});
