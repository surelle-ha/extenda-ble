# Extenda BLE

One Rust + Tauri desktop application for sharing local BLE devices and bridging
remote GATT services through a real local Bluetooth radio. Nuxt/Vue, PNPM,
Tailwind, Vue Bits and Anime.js provide the dark, paged interface.

```text
Phone / BLE app ⇄ BLE ⇄ Local PC (Extenda) ⇄ network ⇄ Remote PC (Extenda) ⇄ BLE ⇄ Peripheral
```

Install the same application on both PCs. **Share** exports nearby devices;
**Receive** connects to another PC and can advertise one selected remote device
through the local radio; **Both directions** runs those functions independently.
Reverse the addresses and roles to reverse the stream. LAN operation is the
default; [Tailscale is optional routing](docs/cross-network.md).

## Platforms

| Desktop | Share / remote GATT inspector | Advertise a remote GATT device locally |
| --- | --- | --- |
| Windows 11 x64 | Yes | Experimental; adapter must support BLE peripheral role |
| Debian amd64 | Yes | Not implemented |
| Arch x86_64 | Yes | Not implemented |

Android is no longer a build or release target. A nearby phone uses its existing
BLE application to connect to the local PC. The bridge does not install a virtual
Bluetooth adapter in Android or inject remote devices into its operating system.

The Windows bridge publishes supported services under the **local PC's Bluetooth
identity**, not the original device's MAC/name/manufacturer identity. Windows
reserves GAP, GATT, Device Information and Scan Parameters services. Custom
descriptors, secondary/included services, prepared writes, pairing credentials and
identity checks are not transparently cloned. Service-filtered or proprietary
apps require compatibility testing. This is not universal BLE device emulation.

## First connection

1. Download the desktop package from [Releases](https://github.com/surelle-ha/extenda-ble/releases).
   Windows portable ZIP contains `extenda.exe` and `extenda-cli.exe`. Windows builds
   are unsigned and require WebView2. Linux needs BlueZ and appropriate D-Bus access.
2. On the PC near the peripheral, choose **Settings → Share**. Choose its reachable
   listen address (for example `192.168.1.10:7443`).
3. For secure mode, create an identity bundle in a **new private directory**, with
   the exact IP/DNS name the other PC will use. Keep `server.key` on this PC.
4. Transfer only `ca.pem`, `client.pem`, `client.key` through a trusted channel to
   the receiving PC. These credentials permit full GATT control. Restrict inbound
   TCP 7443 in the host firewall to that PC's address.
5. On the receiving PC choose **Receive**, enter `https://192.168.1.10:7443`, and
   import the three files (or import their directory). Press the central connect
   circle. Credentials stay in memory; non-secret settings are saved separately. Optional
   auto-start reloads credentials from your configured private identity directory.
6. Choose a device and **Start BLE bridge**. When its status says **Advertising**,
   scan from the nearby phone. Select the local PC/service, then use its GATT
   characteristics. The remote BLE connection remains open for the bridge lifetime.
7. For two-way use, repeat identity enrollment in the other direction, select
   **Both directions** on each PC, and start a bridge for the intended remote
   peripheral on each. Hardware must support simultaneous central/peripheral use.

See the [Windows setup guide](docs/windows-setup.md) for commands and diagnostics.
The local bridge exposes plain BLE characteristics to nearby clients; network
mTLS does not extend over the separate BLE air link. Pairing and access controls
for a particular peripheral/app must be evaluated separately.

## Optional operation without keys

Both peers must explicitly select **Use without keys · insecure HTTP** or pass
`--allow-insecure`. This uses `http://` / `ws://` without application encryption or
Client authentication. A persistent warning appears in the UI, and the CLI warns
on startup. It is never an automatic fallback after a TLS failure. Restrict the
listener/firewall to intended peers; anyone who can reach it can control BLE.

```powershell
# On the sharing PC
extenda-cli serve --bind 192.168.1.10:7443 --allow-insecure
# On the receiving PC: list remote advertisements
extenda-cli stream --endpoint http://192.168.1.10:7443 --allow-insecure
# Publish the selected remote device through the receiving PC's Windows radio
extenda-cli bridge --endpoint http://192.168.1.10:7443 --allow-insecure --device DEVICE_ID
```

## Build and verify

Install stable Rust, Node 24+, PNPM 12.25.1 and
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install --frozen-lockfile
pnpm ui:check
pnpm ui:build
cargo test --locked -p extenda-core -p extenda-server -p extenda-client
cargo clippy --workspace --all-targets --locked -- -D warnings
```

- Windows: `./scripts/build-windows.ps1` → `dist/v3/extenda-windows-x64.zip`.
- Debian: `bash scripts/build-debian.sh` → unified .deb and CLI.
- Arch: `cd packaging/arch && makepkg` as a non-root user.
- Development: `pnpm ui:dev` and `pnpm app:dev` in separate terminals.

Commitlint/Husky and CI use Conventional Commits, e.g.
`feat(bridge): relay remote GATT through a local Windows radio`.

See [architecture](docs/architecture.md) and [security/recovery](docs/security.md).
Our code is MIT; vendored Vue Bits retains its separate
[MIT + Commons Clause license](apps/ui/app/components/VUE-BITS-LICENSE.md).
