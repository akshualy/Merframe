import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogClose,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";

export function InventorySyncIntroDialog({
  open,
  onOpenChange,
}: {
  open: boolean;
  onOpenChange: (open: boolean) => void;
}) {
  return (
    <Dialog open={open} onOpenChange={onOpenChange}>
      <DialogContent>
        <DialogHeader>
          <DialogTitle>Synchronizing Your Inventory</DialogTitle>
          <DialogDescription>
            Your Inventory will be synchronized to Merframe whenever Warframe's
            server sends it to the game client.
          </DialogDescription>
        </DialogHeader>
        <div className="flex flex-col gap-3 text-sm">
          <p>
            That happens when you log in, and whenever you come back from a
            relay or mission. If you're already logged in, leave a relay or
            finish a mission to start using most of Merframe's features (such as
            the Inventory or Foundry page).
          </p>
          <p>
            The bar at the top (next to "Warframe running") shows when your
            inventory was last received. Merframe keeps the latest one, so you
            can keep using it after you close the game.
          </p>
        </div>
        <DialogFooter>
          <DialogClose asChild>
            <Button>Got It</Button>
          </DialogClose>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
