import { ArrowRight } from "lucide-react";
import { useMemo } from "react";
import {
  DataTable,
  type DataTableColumn,
  sortedLastWhenUnknown,
} from "@/components/data-table";
import { Figure } from "@/components/figure";
import { FilterGrid } from "@/components/filter-grid";
import { FilterSelect } from "@/components/filter-select";
import { Section, Surface } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Dash } from "@/components/ui/dash";
import { useFilters } from "@/hooks/use-filters";
import { type FilterOption, NO_FILTER_MATCHES } from "@/lib/filters";
import { counted, num } from "@/lib/format";
import type {
  StarChartNodeRequirement,
  StarChartNodeState,
  StarChartOpenNode,
  StarChartOverview,
  StarChartRouteFilter,
} from "@/types";

export type StarChartNodeGoal = "steel_path_unlock" | StarChartRouteFilter;

interface StarChartNodeEntry extends StarChartOpenNode {
  region: string;
}

const GOALS: (FilterOption<StarChartNodeGoal> & {
  counts: (node: StarChartOpenNode) => boolean;
})[] = [
  {
    value: "steel_path_unlock",
    label: "Steel Path unlock",
    counts: (node) => node.unlocks_steel_path,
  },
  { value: "mastery", label: "Mastery", counts: (node) => node.xp > 0 },
  {
    value: "steel_path_mastery",
    label: "Steel Path mastery",
    counts: (node) => node.steel_path_xp > 0,
  },
];

const STATE_ORDER: StarChartNodeState[] = ["clear_next", "blocked", "played"];

const STATE_BADGES: Record<
  StarChartNodeState,
  { label: string; variant: "default" | "muted" | "secondary" }
> = {
  clear_next: { label: "Clear now", variant: "default" },
  blocked: { label: "Blocked", variant: "muted" },
  played: { label: "Cleared", variant: "secondary" },
};

const STATE_OPTIONS: FilterOption<StarChartNodeState>[] = STATE_ORDER.map(
  (value) => ({ value, label: STATE_BADGES[value].label }),
);

function countsFor(goal: StarChartNodeGoal, node: StarChartOpenNode): boolean {
  return GOALS.some((option) => option.value === goal && option.counts(node));
}

function steelPathHint(unlocked: boolean, nodesLeft: number): string {
  if (unlocked) {
    return "Toggle it on the right side of the star chart.";
  }
  return nodesLeft === 0
    ? "Every node is cleared. Talk to Teshin in a Relay to unlock it."
    : 'You can filter for required nodes in "Nodes left". Then talk to Teshin in a Relay.';
}

function requirementLabel(requirement: StarChartNodeRequirement): string {
  if ("mastery_rank" in requirement) {
    return `Mastery Rank ${requirement.mastery_rank}`;
  }

  if ("quest" in requirement) {
    return `the quest ${requirement.quest}`;
  }

  return `${num(requirement.entry_fee.count)} ${requirement.entry_fee.name}`;
}

function needs(node: StarChartOpenNode): string[] {
  const unlocker = node.clear_first.at(-1);
  return [
    ...(unlocker ? [`${unlocker} cleared`] : []),
    ...node.requirements.map(requirementLabel),
  ];
}

const NODE_COLUMNS: DataTableColumn<StarChartNodeEntry>[] = [
  {
    accessorKey: "name",
    header: "Node",
    enableHiding: false,
    cell: ({ row }) => <span className="font-medium">{row.original.name}</span>,
  },
  { accessorKey: "region", header: "Region" },
  {
    id: "mission",
    header: "Mission",
    accessorFn: (node) => node.mission ?? "Junction",
  },
  {
    id: "state",
    header: "Status",
    accessorFn: (node) => STATE_ORDER.indexOf(node.state),
    cell: ({ row }) => (
      <Badge variant={STATE_BADGES[row.original.state].variant}>
        {STATE_BADGES[row.original.state].label}
      </Badge>
    ),
  },
  {
    id: "needs",
    header: "Needs",
    enableSorting: false,
    meta: { wrap: true },
    cell: ({ row }) => {
      const needed = needs(row.original);
      return needed.length > 0 ? (
        <span className="text-muted-foreground">{needed.join(", ")}</span>
      ) : (
        <Dash />
      );
    },
  },
  sortedLastWhenUnknown(
    "xp",
    "XP",
    (node) => node.xp || null,
    (xp) => `+${num(xp)}`,
  ),
  sortedLastWhenUnknown(
    "steel_path_xp",
    "Steel Path XP",
    (node) => node.steel_path_xp || null,
    (xp) => `+${num(xp)}`,
  ),
];

