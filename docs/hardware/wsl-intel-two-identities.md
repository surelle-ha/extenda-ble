# Existing Intel adapter in WSL: two-identity qualification

Test date: 2026-12-29 UTC. This tests local radio identities, not two remote Canada
peripherals. No extra Bluetooth hardware was used.

## Results

| Check | Result |
| --- | --- |
| Physical Intel USB controller available inside WSL | Passed |
| Two connectable advertisements with distinct static random addresses | Passed |
| Physical Android phone detects both entries together | Passed |
| Phone connects to A, discovers GATT and reads `identity=A` | Passed |
| Phone connects to B, discovers GATT and reads `identity=B` | Passed |
| Phone maintains both connections simultaneously | Failed in the tested combination |
| Windows Bluetooth ownership restored and test sharing removed | Passed |

The controller is Intel AX201 USB `8087:0026`. The guest was Ubuntu on WSL2 kernel
`6.18.58.1-microsoft-standard-WSL2`. The capability probe reported 12 advertising
sets and a 160-byte maximum advertising-data length. Only two identities were
tested. These reported capacities do not establish twelve concurrent BLE links.

## Method

1. Verified the official usbipd-win 5.3.0 x64 installer's publisher signature and
   SHA-256 against the publisher's release asset digest.
2. Installed USB/IP tooling, restricted its Windows firewall rule to the WSL guest,
   and shared only the explicitly selected Intel adapter.
3. Paused the prior Extenda radio bridge and attached the physical controller to
   WSL. Linux loaded its Bluetooth USB/Intel driver and recognized the adapter.
4. Used the [Rust capability tool](../../tools/hci-qualification/README.md) to query
   the actual controller. This was not a simulated HCI controller.
5. Ran the bounded Rust HCI fixture with two connectable legacy advertising sets,
   each configured with its own random-static address and scan-response name.
6. Used nRF Connect on a physical phone to discover both, connect individually,
   discover their services and read distinct identity markers.

| Fixture | Test address | Characteristic read |
| --- | --- | --- |
| Extenda Test A | C2:EA:DA:10:00:A1 | `identity=A` |
| Extenda Test B | C2:EA:DA:10:00:B1 | `identity=B` |

Both used the same test GATT layout. This demonstrates that equal service UUIDs
can route to distinct per-connection values. It does not establish support for
arbitrary heterogeneous remote GATT layouts or production pairing/authentication.

## Simultaneous-connection failure

The second connection failed with Android GATT error 133 while the first remained
connected. The test was repeated in the opposite order: B connected first, but A
could not connect while B remained connected. The fixture explicitly disabled
and restarted the unconnected advertising set after the first connection; the
controller accepted those commands, but the second link still did not establish.

No second successful HCI connection was logged. The root cause is not isolated:
the fixture, phone stack, controller firmware or their interaction may be involved.
This result must not be generalized into a confirmed one-link hardware limit, nor
reported as successful simultaneous multi-device use.

## Restoration

The fixtures were stopped, the USB device detached from WSL and its temporary
sharing registration removed. Initial unbinding by bus ID failed after detachment;
cleanup using the recorded sharing GUID completed, with the final state checked
for no client address, no sharing GUID and no stub binding. Windows again reported
the adapter present with BLE central/peripheral support. The test USB/IP firewall
rule was disabled and its service left stopped with manual startup.

The prior Canada bridge was restarted. The remote device's advertised address had
changed during the test, so its user-confirmed name was refreshed from the secure
Canada scan before resuming the bridge. Private identifiers, deployment logs and
phone captures are retained locally in ignored `target/wsl-two-identities/`.

## Implementation implications

- There is no need to purchase hardware merely to obtain two separate scan entries
  and individually connectable identities on this tested laptop.
- A Linux HCI backend is still needed in Extenda; the released Windows GATT backend
  has not gained this functionality from the test.
- Concurrent multi-peripheral use is not qualified. Resolve the failed second-link
  test before promising that capability or routing multiple Canada devices at once.
- Production selection must use controller capabilities and tested driver/firmware
  combinations, not an Intel brand check. WSL is one optional Windows deployment;
  native Linux does not need WSL. Other controllers require their own qualification.
- Driver installation and USB handoff require explicit user consent. The desktop
  app must not silently install WSL, change drivers or take Bluetooth ownership.

The two-identity fixture exposes only local, read-only diagnostic values. This
qualification does not validate remote application commands or replace the
separate real-peripheral notification test documented in [validation](../validation.md).
