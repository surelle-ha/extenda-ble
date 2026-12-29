# TrouBLE two-identity comparison

Linux-only diagnostic using an existing Rust BLE host. This package has its own
workspace and lockfile; it is not linked into Extenda desktop builds.

It pins TrouBLE commit `a146dcfcf4bc89d8e61f1720cebb9ff77ec016f3` and the matching
upstream transport dependencies. See [TrouBLE](https://github.com/embassy-rs/trouble)
for the host's own documentation and licenses.

Prepare an explicitly selected physical controller exactly as described in the
[parent qualification instructions](../README.md). This temporarily interrupts
its existing Bluetooth use. No WSL, driver or USB setup is performed by this tool.

```sh
cargo build --locked --manifest-path tools/hci-qualification/trouble-host/Cargo.toml
sudo tools/hci-qualification/trouble-host/target/debug/extenda-trouble-qualification 0 900
```

The first argument is the required controller index (`0` means `hci0`), and the
second is a duration in seconds (default 900, capped at 1800). Run without a
controller index to get an error rather than selecting a radio automatically.
Ctrl+C ends the process. Always restore the adapter to its original owner afterward.

The tool advertises **Extenda Test A** (`C2:EA:DA:10:00:A1`) and **Extenda Test B**
(`C2:EA:DA:10:00:B1`). Connect a physical phone to A, then attempt B while A remains
connected. Read service `e17e0001-335e-4b80-a841-d37bf0e8a001`, characteristic
`e17e0002-335e-4b80-a841-d37bf0e8a001`. Per-connection address tracking selects the
read-only `identity=A` or `identity=B` marker; an unknown identity is rejected.
Logs include active-link counts. Two open tabs on a phone are not evidence of two
active links: read both values and check the connection/disconnection event order.

Only the initial two connections are accepted; this is not a recovering proxy.
After testing a failed second connection, disconnect A and retry B without
resetting the fixture. This provides a standalone B control in the same host run.
Restart the fixture for a fresh two-connection test. The security feature is not
enabled, and the markers contain no real-device data or credentials. No Canada
connection, real peripheral commands or remote profile forwarding are involved.

The Intel AX201/WSL/physical-phone run reproduced Android error 133 for the second
link. A stayed readable; B connected and read after A was disconnected. See the
[hardware record](../../../docs/hardware/wsl-intel-two-identities.md).
