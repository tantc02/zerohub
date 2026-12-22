# Contributing

## Set up

You need Rust, Node.js 22 and pnpm. Go is only needed to build the NetBird client.

```bash
cd apps/desktop
pnpm install
pnpm dev        # the interface with made-up data, in a browser
```

`src/dev/mock.ts` lists the options, for example
`http://127.0.0.1:5317/?platform=windows&theme=dark&count=15&window=tray`.

To run the real app without touching your system, start the helper in dev mode. It needs no
administrator, creates no interfaces and offers each network as a SOCKS5 proxy instead:

```bash
cargo run -p zerohub-helper -- dev --dir /tmp/zerohub --netbird /path/to/netbird
ZEROHUB_HELPER_ADDR=/tmp/zerohub/helper.sock pnpm --dir apps/desktop tauri dev
```

## Before a pull request

```bash
pnpm --dir apps/desktop test && pnpm --dir apps/desktop build
cargo test --workspace
```

- Every feature works on macOS and on Windows. Say what you could not test.
- New providers implement the traits in `crates/zerohub-core/src/provider`. Nothing outside that
  directory should know which client runs.
- New requests to the helper take ids, not paths, commands or arguments.
- The interface follows the design. Screens that have none yet are listed in
  [docs/design-gaps.md](docs/design-gaps.md); ask there instead of inventing one.
- No real host names, addresses, keys or names in code, tests, logs or screenshots.
