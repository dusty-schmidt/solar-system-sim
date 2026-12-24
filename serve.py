#!/usr/bin/env python3
"""Serve the simulator on this computer only: python3 serve.py [port]

Python's plain http.server lets browsers reuse old files after an update, and a mix of old and new code fails
("s.state.history is undefined"). This one tells the browser to check for newer files on every load.
It also sends the two headers that let a page share memory between threads, which the simulator uses to run
gravity on several processor cores. Behind any other server it still works, on one core.
"""
import sys
from functools import partial
from http.server import SimpleHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path


class Handler(SimpleHTTPRequestHandler):
    def end_headers(self):
        self.send_header("Cache-Control", "no-cache")
        self.send_header("Cross-Origin-Opener-Policy", "same-origin")
        self.send_header("Cross-Origin-Embedder-Policy", "require-corp")
        super().end_headers()

    def log_message(self, *args):  # keep the terminal quiet
        pass


if __name__ == "__main__":
    port = int(sys.argv[1]) if len(sys.argv) > 1 else 8765
    server = ThreadingHTTPServer(("127.0.0.1", port), partial(Handler, directory=Path(__file__).parent))
    print(f"Open http://127.0.0.1:{port}/  (Ctrl+C stops it)", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
