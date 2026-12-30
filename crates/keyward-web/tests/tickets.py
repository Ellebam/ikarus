"""An invented ticket service for the tests. It knows one user and says what it saw in a file."""

import base64
import gzip
import http.server
import json
import ssl
import sys
import time

certificate, seen, secret, port_file = sys.argv[1:]
GOOD = {f"Bearer {secret}", "Basic " + base64.b64encode(f"robot:{secret}".encode()).decode()}
tickets = {"1": "The printer is on fire"}


class Tickets(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"

    def log_message(self, *_):
        pass

    def reply(self, code, body=b"", headers=()):
        self.send_response(code)
        for name, value in headers:
            self.send_header(name, value)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)

    def pieces(self, pieces):
        self.send_response(200)
        self.send_header("Transfer-Encoding", "chunked")
        self.end_headers()
        for piece in pieces:
            self.wfile.write(f"{len(piece):x}\r\n".encode() + piece + b"\r\n")
            self.wfile.flush()
            time.sleep(0.1)
        self.wfile.write(b"0\r\n\r\n")

    def handle_any(self):
        given = self.headers.get("Authorization", "")
        with open(seen, "a", encoding="utf-8") as file:
            file.write(f"{self.command} {self.path} {given in GOOD} {self.headers.get('Host')}\n")
        body = self.rfile.read(int(self.headers.get("Content-Length") or 0))
        if given not in GOOD:
            return self.reply(401, b"who are you")
        name = self.path.removeprefix("/rest/api/")
        if name == "tickets" and self.command == "POST":
            number = str(len(tickets) + 1)
            tickets[number] = json.loads(body)["title"]
            return self.reply(201, json.dumps({"number": number}).encode())
        if name.startswith("tickets/"):
            return self.reply(200, json.dumps({"title": tickets[name.split("/")[1]]}).encode())
        if name == "echo":
            text = given.encode()
            if self.headers.get("Range", "").startswith("bytes=0-"):
                return self.reply(206, text[: int(self.headers["Range"][8:]) + 1])
            return self.reply(200, text)
        if name == "echo-header":
            return self.reply(200, b"", [("X-Echo", given)])
        if name == "echo-pieces":
            text = given.encode()
            return self.pieces([b"start "] + [text[i : i + 5] for i in range(0, len(text), 5)])
        if name == "echo-gzip":
            return self.reply(200, gzip.compress(given.encode()), [("Content-Encoding", "gzip")])
        if name == "elsewhere":
            return self.reply(302, b"", [("Location", "https://other.example/rest/api/tickets/1")])
        if name == "moved":
            home = self.headers["Host"]
            return self.reply(302, b"", [("Location", f"https://{home}/rest/api/tickets/1")])
        if name == "long":
            return self.pieces([b"part\n"] * 300)
        return self.reply(404)

    do_GET = do_POST = do_PUT = do_DELETE = do_HEAD = handle_any


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), Tickets)
context = ssl.SSLContext(ssl.PROTOCOL_TLS_SERVER)
context.load_cert_chain(certificate)
server.socket = context.wrap_socket(server.socket, server_side=True, do_handshake_on_connect=False)
with open(port_file, "w", encoding="utf-8") as file:
    file.write(f"{server.server_address[1]}\n")
server.serve_forever()
