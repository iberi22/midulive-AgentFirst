# Agent contract — CLI + scripts (no MCP)

Status: **Phase 2 implemented** (OBS import, below). The full operating
surface (stream/record/scenes/sources/effects control) is part of Phase 3 in
[`../TODO.md`](../TODO.md); commands marked *planned* do not exist yet and must
not be relied upon.

Design rules:

- The binary is the only agent surface: **CLI commands with `--json`, plus the
  wrapper scripts in `scripts/agent/`** (PowerShell/Windows, sh/macOS). No MCP,
  no HTTP API.
- One `Engine` owner per machine (GUI or headless daemon). CLI control commands
  talk to that owner; configuration-editing commands go through the binary
  itself (`normalize()` + atomic `save`), never by editing `config.json` by hand.
- Stdout carries exactly one JSON object when `--json` is passed; human logs go
  to stderr and the log file. Exit codes: `0` ok (including idempotent no-ops),
  `1` runtime/IO error, `2` usage/invalid argument, `3` not found,
  `4` preflight/confirmation required, `5` owner not running/conflict,
  `6` stream/record operational failure, `124` `--wait` timeout.
- Redaction is mandatory: responses and reports never contain stream keys or
  tokens — only `key_present` booleans and key lengths.

## Implemented: OBS import

```
midulive [--]import-obs [--obs-dir <dir>] [--profile <name|path>]
         [--scene-collection <name|path>] [--scene <name>]
         [--dry-run] [--force] [--no-secrets] [--json] [--report <path>] [--out-config <path>]
```

- `--dry-run` prints/writes the report and saves nothing.
- `--no-secrets` imports destinations without keys (disabled).
- `--report <path>` writes the redacted JSON report (schema in `obs_import::report_json`).
- `--json` prints the report to stdout instead of the human report.
- Without `--dry-run`, the live config is backed up to
  `config.json.pre-obs-<timestamp>` before saving. Refuses to run while another
  Midulive instance is open unless `--dry-run` or `--force`.

## Implemented: diagnostics

```
midulive --selftest [--list] [--secs N] [--software] [--hevc] [rtmp://...]
```

Headless end-to-end check (composes, encodes, records, can emit to a local
RTMP server). Exit `0`/`1`. See `src/selftest.rs` for all flags.

## Planned (Phase 3): operating the stream

Commands below are the target contract from [`TODO.md`](../TODO.md) Phase 3;
until they land, agents must use the GUI yourself or the scripts wrappers.

| Area | Commands (`--json` everywhere) |
|---|---|
| Status | `status`, `daemon start\|stop\|status`, `logs tail` |
| Stream/record | `stream start [--confirm-preflight] [--wait] [--destinations ids]`, `stream stop`, `stream resync`, `record start\|stop`, `snapshot` |
| Scenes/sources/overlays | `scene list\|create\|delete\|rename\|set`, `source list\|add\|remove\|update`, `source geometry\|visible\|crop`, `source effects set` (mask, border, shadow, background removal, opacity), `transition set` |
| Destinations/audio/output | `destinations list\|add\|remove\|enable\|disable` (keys only via stdin/env), `audio set`, `video set`, `output set`, `devices list` |
| Import | `import-obs` (implemented, above) |

Agent workflow (OpenCode Go models, see [`agents/opencode-go/`](../agents/opencode-go/README.md)):

1. `scripts/agent/status.ps1` → confirm nothing is already live.
2. `preflight` → surface problems; never bypass silently.
3. `start-stream` wrapper → wait for every enabled destination `Live`.
4. Verify with `status`/`logs tail`; stop cleanly with `stop-stream` wrapper.
