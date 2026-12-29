# Linux HCI qualification tools

Experimental Rust tools for testing an explicitly selected physical Bluetooth
controller. They are isolated from Extenda's desktop release workspace and do not
install drivers, install WSL, bind USB devices or select a controller by vendor.

The implementation uses Linux HCI sockets and has no Cargo dependencies. These
tools are not a production Bluetooth host stack or a remote-device proxy.

## Build

On Linux with Rust installed:

```sh
cargo build --release --manifest-path tools/hci-qualification/Cargo.toml
```

The binaries are under this directory's `target/release/`. A physical controller
must already be available to Linux with working firmware and kernel drivers.
When using WSL, explicit USB passthrough is required first.

## Read capabilities

Determine the intended controller index using Linux Bluetooth tools. For example,
`hci0` has index `0`. Then, with the controller powered on:

```sh
sudo tools/hci-qualification/target/release/extenda-hci-capabilities 0
```

This sends read-only HCI queries for version, supported commands, LE features,
advertising-data length and supported advertising-set count. It does not enable
advertising. Socket access requires the appropriate Linux capabilities, typically
provided by root for an isolated qualification test.

## Two-identity fixture

Use only after agreeing to interrupt the selected controller's existing Bluetooth
connections. The fixture takes exclusive HCI user-channel ownership. Release any
BlueZ owner and power down the selected controller first. In an isolated VM with
only the authorized test adapter, the preparation used was:

```sh
sudo systemctl stop bluetooth
sudo btmgmt --index 0 power off
sudo tools/hci-qualification/target/release/extenda-two-identities 0 900
```

The arguments are controller index, maximum run duration in seconds and optional
mode (`legacy`, `extended` or `directed`). Duration
defaults to 900 seconds and is capped at 1800. SIGINT/SIGTERM request cleanup.
The fixture disables advertising and resets its controller on normal exit. The
caller remains responsible for returning adapter ownership to the original OS.

`extended` uses extended connectable, non-scannable advertisements. `directed`
starts with legacy advertisements, then targets the remaining identity at the
first connected phone. These are comparison modes, not a proven workaround.
The follow-up run still failed concurrent use; directed mode lost the first link
before establishing the second. The fixture also requests a wider connection
interval and logs controller connection metadata. Keep its logs private.

The two deliberately labelled local fixtures are:

| Name | Static random address | Read-only marker |
| --- | --- | --- |
| Extenda Test A | C2:EA:DA:10:00:A1 | `identity=A` |
| Extenda Test B | C2:EA:DA:10:00:B1 | `identity=B` |

Both use service `e17e0001-335e-4b80-a841-d37bf0e8a001` and characteristic
`e17e0002-335e-4b80-a841-d37bf0e8a001`. The read handler selects values by the
connection's advertising-set identity, rather than by UUID alone. Logs identify
successful connection handles, identity associations, requests and responses.

The fixture implements only the bounded ATT/GATT subset needed for this test,
uses MTU 23, exposes no application writes and does not support bonding. Its
unencrypted markers contain no credentials or real-device data. Production use
requires a qualified host stack, BLE access controls and Extenda integration.

## Interpreting results

Observe distinct addresses on a physical phone, connect and read each marker,
then attempt both connections at once. Report these as separate outcomes.
An advertising-set count is not a proven concurrent-connection count.

See [the Intel/WSL test record](../../docs/hardware/wsl-intel-two-identities.md).
That run passed simultaneous discovery and individual connections/reads, but
failed simultaneous connections on the tested phone/controller/fixture combination.

## Independent host comparison

The isolated [TrouBLE comparison tool](trouble-host/README.md) repeats the test
using a pinned upstream Rust BLE host rather than this small ATT implementation.
It reproduced the second-link failure. It does not add a production backend to
the desktop release, and its dependencies are isolated from that release.
