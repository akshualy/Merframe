import { Globe, ScrollText } from "lucide-react";
import { GameIcon, LucideSlotGameIcon } from "@/components/game-icon";
import { type OptionTab, OptionTabs } from "@/components/option-tabs";
import { EmptyNote, Page, Section } from "@/components/page";
import { Button } from "@/components/ui/button";
import { CheckboxField } from "@/components/ui/checkbox";
import { useNow } from "@/hooks/use-now";
import { useRollover } from "@/hooks/use-rollover";
import { useTabParam } from "@/hooks/use-tab-param";
import { api, reportError } from "@/lib/bridge";
import { toggled } from "@/lib/filters";
import { secondsUntil } from "@/lib/format";
import { cycleCardSpan, timeLeft } from "@/lib/world";
import { useAppStore, useSettings } from "@/stores/app-store";
import { usePreferencesStore } from "@/stores/preferences-store";
import type { Fissure, FissureKind } from "@/types";
import { WorldArbitrationCard } from "./arbitrations";
import { ALERT_MARK, BountiesSection } from "./bounties";
import { FissuresByTier } from "./fissures";
import { MarketSalesPanel } from "./market-sales";
import {
  ArchonPanel,
  BaroPanel,
  CircuitPanel,
  DarvoPanel,
  NightwavePanel,
  ResetsPanel,
  ResurgencePanel,
  SortiePanel,
} from "./panels";
import { WorldRewardAlertsPanel } from "./rewards";
import { TimerChip } from "./timers";

type WorldPageTab = "overview" | "bounties" | "missions" | "vendors";

const PANEL_COLUMNS = "grid items-start gap-4 @lg:grid-cols-2";

const FISSURE_KINDS: { value: FissureKind; label: string }[] = [
  { value: "normal", label: "Normal" },
  { value: "steelPath", label: "Steel Path" },
  { value: "voidStorm", label: "Void Storm" },
];

function fissureKind(fissure: Fissure): FissureKind {
  if (fissure.is_storm) {
    return "voidStorm";
  }

  return fissure.steel_path ? "steelPath" : "normal";
}

