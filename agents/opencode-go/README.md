# Agentes con OpenCode Go — Midulive AgentFirst

Configuración lista para que tus agentes de IA (OpenCode con suscripción **OpenCode Go**) instalen, auto-configuren y operen Midulive en este PC. **Sin MCP**: todo es CLI del binario (`--json`) + scripts.

## Puesta en marcha (una vez)

1. Inicia sesión en OpenCode Go en OpenCode CLI: `opencode auth login` → selecciona **OpenCode Go**.
2. Copia `agents/opencode-go/opencode.json` a la raíz del repo (o a `~/.config/opencode/opencode.json` para uso global).
3. Modelos por rol:
   - **Ejecutor** (subagentes, tareas repetitivas): `opencode-go/muse-ember-1.1-free` (el de este ejemplo).
   - **Planificador** (decisiones, supervisión): cambia `"model"` por un modelo mayor de tu plan Go (ver el catálogo en `opencode models opencode-go`).
   - Si usas OpenCode Zen en vez de Go, el ID equivalente es `opencode/muse-ember-1.1-free`.

## Cómo opera el agente (flujo cerrado)

1. Estado: `.\scripts\agent\status.ps1` (o `midulive.exe status --json`).
2. Auto-configuración desde OBS: `.\scripts\agent\configure-from-obs.ps1` (dry-run con reporte la primera vez; `-Apply` para importar de verdad).
3. Antes de emitir: `midulive.exe preflight --json`; si hay problemas, scripts con `-ConfirmPreflight` solo tras avisar al usuario.
4. Emitir: `.\scripts\agent\start-stream.ps1` → esperar estado `Live` con `status` → ante fallos, `logs tail`.
5. Editar el directo (escenas, fuentes, overlays, filtros, efectos, destinos, audio): solo comandos CLI `--json` (`scene`, `source`, `source effects`, `destinations`, `audio`, `output`…); nunca editar `config.json` a mano.
6. Parar: `.\scripts\agent\stop-stream.ps1`.

## Reglas duras para el agente

- **Jamás** imprimir, loguear ni versionar claves de streaming ni tokens: los reports van redactados (`key_present`, longitud). Las claves se introducen solo por stdin/env cuando un comando lo pida.
- Un solo proceso dueño del motor: si la GUI está abierta, no lances otro Midulive; usa la CLI contra la instancia viva.
- Compilación solo en GitHub Actions (ver `AGENTS.md`): nada de `cargo build` en esta máquina.
