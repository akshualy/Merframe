import { type ReactNode, useEffect } from "react";
import { Route, Routes } from "react-router";
import {
  NotificationFade,
  NotificationOverlay,
} from "@/components/notification-overlay";
import {
  ArbitrationLiveSlot,
  DucateringSlot,
  LarvlingSlot,
  PortauSlot,
  RecommendationSlot,
  RewardSlot,
  RivenSlot,
} from "@/components/overlay-slots";
import { useDisplayPreferences } from "@/hooks/use-display-preferences";
import { useOverlayFeed } from "@/hooks/use-overlay-feed";
import { api, logError } from "@/lib/bridge";
import { cn } from "@/lib/utils";
import { useOverlayStore } from "@/stores/overlay-store";

const OVERLAY_CLASS = "overlay-window";

const FIT = {
  left: "w-fit",
  centre: "mx-auto w-fit",
  right: "ml-auto w-fit",
};

function OverlayFrame({
  opacity,
  fit,
  scroll = true,
  children,
}: {
  opacity: number;
  fit?: keyof typeof FIT;
  scroll?: boolean;
  children: ReactNode;
}) {
  return (
    <div
      style={{ opacity: opacity / 100 }}
      className={cn(
        "bg-card text-foreground flex max-h-full flex-col gap-2 rounded-xl border p-2",
        scroll ? "overflow-y-auto" : "overflow-hidden",
        fit && FIT[fit],
      )}
    >
      {children}
    </div>
  );
}

export function OverlayWindow() {
  const overlays = useOverlayFeed();
  useDisplayPreferences(overlays);

  useEffect(() => {
    document.documentElement.classList.add(OVERLAY_CLASS);
    return () => document.documentElement.classList.remove(OVERLAY_CLASS);
  }, []);

  const loaded = useOverlayStore((state) => state.loaded);

  useEffect(() => {
    if (!loaded) {
      return;
    }
    const report = async () => {
      try {
        await api.overlayPageReady();
      } catch (error) {
        logError("Reporting the overlay page failed", error);
      }
    };
    report();
  }, [loaded]);

  const comparing = overlays.riven?.before?.pending != null;
  const split = overlays.overlay_riven_split;

  useEffect(() => {
    if (!comparing) {
      return;
    }
    return () => {
      api
        .overlayContentShrank()
        .catch((error) =>
          logError("Reporting the smaller overlay content failed", error),
        );
    };
  }, [comparing]);

  return (
    <div className="h-screen w-full p-2">
      <Routes>
        <Route
          path="relic"
          element={
            overlays.reward && (
              <OverlayFrame opacity={overlays.opacity} fit="centre">
                <RewardSlot trigger={overlays.reward} compact />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="recommend"
          element={
            overlays.recommendation && (
              <OverlayFrame opacity={overlays.opacity} scroll={false}>
                <RecommendationSlot
                  trigger={overlays.recommendation}
                  refinement={overlays.overlay_recommendation_refinement}
                  limit={overlays.overlay_recommendation_count}
                  compact
                />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="riven"
          element={
            overlays.riven && (
              <OverlayFrame
                opacity={overlays.opacity}
                fit={split ? "left" : "centre"}
              >
                <RivenSlot
                  trigger={overlays.riven}
                  options={overlays}
                  roll={split ? "current" : "both"}
                  compact
                />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="riven-offered"
          element={
            comparing &&
            split && (
              <OverlayFrame opacity={overlays.opacity} fit="right">
                <RivenSlot
                  trigger={overlays.riven}
                  options={overlays}
                  roll="offered"
                  compact
                />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="ducatering"
          element={
            overlays.ducatering && (
              <OverlayFrame opacity={overlays.opacity}>
                <DucateringSlot
                  trigger={overlays.ducatering}
                  clipboard={overlays.ducatering_clipboard}
                  compact
                />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="arbitration"
          element={
            overlays.arbitration && (
              <OverlayFrame opacity={overlays.opacity} scroll={false}>
                <ArbitrationLiveSlot trigger={overlays.arbitration} />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="portau"
          element={
            overlays.portau && (
              <OverlayFrame opacity={overlays.opacity} scroll={false}>
                <PortauSlot trigger={overlays.portau} />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="larvling"
          element={
            overlays.larvling && (
              <OverlayFrame opacity={overlays.opacity} scroll={false}>
                <LarvlingSlot trigger={overlays.larvling} />
              </OverlayFrame>
            )
          }
        />
        <Route
          path="notify"
          element={
            overlays.notification && (
              <NotificationFade key={overlays.notification.id}>
                <OverlayFrame opacity={overlays.opacity} scroll={false}>
                  <NotificationOverlay trigger={overlays.notification} />
                </OverlayFrame>
              </NotificationFade>
            )
          }
        />
      </Routes>
    </div>
  );
}
