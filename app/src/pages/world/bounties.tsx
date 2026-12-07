import { Countdown } from "@/components/countdown";
import { ItemImage } from "@/components/item-image";
import { OptionTabs } from "@/components/option-tabs";
import { OwnershipMark } from "@/components/ownership-mark";
import { EmptyNote, Section } from "@/components/page";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { percent, secondsUntil } from "@/lib/format";
import { cn } from "@/lib/utils";
import { usePreferencesStore } from "@/stores/preferences-store";
import type { WorldBounty, WorldBountyBoard } from "@/types";

function BountyCard({ bounty }: { bounty: WorldBounty }) {
  return (
    <div
      className={cn(
        "bg-background flex flex-col gap-3 rounded-xl border p-3",
        bounty.alerting && "border-primary",
      )}
    >
      <div className="flex flex-col gap-1">
        <div className="flex items-start justify-between gap-2">
          <span className="font-semibold">{bounty.name}</span>
          {bounty.alerting && <Badge>Alert</Badge>}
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
                reward.wanted && "text-primary font-semibold",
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

export function alertingCount(board: WorldBountyBoard): number {
  return (
    board.rotations.filter((rotation) => rotation.alerting).length +
    board.bounties.filter((bounty) => bounty.alerting).length
  );
}

function hubTab(board: WorldBountyBoard) {
  const available = alertingCount(board);
  return {
    value: board.syndicate_tag,
    label:
      available > 0
        ? `${board.syndicate} (${available} available)`
        : board.syndicate,
  };
}

interface AlertedBounty {
  key: string;
  syndicateTag: string;
  syndicate: string;
  label: string;
  imageName: string | null;
}

function alertedBounties(boards: WorldBountyBoard[]): AlertedBounty[] {
  const alerted = boards.flatMap(
    ({ syndicate_tag, syndicate, rotations, bounties }) => {
      const entry = (label: string, imageName: string | null) => ({
        key: `${syndicate_tag}:${label}`,
        syndicateTag: syndicate_tag,
        syndicate,
        label,
        imageName,
      });
      return [
        ...rotations
          .filter((rotation) => rotation.alerting)
          .map((rotation) => entry(rotation.label, null)),
        ...bounties
          .filter((bounty) => bounty.alerting)
          .flatMap((bounty) => {
            const wanted = bounty.rewards.filter((reward) => reward.wanted);
            return wanted.length > 0
              ? wanted.map((reward) => entry(reward.label, reward.image_name))
              : [entry(bounty.name, null)];
          }),
      ];
    },
  );
  return [...new Map(alerted.map((entry) => [entry.key, entry])).values()];
}

function AlertedBounties({
  boards,
  onPick,
}: {
  boards: WorldBountyBoard[];
  onPick: (syndicateTag: string) => void;
}) {
  return (
    <div className="mb-3 flex flex-wrap gap-2 empty:hidden">
      {alertedBounties(boards).map((alerted) => (
        <Button
          key={alerted.key}
          variant="outline"
          size="sm"
          onClick={() => onPick(alerted.syndicateTag)}
        >
          {alerted.imageName && (
            <ItemImage imageName={alerted.imageName} size={20} />
          )}
          {alerted.label}{" "}
          <span className="text-muted-foreground">{alerted.syndicate}</span>
        </Button>
      ))}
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
            options={boards.map(hubTab)}
            onChange={setBountyHub}
          />
        )
      }
      action={
        board && (
          <div className="flex items-center gap-3 text-sm">
            {board.rotations.map((rotation) => (
              <Badge key={rotation.label} variant="secondary">
                {rotation.label}
              </Badge>
            ))}
            <Countdown seconds={secondsUntil(board.expiry, now)} />
          </div>
        )
      }
    >
      <AlertedBounties boards={boards} onPick={setBountyHub} />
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
