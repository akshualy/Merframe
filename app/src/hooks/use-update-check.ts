import { check } from "@tauri-apps/plugin-updater";
import { useEffect } from "react";
import { api, logError } from "@/lib/bridge";
import { useAppStore } from "@/stores/app-store";

const SIX_HOURS_IN_MS = 6 * 60 * 60 * 1_000;

async function offerNewUpdate() {
  try {
    const update = (await api.updatesSupported()) ? await check() : null;
    const { offeredVersion, setUpdate } = useAppStore.getState();
    if (update && update.version !== offeredVersion) {
      setUpdate(update);
    }
  } catch (error) {
    logError("Update check", error);
  }
}

export function useUpdateCheck(enabled: boolean) {
  useEffect(() => {
    if (!enabled) {
      return;
    }

    offerNewUpdate();

    const timer = window.setInterval(offerNewUpdate, SIX_HOURS_IN_MS);
    return () => window.clearInterval(timer);
  }, [enabled]);
}
