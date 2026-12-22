# Providers

The goal is one app for every zero trust client, with as little to install as possible. This is
from source code and documentation, December 2026. Tailscale and Cloudflare were **not tried**.

| | NetBird | Tailscale | Cloudflare Zero Trust |
|---|---|---|---|
| Status | Supported | Next | Later |
| Client | Open, BSD-3-Clause | `tailscaled` is open, BSD-3-Clause | Closed |
| Can be included | Yes | Yes | No, users install Cloudflare's client |
| Several networks at once | One daemon each | Possible, one daemon per tailnet | Documented only as switching between organizations |
| Control | gRPC | LocalAPI, HTTP over a socket or pipe | `warp-cli` |

## Tailscale

`--socket`, `--statedir`, `--tun` and `--port` separate most of it. What remains:

- **DNS.** Every tailnet uses `100.100.100.100`, so the system cannot send two of them there. Turn
  DNS off in the daemons and run a small proxy that asks each one through its LocalAPI.
- **Addresses.** Peers are in `100.64.0.0/10`, like those of NetBird. Tailscale changes from one
  /10 route to a route per peer when another interface uses the range. The order of connecting has
  to be tested.
- **Windows.** The adapter GUID and the firewall rule `Tailscale-In` are fixed, as in NetBird, and
  need a similar patch.

## Cloudflare Zero Trust

- ZeroHub can only control an installed client: state, on, off, organization.
- Organizations come from an MDM file, and the user
  [switches between them](https://developers.cloudflare.com/cloudflare-one/team-and-resources/devices/cloudflare-one-client/deployment/mdm-deployment/switch-organizations/).
- The client may take all traffic and DNS, so running it next to other networks has to be tested.
- [usque](https://github.com/Diniboy1123/usque) is an open but unofficial client. Not a default
  choice, because Cloudflare does not support it.
