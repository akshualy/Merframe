import {
  Bell,
  Handshake,
  Save,
  Siren,
  SlidersHorizontal,
  TriangleAlert,
  Undo2,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import { useLocation } from "react-router";
import { type OptionTab, OptionTabsList } from "@/components/option-tabs";
import { Page } from "@/components/page";
import { Button } from "@/components/ui/button";
import { Tabs, TabsContent } from "@/components/ui/tabs";
import { useTabParam } from "@/hooks/use-tab-param";
import { api, reportError } from "@/lib/bridge";
import { notify } from "@/lib/toast";
import { cn, scrollToSection } from "@/lib/utils";
import { useAppStore, useSettings } from "@/stores/app-store";
import type { Settings } from "@/types";
import { ArbitrationAlertSettingsSection } from "./arbitrations";
import { BountyAlertSettings } from "./bounties";
import { DangerZone } from "./danger-zone";
import { PricesAndData, UpdateCheckSetting } from "./data";
import { DisplaySetting } from "./display";
import { EventFeed } from "./feed";
import { FissureAlerts } from "./fissures";
import { NotificationChannels } from "./notifications";
import { WorldRewardAlertSettings } from "./rewards";
import { SaleSafetySetting } from "./sale-safety";
import { StatusBarSetting } from "./status-bar";
import { CycleTimers } from "./timers";
import { TraySetting } from "./tray";

type SettingsTab = "general" | "market" | "notifications" | "alerts";

const TABS: OptionTab<SettingsTab>[] = [
  { value: "general", label: "General", icon: <SlidersHorizontal /> },
  { value: "market", label: "Market and Data", icon: <Handshake /> },
  { value: "notifications", label: "Notifications", icon: <Bell /> },
  { value: "alerts", label: "Alerts", icon: <Siren /> },
];

const TAB_CONTENT = "flex w-full flex-none flex-col gap-6";

export function SettingsPage() {
  const stored = useSettings();
  const setStored = useAppStore((state) => state.setSettings);
  const [draft, setDraft] = useState(stored);
  const [saving, setSaving] = useState(false);
  const [tab, setTab] = useTabParam<SettingsTab>("general");

  useEffect(() => {
    setDraft(stored);
  }, [stored]);

  const { hash } = useLocation();
  useEffect(() => {
    if (hash) {
      scrollToSection(hash.slice(1));
    }
  }, [hash]);

  const patch = useCallback(
    (next: Partial<Settings>) =>
      setDraft((current) => ({ ...current, ...next })),
    [],
  );

  const patchAlerts = useCallback(
    (next: Partial<Settings["alerts"]>) =>
      setDraft((current) => ({
        ...current,
        alerts: { ...current.alerts, ...next },
      })),
    [],
  );

  const handleSave = useCallback(async () => {
    setSaving(true);
    try {
      setStored(await api.settingsSet(draft));
      notify.success("Settings saved");
    } catch (error) {
      reportError(error);
    } finally {
      setSaving(false);
    }
  }, [draft, setStored]);

  const dirty = JSON.stringify(draft) !== JSON.stringify(stored);

  const settingsEditor = useAppStore((state) => state.settingsEditor);
  const setSettingsEditor = useAppStore((state) => state.setSettingsEditor);
  useEffect(() => {
    if (!dirty || useAppStore.getState().settingsEditor === "sidebar") {
      return;
    }

    setSettingsEditor("page");
    return () => setSettingsEditor(null);
  }, [dirty, setSettingsEditor]);

  return (
    <Page title="Settings" quote="settings">
      <Tabs
        className={cn(
          "flex-row flex-wrap items-center gap-6",
          settingsEditor === "sidebar" && "opacity-50",
        )}
        inert={settingsEditor === "sidebar"}
        value={tab}
        onValueChange={setTab}
      >
        <OptionTabsList variant="page" options={TABS} />
        <div className="sticky top-2 z-10 h-13 flex-1 basis-md">
          {dirty && (
            <div className="bg-card text-foreground border-border ml-auto flex w-fit items-center gap-3 rounded-lg border py-2 pr-2 pl-4 text-sm shadow-md">
              <TriangleAlert className="text-warning size-4" />
              <span className="font-medium">You have unsaved settings.</span>
              <Button
                variant="secondary"
                size="sm"
                onClick={() => setDraft(stored)}
                disabled={saving}
              >
                <Undo2 className="size-4" />
                Discard
              </Button>
              <Button size="sm" onClick={handleSave} pending={saving}>
                <Save className="size-4" />
                Save
              </Button>
            </div>
          )}
        </div>
        <TabsContent value="general" className={TAB_CONTENT}>
          <DisplaySetting draft={draft} patch={patch} />
          <StatusBarSetting draft={draft} patch={patch} />
          <UpdateCheckSetting draft={draft} patch={patch} />
          <TraySetting draft={draft} patch={patch} />
          <EventFeed draft={draft} patch={patch} />
          <DangerZone />
        </TabsContent>
        <TabsContent value="market" className={TAB_CONTENT}>
          <PricesAndData draft={draft} patch={patch} />
          <SaleSafetySetting draft={draft} patch={patch} />
        </TabsContent>
        <TabsContent value="notifications" className={TAB_CONTENT}>
          <NotificationChannels draft={draft} patch={patch} />
        </TabsContent>
        <TabsContent
          value="alerts"
          className="grid w-full flex-none items-start gap-6 @7xl:grid-cols-2"
        >
          <FissureAlerts draft={draft} patchAlerts={patchAlerts} />
          <CycleTimers draft={draft} patchAlerts={patchAlerts} />
          <WorldRewardAlertSettings draft={draft} patchAlerts={patchAlerts} />
          <BountyAlertSettings draft={draft} patchAlerts={patchAlerts} />
          <ArbitrationAlertSettingsSection
            draft={draft}
            patchAlerts={patchAlerts}
          />
        </TabsContent>
      </Tabs>
    </Page>
  );
}
