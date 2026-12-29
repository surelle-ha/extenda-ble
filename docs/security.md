# Security and recovery

Secure mode is the default: HTTPS/WSS uses rustls mutual TLS. The receiving PC
trusts only its enrolled CA and verifies the sharing PC's hostname/IP. The host
requires a Client certificate signed by its configured CA. There is no certificate
verification bypass, no proxy inheritance, and no silent downgrade to HTTP.

The provisioner creates one CA and a Server/Client pair in a new directory. It
does not retain the CA private key. Revocation requires replacing the trust bundle
and enrolling peers again. Every trusted Client has GATT control; this is not a
multi-user authorization system. Use an administered PKI for that scenario.

Keys are optional only through an explicit insecure opt-in on both peers. This
mode uses plain HTTP/WS and has no application encryption or Client authentication.
Warnings are shown persistently in the UI and at CLI startup. Restrict the host
bind address and firewall to intended PCs. A VPN can protect its own transport,
but Extenda still accurately labels its HTTP mode insecure.

Identity files are 0700/0600 on Unix and inherit their parent ACL on Windows.
Provision under a private directory. Transfer only the receiving Client bundle
through an independently trusted channel. Never publish identity files with builds.
The UI keeps imported PEM contents in memory; only addresses, paths, direction and
explicit mode preferences are saved. Memory zeroization is not guaranteed.

The separate local BLE bridge uses plain local characteristics for compatibility.
Nearby clients can discover/connect to the local radio; mTLS protects only the PC
network hop. Original BLE pairing/bond identities and manufacturer authentication
are not copied. Windows reserves certain standard services. Verify app-specific
pairing, access, advertisement filters and protocol behavior before relying on it.

Bridge messages are bounded, write values are limited to 512 bytes, queues are
bounded, and pending operations have deadlines. Reads/writes are never replayed
on retry. A timed-out write may have completed: verify peripheral state. Notifications
that exceed the local client's MTU fail instead of being silently truncated.

The scanner and transport retry with bounded backoff. Remote bridge failure
withdraws local advertisements and reconnects with a fresh session; queued operations
fail. Adapter permissions, pairing and hardware failures can still require manual
intervention. Power loss/force-kill may skip graceful cleanup. Windows scheduled
hosting is configured in the signed-in user session for BLE API compatibility.

Packaged Tauri assets use a restrictive CSP and have no shell plugin. The Rust
backend handles network/Bluetooth operations. Windows packages are currently unsigned;
Android is not built or distributed in v0.3. Linux can share/inspect but its local
radio bridge is not implemented. The Windows bridge is experimental, not universal
or identity-transparent Bluetooth virtualization.
