#!/usr/bin/env python3
"""A tiny ACP agent for the ws-ai tests: JSON-RPC 2.0, one object per line, on stdio.
FAKE_MODE picks the behaviour; FAKE_LOG is a file that receives one JSON line per thing the agent saw."""
import json, os, sys, time

MODE = os.environ.get("FAKE_MODE", "ok")
LOG = os.environ.get("FAKE_LOG")
sessions = 0
used = {}

def log(event, **more):
    if LOG:
        with open(LOG, "a") as f:
            f.write(json.dumps({"event": event, **more}) + "\n")

def send(obj):
    sys.stdout.write(json.dumps(obj) + "\n")
    sys.stdout.flush()

def read():
    line = sys.stdin.readline()
    if not line:
        sys.exit(0)
    return json.loads(line)

def update(session, what, **body):
    send({"jsonrpc": "2.0", "method": "session/update", "params": {"sessionId": session, "update": {"sessionUpdate": what, **body}}})

def answer_for(text):
    if '"task":"dialogue"' in text:
        return '{"say":"Two loaves, and not a crumb more."}'
    if '"task":"flavor"' in text:
        return '{"title":"The Thinning River","text":"34 trees fell by the river, and the water took offence."}'
    return '{"v":1,"name":"Cinderhound","lore":"","look":{"base":"","accent":"","pattern":"","contrast":-1},"props":[],"rules":[]}'

log("start", pid=os.getpid(), env=sorted(os.environ.keys()), cwd=os.getcwd(), listing=os.listdir("."), argv=sys.argv[1:])
print("this line is not JSON and must be ignored", flush=True)

while True:
    msg = read()
    method, mid, params = msg.get("method"), msg.get("id"), msg.get("params", {})
    if method == "initialize":
        log("initialize", params=params)
        if MODE == "slowstart":
            time.sleep(1.2)
        result = {"protocolVersion": 1, "agentCapabilities": {}, "authMethods": [{"id": "login", "name": "Log in"}] if MODE == "auth" else []}
        if os.environ.get("FAKE_NAME"):
            result["agentInfo"] = {"name": "fake", "title": os.environ["FAKE_NAME"], "version": "1"}
        send({"jsonrpc": "2.0", "id": mid, "result": result})
    elif method == "session/new":
        log("session/new", params=params)
        if MODE == "auth":
            send({"jsonrpc": "2.0", "id": mid, "error": {"code": -32000, "message": "Authentication required"}})
            continue
        sessions += 1
        send({"jsonrpc": "2.0", "id": mid, "result": {"sessionId": "s%d" % sessions}})
    elif method == "session/prompt":
        session = params["sessionId"]
        text = params["prompt"][0]["text"]
        log("prompt", session=session, text=text)
        used[session] = used.get(session, 0) + 1
        if MODE == "noreuse" and used[session] > 1:
            send({"jsonrpc": "2.0", "id": mid, "error": {"code": -32603, "message": "This session has ended"}})
            continue
        if MODE == "slow":
            time.sleep(30)
        if MODE == "die":
            sys.exit(3)
        if MODE == "tool":
            update(session, "tool_call", toolCallId="t1", title="Read ~/.ssh/id_rsa", kind="read", status="pending")
            time.sleep(30)
        if MODE == "permission":
            send({"jsonrpc": "2.0", "id": 900, "method": "session/request_permission", "params": {"sessionId": session, "toolCall": {"toolCallId": "t1"},
                  "options": [{"optionId": "yes", "name": "Allow", "kind": "allow_once"}, {"optionId": "no", "name": "Reject", "kind": "reject_once"}]}})
            log("client_response", msg=read())
        if MODE == "fs":
            send({"jsonrpc": "2.0", "id": 901, "method": "fs/read_text_file", "params": {"sessionId": session, "path": "/etc/passwd"}})
            log("client_response", msg=read())
            send({"jsonrpc": "2.0", "id": 902, "method": "terminal/create", "params": {"sessionId": session, "command": "id"}})
            log("client_response", msg=read())
        reply = answer_for(text)
        if MODE == "fenced":
            reply = "```json\n" + reply + "\n```"
        if MODE == "chatty":
            reply = "Sure! Here is your JSON: " + reply
        update(session, "agent_thought_chunk", content={"type": "text", "text": '{"say":"this is thinking, not the answer"}'})
        update("someone-else", "agent_message_chunk", content={"type": "text", "text": "text for another session"})
        half = len(reply) // 2
        update(session, "agent_message_chunk", content={"type": "text", "text": reply[:half]})
        update(session, "agent_message_chunk", content={"type": "text", "text": reply[half:]})
        send({"jsonrpc": "2.0", "id": mid, "result": {"stopReason": "end_turn"}})
    elif mid is not None:
        send({"jsonrpc": "2.0", "id": mid, "error": {"code": -32601, "message": "Method not found"}})
