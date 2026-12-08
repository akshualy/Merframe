import { useCallback, useEffect, useState } from "react";
import { ReleaseNotesList } from "@/components/release-notes-list";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { api, logError, openExternal } from "@/lib/bridge";
import { useAppStore } from "@/stores/app-store";
import type { MerframeReleaseNotes } from "@/types";

export function WhatsNewDialog() {
  const saveSettings = useAppStore((state) => state.saveSettings);
  const [notes, setNotes] = useState<MerframeReleaseNotes | null>(null);
  const [open, setOpen] = useState(false);

  useEffect(() => {
    api.unseenReleaseNotes().then(
      (unseen) => {
        setNotes(unseen);
        setOpen(unseen !== null);
      },
      (error) => logError("Release notes", error),
    );
  }, []);

  const close = useCallback(() => setOpen(false), []);

  const handleMute = useCallback(async () => {
    const failure = await saveSettings({ show_release_notes: false });
    if (failure === null) {
      close();
    }
  }, [saveSettings, close]);

  return (
    <Dialog open={open} onOpenChange={setOpen}>
      {notes && (
        <DialogContent className="sm:max-w-lg">
          <DialogHeader>
            <DialogTitle>What's New in Merframe {notes.version}</DialogTitle>
            <DialogDescription>
              You can toggle whether this shows in Settings -&gt; Updates.
            </DialogDescription>
          </DialogHeader>
          <ReleaseNotesList changes={notes.changes} />
          <DialogFooter>
            <Button variant="outline" onClick={handleMute}>
              Don't Show Again
            </Button>
            <Button variant="outline" onClick={() => openExternal(notes.url)}>
              View on GitHub
            </Button>
            <Button onClick={close}>Close</Button>
          </DialogFooter>
        </DialogContent>
      )}
    </Dialog>
  );
}
