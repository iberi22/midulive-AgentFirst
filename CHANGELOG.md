# Changelog

All notable changes to this fork (`iberi22/midulive-AgentFirst`) are documented
in this file. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html)
for its release tags.

Upstream history before this fork lives in
[midudev/midulive releases](https://github.com/midudev/midulive/releases).
The upstream license (GPL-3.0-only, plus the credit/name terms in
[NOTICE.md](NOTICE.md)) is unchanged.

## [Unreleased]

### Added

- **Windows support (adopted port)**: native `platform-windows` backend —
  Windows Graphics Capture + DXGI fallback, D3D11 compositor, Media Foundation
  encoders (NVENC/AMF/QSV with software fallback), WASAPI audio, WebView2
  browser sources, ONNX background removal. Port by ElegantCatterpillar,
  merged with current upstream (`midudev/midulive`).
- **OBS import on Windows**: `--profile`, `--scene-collection`, `--scene`,
  `--no-secrets`, `--report` (redacted JSON), `--out-config`, and the
  `import-obs` subcommand alias; Windows source ids (`monitor_capture`,
  `dshow_input`, WASAPI, `text_gdiplus`, `game_capture`), flattened OBS
  groups, Aitum/vertical-canvas lienzo, collection transition, `bwtest`,
  and `recordEncoder.json` mapping.
- **Graceful HEVC fallback**: recording/streaming falls back to H.264 with a
  warning when no HEVC encoder exists (stock Windows has no software HEVC).
- **Cloud-only CI**: Windows job (`fmt+clippy+test+build` + downloadable
  artifact) compiled exclusively on GitHub Actions; macOS regression job.
- **Release automation**: dual-platform release workflow (macOS + Windows
  zip/sha256 → GitHub Release), daily upstream-sync workflow (opens a PR, or
  an issue listing conflicts), and automatic issues with failed-run logs when
  CI fails.
- **Agent configuration**: OpenCode Go provider config in
  [`agents/opencode-go/`](agents/opencode-go/README.md) and the CLI contract
  in [`docs/AGENT.md`](docs/AGENT.md). No MCP by design: CLI `--json` + scripts.
- **Documentation**: [`docs/WINDOWS.md`](docs/WINDOWS.md) (install, OBS import,
  encoder requirements, troubleshooting) and [`CONTRIBUTING.md`](CONTRIBUTING.md).

### Changed

- CI clippy runs without `-D warnings` during the port adoption phase
  (lint sweep tracked in [TODO.md](TODO.md)); it still fails on real errors.

[Unreleased]: https://github.com/iberi22/midulive-AgentFirst/compare/main...HEAD
