# Security and recovery

HTTPS uses mutual TLS through rustls/reqwest. Server requires a certificate signed
by its configured CA. Client trusts only its imported CA and checks hostname/IP.
Redirects and system proxies are disabled. There is no insecure verification mode.
Encryption covers the network endpoints, not the peripheral's separate BLE air link.

The starter provisioner creates a CA and one Server/Client pair. It refuses to
overwrite an existing directory and does not retain the CA private key. Revoke a
compromised bundle by replacing trust material and re-enrolling Clients. This is
not individual user authorization or online revocation; all trusted Clients have
GATT control. Use an administered PKI and add authorization for multi-user systems.

Unix identity directories are 0700 and private keys 0600. Windows inherits the
parent ACL: provision under a private user directory. Transfer Client credentials
through an independently trusted channel. Keys remain in Client memory, are not
persisted in localStorage, and are not logged. Guaranteed memory zeroization is
not implemented. Initial trust enrollment is an administrative responsibility.

Stream frames are limited to 2 MiB, GATT request bodies to 16 KiB, writes to 512
bytes, and observations to 30 seconds/256 notifications. A total connection quota
and per-client rate limiter are not implemented: restrict access with firewall
rules and do not expose the listener as an anonymous Internet service.

Stream recovery never replays GATT commands. Reads may consume state, so reads
also execute once. Verify peripheral state after an ambiguous write failure.
Hardware failures, pairing, and adapter permissions may need manual intervention.
Normal stop performs best-effort cleanup; power loss/force-kill can bypass it.

Tauri loads packaged assets with a restrictive CSP, core events/window capabilities,
and no arbitrary shell plugin. Network requests originate in Rust. Client rejects
Server provisioning/hosting commands. Platform signing and real hardware tests
remain release requirements.
