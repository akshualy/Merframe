import { Badge } from "@/components/ui/badge";
import { Hint } from "@/components/ui/hint";
import type { FoundryProgenitorBonus, FoundryProgenitorCopy } from "@/types";

function copyName(copy: FoundryProgenitorCopy): string {
  return copy.custom_name ?? `Copy ${copy.number}`;
}

function ProgenitorBonus({
  bonus,
  title,
}: {
  bonus: FoundryProgenitorBonus;
  title?: string;
}) {
  return (
    <Badge variant={bonus.maxed ? "accent" : "secondary"} title={title}>
      {bonus.element} {bonus.percent}%
    </Badge>
  );
}

export function ProgenitorBonuses({
  copies,
}: {
  copies: FoundryProgenitorCopy[];
}) {
  return copies.map((copy) => (
    <ProgenitorBonus
      key={copy.number}
      bonus={copy.bonus}
      title={`Progenitor bonus of ${copyName(copy)}, Rank ${copy.rank}`}
    />
  ));
}

export function ProgenitorCopies({
  copies,
}: {
  copies: FoundryProgenitorCopy[];
}) {
  if (copies.length === 0) {
    return null;
  }

  return (
    <div className="flex flex-col gap-1.5">
      <Hint as="span">Progenitor bonus per owned copy</Hint>
      <ul className="flex flex-col gap-1">
        {copies.map((copy) => (
          <li key={copy.number} className="flex items-center gap-3 text-sm">
            <span className="flex-1 truncate">{copyName(copy)}</span>
            <Hint as="span">Rank {copy.rank}</Hint>
            <ProgenitorBonus bonus={copy.bonus} />
          </li>
        ))}
      </ul>
    </div>
  );
}
