# Third-party notices

The installers include:

- **NetBird client 0.85.2**, built from
  [`4e4ed36`](https://github.com/netbirdio/netbird/commit/4e4ed365f7691babb7a44d5d5be85a70784ea8a9)
  with the patches in `patches/netbird`. BSD-3-Clause, Copyright (c) NetBird GmbH & AUTHORS. The
  license text is installed as `licenses/NetBird.txt`.
- **Wintun 0.14.1** (Windows), the signed driver library as published on
  [wintun.net](https://www.wintun.net), under its prebuilt binaries license, installed as
  `licenses/Wintun.txt`.

The files in `crates/zerohub-core/proto` come from NetBird, BSD-3-Clause.

Rust, Go and JavaScript dependencies are listed in `Cargo.lock`, NetBird's `go.mod` and
`apps/desktop/pnpm-lock.yaml`, and keep their own licenses.
