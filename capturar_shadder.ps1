# Lanza SHADDER v10 con la captura armada, sin escribir variables a mano.
#   .\capturar_shadder.ps1 -Check     solo muestra lo que haria, no arranca el juego
#   .\capturar_shadder.ps1            arranca SHADDER con la captura puesta
#
# SHADDER deriva de larp y trae LARP_CAPTURE_FULLRES y LARP_CAPTURE_SCENE, asi
# que captura a resolucion nativa sin decimado. Ver capture.rs, save_as().
#
# La captura NO se dispara sola: cuando estes en el mundo, crea el archivo
#   G:\capturas\shadder\now
# y ese frame se guarda (el archivo se borra solo). Repite por cada captura.
param(
    [switch]$Check,
    [string]$Carpeta = 'G:\capturas\shadder',
    [string]$Juego   = 'H:\GTA VI\GTA6.Xbox.v1.0.2.1-CYBERLEEK\game_scarlett_master.exe',
    [string]$Shadder = 'G:\shadder\target\release\shadder-v10-engine.exe'
)

$ErrorActionPreference = 'Stop'

$faltan = @()
foreach ($p in @($Shadder, $Juego)) {
    if (-not (Test-Path -LiteralPath $p)) { $faltan += $p }
}
if ($faltan.Count -gt 0 -and -not $Check) {
    throw "no existe: $($faltan -join ', ')"
}
if (-not (Test-Path -LiteralPath $Carpeta)) {
    New-Item -ItemType Directory -Path $Carpeta -Force | Out-Null
}

$env:LARP_GAME_DIR        = Split-Path -Parent $Juego
$env:LARP_DATA_DIR        = 'G:\shadder\data'
$env:LARP_CACHE_DIR       = 'G:\shadder\cache'
$env:LARP_CAPTURE         = $Carpeta
$env:LARP_CAPTURE_FULLRES = '1'
# Sin LARP_CAPTURE_WORLD ni LARP_CAPTURE_WORLD_EVERY: nada de frames de carga.
Remove-Item Env:LARP_CAPTURE_WORLD       -ErrorAction SilentlyContinue
Remove-Item Env:LARP_CAPTURE_WORLD_EVERY -ErrorAction SilentlyContinue
# Sin LARP_CAPTURE_SCENE: se quiere el back buffer final, con HUD, como en vodka.
Remove-Item Env:LARP_CAPTURE_SCENE       -ErrorAction SilentlyContinue

Write-Output "LARP_CAPTURE         = $env:LARP_CAPTURE"
Write-Output "LARP_CAPTURE_FULLRES = $env:LARP_CAPTURE_FULLRES  (resolucion nativa, sin decimado)"
Write-Output "LARP_CAPTURE_SCENE   = (sin definir: back buffer con HUD)"
Write-Output "LARP_CAPTURE_WORLD   = (sin definir)"
Write-Output "LARP_GAME_DIR        = $env:LARP_GAME_DIR"
Write-Output "LARP_DATA_DIR        = $env:LARP_DATA_DIR"
Write-Output "binario              = $Shadder"
Write-Output "titulo               = $Juego"

if ($Check) {
    Write-Output ''
    if ($faltan.Count -gt 0) {
        Write-Output "Falta por compilar o instalar: $($faltan -join ', ')"
        Write-Output 'Compila SHADDER con: cargo build --release -p larp'
    } else {
        Write-Output 'Todas las rutas existen.'
    }
    Write-Output 'Solo comprobacion: no se arranca el juego.'
    exit 0
}

Write-Output ''
Write-Output "Arrancando. Para capturar: New-Item -ItemType File '$Carpeta\now' -Force"
& $Shadder run $Juego --execute
exit $LASTEXITCODE
