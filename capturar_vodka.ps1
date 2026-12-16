# Lanza vodka con la captura armada, sin escribir variables a mano.
#   .\capturar_vodka.ps1 -Check     solo muestra lo que haria, no arranca el juego
#   .\capturar_vodka.ps1            arranca vodka con la captura puesta
#
# La captura NO se dispara sola: cuando estes en el mundo, crea el archivo
#   G:\capturas\vodka_world\now
# y ese frame se guarda (el archivo se borra solo). Repite por cada captura.
param(
    [switch]$Check,
    [string]$Carpeta = 'G:\capturas\vodka_world',
    [string]$Juego   = 'H:\GTA VI\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe',
    [string]$Vodka   = 'H:\vodka\vodka.exe'
)

$ErrorActionPreference = 'Stop'

foreach ($p in @($Vodka, $Juego)) {
    if (-not (Test-Path -LiteralPath $p)) { throw "no existe: $p" }
}
if (-not (Test-Path -LiteralPath $Carpeta)) {
    New-Item -ItemType Directory -Path $Carpeta -Force | Out-Null
}

$env:LARP_GAME_DIR          = Split-Path -Parent $Juego
$env:LARP_DATA_DIR          = 'H:\vodka\data'
$env:LARP_CACHE_DIR         = 'H:\vodka\cache'
$env:LARP_CAPTURE           = $Carpeta
$env:LARP_CAPTURE_FULLRES   = '1'
# Sin LARP_CAPTURE_WORLD ni LARP_CAPTURE_WORLD_EVERY: nada de frames de carga.
Remove-Item Env:LARP_CAPTURE_WORLD       -ErrorAction SilentlyContinue
Remove-Item Env:LARP_CAPTURE_WORLD_EVERY -ErrorAction SilentlyContinue

Write-Output "LARP_CAPTURE         = $env:LARP_CAPTURE"
Write-Output "LARP_CAPTURE_FULLRES = $env:LARP_CAPTURE_FULLRES"
Write-Output "LARP_CAPTURE_WORLD   = (sin definir)"
Write-Output "LARP_GAME_DIR        = $env:LARP_GAME_DIR"
Write-Output "titulo               = $Juego"

if ($Check) {
    Write-Output ''
    Write-Output 'Solo comprobacion: no se arranca el juego.'
    exit 0
}

Write-Output ''
Write-Output "Arrancando. Para capturar: New-Item -ItemType File '$Carpeta\now' -Force"
& $Vodka run $Juego --execute
exit $LASTEXITCODE
