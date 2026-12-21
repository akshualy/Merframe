import { TriangleAlert } from "lucide-react";
import { useCallback, useMemo, useState } from "react";
import { DataTable, type DataTableColumn } from "@/components/data-table";
import { FilterGrid } from "@/components/filter-grid";
import { FilterSelect } from "@/components/filter-select";
import { ItemImage } from "@/components/item-image";
import {
  type ListedSaleSafetyKind,
  SALE_SAFETY_FILTERS,
  SaleSafetyTooltip,
} from "@/components/sale-safety";
import { Badge } from "@/components/ui/badge";
import { Dash } from "@/components/ui/dash";
import {
  DropdownMenuItem,
  DropdownMenuSeparator,
} from "@/components/ui/dropdown-menu";
import { useFilters } from "@/hooks/use-filters";
import { itemAt } from "@/lib/arrays";
import { api, MARKET_ORDER_MAX_QUANTITY } from "@/lib/bridge";
import type { FilterOption } from "@/lib/filters";
import { dateTime, num } from "@/lib/format";
import { cn } from "@/lib/utils";
import { useSettings } from "@/stores/app-store";
import type {
  ItemSummary,
  MarketCategory,
  MarketOrders,
  OrderPatch,
  OrderRow,
  OrderType,
  Pricing,
} from "@/types";
import {
  ListingToolbar,
  RowActions,
  type RunMarketAction,
  VisibleBadge,
} from "./listing-controls";
import {
  type OrderBulkAction,
  OrderBulkDialog,
  OrderBulkMenu,
} from "./order-bulk-dialog";

const CATEGORIES: { value: MarketCategory; label: string }[] = [
  { value: "parts", label: "Parts" },
  { value: "relics", label: "Relics" },
  { value: "mods", label: "Mods" },
  { value: "arcanes", label: "Arcanes" },
  { value: "sets", label: "Sets" },
  { value: "misc", label: "Misc" },
];

const SIDES: { value: OrderType; label: string }[] = [
  { value: "sell", label: "Sell" },
  { value: "buy", label: "Buy" },
];

type OrderStock = "missing" | "stocked" | ListedSaleSafetyKind;

const STOCK: FilterOption<OrderStock>[] = [
  { value: "missing", label: "Missing items" },
  { value: "stocked", label: "Fully stocked" },
  ...SALE_SAFETY_FILTERS,
];

function stockMatches(order: OrderRow, stock: OrderStock): boolean {
  switch (stock) {
    case "missing":
      return order.show_warning;
    case "stocked":
      return !order.show_warning;
    default:
      return order.sale?.state.kind === stock;
  }
}

const PRICING_MARKS: Record<Pricing, { label: string; tone: string }> = {
  overpriced: { label: "Overpriced", tone: "text-warning" },
  underpriced: { label: "Underpriced", tone: "text-vaulted" },
};

const PRICING: FilterOption<Pricing>[] = (
  Object.keys(PRICING_MARKS) as Pricing[]
).map((value) => ({ value, label: PRICING_MARKS[value].label }));

interface OrderFilters {
  category: MarketCategory | null;
  side: OrderType | null;
  stock: OrderStock | null;
  pricing: Pricing | null;
}

interface ListedOrder {
  order: OrderRow;
  item: ItemSummary;
}

const PRICING_COLUMN: DataTableColumn<ListedOrder> = {
  id: "pricing",
  accessorFn: ({ order }) => order.pricing,
  header: "Pricing",
  cell: ({ row }) => {
    const { pricing } = row.original.order;
    if (pricing === null) {
      return <Dash />;
    }

    const mark = PRICING_MARKS[pricing];
    return <span className={cn("font-medium", mark.tone)}>{mark.label}</span>;
  },
};

function detail(order: OrderRow) {
  if (order.rank !== null) {
    return `rank ${order.rank}`;
  }
  return order.subtype;
}

