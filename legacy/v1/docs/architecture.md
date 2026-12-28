# Architecture

## Windows desktop extension

`src/lib.rs` shares protocol, transport, and BLE APIs between the CLI and Iced
entry point at `src/bin/desktop.rs`. `src/desktop` owns views, asynchronous UI
state, and a nonsecret profile. The optional `desktop` Cargo feature adds Iced
and VirtualHere integration while keeping a small headless CLI build.

`src/bridge.rs` manages a dedicated loopback SSH TCP tunnel and the external
VirtualHere client API. The existing vendor driver imports the entire remote USB
adapter into Windows; it does not tunnel GATT through our Rust protocol. Native
mode and GATT mode have exclusive UI ownership. See [Windows deployment](windows.md).

```text
Iced UI -> OpenSSH -L loopback -> SSH/Tailscale -> remote loopback USB server
               ^                                        |
               |                                        v
     VirtualHere Windows driver <----- USB transport ---- USB Bluetooth dongle
               |
       Windows Bluetooth stack -> Windows Settings / normal applications
```

Native mode only auto-reattaches the explicitly chosen device and only when listed
under this session's loopback hub. It does not set global auto-use flags, install
drivers, manage remote service settings, or coordinate other VirtualHere clients.

Implementation references: [OpenSSH manual](https://man.openbsd.org/ssh) and
[btleplug API documentation](https://docs.rs/btleplug/0.11.8/btleplug/).

```text
Local Rust CLI -> local OpenSSH -> encrypted SSH over Tailscale
                                      -> remote Rust stdio agent
                                           -> btleplug -> OS Bluetooth -> BLE peripheral
```

## Source layout

- `src/main.rs`: clap commands, agent lifecycle, cancellation, operation deadlines.
- `src/protocol.rs`: versioned JSON messages, input validation, bounded framing.
- `src/transport.rs`: OpenSSH process lifecycle, target validation, retry policy.
- `src/ble.rs`: native adapter access, scanning, GATT operations, cleanup.
- `.github/workflows/ci.yml`: platform checks and commit-message enforcement.
- `.husky/commit-msg`: local Conventional Commit validation.

The single package keeps deployment to one binary and isolates responsibilities
in modules. Transport has no knowledge of adapter APIs. Device identifiers and
GATT UUIDs cross the transport boundary as data, never shell commands.

## Protocol and lifecycle

One SSH session handles one request and response. Newline-delimited JSON uses
protocol version 1; each frame including newline is limited to 1 MiB. The agent
validates durations and hex payload size (512 bytes) before touching hardware.
Responses contain either a JSON result or a diagnostic error. Stdout is reserved
for protocol traffic; login banners/shell startup output on stdout cause failure.

The agent receives a request within 20 seconds, initializes an adapter, executes
with a deadline, disconnects, writes its response, and exits. The client keeps
stdin open during the operation so EOF is a cancellation signal. Killing the
local SSH process closes that channel once the server detects disconnect.

Each retry creates a new session rather than reusing potentially stale state.
Writes have no retry because exactly-once execution cannot be inferred after a
lost acknowledgement. There is no persistent queue or automatic write replay.

## Security boundary

SSH authenticates the host through preverified known_hosts and the caller through
the remote SSH service. Encryption covers local client to remote host, including
relayed tailnet routes. The SSH client/config, known_hosts, remote account, remote
binary and both endpoint operating systems are trusted. There is no unauthenticated
application listener. SSH access to this account grants BLE operations allowed by
that account; the protocol is not an authorization boundary between SSH users.

Use a dedicated account and consider an OpenSSH authorized_keys forced command
such as `restrict,command="/usr/local/bin/bleoverip agent --adapter 0"` for a dedicated
key. With this configuration the adapter is fixed server-side. Validate the forced
command with your SSH deployment before relying on it.

The BLE radio link has the peripheral's own pairing/encryption properties. SSH
does not add BLE pairing or protect an already compromised endpoint. Device IDs
alone are not cryptographic identities. Establish trusted BLE bonds where supported.

## Deployment acceptance

On real hardware verify: scan matches nearby devices; discovery lists expected
services; known characteristic reads and controlled writes work; notification
capture matches device events; disabled adapter produces bounded failures;
temporarily interrupted connectivity recovers a read; interrupted writes do not
replay; unknown/changed host keys are rejected; Ctrl+C releases the peripheral.
