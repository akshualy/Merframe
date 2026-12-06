import { Eye, EyeOff } from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import { DataTable } from "@/components/data-table";
import { FilterField, FilterGrid } from "@/components/filter-grid";
import { FilterSelect } from "@/components/filter-select";
import { GoodRollAttribution } from "@/components/good-roll";
import { prefetchImages } from "@/components/item-image";
import { OptionTabsList } from "@/components/option-tabs";
import { EmptyPanel, Page, Section } from "@/components/page";
import { Input } from "@/components/ui/input";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import { useAsyncData } from "@/hooks/use-async-data";
import { useFilters } from "@/hooks/use-filters";
import { useTabParam } from "@/hooks/use-tab-param";
import { api } from "@/lib/bridge";
import {
  failsYesNo,
  plainOptions,
  type YesNo,
  yesNoOptions,
} from "@/lib/filters";
import { num } from "@/lib/format";
import { attributeLabel } from "@/lib/rivens";
import type { RivenRow } from "@/types";
import { rivenColumns } from "./columns";
import { RivenDetails } from "./details";
import { RivenListingDialog } from "./listing-dialog";
import { VeiledChallenge } from "./veiled";

interface RivenStashFilters {
  weaponClass: string | null;
  listed: YesNo | null;
  rerolled: YesNo | null;
  trashPriceUnder: string | null;
}

const NO_STASH_FILTERS: RivenStashFilters = {
  weaponClass: null,
  listed: null,
  rerolled: null,
  trashPriceUnder: null,
};

const LISTED_OPTIONS = yesNoOptions("Listed", "Not listed");
const REROLLED_OPTIONS = yesNoOptions("Rerolled", "Not rerolled");

export function RivensPage() {
  const { data, error, loading } = useAsyncData("rivens_tab", api.rivensTab, [
    "inventoryUpdated",
    "pricesUpdated",
    "rivenDataUpdated",
    "marketUpdated",
  ]);
  const [tab, setTab] = useTabParam<"unveiled" | "veiled">("unveiled");
  const [listing, setListing] = useState<RivenRow | null>(null);
  const filters = useFilters(NO_STASH_FILTERS);
  const { weaponClass, listed, rerolled, trashPriceUnder } = filters.values;

  useEffect(() => {
    if (!data) {
      return;
    }
    prefetchImages([
      ...data.unveiled.map((row) => row.image_name),
      ...data.veiled.flatMap((group) =>
        group.rivens.map((riven) => riven.image_name),
      ),
    ]);
  }, [data]);

  const classes = useMemo(() => {
    const found = new Set<string>();
    for (const row of data?.unveiled ?? []) {
      if (row.weapon_class) {
        found.add(row.weapon_class);
      }
    }
    return [...found].sort();
  }, [data?.unveiled]);

  const unveiled = useMemo(
    () =>
      (data?.unveiled ?? []).filter(
        (row) =>
          (weaponClass === null || row.weapon_class === weaponClass) &&
          (listed === null || !failsYesNo(listed, row.listed_in_wfm)) &&
          (rerolled === null || !failsYesNo(rerolled, row.rerolls > 0)) &&
          (trashPriceUnder === null ||
            (row.trash_price !== null &&
              row.trash_price < Number(trashPriceUnder))),
      ),
    [data?.unveiled, weaponClass, listed, rerolled, trashPriceUnder],
  );

  const veiledCount = (data?.veiled ?? []).reduce(
    (total, group) => total + group.count,
    0,
  );

  const columns = useMemo(() => rivenColumns(setListing), []);
  const handleCloseListing = useCallback(() => setListing(null), []);

  return (
    <Page
      title="Riven Explorer"
      quote="rivens"
      loading={loading && !data}
      error={error}
    >
      <Tabs className="gap-6" value={tab} onValueChange={setTab}>
        <OptionTabsList
          variant="page"
          options={[
            {
              value: "unveiled",
              label: `Unveiled (${num(data?.unveiled.length ?? 0)})`,
              icon: <Eye />,
            },
            {
              value: "veiled",
              label: `Veiled (${num(veiledCount)})`,
              icon: <EyeOff />,
            },
          ]}
        />
        <Section>
          <TabsContent value="unveiled">
            <DataTable
              tableId="rivens"
              columns={columns}
              data={unveiled}
              resetKey={JSON.stringify(filters.values)}
              searchPlaceholder="Filter rivens"
              searchValue={(row) =>
                [
                  row.weapon,
                  row.name ?? "",
                  ...row.attributes.map(attributeLabel),
                ].join(" ")
              }
              initialSorting={[{ id: "grade", desc: true }]}
              rowKey={(row) => row.item_id}
              filters={
                <FilterGrid
                  activeFilters={filters.active}
                  onClear={filters.clear}
                >
                  {classes.length > 1 && (
                    <FilterSelect
                      label="Weapon class"
                      value={weaponClass}
                      options={plainOptions(classes)}
                      onChange={(value) => filters.set("weaponClass", value)}
                    />
                  )}
                  <FilterSelect
                    label="Listed on warframe.market"
                    value={listed}
                    options={LISTED_OPTIONS}
                    onChange={(value) => filters.set("listed", value)}
                  />
                  <FilterSelect
                    label="Rerolled"
                    value={rerolled}
                    options={REROLLED_OPTIONS}
                    onChange={(value) => filters.set("rerolled", value)}
                  />
                  <FilterField label="Trash price under">
                    <Input
                      type="number"
                      min={1}
                      aria-label="Trash price under, in Platinum"
                      placeholder="Any"
                      value={trashPriceUnder ?? ""}
                      onChange={(event) =>
                        filters.set(
                          "trashPriceUnder",
                          event.target.value || null,
                        )
                      }
                      className="h-8 text-xs md:text-xs"
                    />
                  </FilterField>
                </FilterGrid>
              }
              renderSubRow={(row) => <RivenDetails riven={row} />}
            />
            <GoodRollAttribution attribution={data?.attribution ?? null} />
          </TabsContent>
          <TabsContent value="veiled">
            {data && data.veiled.length > 0 ? (
              <div className="flex flex-col gap-3">
                {data.veiled.map((group) => (
                  <VeiledChallenge key={group.challenge_id} group={group} />
                ))}
              </div>
            ) : (
              <EmptyPanel>No veiled rivens in the inventory.</EmptyPanel>
            )}
          </TabsContent>
        </Section>
      </Tabs>

      {listing && (
        <RivenListingDialog
          key={listing.item_id}
          riven={listing}
          onClose={handleCloseListing}
        />
      )}
    </Page>
  );
}
