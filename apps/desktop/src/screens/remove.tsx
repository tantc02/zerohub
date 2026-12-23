import { AlertDialog } from "radix-ui";
import type { ReactNode } from "react";
import type { Network } from "../lib/types";
import { Button } from "../ui/controls";

/** Asks before something is taken away or turned off. Focus starts on Cancel, which AlertDialog does on its own. */
export function Confirm(props: { open: boolean; close: () => void; title: string; action: string; kind?: "destructive" | "primary"; run: () => void; children: ReactNode }) {
  return (
    <AlertDialog.Root open={props.open} onOpenChange={(open) => !open && props.close()}>
      <AlertDialog.Portal>
        <AlertDialog.Overlay className="scrim">
          <AlertDialog.Content className="dialog sheet">
            <AlertDialog.Title asChild><h2 style={{ marginBottom: 8 }}>{props.title}</h2></AlertDialog.Title>
            <AlertDialog.Description asChild><div className="dim pretty">{props.children}</div></AlertDialog.Description>
            <div style={{ display: "flex", justifyContent: "flex-end", gap: 8, marginTop: 22 }}>
              <AlertDialog.Cancel asChild><Button>Cancel</Button></AlertDialog.Cancel>
              <AlertDialog.Action asChild><Button kind={props.kind ?? "destructive"} onClick={props.run}>{props.action}</Button></AlertDialog.Action>
            </div>
          </AlertDialog.Content>
        </AlertDialog.Overlay>
      </AlertDialog.Portal>
    </AlertDialog.Root>
  );
}

export function RemoveNetwork({ network, close, remove }: { network?: Network; close: () => void; remove: (id: string) => void }) {
  return (
    <Confirm open={network !== undefined} close={close} title={`Remove ${network?.name}?`} action="Remove network" run={() => network && remove(network.id)}>
      <p>This disconnects the network and deletes its keys and settings from this device. To use it again, you’ll need to sign in or get a new setup key.</p>
      <p style={{ marginTop: 10 }}>Your other networks aren’t affected.</p>
    </Confirm>
  );
}
