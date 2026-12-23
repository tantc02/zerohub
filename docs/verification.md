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
| A client that ends twice within a minute stays stopped until "Restart" | | Pass |
| A silent server is tried again every 30 seconds | | Pass, connected 31 s after it came back |
| Other networks connect while one waits for a silent server | | Pass |
| Turning off or removing a network that waits for a silent server | | Pass, within 2 s plus 10 s if it was connected |
| A rejected setup key, a website or a dead address instead of a server | | Pass |
| A server with an untrusted certificate is refused | | Pass |
| The user's own NetBird, two networks, 0.54, 0.55, 0.59, 0.60 and 0.85.2 | | Pass. 0.52 and 0.53 fail to log in |
| Switching to the managed copy and back restarts the networks without a new login | | Pass, 3 s |
| A third network, or going back with three, is refused with the user's own NetBird | | Pass, running networks stay up |
| Turning NetBird off, also across a restart of the helper | | Pass |
| Networks with the same addresses: refused, switched, skipped by “Connect all”, turned off when a server adds a range | | Pass |
| The network of an installed client: on, off, switched, left on when quitting, turned on without ZeroHub. Its files stay the same | | Pass, with a daemon that plays the installed one |

The real tests used an earlier helper with the stock NetBird client.

The app was run on macOS against the lab: overview, routes, network page, settings, sign-in and
cancel, a wrong address and a rejected setup key in the Add dialog, a stopped service and its
restart, rename, a stopped helper, removal, Services with the real NetBird of the Mac and switching to
the managed copy, tray panel, quit and disconnect. The Windows look, the
first setup, Services and every number of networks from 0 to 15 were checked in a browser with made-up data.

## Not tested yet

- **Anything on Windows.** The code is type-checked for it, and CI builds and runs the unit tests.
- Installing and restarting the helper from the app, and a denied administrator prompt. Updating it worked once.
- Turning the real NetBird app off and on from ZeroHub.
- The text of "Copy details".
- Adding a server on the internet from the app: here a firewall held the connection of the test
  program. TLS was tested with a local server.
- The included client as administrator, and more than two networks.
- Copying the user's NetBird as administrator, and the prompts of Services. Only the signature check
  itself was tried. The lab used the same program for both copies.
- Sleep and wake, changing Wi-Fi, restarting the computer, removing the helper.
- Intel Macs, and macOS before 27. Older versions use another window material.
- The orange dot of the tray icon on a dark menu bar, after its last fix.
