"""Call one tool on the project's Ghidra MCP server (pyghidra-mcp, see .mcp.json).

For sessions/agents that don't have the MCP tools loaded directly.

    python tools/ghidra-mcp/call.py                      # list tools + schemas
    python tools/ghidra-mcp/call.py decompile_function '{"binary_name": "mgrr.exe-...", "name_or_address": "0x401000"}'

Run it from the repo root (not from %TEMP%: a stray %TEMP%\\ghidra folder
shadows the Java `ghidra` package and pyghidra dies with RecursionError).
Output is decompiler text: read it, never paste it into the repo.
"""
import asyncio
import json
import os
import sys

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

ROOT = os.path.dirname(os.path.dirname(os.path.dirname(os.path.abspath(__file__))))


async def main() -> None:
    cfg = json.load(open(os.path.join(ROOT, ".mcp.json")))["mcpServers"]["ghidra"]
    env = dict(os.environ)
    env.update(cfg["env"])
    params = StdioServerParameters(command=cfg["command"], args=cfg["args"], env=env, cwd=ROOT)
    async with stdio_client(params) as (r, w):
        async with ClientSession(r, w) as s:
            await s.initialize()
            if len(sys.argv) < 2:
                for t in (await s.list_tools()).tools:
                    print(f"{t.name}: {json.dumps(t.inputSchema.get('properties', {}))}")
                return
            args = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
            res = await s.call_tool(sys.argv[1], args)
            for c in res.content:
                print(getattr(c, "text", c))


asyncio.run(main())
