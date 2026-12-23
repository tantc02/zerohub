# Not designed yet

These states exist but the design does not cover them. The app uses parts of the design that are
already there. Replace the stand-in once there is a design.

| State | Stand-in |
|---|---|
| A network fails for another reason than a silent server or a stopped service | Like a silent server: "Can’t connect", the message, "Try again now" |
| The helper is outdated | The first setup again |
| Setup fails although permission was given | The message instead of "Permission wasn’t given…", and "Try again" |
| The user's NetBird is too old for ZeroHub (before 0.60) | Setup installs ZeroHub's copy. In Details, the choice is disabled and says "is too old for ZeroHub" |
| The user's NetBird is at its limit of two networks (macOS) | Add network says so, and "Continue in browser" is disabled |
| More than two networks, and the user picks their own NetBird | The choice stays, with a message below |
| The user removes their NetBird while ZeroHub uses it | Networks go on with the copy the helper made. Services offers "Install" for ZeroHub's own |
| No disk space, or installing is blocked by a policy | The message of the system |
| NetBird is turned off, but its networks are still in the list | Turning one on fails, and only the command line says why |
| Restarting the helper is denied or fails | The banner stays |
| Another failed action, such as an import or a login link that cannot be opened | Nothing visible besides the state |
| Two networks answer for the same domain | A warning in the command line only |
| The helper is from an older version | The first setup, on Overview, Routes and Activity. Its words don’t say that this is an update |
| The network of the NetBird app, which ZeroHub can only turn on and off | A normal network. Its line says “In the NetBird app”, it has no pencil, its Options tab says where to change them, and “Sign in” is “Open NetBird” |
| Several networks turned off because of their addresses | One notice after the other |
| Resources of a network that is not connected | The messages of the Peers tab, with "resources". They are only known while connected |
| The tray panel after the last network was removed | "No networks left", the rest as before the first one |
| No networks in the list while the helper is starting, stopped or outdated | Nothing is claimed: no "No networks yet", no "Add network" |
| Routes without networks while the NetBird app is connected | The table with the routes of the NetBird app |
| Never signed in, as opposed to an expired sign-in | "Off" until connected for the first time |

## Where the app differs from the design

| Design | App | Why |
|---|---|---|
| ZeroHub downloads NetBird, with progress and Cancel | Its copy comes with the app and is only put in place | It has two patches without which three networks, or two on Windows, cannot run. Nobody else publishes that build |
| The managed copy: version, "Signed by NetBird", updates "Automatic" | "adapted by ZeroHub", "Not signed", "With ZeroHub" | It is not NetBird's own build |
| On Windows, ZeroHub uses the official NetBird | It always uses its own copy, and Details shows no choice | All daemons of an unchanged NetBird use the same network adapter |
| Cancel while setting up | No button | Only the prompt takes time, and it has its own Cancel |
| Turning off the network of the exit node pauses internet traffic, and the question says so | Traffic goes out directly, and the question does not mention it | Saying “paused” would be untrue: there is no kill switch yet, see security.md |
| “Disconnect all” becomes “Reconnect N” and turns on what was on before | “Connect all”, which skips networks that don’t fit | Not built yet |
| Tailscale | Not shown | Not supported yet, see [providers.md](providers.md) |
| Import: "ZeroHub then runs them in place of the NetBird app." | Adds "so turn them off there first" | ZeroHub does not touch the NetBird app. It refuses to connect a network that runs there already |
| The banner of a stopped helper does not mention the prompt | A sentence says that the system will ask | The prompt should never come as a surprise |