export function OrdersTable({
  orders,
  onCompare,
  onRefresh,
  onSetVisibility,
  runMarketAction,
}: {
  orders: MarketOrders;
  onCompare: (slug: string, side: OrderType, rank: number | null) => void;
  onRefresh: () => void;
  onSetVisibility: (visible: boolean) => void;
  runMarketAction: RunMarketAction;
}) {
  const { items, rows } = orders;
  const priceCheck = useSettings().market_price_check;
  const [bulk, setBulk] = useState<OrderBulkAction>("amount");
  const [confirming, setConfirming] = useState(false);
  const filters = useFilters<OrderFilters>({
    category: null,
    side: null,
    stock: null,
    pricing: null,
  });
  const { category, side, stock, pricing } = filters.values;

  const entries = useMemo(
    () => rows.map((order) => ({ order, item: itemAt(items, order.item) })),
    [items, rows],
  );

  const filteredEntries = useMemo(
    () =>
      entries.filter(({ order }) => {
        if (category && order.category !== category) {
          return false;
        }
        if (side && order.order_type !== side) {
          return false;
        }
        if (stock && !stockMatches(order, stock)) {
          return false;
        }
        if (pricing && order.pricing !== pricing) {
          return false;
        }
        return true;
      }),
    [entries, category, side, stock, pricing],
  );

  const columns = useMemo<DataTableColumn<ListedOrder>[]>(
    () => [
      {
        id: "order_type",
        accessorFn: ({ order }) => order.order_type,
        header: "Side",
        cell: ({ row }) => {
          const side = row.original.order.order_type;
          return (
            <Badge variant={side === "sell" ? "default" : "secondary"}>
              {side}
            </Badge>
          );
        },
      },
      {
        id: "name",
        accessorFn: ({ item }) => item.name,
        header: "Item",
        enableHiding: false,
        meta: { wrap: true },
        cell: ({ row }) => {
          const { order, item } = row.original;
          return (
            <>
              <ItemImage
                imageName={item.image_name}
                size={24}
                alt={item.name}
              />
              <span className="font-medium">{item.name}</span>
              {detail(order) && <Badge variant="muted">{detail(order)}</Badge>}
            </>
          );
        },
      },
      {
        id: "category",
        accessorFn: ({ order }) => order.category,
        header: "Group",
        cell: ({ row }) => (
          <span className="text-muted-foreground">
            {row.original.order.category}
          </span>
        ),
      },
      {
        id: "platinum",
        accessorFn: ({ order }) => order.platinum,
        header: "Plat",
        meta: { numeric: true },
        cell: ({ row }) => (
          <span className="text-primary font-bold">
            {num(row.original.order.platinum)}
          </span>
        ),
      },
      {
        id: "lowest",
        accessorFn: ({ order }) => order.lowest?.plat ?? null,
        header: "Lowest",
        meta: { numeric: true, label: "Lowest price" },
        cell: ({ row }) => {
          const { lowest } = row.original.order;
          return lowest === null ? (
            <Dash />
          ) : (
            <span>
              {num(lowest.plat)}
              {lowest.from === "rank_zero" ? "+" : ""}
            </span>
          );
        },
      },
      ...(priceCheck ? [PRICING_COLUMN] : []),
      {
        id: "quantity",
        accessorFn: ({ order }) => order.quantity,
        header: "Qty",
        meta: { numeric: true, label: "Quantity" },
        cell: ({ row }) => num(row.original.order.quantity),
      },
      {
        id: "owned",
        accessorFn: ({ order }) => order.owned,
        header: "Owned",
        meta: { numeric: true },
        cell: ({ row }) => {
          const { owned, show_warning, sale } = row.original.order;
          const value =
            show_warning || sale?.state.kind === "over_listed" ? (
              <Badge variant="warning">
                <TriangleAlert />
                {num(owned)}
              </Badge>
            ) : (
              num(owned)
            );
          return sale ? (
            <SaleSafetyTooltip safety={sale}>{value}</SaleSafetyTooltip>
          ) : (
            value
          );
        },
      },
      {
        id: "visible",
        accessorFn: ({ order }) => order.visible,
        header: "Visible",
        cell: ({ row }) => (
          <VisibleBadge visible={row.original.order.visible} />
        ),
      },
      {
        id: "updated_at",
        accessorFn: ({ order }) => order.updated_at,
        header: "Updated",
        cell: ({ row }) => dateTime(row.original.order.updated_at),
      },
      {
        id: "actions",
        header: "",
        enableSorting: false,
        enableHiding: false,
        cell: ({ row }) => {
          const { order, item } = row.original;
          const slug = item.market_slug;
          const priceToMatch = priceCheck ? order.price_to_match : null;
          const updateOrder = (patch: OrderPatch, message: string) =>
            runMarketAction(
              api.marketUpdateOrder(order.id, patch),
              message,
              "published",
            );

          return (
            <RowActions label="Order actions">
              {slug && (
                <DropdownMenuItem
                  onSelect={() => onCompare(slug, order.order_type, order.rank)}
                >
                  Compare on the market
                </DropdownMenuItem>
              )}
              {order.show_warning && (
                <DropdownMenuItem
                  onSelect={() =>
                    runMarketAction(
                      api.marketRepairOrder(order.id, "amount"),
                      "Listing matched to the inventory",
                      "published",
                    )
                  }
                >
                  Fix the missing items
                </DropdownMenuItem>
              )}
              <DropdownMenuSeparator />
              {priceToMatch !== null && (
                <DropdownMenuItem
                  onSelect={() =>
                    runMarketAction(
                      api.marketRepairOrder(order.id, "price"),
                      "Price set to the lowest",
                      "published",
                    )
                  }
                >
                  Set price to the lowest ({num(priceToMatch)})
                </DropdownMenuItem>
              )}
              <DropdownMenuItem
                onSelect={() =>
                  updateOrder(
                    { platinum: Math.max(1, order.platinum - 1) },
                    "Price lowered by 1",
                  )
                }
              >
                Lower price by 1
              </DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() =>
                  updateOrder(
                    { visible: !order.visible },
                    order.visible ? "Order hidden" : "Order shown",
                  )
                }
              >
                {order.visible ? "Hide order" : "Show order"}
              </DropdownMenuItem>
              <DropdownMenuItem
                disabled={order.quantity >= MARKET_ORDER_MAX_QUANTITY}
                onSelect={() =>
                  updateOrder(
                    { quantity: order.quantity + 1 },
                    "Quantity raised by 1",
                  )
                }
              >
                Raise quantity by 1
              </DropdownMenuItem>
              <DropdownMenuItem
                onSelect={() =>
                  runMarketAction(
                    api.marketCloseOrder(order.id, 1),
                    "Order closed for one unit",
                  )
                }
              >
                {order.order_type === "sell"
                  ? "Mark one as sold"
                  : "Mark one as bought"}
              </DropdownMenuItem>
              <DropdownMenuSeparator />
              <DropdownMenuItem
                variant="destructive"
                onSelect={() =>
                  runMarketAction(
                    api.marketDeleteOrder(order.id),
                    "Order deleted",
                  )
                }
              >
                Delete order
              </DropdownMenuItem>
            </RowActions>
          );
        },
      },
    ],
    [onCompare, priceCheck, runMarketAction],
  );

  const bulkCounts: Record<OrderBulkAction, number> = {
    amount: rows.filter((row) => row.show_warning).length,
    price: rows.filter((row) => row.price_to_match !== null).length,
    underpriced: rows.filter((row) => row.pricing === "underpriced").length,
    amount_and_price: rows.filter(
      (row) => row.show_warning || row.price_to_match !== null,
    ).length,
    remove: rows.length,
  };

  const openBulk = useCallback((action: OrderBulkAction) => {
    setBulk(action);
    setConfirming(true);
  }, []);

  const closeBulk = useCallback(() => setConfirming(false), []);

  return (
    <>
      <OrderBulkDialog
        action={bulk}
        count={bulkCounts[bulk]}
        open={confirming}
        onClose={closeBulk}
        runMarketAction={runMarketAction}
      />
      <DataTable
        tableId="marketOrders"
        columns={columns}
        data={filteredEntries}
        resetKey={JSON.stringify([category, side, stock, pricing])}
        searchPlaceholder="Filter orders"
        searchValue={({ item }) => item.name}
        initialSorting={[{ id: "updated_at", desc: true }]}
        rowKey={({ order }) => order.id}
        emptyMessage="No order matches these filters."
        toolbar={
          <ListingToolbar
            noun="orders"
            empty={rows.length === 0}
            onSetVisibility={onSetVisibility}
            onRefresh={onRefresh}
          >
            <OrderBulkMenu
              counts={bulkCounts}
              priceCheck={priceCheck}
              onSelect={openBulk}
            />
          </ListingToolbar>
        }
        filters={
          <FilterGrid activeFilters={filters.active} onClear={filters.clear}>
            <FilterSelect
              label="Group"
              value={category}
              options={CATEGORIES}
              onChange={(value) => filters.set("category", value)}
            />
            <FilterSelect
              label="Side"
              value={side}
              options={SIDES}
              onChange={(value) => filters.set("side", value)}
            />
            <FilterSelect
              label="Stock"
              value={stock}
              options={STOCK}
              onChange={(value) => filters.set("stock", value)}
            />
            {priceCheck && (
              <FilterSelect
                label="Pricing"
                value={pricing}
                options={PRICING}
                onChange={(value) => filters.set("pricing", value)}
              />
            )}
          </FilterGrid>
        }
      />
    </>
  );
}
