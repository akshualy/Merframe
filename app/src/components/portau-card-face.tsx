import { cn } from "@/lib/utils";
import type { PortauCard, PortauSuit } from "@/types";

const SHEET_COLUMNS = 5;
const SHEET_ROWS = 3;
const FACES: (PortauCard | "back")[] = [
  "A",
  "2",
  "3",
  "4",
  "5",
  "6",
  "7",
  "8",
  "9",
  "10",
  "J",
  "Q",
  "K",
  "joker",
  "back",
];

export function PortauCardFace({
  face,
  suit,
  className,
}: {
  face: PortauCard | "back";
  suit: PortauSuit | null;
  className?: string;
}) {
  const index = FACES.indexOf(face);
  const column = index % SHEET_COLUMNS;
  const row = Math.floor(index / SHEET_COLUMNS);
  return (
    <div
      aria-hidden
      className={cn("h-22 w-16 shrink-0 rounded-md", className)}
      style={{
        backgroundImage: `url(/game/portau-${suit ?? "moons"}.png)`,
        backgroundPosition: `${(column / (SHEET_COLUMNS - 1)) * 100}% ${(row / (SHEET_ROWS - 1)) * 100}%`,
        backgroundSize: `${SHEET_COLUMNS * 100}% ${SHEET_ROWS * 100}%`,
      }}
    />
  );
}
