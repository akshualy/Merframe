import type { ReactNode } from "react";
import { Amount } from "@/components/currency";
import { PortauCardFace } from "@/components/portau-card-face";
import { Hint } from "@/components/ui/hint";
import { Progress } from "@/components/ui/progress";
import { changeTone, signed } from "@/lib/chart";
import { counted, num, percent } from "@/lib/format";
import { cn } from "@/lib/utils";
import type {
  PortauAdvice,
  PortauCard,
  PortauMatchView,
  PortauMove,
  PortauResult,
  PortauTrigger,
} from "@/types";

const FACE_NAMES: Partial<Record<PortauCard, string>> = {
  A: "Ace",
  J: "Jack",
  Q: "Queen",
  K: "King",
  joker: "Joker",
};

const RESULTS: Record<PortauResult, string> = {
  won: "You won",
  lost: "You lost",
  tied: "Draw",
};

function cardName(card: PortauCard) {
  return FACE_NAMES[card] ?? card;
}

function moveText(move: PortauMove) {
  switch (move.kind) {
    case "play":
      return {
        title:
          move.card === "joker"
            ? `Play the Joker on ${cardName(move.slot)}`
            : `Play the ${cardName(move.card)}`,
        detail: `For ${counted(move.points, "point")}`,
      };
    case "steal":
      return {
        title: `Play the ${cardName(move.card)}`,
        detail: "Steals the Joker",
      };
    case "trade":
      return {
        title: `Trade the ${cardName(move.card)}`,
        detail: "Costs 1 point",
      };
    case "full_hand_trade":
      return { title: "Trade all & end turn", detail: "Nothing is playable" };
  }
}

function winChance({ win_chance, proven }: PortauAdvice) {
  const decided = proven && (win_chance === 0 || win_chance === 1);
  if (!decided && win_chance > 0.99) {
    return "over 99%";
  }
  if (!decided && win_chance < 0.01) {
    return "under 1%";
  }
  return percent(win_chance, 0);
}

function MatchRow({
  card,
  title,
  detail,
  children,
}: {
  card: ReactNode;
  title: string;
  detail?: string;
  children?: ReactNode;
}) {
  return (
    <div className="flex h-22 items-center gap-4">
      {card}
      <div className="flex min-w-0 flex-1 flex-col">
        <span className="truncate text-lg font-semibold">{title}</span>
        {detail && <Hint className="truncate">{detail}</Hint>}
        {children}
      </div>
    </div>
  );
}

function MatchView({ view }: { view: PortauMatchView }) {
  switch (view.state) {
    case "house_turn":
      return (
        <MatchRow
          card={
            <PortauCardFace face="back" suit={null} className="opacity-50" />
          }
          title="The House's turn"
          detail="The best move shows on your turn."
        />
      );
    case "advised": {
      const { advice, suit } = view;
      const { best } = advice;
      return (
        <MatchRow
          card={
            <PortauCardFace
              face={best.kind === "full_hand_trade" ? "back" : best.card}
              suit={suit}
            />
          }
          {...moveText(best)}
        >
          <div className="mt-2 flex flex-col gap-1">
            <Progress value={advice.win_chance * 100} />
            <span className="text-sm font-semibold">
              {winChance(advice)} win chance
            </span>
          </div>
        </MatchRow>
      );
    }
    case "finished":
      return (
        <MatchRow
          card={<PortauCardFace face="back" suit={null} />}
          title={RESULTS[view.result]}
        >
          {view.change !== null && (
            <Amount
              currency="chips"
              className={cn("text-lg font-semibold", changeTone(view.change))}
            >
              {signed(view.change, num)}
            </Amount>
          )}
        </MatchRow>
      );
  }
}

export function PortauOverlay({ trigger }: { trigger: PortauTrigger }) {
  const { balance, earned, view } = trigger;
  return (
    <div className="flex flex-col gap-3 p-1">
      <div className="flex items-center justify-between gap-4 border-b pb-2 text-sm">
        {balance === null ? (
          <span className="font-semibold">Portau</span>
        ) : (
          <Amount currency="chips" className="text-base font-semibold">
            {num(balance)}
          </Amount>
        )}
        <span className="flex items-center gap-2">
          <span className="text-muted-foreground">This session</span>
          <Amount
            currency="chips"
            className={cn("font-semibold", changeTone(earned))}
          >
            {signed(earned, num)}
          </Amount>
        </span>
      </div>
      <MatchView view={view} />
    </div>
  );
}