function StarChartFigures({ overview }: { overview: StarChartOverview }) {
  const nodes = overview.regions.flatMap((region) => region.nodes);
  const unlockNodes = nodes.filter((node) =>
    countsFor("steel_path_unlock", node),
  ).length;
  const masteryNodes = nodes.filter((node) => countsFor("mastery", node));
  const steelPathMasteryNodes = nodes.filter((node) =>
    countsFor("steel_path_mastery", node),
  );
  const xp = masteryNodes.reduce((sum, node) => sum + node.xp, 0);
  const steelPathXp = steelPathMasteryNodes.reduce(
    (sum, node) => sum + node.steel_path_xp,
    0,
  );

  return (
    <Surface className="grid gap-x-8 gap-y-4 px-6 py-4 @lg:grid-cols-2 @4xl:grid-cols-4">
      <Figure
        className="text-lg"
        label="Arbitrations"
        value={overview.arbitrations_unlocked ? "Unlocked" : "Locked"}
        title={
          overview.arbitrations_unlocked
            ? "Find the current one in the Alerts panel."
            : "Unlocks with the task of the Eris Junction on Pluto: equip a Focus Lens."
        }
      />
      <Figure
        className="text-lg"
        label="Steel Path"
        value={
          overview.steel_path_unlocked
            ? "Unlocked"
            : `${counted(unlockNodes, "node")} left`
        }
        title={steelPathHint(overview.steel_path_unlocked, unlockNodes)}
      />
      <Figure
        className="text-lg"
        label="Mastery"
        value={`${counted(masteryNodes.length, "node")}, +${num(xp)} XP`}
        title="Junctions included"
      />
      <Figure
        className="text-lg"
        label="Steel Path mastery"
        value={`${counted(steelPathMasteryNodes.length, "node")}, +${num(steelPathXp)} XP`}
        title="Junctions included"
      />
    </Surface>
  );
}

type StarChartNodeFilters = {
  region: string | null;
  state: StarChartNodeState | null;
};

export function MasteryStarChart({
  overview,
  goal: chosenGoal,
  onGoal,
}: {
  overview: StarChartOverview;
  goal: StarChartNodeGoal | null;
  onGoal: (goal: StarChartNodeGoal | null) => void;
}) {
  const filters = useFilters<StarChartNodeFilters>({
    region: null,
    state: null,
  });
  const nodes = useMemo(
    () =>
      overview.regions.flatMap((region) =>
        region.nodes.map((node) => ({ ...node, region: region.name })),
      ),
    [overview],
  );

  const goals = GOALS.filter(
    (option) =>
      option.value !== "steel_path_unlock" || !overview.steel_path_unlocked,
  );
  const goal = goals.find((option) => option.value === chosenGoal) ?? null;
  const region =
    overview.regions.find(({ name }) => name === filters.values.region)?.name ??
    null;
  const chosen = {
    goal: goal?.value ?? null,
    region,
    state: filters.values.state,
  };
  const shown = nodes.filter(
    (node) =>
      (goal === null || goal.counts(node)) &&
      (region === null || node.region === region) &&
      (chosen.state === null || node.state === chosen.state),
  );

  const routes = overview.regions
    .map((entry) => ({
      name: entry.name,
      nodes: entry.nodes.filter((node) => node.state !== "played"),
    }))
    .filter((entry) => entry.nodes.length > 0);

  return (
    <>
      <StarChartFigures overview={overview} />

      {routes.length > 0 && (
        <Section
          title="Clear Order"
          description="Colored nodes are available right now."
        >
          <div className="flex flex-col gap-3">
            {routes.map((region) => (
              <div key={region.name} className="flex items-start gap-3">
                <span className="w-24 shrink-0 text-sm font-medium">
                  {region.name}
                </span>
                <ol className="flex min-w-0 flex-wrap items-center gap-1">
                  {region.nodes.map((node, index) => (
                    <li key={node.name} className="flex items-center gap-1">
                      {index > 0 && (
                        <ArrowRight className="text-muted-foreground size-3" />
                      )}
                      <Badge
                        variant={
                          node.state === "clear_next" ? "default" : "muted"
                        }
                      >
                        {node.name}
                      </Badge>
                    </li>
                  ))}
                </ol>
              </div>
            ))}
          </div>
        </Section>
      )}

      <Section
        title="Nodes Left"
        description="Junctions only count for mastery. A dash means the node gives no XP there, or you already cleared it."
      >
        <DataTable
          tableId="mastery-star-chart"
          columns={NODE_COLUMNS}
          data={shown}
          resetKey={JSON.stringify(chosen)}
          searchPlaceholder="Search nodes"
          searchValue={(node) =>
            `${node.name} ${node.region} ${node.mission ?? "Junction"}`
          }
          initialSorting={[
            { id: "state", desc: false },
            { id: "xp", desc: true },
            { id: "steel_path_xp", desc: true },
          ]}
          rowKey={(node) => `${node.region}/${node.name}`}
          emptyMessage={NO_FILTER_MATCHES}
          filters={
            <FilterGrid
              activeFilters={
                Object.values(chosen).filter((value) => value !== null).length
              }
              onClear={() => {
                filters.clear();
                onGoal(null);
              }}
            >
              <FilterSelect
                label="Goal"
                value={chosen.goal}
                options={goals}
                onChange={onGoal}
              />
              <FilterSelect
                label="Region"
                value={region}
                options={overview.regions.map(({ name }) => ({
                  value: name,
                  label: name,
                }))}
                onChange={(value) => filters.set("region", value)}
              />
              <FilterSelect
                label="Status"
                value={chosen.state}
                options={STATE_OPTIONS}
                onChange={(value) => filters.set("state", value)}
              />
            </FilterGrid>
          }
        />
      </Section>
    </>
  );
}
