# Personal offline patch

Based on crates.io ureq 3.5.0. Original licenses retained.
Only the transport entry point is guarded: it always returns PermissionDenied before side effects.
Local CLI/MCP uses std::net, unaffected by this patch.
