"""Interoperability smoke test against the release Server using Python/OpenSSL."""
import http.client
import json
import pathlib
import socket
import ssl
import subprocess
import sys
import tempfile
import time

root = pathlib.Path(__file__).resolve().parent.parent
binary = root / "target/release" / ("extenda-ble-cli.exe" if sys.platform == "win32" else "extenda-ble-cli")
with tempfile.TemporaryDirectory(prefix="extenda-tls-") as work:
    identity = pathlib.Path(work) / "identity"
    subprocess.run([str(binary), "provision", "--directory", str(identity), "--hostname", "127.0.0.1"], check=True)
    with socket.socket() as sock:
        sock.bind(("127.0.0.1", 0))
        port = sock.getsockname()[1]
    server = subprocess.Popen([str(binary), "serve", "--bind", f"127.0.0.1:{port}", "--identity", str(identity), "--demo"], stdout=subprocess.DEVNULL)
    try:
        context = ssl.create_default_context(cafile=str(identity / "ca.pem"))
        context.load_cert_chain(str(identity / "client.pem"), str(identity / "client.key"))
        for attempt in range(30):
            try:
                conn = http.client.HTTPSConnection("127.0.0.1", port, context=context, timeout=5)
                conn.request("GET", "/v2/stream")
                snapshot = json.loads(conn.getresponse().readline())
                break
            except ConnectionRefusedError:
                time.sleep(0.1)
        assert snapshot["status"] == "demo" and snapshot["devices"][0]["id"] == "demo-sensor"
        conn.close()
        anonymous = ssl.create_default_context(cafile=str(identity / "ca.pem"))
        try:
            conn = http.client.HTTPSConnection("127.0.0.1", port, context=anonymous, timeout=5)
            conn.request("GET", "/v2/stream")
            conn.getresponse()
            raise AssertionError("Anonymous client was accepted")
        except (ssl.SSLError, ConnectionError, http.client.RemoteDisconnected):
            pass
        conn.close()
        try:
            conn = http.client.HTTPSConnection("localhost", port, context=context, timeout=5)
            conn.request("GET", "/v2/stream")
            conn.getresponse()
            raise AssertionError("Wrong server hostname was accepted")
        except ssl.SSLCertVerificationError:
            pass
        conn.close()
        print("PASS: live stream, mandatory client certificate, hostname verification")
    finally:
        server.terminate()
        server.wait(timeout=5)
