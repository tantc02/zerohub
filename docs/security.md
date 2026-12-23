# Security

## What is protected

ZeroHub starts programs as administrator and holds the keys of private networks. These must hold:

1. A local user other than the one who installed ZeroHub cannot control it or read its keys.
2. The user's own programs can switch networks, but cannot make the helper run a program, write a
   file or use an argument of their choice.
3. A web page, a management server or a peer cannot reach the helper through the app.

| Boundary | Protection |
|---|---|
| App → helper, macOS | The kernel tells the helper who connects. Only root and the installing user are served |
| App → helper, Windows | The pipe admits SYSTEM, administrators and the installing user. Remote clients are refused, and only administrators can create a pipe under `ProtectedPrefix\Administrators` |
| Requests | A closed list, 64 KiB and 10 seconds at most. Networks are addressed by ids the helper made |
| Keys | In a directory only administrators can open, files `0600`. Setup keys are passed on and not stored |
| Programs that run as administrator | The helper and one NetBird, both copied to a directory only administrators can change, see below |
| Daemons | Their sockets are inside the closed directory |
| The NetBird app | The helper asks its daemon for the state and may only connect and disconnect it, as any local user could with NetBird’s own command. Settings, profiles and logins are never changed, and every other request for it is refused |
| Web view | Strict CSP, own files only, no navigation. An allowlist of commands per window and no plugins. It cannot name an address to open, or a program or argument for the administrator prompt |
| Administrator prompt | Three fixed steps: install, put a NetBird in place, restart. Arguments are quoted by the system. Restarting runs the installed copy, which only administrators can change |
| Unknown servers | Before a network is added, the app asks the address for its NetBird key: as the user, with certificate checks, 10 seconds and 16 KiB at most. The helper itself opens no connection to the network |
| Links | `https` only (`http` for this computer), without credentials, from the helper |
| Network | Management servers need `https`, except on this computer |

## Which NetBird runs

The user's own NetBird is in a place that administrator accounts can change without a password, so
the helper never starts that file. It copies it, checks the copy and starts the copy.

| Copy | Accepted when |
|---|---|
| The user's, signed by NetBird | The signature leads to Apple and to the team of NetBird GmbH. A new version is taken over on the next start of a network |
| The user's, from Homebrew or self-built | An administrator agreed in the prompt. A changed file is not taken over until they do again |
| ZeroHub's | It comes with the app, and an administrator agreed to install it |

The app looks for the user's NetBird without administrator rights. It tells the helper only which
of the three to use, never a path.

## Review

Reviewed before the first publication, in December 2026, by hand, with
[cloudflare/security-audit-skill](https://github.com/cloudflare/security-audit-skill) as the
guide for desktop apps, local IPC, web views and supply chain. This was a review by the authors
and their tools, not an independent audit.

Found and fixed:

| Problem | Fix |
|---|---|
| Without an included client, the helper ran the one in `/Applications` as root. Administrator accounts can replace that app without a password, so any program of theirs could have become root | Only copies in `/Library/PrivilegedHelperTools` run |
| NetBird uses exit nodes as soon as they are offered, so connecting to a network could have rerouted all traffic | Every connection starts with all routes off |
| Relative jumps around a plugin call in the Windows installer could have skipped the wrong instructions | Structured conditions |
| The helper tested servers itself, so as administrator, before starting a login | Only NetBird contacts them. A login gives way to newer orders instead |
| GitHub Actions were referenced by movable tags | Pinned to commits |

`Cargo.lock` was checked against OSV and `pnpm-lock.yaml` with `pnpm audit`: no known
vulnerabilities on 2026-12-22. Three crates are reported as unmaintained (`zbus_names`, `zvariant`,
`zvariant_derive`); they are used on Linux only and are not part of the builds. CI repeats both
checks.

## Known limits

- **The confirmation before a removal is part of the web view.** Code that runs in it could remove
  networks, as it could already disconnect them. The CSP allows only the app's own files.
- **An older NetBird passes the check.** Its signature stays valid, so a program with access to
  `/Applications` could bring back a version with known holes, though none before 0.60.
- **Releases are not signed.** A program running as you could change the app before you install
  the helper and so gain administrator rights with your password. Signed builds and a macOS
  package will close this. Until then, build from source or compare checksums.
- **Your own programs can control your networks**, as with NetBird's client. That includes adding
  a network and allowing SSH on it. NetBird then lets peers with access log in as local users of
  this device, though not as root. Do not give an account that must stay limited the helper.
- **DNS can bypass the exit node.** If your DNS server is on the local network, queries still go
  there directly.
- **No kill switch.** When the network of the exit node drops, traffic goes out directly.
- **Names of overlapping domains** are answered by the network that connected first.
- **The administrators of a network** decide which routes and domains it offers. ZeroHub keeps
  networks apart that offer the same addresses; it does not judge what a network offers. A network
  that begins to offer the addresses of another one turns itself off, not the other.
