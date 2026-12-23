import { ContextMenu } from "radix-ui";
import type { ReactElement } from "react";
import { ip } from "../lib/format";
import type { Network } from "../lib/types";
import { useApp } from "./app";

export function NetworkMenu({ network: n, children }: { network: Network; children: ReactElement }) {
  const { api, run, signIn, rename, remove, halted } = useApp();
  const live = n.wanted || n.state === "needs_login";
  return (
    <ContextMenu.Root>
      <ContextMenu.Trigger asChild>{children}</ContextMenu.Trigger>
      <ContextMenu.Portal>
        <ContextMenu.Content className="menu sheet" collisionPadding={8}>
          <ContextMenu.Item className="item" disabled={halted} onSelect={() => (live ? run(api.change({ cmd: "disconnect", id: n.id })) : signIn(n.id))}>
            {live ? "Disconnect" : "Connect"}
          </ContextMenu.Item>
          <ContextMenu.Item className="item" disabled={!n.address} onSelect={() => run(api.copyAddress(n.id))}>
            <span>Copy address</span>
            {n.address && <span>{ip(n.address)}</span>}
          </ContextMenu.Item>
          <ContextMenu.Item className="item" onSelect={() => run(api.openConsole(n.id))}>Open admin console</ContextMenu.Item>
          {n.managed && <>
            <ContextMenu.Item className="item" disabled={halted} onSelect={() => rename(n.id)}>Rename</ContextMenu.Item>
            <ContextMenu.Separator className="rule" />
            <ContextMenu.Item className="item danger" disabled={halted} onSelect={() => remove(n.id)}>Remove network</ContextMenu.Item>
          </>}
        </ContextMenu.Content>
      </ContextMenu.Portal>
    </ContextMenu.Root>
  );
}
