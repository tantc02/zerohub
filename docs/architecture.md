# Architecture

## Why several daemons

A NetBird daemon holds one connection; profiles only switch between networks
([netbird#446](https://github.com/netbirdio/netbird/issues/446)). ZeroHub runs one
daemon per network and does the parts they cannot do alone: keep them apart, decide who
gets a contested route, and write DNS.

| Shared by default | How ZeroHub separates it |
|---|---|
| Socket, state, logs | `--daemon-addr`, `NB_STATE_DIR`, `NB_RUNTIME_DIR`, `--log-file` per network |
| Interface, WireGuard port | `utun101…` or `zerohub1…`, and a free UDP port |
| Host routes (macOS) | A daemon removes every route with its flag on connect. The user's own NetBird has three flags, so two networks fit next to it. The included build runs without a flag and removes nothing: `patches/netbird/0002` |
| Scoped default route (macOS) | Not installed, `NB_USE_LEGACY_ROUTING` |
| DNS | Off in the daemons. The helper writes one `scutil` key or set of NRPT rules per network |
| SSH config | `NB_DISABLE_SSH_CONFIG` |
| Network adapter and firewall rule (Windows) | A GUID and a name per network: `patches/netbird/0001` |

## Processes

```
apps/desktop          crates/zerohub-helper                netbird × n
web view ── Tauri ──  LaunchDaemon (root)          ── gRPC over a socket or pipe
          commands    Windows service (SYSTEM)        only the helper can open
```

- **Web view.** Draws a snapshot and sends requests by id. No plugin is reachable from it.
- **App.** Runs as the user. Polls the helper, updates the tray icon and notifications, asks a
  server whether it is one before adding it, opens login pages, and installs or restarts the helper.
- **Helper.** Supervises the daemons and is the only place that stores networks. Answers one JSON
  line per connection, see `Request` in `crates/zerohub-core/src/model.rs`.

## Services

A service is the client that runs the networks of one kind. The helper stores one choice for each:

| Choice | Runs | Networks |
|---|---|---|
| `installed` | A checked copy of the NetBird the user installed, 0.60 or newer | 2 on macOS, not on Windows |
| `managed` | The build that comes with ZeroHub | 32 |
| `off` | Nothing | |

The first setup takes the user's NetBird if it can, and installs nothing then. Changing the choice
stops the networks of that kind, moves them to free slots and starts them again without a new
login. `Services` in the app never changes the user's own files. [security.md](security.md)
explains which copies are accepted.

## Code

| Module | Purpose |
|---|---|
| `core/model.rs` | Types on disk and on the wire, validation of names and addresses |
| `core/provider` | `Engine` starts and prepares a client, `Session` talks to a running one. NetBird is the only implementation |
| `core/arbiter.rs` | Which network gets which route, domain and exit node. No I/O |
| `core/dns.rs` | Which domains go to which server |
| `helper/manager.rs` | Handles requests |
| `core/provider/netbird/installed.rs` | Finds the user's NetBird, checks signature and version |
| `helper/clients.rs` | Which copy runs, and whether it is in place |
| `helper/task.rs` | One per network: start, log in, follow, restart |
| `helper/board.rs` | What the interface sees, and recent events |
| `helper/platform` | Service, permissions and DNS of each system |
| `desktop/src-tauri/state.rs` | The snapshot and its loop |
| `desktop/src-tauri/helper.rs` | Talks to the helper, and the steps that need an administrator |
| `desktop/src-tauri/services.rs` | What Services shows, setup and switching |
| `desktop/src-tauri/probe.rs` | Checks the address of a new network |
| `desktop/src-tauri/window.rs`, `tray.rs` | Windows, native materials, tray |

## Errors

| Problem | Who notices | What happens |
|---|---|---|
| The server does not answer | NetBird, after up to 30 s | Tried again every 30 s, the error stays visible |
| The client ended | `helper/task.rs` | Started again once; the second time within a minute it waits for the user |
| The setup key is rejected | The login | The dialog stays open, the new network is removed again |
| The helper does not answer | `desktop/src-tauri/state.rs` | After 15 s at login, else at once: a banner, every switch off |
| Helper or NetBird missing or outdated | The app, on every start | The setup screen |

A login can take half a minute, so it gives way to a newer order such as Disconnect.

## Routes

NetBird switches on every route it receives, exit nodes included. Before each connect the helper
therefore writes `deselect_all` to the daemon's state, and then selects what the arbiter allows:

1. An exit node is used only if chosen, and only one.
2. Every other route is used, unless the user switched it off.

Two networks are never on together if they share addresses, because a packet could
not tell which one it is for. Addresses are the network's own range and every route, except exit
nodes and routes the user switched off. The helper enforces this, the app only asks:

- It remembers what each network reached (`Network::reach`), so it can compare networks that are off.
- `Connect` is refused while such a network is on, unless its id is in `switch`. The app asks first.
- Addresses that are not known yet show up after connecting. The network that connected or changed
  last is turned off again, never the one that was there before. So the administrators of one
  network cannot turn off another.
- The network of the installed NetBird app counts too. It can be turned on without ZeroHub, so it is
  never refused; a network that is in its way turns off.
- "Connect all" goes through the list from the top and skips what does not fit.
- A network that reconnects keeps its addresses. One that waits for a sign-in does not.

## The network of the NetBird app

Its active profile is a network like the others, with the id `system`. The helper asks the installed
daemon for its state (`helper/system.rs`) and may call only `Up` and `Down` on it, when the user asks.
Options, routes, the name and the login stay with the NetBird app. Quitting ZeroHub leaves it on.

## DNS

Each network answers for its domains. If two use the same one, such as `netbird.selfhosted`, the
first connected answers and the other shows a warning. Nameserver groups that match every domain
are not applied.

## Adding a provider

Add a variant to `Provider`, implement `Engine` and `Session`, and return it from
`provider::engine`. Then add it to `services.rs` and `clients.rs`,
to `NAMES` in `lib/services.ts`, and to `probe.rs`. See [providers.md](providers.md) for
what is known about the next ones.
