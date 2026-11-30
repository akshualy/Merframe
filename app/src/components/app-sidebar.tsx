import { Info, Pencil, Settings } from "lucide-react";
import { NavLink } from "react-router";
import { BrandBar } from "@/components/brand-bar";
import { SidebarEditor } from "@/components/sidebar-editor";
import {
  SIDEBAR_PAGES,
  type SidebarLink,
  SidebarLinkIcon,
} from "@/components/sidebar-pages";
import { cn } from "@/lib/utils";
import { useAppStore, useSettings } from "@/stores/app-store";
import type { SidebarEntry, SidebarPage } from "@/types";

const FOOTER_NAV: SidebarLink[] = [
  { to: "/settings", label: "Settings", icon: Settings },
  { to: "/about", label: "About", icon: Info },
];

const SIDEBAR_ITEM_CLASS =
  "text-foreground hover:bg-secondary/60 hover:text-accent flex items-center gap-3 rounded-lg px-3 py-2 text-sm font-bold transition-colors duration-200";

function shownGroups(entries: SidebarEntry[]): SidebarPage[][] {
  let group: SidebarPage[] = [];
  const groups = [group];
  for (const entry of entries) {
    if (entry.kind === "separator") {
      group = [];
      groups.push(group);
    } else if (!entry.hidden) {
      group.push(entry.page);
    }
  }

  return groups.filter((pages) => pages.length > 0);
}

function Item({ to, label, icon }: SidebarLink) {
  return (
    <NavLink
      to={to}
      className={({ isActive }) =>
        cn(
          SIDEBAR_ITEM_CLASS,
          isActive && "bg-secondary text-primary hover:text-primary",
        )
      }
    >
      <SidebarLinkIcon icon={icon} />
      <span className="truncate">{label}</span>
    </NavLink>
  );
}

export function AppSidebar() {
  const entries = useSettings().sidebar;
  const settingsEditor = useAppStore((state) => state.settingsEditor);
  const setSettingsEditor = useAppStore((state) => state.setSettingsEditor);

  return (
    <aside className="bg-card flex w-60 shrink-0 flex-col border-r">
      <BrandBar />
      {settingsEditor === "sidebar" ? (
        <SidebarEditor
          entries={entries}
          onClose={() => setSettingsEditor(null)}
        />
      ) : (
        <>
          <nav className="flex flex-1 flex-col gap-2 overflow-y-auto p-3">
            {shownGroups(entries).map((group) => (
              <div
                key={group[0]}
                className="flex flex-col gap-1 not-first:border-t not-first:pt-2"
              >
                {group.map((page) => (
                  <Item key={page} {...SIDEBAR_PAGES[page]} />
                ))}
              </div>
            ))}
          </nav>
          <div className="flex flex-col gap-1 border-t p-3">
            {FOOTER_NAV.map((entry) => (
              <Item key={entry.to} {...entry} />
            ))}
            <button
              type="button"
              className={cn(
                SIDEBAR_ITEM_CLASS,
                "cursor-pointer disabled:pointer-events-none disabled:opacity-50",
              )}
              disabled={settingsEditor === "page"}
              onClick={() => setSettingsEditor("sidebar")}
            >
              <Pencil className="size-4 shrink-0" />
              <span className="truncate">Edit Sidebar</span>
            </button>
          </div>
        </>
      )}
    </aside>
  );
}