export function WorldPage() {
  const data = useAppStore((state) => state.world);
  const setWorld = useAppStore((state) => state.setWorld);
  const now = useNow();
  const [tab, setTab] = useTabParam<WorldPageTab>("overview");
  const fissureKinds = usePreferencesStore((state) => state.fissureKinds);
  const setFissureKinds = usePreferencesStore((state) => state.setFissureKinds);

  const rollovers = data
    ? [
        ...data.timers.map((timer) => timer.ends),
        ...data.bounty_boards.map((board) => board.expiry),
        data.daily_reset.expiry,
        data.weekly_reset.expiry,
      ]
    : [];
  useRollover(rollovers, now, () => {
    api.worldstate().then(setWorld, reportError);
  });

  const fissures = (data?.fissures ?? [])
    .filter((fissure) => secondsUntil(fissure.expiry, now) > 0)
    .filter((fissure) => fissureKinds.includes(fissureKind(fissure)))
    .sort(
      (left, right) =>
        new Date(left.expiry).getTime() - new Date(right.expiry).getTime(),
    );

  const arbitrationShown = useSettings().alerts.arbitrations.show_on_world_page;
  const cycleCards = (data?.timers.length ?? 0) + (arbitrationShown ? 1 : 0);

  const sortie = data?.sortie ?? null;
  const baro = data?.baro ?? null;
  const baroLeavesIn =
    baro !== null && "Present" in baro
      ? secondsUntil(baro.Present.leaves, now)
      : 0;
  const bountyBoards = (data?.bounty_boards ?? []).filter(
    (board) => secondsUntil(board.expiry, now) > 0,
  );
  const alertingBounties = bountyBoards
    .flatMap((board) => board.bounties)
    .filter((bounty) => bounty.alerting).length;

  const tabs: OptionTab<WorldPageTab>[] = [
    { value: "overview", label: "Overview", icon: <Globe /> },
    {
      value: "bounties",
      label: "Bounties",
      icon: <ScrollText />,
      mark: alertingBounties > 0 && ALERT_MARK,
    },
    {
      value: "missions",
      label: "Missions",
      icon: <LucideSlotGameIcon name="sortie" />,
    },
    {
      value: "vendors",
      label: "Vendors",
      icon: <LucideSlotGameIcon name="baro" />,
      mark: baroLeavesIn > 0 && "Baro Ki'Teer is here",
    },
  ];

  return (
    <Page title="World" quote="world">
      <OptionTabs variant="page" value={tab} options={tabs} onChange={setTab} />

      {tab === "overview" && (
        <>
          {data?.timers.length ? (
            <div className="grid gap-3 @sm:grid-cols-2 @5xl:grid-cols-6">
              {data.timers.map((timer, index) => (
                <TimerChip
                  key={timer.name}
                  timer={timer}
                  now={now}
                  className={cycleCardSpan(index, cycleCards)}
                />
              ))}
              {arbitrationShown && (
                <WorldArbitrationCard
                  now={now}
                  className={cycleCardSpan(cycleCards - 1, cycleCards)}
                />
              )}
            </div>
          ) : (
            <EmptyNote>The world state has not been fetched yet.</EmptyNote>
          )}

          <div className="flex flex-wrap gap-2 empty:hidden">
            {baroLeavesIn > 0 && (
              <Button variant="outline" onClick={() => setTab("vendors")}>
                <GameIcon name="baro" />
                Baro Ki'Teer is here, {timeLeft(baroLeavesIn)} left
              </Button>
            )}
            {alertingBounties > 0 && (
              <Button variant="outline" onClick={() => setTab("bounties")}>
                <ScrollText />
                {alertingBounties === 1
                  ? "1 bounty matches your alerts"
                  : `${alertingBounties} bounties match your alerts`}
              </Button>
            )}
          </div>

          <Section
            title="Void Fissures"
            description={`${fissures.length} active`}
            action={
              <div className="flex flex-wrap gap-x-4 gap-y-2">
                {FISSURE_KINDS.map(({ value, label }) => (
                  <CheckboxField
                    key={value}
                    id={`fissure-kind-${value}`}
                    checked={fissureKinds.includes(value)}
                    onChange={(checked) =>
                      setFissureKinds(toggled(fissureKinds, value, checked))
                    }
                  >
                    {label}
                  </CheckboxField>
                ))}
              </div>
            }
          >
            <FissuresByTier fissures={fissures} now={now} />
          </Section>

          <WorldRewardAlertsPanel
            rewards={data?.world_reward_alerts ?? []}
            now={now}
          />
        </>
      )}

      {tab === "bounties" && (
        <BountiesSection boards={bountyBoards} now={now} />
      )}

      {tab === "missions" && (
        <div className={PANEL_COLUMNS}>
          <div className="flex flex-col gap-4">
            <ResetsPanel
              daily={data?.daily_reset ?? null}
              weekly={data?.weekly_reset ?? null}
              sortie={sortie}
              now={now}
            />
            <SortiePanel sortie={sortie} now={now} />
            <ArchonPanel hunt={data?.archon_hunt ?? null} now={now} />
            <CircuitPanel circuit={data?.circuit ?? null} now={now} />
          </div>
          <NightwavePanel nightwave={data?.nightwave ?? null} now={now} />
        </div>
      )}

      {tab === "vendors" && (
        <div className={PANEL_COLUMNS}>
          <div className="flex flex-col gap-4">
            <DarvoPanel deals={data?.daily_deals ?? []} now={now} />
            <BaroPanel
              baro={baro}
              manifest={data?.baro_manifest ?? []}
              now={now}
            />
          </div>
          <div className="flex flex-col gap-4">
            <ResurgencePanel
              resurgence={data?.prime_resurgence ?? null}
              now={now}
            />
            <MarketSalesPanel sales={data?.market_sales ?? []} now={now} />
          </div>
        </div>
      )}
    </Page>
  );
}
