# AGENTS.md — Midulive AgentFirst

Fork de `midudev/midulive` (Rust) en `iberi22/midulive-AgentFirst`. Objetivo: usable en Windows en este PC, auto-configurado desde OBS Studio, operable 100% por agentes de IA. Plan completo por fases: [`TODO.md`](TODO.md).

## Reglas del proyecto (no negociables)

- **Cero Cargo en esta máquina.** Todo build/test/clippy/fmt corre en GitHub Actions; los artefactos se bajan con `gh run download`. Loop: push a `agent/*` → `gh run watch` → bajar artefacto. (El formateo también es remoto: workflow `fmt-fix`.)
- **Sin MCP.** La superficie agéntica es únicamente CLI del binario con `--json` + scripts en `scripts/agent/` (PowerShell en Windows, sh en macOS). Proveedor de modelos: OpenCode Go — ver [`agents/opencode-go/`](agents/opencode-go/README.md).
- **Jamás secretos en texto:** nada de stream keys, tokens OAuth ni `service.json` en repo, logs, reports o respuestas de agente. Los informes van redactados (`key_present` + longitud). Claves solo por stdin/env.
- `config.json` no se edita a mano: todo cambio pasa por comandos del binario (`normalize()` + `save_seq`).
- Todo el `unsafe` vive en `crates/platform` (macOS) y `crates/platform-windows` (Windows). `src/` declara `#![forbid(unsafe_code)]`: respétalo.
- Una sola instancia de Midulive por máquina (lockfile del dueño). Nunca dos motores.
- Ramas `agent/<tema>` contra el fork (`origin`); `upstream` es solo lectura. Todos los `gh` con `-R iberi22/midulive-AgentFirst`.
- Base Windows: port adoptado de ElegantCatterpillar (`crates/platform-windows`) fusionado con `upstream/main`; mantener macOS verde en cada fase (job `macos (regresión, tests)`).

## Mapa rápido

- `src/main.rs` — entry: dispatch CLI (import-obs/selftest/agente) antes de la GUI.
- `src/config.rs` — `Config` (escenas, fuentes, destinos, efectos).
- `src/obs_import.rs` — importador OBS→Midulive (perfiles, escenas, Aitum, destinos).
- `src/engine/` — motor RTMP/FLV/recorder/audio (portable) + compositor/devices (portar).
- `src/agent/` — `AgentService` + protocolo CLI (Fase 3).
- `crates/platform` / `crates/platform-windows` — FFI macOS / Windows.
- `scripts/` — bundle/package (macOS), `package-windows.ps1`, `agent/*` (operación por agentes).
- `docs/AGENT.md` — contrato CLI para agentes (Fase 3).

## Verificación pendiente de cada fase

La Fase 1 se verifica en `windows-2025` (clippy/test/build + artefacto) y la regresión en `macos-latest`. La validación con hardware real (cámara, NVENC, OBS instalado) es manual en este PC — ver `docs/qa/manual-windows.md` (Fase 4).
