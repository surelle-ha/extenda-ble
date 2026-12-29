# Optional cross-network connections with Tailscale

LAN operation is the default. Tailscale is optional routing, not an extenda-ble dependency.

1. Install Tailscale on both PCs and join the intended tailnet.
2. Choose each sharing PC's Tailscale IP/MagicDNS name. In secure mode, provision
   its certificate for that exact address/name using a new private identity directory.
3. Bind sharing to its Tailscale interface on port 7443. Restrict tailnet policy
   and the host firewall to the intended receiving PC, not all devices by default.
4. Transfer Client credentials through a trusted channel in secure mode.
5. On the receiving PC connect using that HTTPS endpoint and start a selected
   device's local BLE bridge. The nearby phone needs Bluetooth, not Tailscale.
6. For reverse/two-way use, repeat enrollment and firewall configuration for the
   other direction; both PCs run the same extenda-ble application.

Mutual TLS is the secure default. Explicit keyless HTTP mode is available on both
ends but has no Extenda application encryption or authentication and always displays
an insecure warning. No Tailscale SSH or application proxy is required. Changing
endpoint names in secure mode requires a matching certificate, never a verification bypass.
