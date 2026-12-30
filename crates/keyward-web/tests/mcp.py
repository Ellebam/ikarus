"""A small MCP server with two tools, as an agent would start it. It only knows an address and a token."""

import json
import os
import sys
import urllib.request

TOOLS = {"get_ticket": "Read a ticket", "create_ticket": "Create a ticket"}


def ask(method, path, body=None):
    request = urllib.request.Request(os.environ["TICKETS_URL"] + "/rest/api/" + path, method=method)
    request.add_header("Authorization", "Bearer " + os.environ["TICKETS_TOKEN"])
    data = None if body is None else json.dumps(body).encode()
    with urllib.request.urlopen(request, data) as answer:
        return answer.read().decode()


def call(name, given):
    if name == "get_ticket":
        return ask("GET", "tickets/" + given["number"])
    return ask("POST", "tickets", {"title": given["title"]})


for line in sys.stdin:
    message = json.loads(line)
    if "id" not in message:
        continue
    if message["method"] == "initialize":
        result = {
            "protocolVersion": message["params"]["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "tickets", "version": "1"},
        }
    elif message["method"] == "tools/list":
        result = {"tools": [{"name": n, "description": d, "inputSchema": {"type": "object"}} for n, d in TOOLS.items()]}
    else:
        try:
            text, failed = call(message["params"]["name"], message["params"]["arguments"]), False
        except OSError as error:
            text, failed = str(error), True
        result = {"content": [{"type": "text", "text": text}], "isError": failed}
    print(json.dumps({"jsonrpc": "2.0", "id": message["id"], "result": result}), flush=True)
