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
    args = list(cfg["args"])
    # Each git worktree carries its own copy of the Ghidra project under re/ghidra
    # (a Ghidra project can only be opened by one process at a time), so prefer
    # the copy next to this script over the path baked into .mcp.json.
    local_gpr = os.path.join(ROOT, "re", "ghidra", "MGRR.gpr")
    if "--project-path" in args and os.path.exists(local_gpr):
        args[args.index("--project-path") + 1] = local_gpr
    params = StdioServerParameters(command=cfg["command"], args=args, env=env, cwd=ROOT)
    async with stdio_client(params) as (r, w):
        async with ClientSession(r, w) as s:
            await s.initialize()
            if len(sys.argv) < 2:
                for t in (await s.list_tools()).tools:
                    print(f"{t.name}: {json.dumps(t.inputSchema.get('properties', {}))}")
                return
            tool_args = json.loads(sys.argv[2]) if len(sys.argv) > 2 else {}
            res = await s.call_tool(sys.argv[1], tool_args)
            for c in res.content:
                print(getattr(c, "text", c))


asyncio.run(main())
