import { useState } from "react";
import { useShallow } from "zustand/react/shallow";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { useListen } from "@/hooks/use-listen";
import { api, reportError } from "@/lib/bridge";
import { useAppStore } from "@/stores/app-store";
import type { WindowCloseBehavior } from "@/types";

export function WindowCloseDialog() {
  const { ready, saveSettings } = useAppStore(
    useShallow((state) => ({
      ready: state.ready,
      saveSettings: state.saveSettings,
    })),
  );
  const [open, setOpen] = useState(false);
  const [running, setRunning] = useState<WindowCloseBehavior | null>(null);

  useListen("windowCloseRequested", () => {
    if (!ready) {
      return;
    }

    setOpen(true);
    api.windowCloseDialogOpened().catch(reportError);
  });

  async function choose(behavior: WindowCloseBehavior) {
    setRunning(behavior);
    try {
      const failure = await saveSettings({ window_close_behavior: behavior });
      if (failure !== null) {
        return;
      }

      setOpen(false);
      await api.closeWindow();
    } catch (error) {
      reportError(error);
    } finally {
      setRunning(null);
    }
  }

  return (
    <ConfirmDialog
      open={open}
      onOpenChange={setOpen}
      title="Closing Merframe"
      description="Merframe can keep running in your tray when you close the window, keeping overlays and notifications functional. You can change your decision at any point in Settings."
      alternative={{
        label: "Quit",
        onClick: () => choose("quit"),
        pending: running === "quit",
      }}
      confirmLabel="Minimize to Tray"
      onConfirm={() => choose("minimize_to_tray")}
      busy={running !== null}
    />
  );
}
