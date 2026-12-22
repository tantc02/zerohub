# Not designed yet

These states exist but the design does not cover them. The app uses parts of the design that are
already there. Replace the stand-in once there is a design.

| State | Stand-in |
|---|---|
| A network fails for another reason than a silent server or a stopped service | Like a silent server: "Can’t connect", the message, "Try again now" |
| The helper is outdated | The first row of the setup, with "This version is too old for ZeroHub" and "Update helper" |
| Setup fails although permission was given | The message in the row, and "Try again" |
| Restarting the helper is denied or fails | The banner stays |
| Another failed action, such as an import or a login link that cannot be opened | Nothing visible besides the state |
| Two networks answer for the same domain | A warning in the command line only |
| An overlap that the installed client wins | The overlap card without a choice |
| More than one overlap on the overview | The first one; Routes shows all |
| A network page without resources or peers | An empty tab |
| Never signed in, as opposed to an expired sign-in | "Off" until connected for the first time |

## Where the app differs from the design

| Design | App | Why |
|---|---|---|
| NetBird is "Not found on this Mac" | "Not set up for ZeroHub yet. ZeroHub uses its own copy…" | NetBird may well be installed; ZeroHub never runs that copy, see [security.md](security.md) |
| Two administrator prompts | Installing the helper also sets up NetBird, so one prompt is enough | The second button is for a missing or outdated NetBird only |
| The banner of a stopped helper does not mention the prompt | A sentence says that the system will ask | The prompt should never come as a surprise |
