# Architecture

## Deployment

The same extenda-ble desktop binary is installed on both PCs. Hosting, receiving,
and local advertising have separate lifetimes. One-way use enables hosting on A
and receiving/advertising on B; reversing those roles reverses the stream. Both
PCs can enable both directions, subject to Bluetooth adapter concurrency support.
No cloud, SSH tunnel or VPN is required for LAN operation.

## Workspace

- `crates/core`: versioned advertisement protocol, bridge messages/profile, PKI provisioner.
- `crates/server`: BLE scanning, bounded one-shot inspector operations, HTTP/mTLS host,
  persistent per-device WebSocket bridge sessions and two labelled diagnostic peripherals.
- `crates/client`: authenticated discovery/inspector client, WebSocket session actor,
  Windows peripheral-role advertising and GATT callback forwarding.
- `crates/cli`: one desktop CLI with provision/serve/stream/bridge/adapter commands.
- `apps/tauri`: one desktop application; independent host/stream/bridge tasks and
  non-secret preferences. All network and Bluetooth work runs in Rust.
- `apps/ui`: Nuxt/Vue pages, connection composable, floating navigation, dark tokens,
  portrait window shell, sticky custom titlebar, idle scrollbar behavior,
  Anime.js page transitions and vendored Vue Bits source.
- `packaging`, `scripts`, `.github/workflows`: unified desktop builds. Android is retired.
- `legacy/v1`: excluded historical adapter-forwarding prototype.

## Data paths

`GET /v2/stream` sends newline-delimited live advertisement snapshots every two
seconds. Entries expire after 30 seconds. It describes the sharing PC's radio;
it does not create Android/Windows system scan entries by itself.

`POST /v2/execute` is a bounded manual inspector. Each action connects, discovers,
executes once and disconnects. It is intentionally separate from continuous use.

`GET /v3/bridge` upgrades to one WebSocket per remote peripheral. The first command
opens a device and returns a typed service/characteristic profile. The connection
then serializes numbered read/write/subscribe requests while streaming notifications
and heartbeats independently. Ownership is scoped to the remote device, shared
between bridge sessions and one-shot inspector operations. Different devices can
have independent sessions; a competing owner of the same device receives a busy
error. An application limit of eight sessions bounds resource use. This is not a
claim that every Bluetooth controller supports eight connections.

The scanner's adapter lock is held only to obtain its adapter handle. It is not
held during a peripheral connection or a WebSocket session. Dropping or cancelling
a session initiates bounded peripheral disconnection and retains device ownership
until that cleanup finishes or times out. Shutdown rejects new owners and waits
for existing ownership/cleanup to drain, with a bounded deadline.

This Server concurrency does not add separate identities to the Windows receiver.
That requires an independently qualified peripheral backend. The current desktop
UI still selects one bridge at a time.

The Windows receiver creates GattServiceProvider instances and local characteristics.
OS read/write callbacks forward operations over that session. Subscription changes
subscribe/unsubscribe the remote characteristic. Remote notifications are delivered
to local subscribers; oversize notifications fail instead of being silently truncated.
The local radio provides its own identity. Reserved Windows services, original
pairing/MAC identity, custom descriptors and secondary services are not emulated.

## Recovery

Discovery and bridge setup retry with bounded backoff. Losing a remote bridge
withdraws local advertisements and establishes a fresh session. Pending operations
fail; no GATT read/write is replayed. Backend scanning retries after adapter errors.
UI hosting and receiving can each be stopped without affecting the other direction.
Exit stops advertisements, aborts receiving, and gives the local host a cleanup window.
