# Architecture

```text
Server UI / CLI -> scanner + GATT executor -> OS BLE adapter -> peripherals
                     |
                 mutual TLS HTTPS
                     |
Client Rust transport -> Tauri events -> Nuxt / Vue / Tailwind / Vue Bits UI
```

There are two products and a shared library:

- `crates/core`: versioned protocol, validation, explicit identity provisioning.
- `crates/server`: scanner cache, serialized GATT executor, HTTPS listener, CLI.
- `crates/client`: platform-independent network transport and CLI.
- `apps/tauri`: Rust IPC, role-specific application builds, Android project.
- `apps/ui`: statically generated shared Nuxt frontend. Rust determines its role.
- `packaging`: native build recipes. `legacy/v1` preserves the superseded prototype.

Server and Client have separate application identifiers. Android compiles only
the Client; it needs no local Bluetooth permission or scanner dependency.

## Streaming and execution

`GET /v2/stream` returns NDJSON current-state snapshots every two seconds.
Discovery/update/manufacturer/service events refresh last-seen times. Devices
expire after 30 seconds. Snapshots contain up to 256 devices, with IDs, names,
RSSI, UUIDs, hex manufacturer/service data, and last-seen timestamps. A sequence
number identifies updates and resets when Server restarts.

This is aggregated discovery, not lossless radio-packet capture. OS duplicate
filtering affects update rates. Watch channels retain only the latest snapshot;
slow Clients skip intermediate snapshots instead of accumulating a queue.
Scanner failures are reported to Clients and retried after three seconds.

`POST /v2/execute` performs one validated GATT command. Concurrent commands return
adapter-busy. Operations connect, discover, execute, and disconnect; pairing/bonding
is handled by the Server OS. GATT work is bounded to 40 seconds plus best-effort
cleanup. Notifications are collected for 1–30 seconds or 256 events. The UI uses
ten seconds. Writes use write-with-response and are never replayed automatically.

Client heartbeats time out after 15 seconds; reconnect backoff caps at 30 seconds.
Stale devices disappear on a failed connection. Android suspension can interrupt
network tasks: this is not an Android foreground service.

## UI and native access

A compact connection rail leads to a live peripheral list and GATT inspector.
On phones these stack vertically. Empty, loading, error, recovery and explicit
demo states remain visible. Inputs have labels; writes require confirmation.
Vue Bits supplies the reduced-motion-aware entry animation. No CDN is required.

The Client makes remote devices usable inside Extenda. It does not register
virtual peripherals for arbitrary third-party applications. Native desktop adapter
forwarding remains a separate integration; stock Android does not provide an app
API to install a virtual Bluetooth controller. This limitation is explicit rather
than hidden behind a simulated device list.
