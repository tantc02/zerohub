<p align="center">
  <img src="docs/images/logo.svg" width="96" height="96" alt="ZeroHub">
</p>
<h1 align="center">ZeroHub</h1>
<p align="center">Run several zero trust networks at the same time, from one app.</p>
<p align="center">
  <a href="https://github.com/tantc02/zerohub/actions/workflows/ci.yml"><img src="https://github.com/tantc02/zerohub/actions/workflows/ci.yml/badge.svg" alt="CI"></a>
  <a href="LICENSE"><img src="https://img.shields.io/badge/license-BSD--3--Clause-blue" alt="License: BSD-3-Clause"></a>
  <img src="https://img.shields.io/badge/platform-macOS%20%7C%20Windows-lightgrey" alt="macOS and Windows">
</p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/images/overview-dark.png">
  <img src="docs/images/overview-light.png" alt="The overview with five networks, three of them connected">
</picture>

A NetBird client is connected to one network at a time. If you work with a company network, a
client's network and your home lab, you keep switching. ZeroHub gives every network its own
daemon, interface, port and DNS, and connects them side by side. A NetBird client you already
have keeps working.

> [!WARNING]
> ZeroHub is in early development and has no signed release yet. On macOS it was used with real
> networks. **On Windows it compiles, but has never been run.** What was tested, and what was not,
> is in [docs/verification.md](docs/verification.md).

## Features

- **Several networks at once.** Up to 32, each isolated from the others.
- **Works with the connection you already have.** The network of your NetBird app shows up in the
  list, and you turn it on and off there. ZeroHub changes nothing else about it.
- **Networks with the same addresses are kept apart.** ZeroHub asks before it turns one off for
  the other, and shows which ones can't be on together.
- **One exit node at a time**, picked across all networks. None is used unless you choose it.
- **DNS per network.** Each network answers for its own domains only.
- **Uses the NetBird you have** on macOS, or brings its own. Install ZeroHub and nothing else.
- **Browser sign-in or setup keys**, and import of the profiles of an installed NetBird.
- **Menu bar and system tray** panel, light and dark, native window materials.
- **Command line** for the same helper.

## Providers

| Provider | Status |
|---|---|
| [NetBird](https://netbird.io), cloud and self-hosted | Supported, client included |
| Tailscale | Planned next |
| Cloudflare Zero Trust | Planned |

What each of them needs is in [docs/providers.md](docs/providers.md).

## Build from source

You need [Rust](https://rustup.rs), [Go](https://go.dev/dl/), [Node.js](https://nodejs.org) 22 with
[pnpm](https://pnpm.io), and the [Tauri prerequisites](https://tauri.app/start/prerequisites/).
On Windows, run the script in Git Bash.

```bash
git clone https://github.com/tantc02/zerohub.git
cd zerohub
scripts/bundle.sh
```

The first run also builds the NetBird client, from a pinned commit with the two small patches in
[patches/netbird](patches/netbird). The installer ends up in `target/release/bundle`.

When you add the first network, ZeroHub asks for an administrator once, to install its helper.

### Command line

```bash
cargo build --release -p zerohub-cli
target/release/zerohub add work https://netbird.example.com
target/release/zerohub connect work
target/release/zerohub list
```

### Remove

Remove your networks in the app first, which also takes this device out of them. Then:

```bash
sudo /Library/PrivilegedHelperTools/dev.zerohub.helper uninstall
```

On Windows the uninstaller removes the service.

## How it works

```
ZeroHub (Tauri, your user)  ──  Unix socket or named pipe  ──  zerohub-helper (administrator)
                                                                 ├─ netbird, network A
                                                                 ├─ netbird, network B
                                                                 └─ routes and DNS of all of them
```

| Path | Contents |
|---|---|
| `apps/desktop` | The app: React and Radix UI in `src`, Tauri in `src-tauri` |
| `crates/zerohub-core` | Model, route and DNS rules, protocol, provider interface |
| `crates/zerohub-helper` | The privileged service |
| `crates/zerohub-cli` | The `zerohub` command |
| `patches/netbird` | Patches for the included NetBird client |

Read [docs/architecture.md](docs/architecture.md) for the details.

## Security

The app has no rights of its own; a small helper does, and accepts a fixed list of requests from
one user. The threat model, the review and the known limits are in
[docs/security.md](docs/security.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## Contributing

Issues and pull requests are welcome, most of all from people who can try it on Windows. Start
with [CONTRIBUTING.md](CONTRIBUTING.md).

## License

[BSD-3-Clause](LICENSE). Included software is listed in
[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md).

ZeroHub is an independent project. It is not affiliated with NetBird, Tailscale or Cloudflare.
