# Optional cross-network connections with Tailscale

LAN operation is the default. Tailscale is optional routing, not an Extenda dependency.

1. Install Tailscale on both endpoints and join the intended tailnet.
2. Choose the Server's Tailscale IP/MagicDNS name. Provision its certificate for
   that exact address/name using a new identity directory.
3. Bind Server to that interface on port 7443. Restrict tailnet policy and the host
   firewall to intended Clients.
4. Transfer Client credentials through a trusted channel.
5. Connect to the HTTPS endpoint using that name/IP.

Mutual TLS remains mandatory. No Tailscale SSH or application proxy is needed.
Changing endpoint names requires a matching certificate; never disable hostname
verification to work around a mismatch.
