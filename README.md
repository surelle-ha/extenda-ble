# extenda-ble

One Rust + Tauri desktop application for sharing local BLE devices and bridging
remote GATT services through a real local Bluetooth radio. Nuxt/Vue, PNPM,
Tailwind, Vue Bits and Anime.js provide the dark, paged interface.

```text
Phone / BLE app ⇄ BLE ⇄ Local PC (Receive) ⇄ network ⇄ Remote PC (Share) ⇄ BLE ⇄ Peripheral
```

Install the same application on both PCs. **Share** exports nearby devices;
**Receive** connects to another PC and can advertise one selected remote device
through the local radio; **Both directions** runs those functions independently.
Reverse the addresses and roles to reverse the stream. LAN operation is the
default; [Tailscale is optional routing](docs/cross-network.md).

## Desktop interface

The default window is 430 × 840 logical pixels, with a dark theme, custom Vue
window controls, a sticky header and scrollbars that hide when idle. Devices and
Settings sit in the floating bottom navigation. The center circle starts or stops
the configured directions. A device opens its own page with a Back button in the
header. Transitions respect reduced-motion preferences.

Typography uses IBM Plex Sans for the interface and IBM Plex Mono for device IDs,
signal readings and diagnostics. Fontsource packages bundle the fonts locally for
offline use; their Open Font License is included in each package. Shared font
tokens and typography rules live in `apps/ui/app/assets/main.css`.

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
   Use the Windows setup installer or Linux AppImage for in-app updates. The Windows
   portable ZIP contains `extenda-ble.exe` and `extenda-ble-cli.exe`. Windows builds
   are not Authenticode-signed and require WebView2. Linux needs BlueZ and appropriate D-Bus access.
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
6. Choose a device and **Start BLE bridge**. **Published** means services exist
   but Windows advertising is pending or paused. When its status says **Advertising**,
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
client authentication. A persistent warning appears in the UI, and the CLI warns
on startup. It is never an automatic fallback after a TLS failure. Restrict the
listener/firewall to intended peers; anyone who can reach it can control BLE.

```powershell
# On the sharing PC
extenda-ble-cli serve --bind 192.168.1.10:7443 --allow-insecure
# On the receiving PC: list remote advertisements
extenda-ble-cli stream --endpoint http://192.168.1.10:7443 --allow-insecure
# Publish the selected remote device through the receiving PC's Windows radio
extenda-ble-cli bridge --endpoint http://192.168.1.10:7443 --allow-insecure --device DEVICE_ID
```

## Build and verify

The desktop app checks for new releases automatically and offers **Install and
restart** in Settings. Use the Windows setup installer or Linux AppImage for
in-app updates; portable ZIP, Debian and Arch installations display their update
instructions. See [updater setup and signed releases](docs/updater.md).

Install stable Rust, Node 24+, PNPM 12.25.1 and
[Tauri prerequisites](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install --frozen-lockfile
pnpm ui:check
pnpm ui:test
pnpm ui:build
cargo test --locked -p extenda-core -p extenda-server -p extenda-client
cargo clippy --workspace --all-targets --locked -- -D warnings
```

- Windows: `./scripts/build-windows.ps1` → `dist/v3/extenda-ble-windows-x64.zip`.
- Debian: `bash scripts/build-debian.sh` → unified .deb and CLI.
- Arch: `cd packaging/arch && makepkg` as a non-root user.
- Development: `pnpm ui:dev` and `pnpm app:dev` in separate terminals.

Commitlint/Husky and CI use Conventional Commits, e.g.
`feat(bridge): relay remote GATT through a local Windows radio`.

See [architecture](docs/architecture.md) and [security/recovery](docs/security.md).
Our code is MIT; vendored Vue Bits retains its separate
[MIT + Commons Clause license](apps/ui/app/components/VUE-BITS-LICENSE.md).

## Installation, operation and troubleshooting

Compare each download's SHA-256 with the release's `SHA256SUMS.txt`. On Windows,
extract into a versioned directory and keep the package files together. For Debian
use `sudo apt install ./extenda-ble_VERSION_amd64.deb`; for Arch use
`sudo pacman -U ./extenda-ble-VERSION-1-x86_64.pkg.tar.zst`. Start BlueZ and grant
the signed-in user the required D-Bus access on Linux. Start the desktop binary
`extenda-ble`, or use the separately supplied `extenda-ble-cli`.

Keep identities outside installation folders and preserve them on upgrade. The
application identifier remains `com.extenda.ble`, retaining existing non-secret
preferences across the executable rename. The app does not install itself into
OS startup. Optional auto-start starts configured roles when the app is launched.
For unattended Windows sharing use a logon task in the signed-in user session;
see the [Windows guide](docs/windows-setup.md).

| CLI command | Purpose |
| --- | --- |
| `provision --directory NEW_PRIVATE_DIR --hostname HOST` | Generate host/client identity bundle; does not retain CA private key |
| `serve --bind IP:7443 --identity HOST_DIR` | Share advertisements and GATT; `--adapter INDEX` selects adapter |
| `stream --endpoint https://HOST:7443 --identity CLIENT_DIR` | Print NDJSON advertisement snapshots with reconnect backoff |
| `bridge --endpoint https://HOST:7443 --identity CLIENT_DIR --device ID` | Publish a selected remote peripheral through a supported Windows radio |
| `adapter` | Report peripheral capability; this alone does not prove advertising works |
| `check --endpoint https://HOST:7444 --identity CLIENT_DIR` | Test an explicitly simulated remote echo; does not test local BLE |

Use `extenda-ble-cli COMMAND --help` for all options. On Windows, run a local
binary as `.\extenda-ble-cli.exe`. `serve --demo` replaces physical scanning with
the labelled `demo-sensor` fixture. Use a separate port if another host is running.
Do not run GUI and CLI hosts on the same address/port.

| Symptom | Check |
| --- | --- |
| TLS error | Endpoint matches certificate IP/name; correct CA/client cert/key; correct PC clocks |
| Connection refused or timeout | Host started; reachable bind address; route/firewall; port not occupied |
| Connected, empty list | Sharing radio/session/permissions; peripheral advertising; Diagnostic device off |
| Listed but phone sees nothing | Start its bridge; check peripheral support and advertising state; scan for local PC identity |
| GATT busy | Stop manual inspector/other bridge; one bridge owns the host adapter controller at a time |
| Published but not Advertising | Windows may pause advertising; test with a physical central; check driver/radio |
| Proprietary app cannot use bridge | Check service support, advertising filters, identity/authentication and timing assumptions |
| Notification too large | Local MTU cannot carry it; bridge fails rather than truncating the value |

Scanning, receiving, bridge setup and GUI hosting retry with bounded backoff.
Failed bridges close the old session and withdraw local providers before retry.
Pending operations fail; reads/writes are never replayed. A timed-out write may
have completed: verify peripheral state before retrying. Pairing, permissions and
driver failures can need manual intervention. Closing stops the app's directions;
minimizing keeps them running.

Validation includes a software diagnostic echo and a user-designated physical
Canada peripheral. With the local Silug Devtool stopped, a fresh phone connection
discovered the sole mirrored F021 service and received live F024 notifications
through the mTLS bridge. Application commands, device authentication and general
Silug compatibility remain unverified. The laptop still uses its own E8A Bluetooth
identity; that name alone does not establish the source. See [validation scope](docs/validation.md).
