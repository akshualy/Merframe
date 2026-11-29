import type { ReactNode } from "react";

import {
  AlertDialog,
  AlertDialogCancel,
  AlertDialogContent,
  AlertDialogDescription,
  AlertDialogTitle,
} from "@/components/ui/alert-dialog";
import { Button } from "@/components/ui/button";
import { DialogFooter, DialogHeader } from "@/components/ui/dialog";

function ConfirmDialog({
  open,
  onOpenChange,
  title,
  description,
  confirmLabel,
  alternative,
  busy = false,
  destructive = false,
  confirmDisabled = false,
  onConfirm,
  onStop,
  children,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
  title: string;
  description: ReactNode;
  confirmLabel: string;
  alternative?: { label: string; onClick: () => void; pending?: boolean };
  busy?: boolean;
  destructive?: boolean;
  confirmDisabled?: boolean;
  onConfirm: () => void;
  onStop?: () => void;
  children?: ReactNode;
}) {
  return (
    <AlertDialog open={open} onOpenChange={onOpenChange}>
      <AlertDialogContent className="sm:max-w-md">
        <DialogHeader>
          <AlertDialogTitle>{title}</AlertDialogTitle>
          <AlertDialogDescription>{description}</AlertDialogDescription>
        </DialogHeader>
        {children}
        <DialogFooter>
          {onStop ? (
            <Button variant="outline" pending={busy} onClick={onStop}>
              Stop
            </Button>
          ) : (
            <>
              <AlertDialogCancel disabled={busy}>Cancel</AlertDialogCancel>
              {alternative && (
                <Button
                  variant="secondary"
                  pending={alternative.pending}
                  disabled={busy}
                  onClick={alternative.onClick}
                >
                  {alternative.label}
                </Button>
              )}
              <Button
                variant={destructive ? "destructive" : "default"}
                pending={busy && !alternative?.pending}
                disabled={confirmDisabled || busy}
                onClick={onConfirm}
              >
                {confirmLabel}
              </Button>
            </>
          )}
        </DialogFooter>
      </AlertDialogContent>
    </AlertDialog>
  );
}

export { ConfirmDialog };
