# Empaqueta el binario Windows en dist\Kastro-<version>-windows-x64.zip (+ .sha256).
# Espejo de scripts\package.sh (macOS). Uso: .\scripts\package-windows.ps1 [-Dev] [-Version X.Y.Z]
# NOTA: en este proyecto los builds corren en GitHub Actions; este script se ejecuta en el runner.
# -Dev genera un .exe de depuración que SOLO abre en la máquina que lo compiló (los shaders
# HLSL de gpui-pre-windows se compilan en tiempo de ejecución desde la ruta del código
# fuente). Para distribuir o probar en otro PC usa el empaquetado por defecto (release).
param([switch]$Dev, [string]$Version)
$ErrorActionPreference = 'Stop'
if (-not $Version) {
  $Version = (Select-String -Path Cargo.toml -Pattern '^version\s*=\s*"(.*)"').Matches[0].Groups[1].Value
}
if ($Dev) { cargo build --locked } else { cargo build --locked --release }
$bin = if ($Dev) { 'target\debug\kastro.exe' } else { 'target\release\kastro.exe' }
if (-not (Test-Path $bin)) { throw "No se encuentra el binario: $bin" }

$stage = 'dist\windows\app'
Remove-Item 'dist\windows' -Recurse -Force -ErrorAction SilentlyContinue
New-Item -ItemType Directory -Force $stage | Out-Null
Copy-Item $bin $stage
Copy-Item LICENSE, NOTICE.md, TRADEMARKS.md, THIRD_PARTY_LICENSES.md $stage

$zip = "dist\Kastro-$Version-windows-x64.zip"
Remove-Item $zip -Force -ErrorAction SilentlyContinue
if (Get-Command 7z -ErrorAction SilentlyContinue) {
  7z a -tzip $zip "$stage\*" | Out-Null
} else {
  Compress-Archive -Path "$stage\*" -DestinationPath $zip
}
$hash = (Get-FileHash $zip -Algorithm SHA256).Hash.ToLower()
"$hash  $(Split-Path $zip -Leaf)" | Set-Content -Encoding ascii "$zip.sha256"
Write-Host "Paquete: $zip"
