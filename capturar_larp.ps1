# Lanza larp con la captura armada, sin escribir variables a mano.
#   .\capturar_larp.ps1 -Check     solo muestra lo que haria, no arranca el juego
#   .\capturar_larp.ps1            arranca larp con la captura puesta
#
# Usa el larp PARCHEADO en G:\larp-fullres (tag v1.3.1 + LARP_CAPTURE_FULLRES),
# no el de H:\Larp\bin, que guarda a media resolucion con decimado.
#
# La captura NO se dispara sola: cuando estes en el mundo, crea el archivo
#   G:\capturas\larp\now
# y ese frame se guarda (el archivo se borra solo). Repite por cada captura.
param(
    [switch]$Check,
    [string]$Carpeta = 'G:\capturas\larp',
    [string]$Juego   = 'H:\GTA VI\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe',
    [string]$Larp    = 'G:\larp-fullres\target\release\larp.exe'
)

$ErrorActionPreference = 'Stop'

foreach ($p in @($Larp, $Juego)) {
    if (-not (Test-Path -LiteralPath $p)) { throw "no existe: $p" }
}
if (-not (Test-Path -LiteralPath $Carpeta)) {
    New-Item -ItemType Directory -Path $Carpeta -Force | Out-Null
}

$env:LARP_GAME_DIR  = Split-Path -Parent $Juego
$env:LARP_DATA_DIR  = 'H:\Larp\data'
$env:LARP_CACHE_DIR = 'H:\Larp\cache'
$env:LARP_CAPTURE   = $Carpeta
$env:LARP_CAPTURE_FULLRES = '1'
# Sin LARP_CAPTURE_WORLD ni LARP_CAPTURE_WORLD_EVERY: nada de frames de carga.
Remove-Item Env:LARP_CAPTURE_WORLD       -ErrorAction SilentlyContinue
Remove-Item Env:LARP_CAPTURE_WORLD_EVERY -ErrorAction SilentlyContinue

Write-Output "LARP_CAPTURE         = $env:LARP_CAPTURE"
Write-Output "LARP_CAPTURE_FULLRES = $env:LARP_CAPTURE_FULLRES  (resolucion nativa, sin decimado)"
Write-Output "LARP_CAPTURE_WORLD   = (sin definir)"
Write-Output "LARP_GAME_DIR        = $env:LARP_GAME_DIR"
Write-Output "LARP_DATA_DIR        = $env:LARP_DATA_DIR"
Write-Output "binario              = $Larp"
Write-Output "titulo               = $Juego"

if ($Check) {
    Write-Output ''
    Write-Output 'Solo comprobacion: no se arranca el juego.'
    exit 0
}

Write-Output ''
Write-Output "Arrancando. Para capturar: New-Item -ItemType File '$Carpeta\now' -Force"
& $Larp run $Juego --execute
exit $LASTEXITCODE
