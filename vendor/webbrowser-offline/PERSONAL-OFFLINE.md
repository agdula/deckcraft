# Personal offline patch

Based on crates.io webbrowser 1.2.4. Original licenses retained.
Only the transport entry point is guarded: it always returns PermissionDenied before side effects.
Local CLI/MCP uses std::net, unaffected by this patch.
