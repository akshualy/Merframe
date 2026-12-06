import { Blocks, Download } from "lucide-react";
import { type ReactNode, useCallback, useMemo, useState } from "react";
import {
  ARCANE_STATUS_LABELS,
  ArcaneCollectionView,
} from "@/components/arcane-collection-view";
import { Amount, PlatinumAndDucats } from "@/components/currency";
import { Figure } from "@/components/figure";
import { LucideSlotGameIcon } from "@/components/game-icon";
import { InventoryTabView } from "@/components/inventory-tab-view";
import { OptionTabs, OptionTabsList } from "@/components/option-tabs";
import { Page, Section } from "@/components/page";
import { useSaleSafetySettings } from "@/components/sale-safety";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import { VosforPackRanking } from "@/components/vosfor-pack-ranking";
import { useAsyncData } from "@/hooks/use-async-data";
import { useInventoryView } from "@/hooks/use-inventory-view";
import { useTabParam } from "@/hooks/use-tab-param";
import { api, reportError } from "@/lib/bridge";
import { num } from "@/lib/format";
import {
  ducats,
  entriesExceptSets,
  INVENTORY_TABS,
  type InventoryTabKey,
  inventoryTotals,
  listableTotals,
} from "@/lib/inventory-entries";
import { notify } from "@/lib/toast";
import { usePreferencesStore } from "@/stores/preferences-store";
import type { ArcaneCollectionStatus, ArcanesTabView } from "@/types";

const LIQUIDATION_NOTE =
  "Copies beyond what a quarter of the last 30 days of trades could absorb count at the buy price, or nothing without a buyer";

const TABS: Record<InventoryTabKey, { label: string; icon: ReactNode }> = {
  parts: {
    label: "All Parts",
    icon: <LucideSlotGameIcon name="prime-parts" />,
  },
  relics: { label: "Relics", icon: <LucideSlotGameIcon name="relic" /> },
  mods: { label: "Mods", icon: <LucideSlotGameIcon name="mods" /> },
  arcanes: { label: "Arcanes", icon: <LucideSlotGameIcon name="arcane" /> },
  misc: { label: "Misc", icon: <LucideSlotGameIcon name="misc" /> },
  sets: { label: "Sets", icon: <Blocks /> },
};

const ARCANE_VIEWS: { value: ArcanesTabView; label: string }[] = [
  { value: "inventory", label: "Inventory" },
  { value: "collection", label: "Collection" },
  { value: "packs", label: "Vosfor Packs" },
];

export function InventoryPage() {
  const saleSafety = useSaleSafetySettings();
  const load = useCallback(() => api.inventoryTab(saleSafety), [saleSafety]);
  const { data, error, loading } = useAsyncData(
    `inventory_tab:${JSON.stringify(saleSafety)}`,
    load,
    ["inventoryUpdated", "pricesUpdated", "favouriteUpdated", "marketUpdated"],
  );
  const [exporting, setExporting] = useState(false);
  const [tab, setTab] = useTabParam<InventoryTabKey>("parts");
  const arcaneView = usePreferencesStore((state) => state.arcaneView);
  const setArcaneView = usePreferencesStore((state) => state.setArcaneView);

  const { entries, flags, filters, updateFilters, visible, listable } =
    useInventoryView(tab, data);
  const pageTotals = useMemo(
    () => (listable ? listableTotals(visible) : inventoryTotals(visible)),
    [visible, listable],
  );
  const pageScope = listable
    ? "Copies safe to list in the rows shown"
    : "Rows shown";
  const accountValue = useMemo(
    () =>
      data ? inventoryTotals(entriesExceptSets(data)).liquidationValue : 0,
    [data],
  );
  const arcaneData =
    tab === "arcanes" && arcaneView !== "inventory" ? data : null;
  const collected = useMemo(() => {
    const rows = data ? data.arcane_collection : [];
    const withStatus = (status: ArcaneCollectionStatus) =>
      rows.filter((row) => row.status === status).length;
    return {
      total: rows.length,
      maxed: withStatus("maxed"),
      canBeMaxed: withStatus("can_be_maxed"),
    };
  }, [data]);
  const showsDucats =
    tab !== "sets" && entries.some((entry) => ducats(entry) !== null);

  const handleExport = useCallback(async () => {
    setExporting(true);
    try {
      const dir = await api.exportBundle();
      if (dir) {
        notify.success("Exported", { description: dir });
      }
    } catch (error) {
      reportError(error);
    } finally {
      setExporting(false);
    }
  }, []);

  return (
    <Page
      title="Inventory"
      quote="inventory"
      actions={
        <Button variant="outline" onClick={handleExport} pending={exporting}>
          <Download className="size-4" />
          Export JSON
        </Button>
      }
      loading={loading && !data}
      error={error}
    >
      <Tabs className="gap-6" value={tab} onValueChange={setTab}>
        <div className="flex flex-wrap items-end justify-between gap-4">
          <OptionTabsList
            variant="page"
            options={INVENTORY_TABS.map((key) => ({
              value: key,
              label: `${TABS[key].label} (${num(data?.[key].length ?? 0)})`,
              icon: TABS[key].icon,
            }))}
          />
          <div className="flex flex-wrap items-center gap-x-6 gap-y-1">
            {arcaneData ? (
              <>
                <Figure
                  label={ARCANE_STATUS_LABELS.maxed}
                  value={`${num(collected.maxed)} of ${num(collected.total)}`}
                />
                <Figure
                  label={ARCANE_STATUS_LABELS.can_be_maxed}
                  title="Arcanes with enough copies to reach their max rank"
                  value={num(collected.canBeMaxed)}
                />
              </>
            ) : (
              <Figure
                label="This tab"
                title={`${pageScope}. ${LIQUIDATION_NOTE}`}
                value={
                  <PlatinumAndDucats
                    platinum={pageTotals.liquidationValue}
                    ducats={showsDucats ? pageTotals.ducats : null}
                  />
                }
              />
            )}
            <Figure
              label="Account"
              title={`Every tab but Sets, which holds the same parts. ${LIQUIDATION_NOTE}`}
              value={<Amount currency="platinum">{num(accountValue)}</Amount>}
            />
          </div>
        </div>

        <Section>
          <TabsContent value={tab} className="flex flex-col gap-3">
            {tab === "arcanes" && (
              <OptionTabs
                value={arcaneView}
                options={ARCANE_VIEWS}
                onChange={setArcaneView}
              />
            )}
            {arcaneData === null ? (
              <InventoryTabView
                key={tab}
                tab={tab}
                entryCount={entries.length}
                visible={visible}
                unpriced={pageTotals.unpriced}
                flags={flags}
                filters={filters}
                updateFilters={updateFilters}
              />
            ) : arcaneView === "packs" ? (
              <VosforPackRanking data={arcaneData} />
            ) : (
              <ArcaneCollectionView data={arcaneData} />
            )}
          </TabsContent>
        </Section>
      </Tabs>
    </Page>
  );
}
