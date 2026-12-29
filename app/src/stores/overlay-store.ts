import { create } from "zustand";
import type { OverlayState } from "@/types";

const IDLE: OverlayState = {
  seq: 0,
  opacity: 100,
  text_size: "small",
  motion: "system",
  ducatering_clipboard: true,
  overlay_recommendation_refinement: "radiant",
  overlay_recommendation_count: 6,
  overlay_riven_recommendation: "all",
  overlay_riven_market_listings: true,
  overlay_riven_trash_price: true,
  overlay_riven_split: false,
  reward: null,
  recommendation: null,
  riven: null,
  ducatering: null,
  arbitration: null,
  portau: null,
  larvling: null,
  notification: null,
  preview: null,
  broken: [],
  monitors: [],
};

interface OverlayStore {
  overlays: OverlayState;
  loaded: boolean;
  setOverlays: (overlays: OverlayState) => void;
  setLoaded: () => void;
}

export const useOverlayStore = create<OverlayStore>((set) => ({
  overlays: IDLE,
  loaded: false,
  setOverlays: (overlays) => set({ overlays }),
  setLoaded: () => set({ loaded: true }),
}));
