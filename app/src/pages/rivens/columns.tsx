import { Tag } from "lucide-react";
import { Amount } from "@/components/currency";
import {
  type DataTableColumn,
  sortedLastWhenUnknown,
} from "@/components/data-table";
import { PolarityIcon } from "@/components/game-icon";
import { GoodRollMarker } from "@/components/good-roll";
import { HeaderHint } from "@/components/header-hint";
import { ItemImage } from "@/components/item-image";
import { SplicedMark, SpliceOptions } from "@/components/spliced-mark";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Hint } from "@/components/ui/hint";
import { num, percent } from "@/lib/format";
import {
  attributeText,
  gradeClasses,
  gradeVariant,
  MAX_RIVEN_RANK,
} from "@/lib/rivens";
import { cn } from "@/lib/utils";
import type { RivenRow } from "@/types";

export function rivenColumns(
  onList: (riven: RivenRow) => void,
): DataTableColumn<RivenRow>[] {
  return [
    {
      id: "name",
      header: "Riven",
      enableHiding: false,
      accessorFn: (row) => `${row.weapon} ${row.name ?? ""}`.trim(),
      cell: ({ row }) => (
        <span className="flex items-center gap-2">
          <ItemImage
            imageName={row.original.image_name}
            size={32}
            alt={row.original.weapon}
          />
          <span className="flex flex-col">
            <span className="font-medium">{row.original.weapon}</span>
            <Hint as="span">
              {row.original.name ?? row.original.riven_type}
            </Hint>
          </span>
        </span>
      ),
    },
    {
      accessorKey: "grade",
      header: "Roll quality",
      cell: ({ row }) => {
        const letter = row.original.grade_letter;
        return (
          <span className="flex items-center gap-2">
            <Badge variant={gradeVariant(letter)}>{letter}</Badge>
            <Hint as="span">{percent(row.original.grade)}</Hint>
          </span>
        );
      },
    },
    {
      accessorKey: "rank",
      header: "Rank",
      meta: { numeric: true },
      cell: ({ row }) => `${row.original.rank}/${MAX_RIVEN_RANK}`,
    },
    {
      accessorKey: "rerolls",
      header: "Rolls",
      meta: { numeric: true },
      cell: ({ row }) => num(row.original.rerolls),
    },
    {
      accessorKey: "rank_required",
      header: "MR",
      meta: { numeric: true, label: "Mastery rank" },
      cell: ({ row }) => row.original.rank_required ?? "-",
    },
    {
      accessorKey: "polarity",
      header: "Polarity",
      cell: ({ row }) =>
        row.original.polarity ? (
          <PolarityIcon polarity={row.original.polarity} size={20} />
        ) : (
          "-"
        ),
    },
    {
      id: "good_roll",
      header: "Good roll",
      accessorFn: (row) =>
        row.good_roll === null ? -1 : Number(row.good_roll.matches),
      cell: ({ row }) => <GoodRollMarker view={row.original.good_roll} />,
    },
    sortedLastWhenUnknown(
      "trash_price",
      () => (
        <HeaderHint
          label="Trash price"
          hint="Median lowest price of sold rivens of last week (current prices may differ)"
        />
      ),
      (row) => row.trash_price,
      (price) => <Amount currency="platinum">{num(price)}</Amount>,
      "Trash price",
    ),
    {
      id: "stats",
      header: "Stats",
      enableSorting: false,
      meta: { wrap: true },
      cell: ({ row }) => (
        <span className="flex flex-col gap-1">
          <span className="flex flex-wrap gap-1">
            {row.original.attributes.map((attribute) => (
              <span key={attribute.tag} className="flex items-center gap-1">
                <Badge
                  variant={attribute.curse ? "warning" : "secondary"}
                  className="shrink whitespace-normal"
                >
                  {attributeText(attribute)}
                </Badge>
                <SplicedMark attribute={attribute} />
                <span
                  className={cn("text-xs", gradeClasses(attribute.grade).text)}
                >
                  {attribute.grade}
                </span>
              </span>
            ))}
          </span>
          <SpliceOptions splices={row.original.splices} />
        </span>
      ),
    },
    {
      id: "list",
      header: "",
      enableSorting: false,
      enableHiding: false,
      cell: ({ row }) =>
        row.original.listed_in_wfm ? (
          <Button
            variant="outline"
            size="sm"
            disabled
            title="Already listed on warframe.market"
          >
            <Tag className="size-3.5" />
            Listed
          </Button>
        ) : (
          <Button
            variant="outline"
            size="sm"
            onClick={(e) => {
              e.stopPropagation();
              onList(row.original);
            }}
          >
            <Tag className="size-3.5" />
            List
          </Button>
        ),
    },
  ];
}
