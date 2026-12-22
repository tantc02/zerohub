# What was tested

State of 2026-12-22, NetBird 0.85.2, macOS 27.0.1 on Apple silicon.

"Lab" means two local NetBird servers with one peer each, and the real helper in dev mode: no
administrator, userspace network. "Real" means interfaces, routes and DNS of the system.

| Question | Real macOS | Lab |
|---|---|---|
| Two networks at once, each with its own daemon, config, socket, interface and port | Pass, next to an installed client | Pass |
| Traffic stays in its network | Pass | Pass, the other network's peer is unreachable |
| Routes offered by a network, by range and by domain | Pass | |
| DNS per network | Pass, separate resolvers | |
| An installed NetBird client keeps working | Pass, also next to another VPN | Pass, routes and DNS of the system unchanged |
| Overlapping routes: first wins, switch, take over on disconnect | **Not tested** | Pass |
| Exit node: only when chosen, only one | **Not tested** | Pass |
| Browser sign-in | Pass | Pass up to the login page |
| Setup key | | Pass |
| A killed daemon comes back, a restarted helper reconnects without a new login | | Pass |
| Removing a network deletes its keys | | Pass |

The real tests used an earlier helper with the stock NetBird client.

The app was run on macOS against the lab: overview, routes, network page, settings, sign-in and
cancel, confirmation before removal, tray panel, quit and disconnect. The Windows look was checked
in a browser with made-up data.

## Not tested yet

- **Anything on Windows.** The code is type-checked for it, and CI builds and runs the unit tests.
- Installing the helper from the app, and updating an older one.
- The included client as administrator, and more than two networks.
- Sleep and wake, changing Wi-Fi, restarting the computer, removing the helper.
- Intel Macs, and macOS before 27. Older versions use another window material.
- The orange dot of the tray icon on a dark menu bar, after its last fix.
