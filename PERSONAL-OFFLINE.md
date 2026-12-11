# Personal offline build — 2026-12-11

This personal branch preserves upstream history and local customizations.

* The updater, its host API, commands, features and dependency (including optional
  facade wiring and Cargo.lock) are removed. Do not replace them with dormant stubs.
* HTTP downloads/integrations are denied unconditionally before middleware, DNS,
  proxies or sockets in the pinned vendored ureq transport, wherever present.
* Browser links and platform URL delegation are blocked. Existing local files
  remain usable. GridCraft's external browser launcher is removed.
* Authenticated local CLI/MCP control remains available. User-supplied remote
  control addresses are refused before DNS; localhost is mapped to 127.0.0.1.
* Preserve Polish proofing, existing account/Discord removals, packaging fixes,
  agent authentication, path restrictions and fork CI exceptions.

Run `python packaging/check-offline-policy.py` before a personal build/package.
Also inspect the Windows GUI/CLI dependency graph and run the offline transport,
removed-command and local-control regressions after merging upstream changes.
The structural checker is a regression gate, not a complete network audit.

Vendored patches retain original licenses and document their exact upstream
version/revision in each vendor directory's PERSONAL-OFFLINE.md. Keep pins and
review changes when refreshing them; never edit global Cargo source caches.

Windows Firewall is an additional system layer requiring administrator rights.
Do not claim OS-wide isolation without verifying the actual rules. Indirect OS
services, network file paths, printers and external processes are outside the
transport gate's guarantee. The maintenance tools may fetch sources and audits;
this policy applies to the installed editing applications and their CLI.
