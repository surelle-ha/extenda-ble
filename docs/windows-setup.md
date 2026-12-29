# Windows setup and bridge diagnostics

Install the same desktop ZIP on both PCs. `extenda.exe` is the UI;
`extenda-cli.exe` provides all roles in one CLI. Keep Bluetooth enabled on both.
On Windows the interactive signed-in account needs access to its Bluetooth adapter.

## Secure hosting

Use PowerShell in the package directory. Replace addresses with your actual PCs.
The certificate hostname must match the address used by the receiver.

```powershell
$root = Join-Path $env:LOCALAPPDATA 'ExtendaBLE'
New-Item -ItemType Directory -Force -Path $root | Out-Null
# Restrict this directory BEFORE provisioning private keys.
$sid = [Security.Principal.WindowsIdentity]::GetCurrent().User.Value
icacls.exe $root /inheritance:r /grant:r ('*'+$sid+':(OI)(CI)F') '*S-1-5-18:(OI)(CI)F' '*S-1-5-32-544:(OI)(CI)F'
.\extenda-cli.exe provision --directory "$root\identity" --hostname 192.168.1.10
.\extenda-cli.exe serve --bind 192.168.1.10:7443 --identity "$root\identity"
```

Provision only once into a new identity directory. Keep `server.key` on the
sharing PC. Copy `ca.pem`, `client.pem`, `client.key` into a private directory on
the receiving PC using an authenticated transfer. Never copy keys into a repository.

Allow only the intended receiver through the host firewall (elevated PowerShell;
replace addresses and executable path):

```powershell
New-NetFirewallRule -Name ExtendaBLE-peer -DisplayName 'Extenda BLE enrolled PC' -Direction Inbound -Action Allow -Profile Any -Protocol TCP -LocalAddress 192.168.1.10 -LocalPort 7443 -RemoteAddress 192.168.1.20 -Program 'C:\Extenda\extenda-cli.exe'
```

For GUI hosting the firewall program path must point to `extenda.exe` instead.
Use an additional specific rule if you use both executables.

## Receiving and advertising

1. In `extenda.exe`, open Settings and select Receive.
2. Enter the sharing PC's HTTPS address.
3. Import its Client identity files. The directory importer loads all three at once.
4. Press the central connect circle. Open Devices and select the intended peripheral.
5. Click Start BLE bridge. Wait for the Advertising status.
6. Scan from a nearby phone. The bridge uses the local PC's Bluetooth identity and
   supported remote service UUIDs; it does not impersonate the original MAC/name.
7. Connect to that local device and exercise the intended characteristics.

CLI equivalents:

```powershell
.\extenda-cli.exe adapter
.\extenda-cli.exe stream --endpoint https://192.168.1.10:7443 --identity C:\Extenda\client-identity
.\extenda-cli.exe bridge --endpoint https://192.168.1.10:7443 --identity C:\Extenda\client-identity --device DEVICE_ID
```

The `adapter` output must report `supported: true` to advertise. A connected stream
alone is not a radio bridge: select a device and start its bridge explicitly.

## Deterministic test without a proprietary peripheral

Run the sharing PC with `--demo` (or enable Diagnostic device in the UI), using a
separate bind port if a real scanner is already running. It is explicitly labelled
simulated and exposes one echo characteristic:

- Device identifier: `demo-sensor`
- Service: `ecda0001-17fa-4653-9d45-8c176422a001`
- Characteristic: `ecda0002-17fa-4653-9d45-8c176422a001`
- Initial read: UTF-8 `Extenda diagnostic`.
- Write bytes, then read: returns those bytes.
- Subscribe: receives the current value every two seconds.

Start a bridge for `demo-sensor`. Confirm from a second physical BLE device that
it can discover the service, read/write the echo, and receive notifications. This
checks the network and radio path; proprietary app compatibility is a separate test.

## Two directions and recovery

On each PC select Both directions. Configure its own host identity/listen address
and the other PC's address/Client identity. Start each PC and choose one remote
device to advertise on each. You can stop sharing or receiving separately in Settings.
The center stop button stops all active directions in that app.

For unattended hosting, use a Task Scheduler logon task under the normal signed-in
user, not SYSTEM. Configure restart on failure and unlimited execution time. An
interactive task needs that user signed in. A CLI instance and GUI must not host
on the same address/port simultaneously. Check Task Scheduler history and captured
stderr if it stops; adapter failure status is also streamed to receivers.

## Without identity files

Both peers must explicitly enable insecure mode. Use HTTP addresses, e.g.:

```powershell
.\extenda-cli.exe serve --bind 192.168.1.10:7443 --allow-insecure
.\extenda-cli.exe bridge --endpoint http://192.168.1.10:7443 --allow-insecure --device DEVICE_ID
```

Extenda provides no application encryption or Client authentication in this mode.
Its UI displays a persistent warning. Keep the listener restricted to the intended
peer. A TLS error never switches the application to insecure mode automatically.

## Adapter reports support but advertising aborts

Peripheral capability is only a prerequisite, not proof that the driver can start
connectable advertisements. Extenda checks the provider's actual advertising state.
An aborted provider is withdrawn and retried; the UI does not label it live.

On the development Windows PC, the initial diagnostic test returned Aborted with
BluetoothError(0), despite the radio being on and peripheral support being reported.
This is recorded as a failed local advertising test, not a successful phone bridge.
A manual Bluetooth off/on or driver/device restart may be needed before retesting;
these operations disconnect Bluetooth accessories. Do not assume compatibility
until a second physical device has completed the diagnostic read/write/notification loop.

The remote-only half of that loop can also be checked with:

```powershell
.\extenda-cli.exe check --endpoint https://SHARING_PC:7444 --identity C:\Extenda\client-identity
```

Run a separate `serve --demo` listener on that port first. The check command refuses
to write diagnostic data unless the remote profile is explicitly labelled simulated.
It does not test the local Bluetooth air link.
