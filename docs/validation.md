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

## Other checks

- Rust tests cover secure and explicit-insecure stream/bridge sessions, diagnostic
  read/write/notifications, shutdown, and rejection of missing client credentials
  or the wrong TLS hostname.
- The deployed sharing GUI has served live advertisement snapshots over mTLS.
  A scan result can come from a devtool simulator; a live scanner does not prove
  that each result is a physical peripheral.
- Static checks and platform builds are recorded in GitHub Actions. A Linux build
  does not imply a Linux peripheral-role implementation.

## Not established

- Connecting to and exercising an actual physical peripheral at the remote site.
- Silug compatibility, original advertising identity emulation, pairing/bond
  transfer, arbitrary descriptors, or proprietary app filters.
- Simultaneous two-way radio forwarding on both PCs. Independent roles exist,
  but this hardware scenario needs its own physical test.

E8A was identified by the user as a local development-tool simulator. Its discovery
must not be presented as proof of a physical Canada BLE peripheral.

Private endpoints, keys, deployment logs and phone screenshots containing hardware
identifiers are not included in public documentation.
