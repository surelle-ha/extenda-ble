# Windows desktop release

`bleoverip-desktop.exe` is the native Rust/Iced UI for Windows x64. It includes two
workflows. The app does not install drivers, enroll host keys, or change system
Bluetooth settings automatically.

## Windows Bluetooth settings: import the remote USB adapter

This path uses the separately installed [VirtualHere Windows client](https://www.virtualhere.com/usb_client_software)
and a VirtualHere server on the remote machine. The vendor supplies the USB
virtualization driver. BLEoverIP manages its documented
[client API](https://www.virtualhere.com/client_api), an OpenSSH tunnel, and recovery.
VirtualHere is proprietary; its binaries/driver are not bundled or covered by this
project's MIT license. Consult the vendor for current licensing and compatibility.

1. Plug a **dedicated USB Bluetooth dongle** into the Canada machine. Avoid using
   an adapter that the remote machine needs for its keyboard/mouse. The whole USB
   adapter transfers to the local Windows host; the remote OS cannot use it at the
   same time. Integrated adapters are only candidates if exposed as a shareable USB
   device; a dedicated dongle is the intended setup.
2. Install/start the appropriate [VirtualHere server](https://www.virtualhere.com/usb_server_software)
   on the remote host (use the vendor's Windows server instead if that host runs
   Windows). Leave USB sharing off for unrelated devices. The vendor's
   [server configuration](https://www.virtualhere.com/configuration_faq) documents
   `AllowedDevices=vendor/product` for limiting exports to your adapter; determine
   its actual USB IDs before setting this.
3. The server must accept **remote loopback** connections on TCP 7575. Keep this
   port blocked from the LAN/public network/tailnet: only SSH needs to be reachable.
   Where your server license supports it, set `NetworkInterface=127.0.0.1` and
   disable discovery using `UseAVAHI=0`. Stop the server before editing its config.
   Otherwise restrict incoming connections with your host firewall. Do not publish
   an unencrypted VirtualHere port. SSH covers all cross-machine USB traffic.
4. On the local Windows machine, install and start VirtualHere and approve its
   vendor driver installation yourself. Record its executable's absolute path,
   e.g. `C:\Tools\vhui64.exe`. Keep it running as an app or service. If it is elevated,
   matching elevation may be required for its IPC access. BLEoverIP does not request
   elevation on your behalf.
5. Configure key-based OpenSSH access through Tailscale. Independently verify the
   server's host-key fingerprint and enroll it in your local `known_hosts`. Test
   `ssh canada-ble true` (or `ssh canada-ble exit` for a Windows cmd remote shell).
   BLEoverIP enforces `StrictHostKeyChecking=yes` and `BatchMode=yes`.
6. In BLEoverIP's **Windows adapter** page, enter the SSH alias, client executable,
   and server port. Click **Connect tunnel**. Discovery may take 5–15 seconds.
7. Select only the Bluetooth dongle and click **Use in Windows**. The app verifies
   the selected device belongs to its loopback hub. Once VirtualHere reports it as
   in use by this client, the UI reports **Adapter imported by VirtualHere**. This
   confirms USB import, not that Windows has loaded a working Bluetooth driver.
8. Click **Open Bluetooth settings**, then **Add device → Bluetooth**. The radio
   is physically in Canada, so its scan sees devices there. Pairing/device support
   still depends on Windows, the dongle driver, and the peripheral. An existing
   local Bluetooth radio can make it harder to tell which radio Windows is using;
   use Device Manager to inspect adapters and manage this manually as needed.

Use a dedicated SSH alias without extra forwarding directives. The SSH account
needs TCP forwarding permission to `127.0.0.1:7575`; an administrator can restrict
it using OpenSSH `PermitOpen`. A forced-command-only BLE agent key from the CLI
documentation cannot also provide this tunnel. Do not configure a second direct
VirtualHere route to the same remote hub. Disable any independent VirtualHere
auto-use rules for the adapter so this app's explicit attach/detach owns its use.

The tunnel listens only on an ephemeral IPv4 loopback port. VirtualHere is pointed
at that port; it never receives the remote Tailscale IP from this app. The SSH
client process is hidden and uses keepalives. Missing/changed host keys fail closed.
The local VirtualHere client, its IPC, local processes, and both OS endpoints are
trusted. USB forwarding is not implemented by the Rust BLE agent.

## Recovery and shutdown

The app checks the SSH process and VirtualHere device list every five seconds.
Failed SSH connections retry with exponential delays capped at 30 seconds until
Disconnect or application close. Once the selected device is listed again, the app
requests its attachment if VirtualHere no longer reports it in use by this client.
It never auto-selects another device or steals a device from a different client.
Driver loading, a failed USB server, or a peripheral's pairing problem may still
need manual intervention. Network latency affects USB/Bluetooth responsiveness;
audio and timing-sensitive devices need real-world validation.

**Detach adapter** stops its use. **Disconnect** also closes SSH and removes only
the hub created by this session. Closing the window requests the same cleanup
before exiting. A forced process kill cannot run cleanup: the SSH child is killed
on normal object drop, but a hard OS termination can leave it or client state
behind. Restart/exit the external client or stop its device manually in that case.

No persistent VirtualHere auto-use setting is changed. An attachment is retried
only while this app's session is active. The saved JSON profile in
`%APPDATA%\BLEoverIP\profile.json` contains host, paths, and port; it stores no
password/private key.

## BLE explorer

This page uses the existing Rust CLI agent installed on a Linux/macOS remote host.
It does not need VirtualHere. Disconnect adapter mode first; both workflows cannot
own the same adapter simultaneously. Scan, select a peripheral, discover its
services, then select a characteristic to fill both UUID fields. Read/write hex
bytes or capture ten seconds of notifications. Write asks for confirmation and
is never replayed. Explorer operations use no automatic retries because some reads
consume state; the CLI still offers configurable safe-operation retries.

## Build and package

From a Windows x64 Rust/MSVC development environment:

```powershell
cargo build --release --locked --features desktop --bins
.\scripts\package-windows.ps1
```

The UI uses Iced 0.14 with its software renderer and Tokio tasks. Network and IPC
operations run asynchronously; no additional console window opens for SSH/API
subprocesses. The CLI remains available as `bleoverip.exe`. Building the CLI for a
headless remote Linux host does not require the `desktop` feature.

The package script produces a ZIP and SHA-256 manifest in `dist`. The build is
unsigned; no code-signing identity was supplied. The portable bundle includes
our two executables, documentation, and license, and excludes VirtualHere.

## Acceptance checks on your hardware

Verify unknown/changed host keys fail closed; only the tunneled server's USB
devices are listed; importing the dongle creates the expected Windows adapter;
pairing and GATT access work through normal Windows apps; disconnecting releases
the adapter; a network outage recreates the tunnel and reattaches the same device;
closing the window releases both the USB device and the SSH process. No remote
machine or physical USB/BLE device was available during local development.
