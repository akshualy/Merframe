import type { LucideIcon } from "lucide-react";
import {
  Anvil,
  Boxes,
  ChartCandlestick,
  ChartPie,
  Globe,
  Handshake,
  ListTodo,
  Pickaxe,
  PictureInPicture2,
} from "lucide-react";
import { type GameIconName, LucideSlotGameIcon } from "@/components/game-icon";
import type { SidebarPage } from "@/types";

export interface SidebarLink {
  to: string;
  label: string;
  icon: LucideIcon | GameIconName;
}

export const SIDEBAR_PAGES: Record<SidebarPage, SidebarLink> = {
  world: { to: "/world", label: "World", icon: Globe },
  reset_checklist: {
    to: "/reset-checklist",
    label: "Reset Checklist",
    icon: ListTodo,
  },
  arbitrations: {
    to: "/arbitrations",
    label: "Arbitrations",
    icon: "arbitration",
  },
  overlays: { to: "/overlays", label: "Overlays", icon: PictureInPicture2 },
  inventory: { to: "/inventory", label: "Inventory", icon: Boxes },
  foundry: { to: "/foundry", label: "Foundry", icon: Anvil },
  resources: { to: "/resources", label: "Resources", icon: Pickaxe },
  mastery: { to: "/mastery", label: "Mastery", icon: "mastered" },
  relics: { to: "/relics", label: "Relic Planner", icon: "relic" },
  rivens: { to: "/rivens", label: "Riven Explorer", icon: "riven" },
  market: { to: "/market", label: "Market", icon: Handshake },
  analytics: {
    to: "/analytics",
    label: "Trading Analytics",
    icon: ChartCandlestick,
  },
  stats: { to: "/stats", label: "Stats", icon: ChartPie },
};

export function SidebarLinkIcon({ icon: Icon }: Pick<SidebarLink, "icon">) {
  return typeof Icon === "string" ? (
    <LucideSlotGameIcon name={Icon} />
  ) : (
    <Icon className="size-4 shrink-0" />
  );
}
