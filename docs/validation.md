# Validation scope

## Physical phone through a remote software echo

A physical Android phone running nRF Connect connected over BLE to the Windows
receiving PC's radio. That PC forwarded operations through mutually authenticated
WSS to an explicitly simulated echo session on the remote Windows PC.

The phone discovered service `ecda0001-17fa-4653-9d45-8c176422a001` and characteristic
`ecda0002-17fa-4653-9d45-8c176422a001`. It read `Extenda diagnostic`, wrote UTF-8
`PHONE-CANADA`, read it back, and received repeated notifications with that value.
This exercises the physical phone/local-radio path and network round trip against
software, not a remote physical sensor.

The fix keeps Windows GATT providers alive during transient
`Aborted`/`BluetoothError(0)` states. Windows subsequently reported active
advertising and the physical phone completed these operations. Pending/paused
advertising is shown as Published rather than Advertising.

## User-designated physical remote peripheral

The released v0.4.0 Windows bridge was also checked with a user-designated device
scanned by the Canada PC in normal, non-diagnostic mode. Its remote GATT profile
contained service F021, characteristic F023 (write) and characteristic F024 (notify).

The initial phone discovery was ambiguous: the local Silug Devtool was publishing
another F021 instance. That simulator was stopped, leaving one F021 instance. nRF
Connect was restarted to discard the old test connections, and the physical phone
made a fresh connection to the laptop with the simulator closed. It discovered
the remaining F021/F023/F024 profile and received repeated F024 notifications
through the mTLS bridge from the Canada peripheral. The phone log explicitly
recorded notifications received from `0000f024-0000-1000-8000-00805f9b34fb`.

This verifies connection, service discovery and remote-to-phone notification
forwarding for that peripheral. No application command was sent to its write-only
F023 characteristic. Silug command handling and device authentication remain
untested. The laptop retained its own Bluetooth identity, including the E8A suffix;
that local identity alone is not evidence of either simulation or remote forwarding.

Private phone captures and the detailed test report are retained locally under
the ignored `target/real-device-test` directory, rather than published with device
identifiers or payload data.

## Other checks

Server regression tests now open two explicitly simulated peripherals concurrently
over both mTLS and explicit insecure WebSockets. Equal characteristic UUIDs retain
independent values, duplicate owners are rejected, dropped sessions can reopen,
and shutdown rejects further operations. Ownership tests cover the application
capacity bound and shutdown drain. These are network/session tests, not evidence
of simultaneous physical BLE connections.

An optional [Intel/WSL two-identity qualification](hardware/wsl-intel-two-identities.md)
also demonstrated separate local test advertisements and individual phone GATT
connections/reads using the existing laptop adapter. Simultaneous connections
failed in that test. It is not an implemented multi-device Extenda backend.

- Rust tests cover secure and explicit-insecure stream/bridge sessions, diagnostic
  read/write/notifications, shutdown, and rejection of missing client credentials
  or the wrong TLS hostname.
- The deployed sharing GUI has served live advertisement snapshots over mTLS.
  A scan result can come from a devtool simulator; a live scanner does not prove
  that each result is a physical peripheral.
- Static checks and platform builds are recorded in GitHub Actions. A Linux build
  does not imply a Linux peripheral-role implementation.

## Not established

- Compatibility with other physical remote peripherals, or application-level
  reads/writes and commands for the tested F021 peripheral.
- Silug compatibility, original advertising identity emulation, pairing/bond
  transfer, arbitrary descriptors, or proprietary app filters.
- Simultaneous two-way radio forwarding on both PCs. Independent roles exist,
  but this hardware scenario needs its own physical test.

The E8A identity was also used by the local development-tool simulator. Its discovery
alone must not be presented as proof of a physical Canada BLE peripheral. The
physical-device check above isolated that simulator before validating forwarding.

Private endpoints, keys, deployment logs and phone screenshots containing hardware
identifiers are not included in public documentation.
