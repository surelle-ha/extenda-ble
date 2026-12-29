# Separate BLE peripherals on the phone: backend assessment

Status: architecture proposal with a [physical Intel/WSL qualification test](hardware/wsl-intel-two-identities.md).
That test passed separate scan entries and individual GATT connections/reads;
simultaneous connections failed. The proposed production backends remain
unimplemented. The released Windows backend still exposes one selected remote
profile under the laptop's Bluetooth identity.

## Optional external-radio prototype

Use a **Nordic nRF5340 DK (PCA10095)** attached to the local PC by a USB data cable.
Run custom peripheral firmware on the board and keep Extenda's desktop application,
networking and session management in Rust.

Nordic's official [Peripheral with multiple identities sample](https://nrfconnectdocs.nordicsemi.com/ncs/latest/nrf/samples/bluetooth/peripheral_with_multiple_identities/README.html)
explicitly supports this board. It demonstrates separate connectable advertisers
with distinct names and random-static identities, using legacy advertising packets.
It also restarts an advertiser after disconnection. This establishes a suitable
radio foundation; it does not implement an Extenda GATT proxy.

The [nRF5340 DK product page](https://www.nordicsemi.com/Products/Development-hardware/nRF5340-DK)
documents USB, advertising extensions and its onboard debugger. A programmable
development board is required for this route; an ordinary Windows USB Bluetooth
adapter does not run this application-specific USB protocol out of the box.

```mermaid
flowchart LR
  P[Phone BLE scanner]
  A[Proxy identity A]
  B[Proxy identity B]
  C[Proxy identity C]
  R[Nordic board]
  W[Local Windows PC<br/>Extenda / Rust]
  H[Canada PC<br/>Extenda / Rust]
  D1[Remote peripheral A]
  D2[Remote peripheral B]
  D3[Remote peripheral C]
  P <-->|BLE| A
  P <-->|BLE| B
  P <-->|BLE| C
  A --- R
  B --- R
  C --- R
  R <-->|USB serial| W
  W <-->|mTLS| H
  H <-->|BLE| D1
  H <-->|BLE| D2
  H <-->|BLE| D3
```

The identity labels represent logical peripherals sharing the board's radio.
Each would map to exactly one enrolled remote device. A phone should consequently
discover separate proxy entries, rather than several services inside the laptop.

## GATT isolation is a separate requirement

A new advertising address does not automatically create an independent attribute
database. Zephyr's current [GATT implementation](https://github.com/zephyrproject-rtos/zephyr/blob/main/subsys/bluetooth/host/gatt.c)
uses a shared service database; that is the basis for the following design constraint.

For a family of devices sharing the tested F021/F023/F024 profile, the proposed
firmware can use that common profile and route callbacks using the connection's
local identity. Every notification must be sent only to subscribers for that
identity's remote device. UUID equality must never be used as the sole device key.

For unrelated peripherals with different service layouts, separate scan entries
alone would not meet the requirement. We would need independently scoped ATT/GATT
databases, a custom connection-specific discovery implementation, or one physical
radio/board per remote peripheral. Do not advertise generic heterogeneous-device
support until service discovery and data isolation pass on actual hardware.

The vendor reference firmware is C/Zephyr. Extenda remains Rust, but this particular
prototype introduces a firmware component in C. [TrouBLE](https://embassy.dev/trouble/)
is a Rust BLE host with advertising-set and connection capacity configuration;
its separate-identity and profile-isolation behavior still needs validation before
selecting it as an all-Rust replacement for this firmware.

## Alternative: Linux with one adapter per mirrored device

A Debian/Arch mini PC with peripheral-capable USB controllers can run an Extenda
backend built with [BlueR, the official BlueZ Rust bindings](https://github.com/bluez/bluer).
BlueR supports local GATT publishing and adapter management. BlueZ exposes its
[GATT manager per adapter](https://github.com/bluez/bluez/blob/master/doc/org.bluez.GattManager.rst).

The proposed allocation is one controller and local GATT application per remote
peripheral. This supplies physical identity separation and avoids combining
different remote profiles into one controller's database. It is a design inference
from those APIs, not an Extenda test result. Qualify the exact controller/firmware
for connectable peripheral operation before buying several units.

[Zephyr's HCI USB sample](https://docs.zephyrproject.org/latest/samples/bluetooth/hci_usb/README.html)
provides another controller-firmware foundation for supported Bluetooth/USB boards.
This still requires Linux integration and hardware testing; multiple advertisements
on one unqualified adapter should not be treated as isolated peripherals.

This alternative preserves Rust for the Extenda backend, but adds a local Linux
gateway and normally one controller per concurrently mirrored device. The Canada
PC can retain its existing OS, subject to its central connection capacity.

## Required changes to Extenda

1. The Server now uses bounded per-device ownership instead of a connection-wide
   adapter mutex and single connected peripheral field. Different device sessions
   can coexist; duplicate owners are rejected and cancellation disconnects only
   the owned peripheral. Its eight-session application ceiling is not a measured
   controller capacity. Real multi-device controller capacity still needs testing.
2. Replace the GUI's single bridge task with a session manager indexed by remote
   endpoint and device key. Keep failure, stop/restart and capacity state per device.
3. Introduce peripheral backends with explicit capabilities: shared Windows GATT,
   Nordic USB identities, and BlueZ adapter allocation. Report identity count,
   connection count and profile-isolation support separately.
4. Extend the typed protocol with profile-instance identifiers. Route by device,
   service instance and characteristic instance, so identical UUIDs on different
   devices cannot cross data paths.
5. Define bounded USB messages for identity/profile configuration, connection
   events, request/reply, subscriptions and notifications. Report firmware capacity
   and protocol version during startup. Bind each configured identity to one device.
6. Preserve the existing mTLS network channel. Design local BLE pairing/access
   controls separately; network TLS does not secure the phone-to-board air link.
7. On network or USB failure, withdraw the affected advertisements and fail pending
   operations. Use per-device reconnect backoff and never replay uncertain writes.
8. Persist stable proxy identities and mappings across restarts, with explicit
   re-enrollment when a remote device cannot be identified reliably.

Proposed source boundaries, when implementation is authorized:

```text
crates/peripheral-api/          backend capabilities and proxy/session identifiers
crates/peripheral-nordic-usb/   Rust USB transport and board supervision
crates/peripheral-bluez/        Rust per-adapter GATT publishing
crates/bridge-manager/         bounded per-device forwarding/recovery
firmware/nordic-proxy/         board firmware and reproducible build configuration
docs/hardware/                flashing, capacity and hardware validation records
```

## Acceptance tests before claiming support

Start with two or three identities, not an unmeasured promise of an arbitrary count.

1. Run the vendor sample and confirm the phone discovers distinct addresses and
   names. Connect to two identities concurrently while another remains discoverable.
2. Implement the common F021 profile and USB routing. Exercise deterministic test
   fixtures first, labelled as fixtures rather than physical peripheral validation.
3. Use two approved physical Canada devices. Verify that a fresh phone connection
   to each proxy receives only that device's notifications. Exercise documented,
   non-actuating reads/writes where available.
4. Disconnect one remote device and confirm the others keep working. Test USB
   removal, host restart, radio reset and network loss without write replay.
5. Test heterogeneous profiles separately, including duplicate UUIDs, discovery,
   descriptors, MTU limits and GATT caching. Require proper profile isolation.
6. Test the intended phone application. Name/address filters, pairing identities,
   application authentication and WAN timing can still affect compatibility.

Only selected, supported peripherals should become connectable proxies. A scanned
beacon that has no GATT server cannot be made into a functional GATT peripheral by
repeating its advertisement. Proxy identities do not automatically reproduce the
original MAC address or transfer existing Bluetooth bonds.

## Hardware decision

### No-purchase investigation on the existing laptop

Read-only checks found an Intel USB Bluetooth controller (`8087:0026`) and a
running Ubuntu WSL2 distribution. The inspected WSL kernel was configured with
`CONFIG_BT=m`, `CONFIG_BT_HCIBTUSB=m`, `CONFIG_USBIP_CORE=m` and
`CONFIG_USBIP_VHCI_HCD=m`. No Bluetooth controller was visible inside WSL. BlueZ
commands were not found on the guest PATH, and usbipd-win was not found on the
host at inspection time. Kernel configuration
alone does not establish that driver modules, Intel firmware and passthrough work.

The subsequent [hardware test](hardware/wsl-intel-two-identities.md) established
two separate connectable identities with individual reads. Two simultaneous phone
connections did not pass. Do not infer a supported production connection count
from the reported advertising-set capacity.

The proposed path is:

1. Prepare the existing WSL environment and install the required USB/IP and Linux
   Bluetooth tooling. Establish a rollback path to the current Windows bridge.
2. During an agreed Bluetooth interruption, pass the Intel USB controller to WSL
   using [Microsoft's documented USB/IP workflow](https://learn.microsoft.com/en-us/windows/wsl/connect-usb).
   The controller cannot simultaneously serve Windows while attached to WSL.
3. Query the real controller's LE advertising features, supported command mask and
   number of supported advertising sets. Inspect Intel firmware/driver readiness.
4. Verify distinct random addresses on two connectable advertising sets, not just
   two names or repeated advertising payloads. The per-set address mechanism is
   illustrated in [Bumble's physical-controller host implementation](https://github.com/google/bumble/blob/main/bumble/device.py).
   This is a reference mechanism, not proof that the laptop controller implements it.
5. Verify the physical phone sees both identities and can connect to both while
   they remain correctly associated with separate data sources.
6. If successful, implement a Rust backend using a low-level HCI transport such as
   [bt-hci's Linux transport](https://github.com/embassy-rs/bt-hci), with per-identity
   connection routing and separately selected GATT profiles. Preserve Extenda's
   mTLS transport to Canada.

Ordinary BlueZ advertisement instances are not enough to establish this behavior.
Its [management protocol](https://github.com/bluez/bluez/blob/master/doc/mgmt-protocol.rst)
uses the controller identity for connectable advertising. A custom HCI host would
need exclusive controller access and must implement or integrate the required
connection/GATT handling, rather than simply register more D-Bus advertisements.

A VM does not add radio capabilities. Software-only virtual controllers do not
transmit over the physical adapter by themselves. Firmware limits and actual
multi-connection behavior determine the supported proxy count. Address rotation
or time-slicing should not be advertised as equivalent to reliable independent
concurrent peripherals without a physical-phone acceptance test.

The initial assessment was read-only. The later user-authorized qualification did
install USB/IP tooling and temporarily hand off the adapter, then restored Windows
ownership. Its measured results and cleanup are recorded separately above.

### Extra-hardware fallback

For the current Windows laptop and F021 device family, obtain **one nRF5340 DK and
a compatible USB data cable** if the existing-controller prototype cannot meet the
requirements. No hardware has been ordered
or flashed as part of this assessment. For independently isolated, unrelated
profiles, plan a radio per device until an alternative ATT/GATT backend is proven.
