#!/usr/bin/env python3
"""Stands in for `ollama serve` in the ws-ai tests: listens on OLLAMA_HOST and answers /api/tags, /api/generate and /api/chat."""
import json, os, sys
from http.server import BaseHTTPRequestHandler, HTTPServer

if sys.argv[1:] != ["serve"]:
    sys.exit(2)
host, port = os.environ["OLLAMA_HOST"].split(":")
if os.environ.get("FAKE_LOG"):
    with open(os.environ["FAKE_LOG"], "a") as f:
        f.write(json.dumps({"event": "serve", "pid": os.getpid(), "env": sorted(os.environ.keys())}) + "\n")

class Handler(BaseHTTPRequestHandler):
    def reply(self, obj):
        body = json.dumps(obj).encode()
        self.send_response(200)
        self.send_header("content-type", "application/json")
        self.send_header("content-length", str(len(body)))
        self.end_headers()
        self.wfile.write(body)
    def do_GET(self):
        self.reply({"models": [{"name": "qwen2.5:1.5b", "size": 986000000}]})
    def do_POST(self):
        self.rfile.read(int(self.headers.get("content-length", 0)))
        if self.path == "/api/chat":
            self.reply({"message": {"role": "assistant", "content": '{"say":"Two loaves, and not a crumb more."}'}, "done": True, "done_reason": "stop"})
        else:
            self.reply({"done": True})
    def log_message(self, *args):
        pass

HTTPServer((host, int(port)), Handler).serve_forever()
