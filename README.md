# Extenda BLE

Two applications for secure remote BLE access. Rust + Tauri 2 + Nuxt 4 + Vue +
Tailwind CSS + Vue Bits + PNPM. Direct local-network connections are the default;
no cloud service, SSH, or VPN is required.

- **Server:** continuously scans its BLE adapter, streams current advertisements,
  and executes authenticated GATT operations on nearby peripherals.
- **Client:** receives live devices, discovers services, reads/writes
  characteristics, and captures notifications inside the application.

The Client does **not** inject peripherals into OS Bluetooth settings. Native
adapter forwarding requires a separate platform integration; the old Windows
prototype is archived in `legacy/v1` and is excluded from v2. Android uses in-app
remote GATT access, following the revised project scope.

| Product | Windows | Debian | Arch | Android |
| --- | --- | --- | --- | --- |
| Server | UI + CLI | .deb UI + CLI binary | split PKGBUILD | not targeted |
| Client | UI + CLI | .deb UI + CLI binary | split PKGBUILD | Tauri APK |

Build recipes and CI jobs cover these targets. Configured targets are not proof
of successfully produced or hardware-tested packages. Windows builds are unsigned
and need WebView2. Android CI produces a development APK; production releases need
your signing identity.

## First LAN connection

1. Run Server on a machine with a BLE adapter. On Linux enable BlueZ and grant
   its unprivileged user the appropriate Bluetooth D-Bus access.
2. Choose a stable LAN IP/DNS name. In Server UI enter a **new private identity
   directory**, enter that IP/name under Certificate hostname/IP, and click
   **Create new identities**. The CLI equivalent is:

   ```sh
   extenda-server provision --directory ./identity --hostname 192.168.1.10
   extenda-server run --bind 0.0.0.0:7443 --identity ./identity
   ```

3. Securely transfer `ca.pem`, `client.pem`, and `client.key` to the intended
   Client. Keep `server.key` on the Server. Use a trusted local transfer or an
   existing authenticated channel. On Windows use a private user directory and
   review its inherited ACLs. The client bundle grants full GATT control.
4. Permit TCP 7443 from authorized Clients through the Server firewall. Start
   Server with its identity directory and LAN bind address. CLI defaults to
   loopback unless you explicitly supply another bind address.
5. In Client enter `https://192.168.1.10:7443`, import its three credential files,
   and connect. The endpoint must match the Server certificate's hostname/IP.
6. Select a peripheral, discover services, select a characteristic, then read,
   observe, or write hex bytes. Writes require confirmation and execute once.

Explicit Server `--demo`/UI demo mode streams a labelled simulated sensor, still
over mutual TLS. It cannot execute GATT operations.

## Build and develop

Install stable Rust, Node 24+, PNPM 12.25.1 and the native
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install --frozen-lockfile
pnpm ui:check
pnpm ui:build
cargo test -p extenda-core -p extenda-server -p extenda-client
cargo clippy --workspace --all-targets --all-features -- -D warnings
```

- Windows: `./scripts/build-windows.ps1` produces separate Server/Client ZIPs.
  In these ZIPs the regular `.exe` launches the UI; terminal commands use the
  `extenda-server-cli.exe` / `extenda-client-cli.exe` executables.
- Debian: install libdbus-1-dev, libwebkit2gtk-4.1-dev, build-essential, libssl-dev,
  librsvg2-dev, libayatana-appindicator3-dev, pkg-config, patchelf, and cmake;
  run `bash scripts/build-debian.sh`. Build on the oldest Debian release you target;
  Ubuntu-built packages may require newer libraries.
- Arch: from this checkout run `cd packaging/arch && makepkg` as a non-root user.
- Android: set ANDROID_HOME/NDK_HOME, install the arm64 Rust target, generate UI,
  then `cd apps/tauri && pnpm exec tauri android build --apk --debug --target aarch64`.
  The generated project is committed; Server features are not compiled in.
- UI development: run `pnpm ui:dev` and `pnpm client:dev` in separate terminals.

Conventional Commits are enforced by commitlint/Husky and CI, e.g.
`feat(server): stream authenticated advertisement snapshots`.

See [architecture](docs/architecture.md), [security](docs/security.md), and
[optional cross-network access](docs/cross-network.md).

Our code is MIT licensed. Vendored Vue Bits source retains its separate
[MIT + Commons Clause license](apps/ui/app/components/VUE-BITS-LICENSE.md).
