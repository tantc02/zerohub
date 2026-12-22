import { AlertDialog } from "radix-ui";
import type { Network } from "../lib/types";
import { Button } from "../ui/controls";

/** Focus starts on Cancel, which AlertDialog does on its own. */
export function RemoveNetwork({ network, close, remove }: { network?: Network; close: () => void; remove: (id: string) => void }) {
  return (
    <AlertDialog.Root open={network !== undefined} onOpenChange={(open) => !open && close()}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="scrim">
          <AlertDialog.Content className="dialog sheet">
            <AlertDialog.Title asChild><h2 style={{ marginBottom: 8 }}>Remove {network?.name}?</h2></AlertDialog.Title>
            <AlertDialog.Description asChild>
              <div className="dim pretty">
                <p>This disconnects the network and deletes its keys and settings from this device. To use it again, you’ll need to sign in or get a new setup key.</p>
                <p style={{ marginTop: 10 }}>Your other networks aren’t affected.</p>
              </div>
            </AlertDialog.Description>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 22 }}>
              <AlertDialog.Cancel asChild><Button>Cancel</Button></AlertDialog.Cancel>
              <AlertDialog.Action asChild><Button kind="destructive" onClick={() => network && remove(network.id)}>Remove network</Button></AlertDialog.Action>
            </div>
          </AlertDialog.Content>
        </AlertDialog.Overlay>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}
