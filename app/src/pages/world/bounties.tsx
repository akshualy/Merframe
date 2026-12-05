import { Countdown } from "@/components/countdown";
import { ItemImage } from "@/components/item-image";
import { OptionTabs } from "@/components/option-tabs";
import { OwnershipMark } from "@/components/ownership-mark";
import { EmptyNote, Section } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { percent, secondsUntil } from "@/lib/format";
import { cn } from "@/lib/utils";
import { usePreferencesStore } from "@/stores/preferences-store";
import type { WorldBounty, WorldBountyBoard } from "@/types";

export const ALERT_MARK = "Matches an alert";

function BountyCard({ bounty }: { bounty: WorldBounty }) {
  return (
    <div
      className={cn(
        "bg-background flex flex-col gap-3 rounded-xl border p-3",
        bounty.alerting && "border-warning",
      )}
    >
      <div className="flex flex-col gap-1">
        <div className="flex items-start justify-between gap-2">
          <span className="font-semibold">{bounty.name}</span>
          {bounty.alerting && <Badge variant="warning">Alert</Badge>}
        </div>
        <div className="flex flex-wrap items-center gap-x-3 gap-y-1 text-sm">
          <span className="text-muted-foreground">
            Level {bounty.level_range}
          </span>
          <span>{bounty.payout}</span>
          {bounty.reward_rotation && (
            <Badge variant="outline">Rotation {bounty.reward_rotation}</Badge>
          )}
        </div>
      </div>
      <ul className="flex flex-col gap-1.5">
        {bounty.rewards.map((reward) => (
          <li
            key={`${reward.label}-${reward.chance}`}
            className="flex items-center gap-2 text-sm"
          >
            <ItemImage imageName={reward.image_name} size={28} />
            <span
              className={cn(
                "min-w-0 flex-1 truncate",
                reward.ownership !== null &&
                  reward.ownership !== "missing" &&
                  "text-muted-foreground",
                reward.wanted && "text-warning font-semibold",
              )}
            >
              {reward.label}
            </span>
            <OwnershipMark ownership={reward.ownership} />
            <span className="text-muted-foreground shrink-0">
              {percent(reward.chance)}
            </span>
          </li>
        ))}
      </ul>
    </div>
  );
}

export function BountiesSection({
  boards,
  now,
}: {
  boards: WorldBountyBoard[];
  now: number;
}) {
  const bountyHub = usePreferencesStore((state) => state.bountyHub);
  const setBountyHub = usePreferencesStore((state) => state.setBountyHub);
  const board =
    boards.find((shown) => shown.syndicate_tag === bountyHub) ?? boards[0];

  return (
    <Section
      title="Bounties"
      controls={
        board && (
          <OptionTabs
            value={board.syndicate_tag}
            options={boards.map(({ syndicate_tag, syndicate, bounties }) => ({
              value: syndicate_tag,
              label: syndicate,
              mark: bounties.some((bounty) => bounty.alerting) && ALERT_MARK,
            }))}
            onChange={setBountyHub}
          />
        )
      }
      action={
        board && (
          <div className="flex items-center gap-3 text-sm">
            {board.reward_rotation && (
              <Badge variant="secondary">
                Rotation {board.reward_rotation}
              </Badge>
            )}
            <Countdown seconds={secondsUntil(board.expiry, now)} />
          </div>
        )
      }
    >
      {board ? (
        <div className="grid items-start gap-3 @2xl:grid-cols-2 @6xl:grid-cols-3">
          {board.bounties.map((bounty) => (
            <BountyCard key={bounty.key} bounty={bounty} />
          ))}
        </div>
      ) : (
        <EmptyNote>
          The bounties of this rotation have not been fetched yet.
        </EmptyNote>
      )}
    </Section>
  );
}
