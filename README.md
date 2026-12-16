# gfxcompare

[![CI](https://github.com/Gotischer/checkQuality/actions/workflows/ci.yml/badge.svg)](https://github.com/Gotischer/checkQuality/actions/workflows/ci.yml)
[![Licencia: GPL-3.0-or-later](https://img.shields.io/badge/licencia-GPL--3.0--or--later-blue.svg)](https://www.gnu.org/licenses/gpl-3.0.html)

Herramienta para comparar la calidad grafica de capas de compatibilidad que
renderizan el mismo titulo: **larp** (LarpCity), **vodka** (VODKA), **kelvaroq**
y **SHADDER** (shadder6/SHADDER).

Responde dos preguntas distintas:

1. **Quien toca el apartado grafico**: inventario y diferencia de shaders,
   binarios y ajustes entre dos proyectos.
2. **Cuanto cambia la imagen**: metricas objetivas entre dos capturas del mismo
   escenario, con mapa de diferencia y veredicto.

## Por que Rust

- Los tres proyectos son Rust (`larp`, `vodka`) o se distribuyen como PE
  (`kelvaroq`), asi que comparte toolchain, estilo y tipos con ellos.
- SSIM y Delta E sobre 4K son millones de operaciones por par: `rayon` los
  reparte entre nucleos y el binario no necesita runtime.
- `cargo test` cubre el sistema de pruebas exigido sin infraestructura extra.

## Instalacion

### Desde cero

Requisitos:

| Pieza | Version | Nota |
|---|---|---|
| Rust | 1.82 o superior | `rustup` lo instala; el crate declara `rust-version = "1.82"` |
| Toolchain | estable | `rustup default stable` |
| Windows | 10 u 11, x64 | el proyecto es win32: usa D3D12 y `CREATE_NO_WINDOW` |
| Git | cualquiera reciente | solo para clonar |

No hay dependencias nativas que instalar aparte: `image`, `rayon`, `serde`,
`clap` y `sha2` son crates de Rust y se compilan solos.

```powershell
# 1. Clonar
git clone https://github.com/Gotischer/checkQuality.git
cd checkQuality

# 2. Instalar la toolchain si no la tienes
rustup default stable

# 3. Compilar en release
cargo build --release

# 4. Comprobar que responde
.\target\release\gfxcompare.exe --help
```

El binario queda en `target\release\gfxcompare.exe` (unos 20 MB). La primera
compilacion tarda uno o dos minutos porque construye las dependencias; las
siguientes son de segundos.

### Comprobar la instalacion

```powershell
cargo test                                  # 138 pruebas
cargo clippy --all-targets -- -D warnings   # sin avisos
cargo fmt --all -- --check                  # formato
```

Los tres comandos son los que corre el CI en `windows-latest`
(`.github/workflows/ci.yml`), asi que si pasan en local pasan alli.

### Uso sin compilar

Cada release publica `gfxcompare.exe` como artefacto. Se descarga, se pone en
una carpeta del `PATH` y se invoca igual que el compilado.

### Integracion con kelvaroq

Solo esa parte necesita algo externo: `kelvaroq-cli.exe`, que se busca en
`--cli`, `KELVAROQ_CLI`, `KELVAROQ_HOME`, `C:\Program Files\Kelvaroq`,
`C:\Program Files (x86)\Kelvaroq` y `H:\Kelvaroq`. Sin el, los demas comandos
funcionan igual y `kelvaroq` avisa de que falta.

## Comandos

### Inventario de un proyecto

```bash
gfxcompare scan G:/larp --project larp --out out/scan_larp.json
gfxcompare scan G:/Temp/vodka-rel/ext --project vodka-bin --out out/scan_vodka_bin.json
```

Modos detectados automaticamente:

| Modo | Cuando | Que mide |
|---|---|---|
| `source` | hay `shaders/**` (`.hlsl`, `.hlsli`, `.cso`, ...) | SHA-256 por shader |
| `binary` | solo hay `.exe`/`.dll` | SHA-256 y senales graficas embebidas |
| `mixed` | ambos | las dos cosas |

En modo binario (kelvaroq, sin fuente) se extraen cadenas ASCII y UTF-16LE y se
buscan senales de render: `shader-replace`, `.hlsl`, `ps_6_`/`vs_6_`/`cs_6_`,
`dxil`, `dxbc`, `d3d12`, `dlss`, `nvngx`, `streamline`, `fidelityfx`,
`ray tracing`, `hdr`.

### Diferencia de shaders entre dos proyectos

```bash
gfxcompare shaders G:/larp G:/Repos/vodka --name-a larp --name-b vodka \
  --out out/shaders_larp_vs_vodka.json
```

Salida: shaders identicos, solo en A, solo en B, modificados (huella distinta),
binarios distintos y `divergence` = rutas distintas / union de rutas.

### Comparacion de capturas

```bash
gfxcompare compare a.png b.png --out-dir out/capturas
gfxcompare compare a.png b.png --json
gfxcompare compare a.png b.png --normalize --out-dir out/capturas
```

`--normalize` lleva las dos capturas al menor tamano comun por promedio de area
antes de medir. Es obligatorio cuando los proyectos capturan a distinta
resolucion: larp escribe a media resolucion y vodka a completa con
`LARP_CAPTURE_FULLRES=1`. Sin `--normalize`, tamanos distintos fallan con un
mensaje explicito en lugar de recortar en silencio.

Genera en `--out-dir`:

| Archivo | Contenido |
|---|---|
| `metrics.json` | todas las metricas |
| `diff.png` | diferencia absoluta amplificada (`--gain`, por defecto 8) |
| `heatmap.png` | mapa SSIM por bloques 8x8: verde conservado, rojo perdido |
| `montage.png` | A, B y diferencia en una sola imagen |
| `resumen.png` | tarjeta PNG con veredicto, metricas y paneles, lista para compartir |
| `informe.md` | informe legible |
| `informe.html` | informe visual que referencia los PNG |

`--image <ruta>` guarda ademas la tarjeta resumen en la ruta indicada, por
ejemplo `--image out/capturas/tarjeta.png`.

## Compuerta de equidad

Antes de comparar pixeles hay que comprobar que los ajustes permiten comparar.
`fairness` lee los ajustes de cada proyecto y rechaza el par cuando difieren las
claves que cambian la imagen.

```bash
gfxcompare fairness H:/Larp/data/7952987A/settings.ini \
  H:/vodka/data/7952987A/settings.ini --name-a larp --name-b vodka \
  --out out/fairness_larp_vodka.json
```

Acepta `.ini` (larp, vodka: seccion `[picture]`) y `.json` (kelvaroq:
`{"settings": {...}}` o un objeto plano). Salida con codigo 1 cuando el par no es
comparable.

| Categoria | Significado | Bloquea |
|---|---|---|
| `differences` | clave en los dos lados con valores distintos | si |
| `unverifiable` | clave de imagen que solo un lado expone | si |
| `ignored` | clave no visual (`frame_rate`, `reflex`, `sync_interval`, ...) | no |

Una diferencia se marca `indeterminate` cuando un lado dice `default` o cuando la
clave falta en uno de los dos: el valor efectivo se desconoce y hay que
comprobarlo en el juego. Las claves de `resolution`, `render_scale`, `upscaler*`,
`frame_generation*`, `ray_reconstruction`, `taa` y `motion_blur` se listan primero.

### Resultado sobre los ajustes reales

| Par | Veredicto | Motivo principal |
|---|---|---|
| larp / vodka | no comparable | `resolution` solo en larp (2560x1440); 66 claves exclusivas |
| larp / kelvaroq | no comparable | `upscaler_mode` quality frente a custom; `rt_lod_light_shadows` off frente a on |
| vodka / kelvaroq | no comparable | `upscaler_mode` quality frente a custom; `rt_lod_light_shadows` off frente a on |

Ningun par de los tres es comparable tal como estan configurados hoy. Igualar
`upscaler_mode`, `resolution` y `rt_lod_light_shadows` es requisito previo a
cualquier comparacion de pixeles.

### Plan de igualacion con kelvaroq como referencia

kelvaroq define la calidad de referencia. `--plan` trata el primer argumento como
referencia y emite que hay que cambiar en el segundo para igualarlo.

```bash
gfxcompare fairness out/kelvaroq_settings.json H:/Larp/data/7952987A/settings.ini \
  --name-a kelvaroq --name-b larp --plan --out out/plan_kelvaroq_larp.json
```

Cada linea trae una accion:

| Accion | Significado |
|---|---|
| `igualar` | el candidato expone la clave y la referencia da un valor concreto |
| `comprobar` | falta un valor concreto en un lado (`default` o ausente): hay que verlo en el juego |
| `no expuesto` | el candidato no tiene esa clave |

Resultado real: larp necesita 8 ajustes que igualar, 23 que comprobar y 25 que no
expone; vodka necesita 2 que igualar, 23 que comprobar y 90 que no expone.

### Seleccion interactiva

`--interactive` lista el plan numerado y pregunta cuales aplicar. Acepta `all`,
`none`, indices (`1,3`) y rangos (`2-4`); Enter no cambia nada.

```bash
gfxcompare fairness out/kelvaroq_settings.json H:/Larp/data/7952987A/settings.ini \
  --name-a kelvaroq --name-b larp --interactive
```

La seleccion se valida antes de usarse: un indice fuera de rango o un rango
invertido devuelven error en lugar de aplicar algo a medias. Ninguna prueba usa
`--interactive`, asi que `cargo test` sigue sin pedir entrada.

### Escritura automatica

`--apply` escribe los ajustes elegidos en el archivo de B, sin editarlo a mano.
Deja una copia `<archivo>.bak-<marca>` antes de tocar nada.

```bash
gfxcompare fairness out/kelvaroq_settings.json H:/Larp/data/7952987A/settings.ini \
  --name-a kelvaroq --name-b larp --interactive --apply
```

Reglas de escritura:

- Solo sustituye el valor de claves que ya existen; las ausentes van a `skipped`
  en lugar de inventarse una linea.
- Conserva comentarios, secciones, orden, espaciado y finales de linea CRLF.
- No toca lineas comentadas (`; upscaler = ...`).
- Si no hay nada que escribir, no crea copia ni modifica el archivo.

Verificado sobre una copia de los ajustes de larp: 2 lineas cambiadas de 412, el
resto intacto.

## Puntuacion sin referencia

`compare` necesita la misma escena. Cuando los proyectos no comparten encuadre,
`score` puntua cada captura por separado y permite rankear.

```bash
gfxcompare score a.png b.png --label kelvaroq --label larp --out out/score.json
gfxcompare score a.png b.png --html out/ranking.html --image out/ranking.png
```

Con `--out` escribe junto al JSON un `informe.html` con las miniaturas
embebidas en base64 y un `resumen.png` con el ranking. `--html` y `--image`
fijan rutas explicitas.

### Una sola imagen con varios proyectos

`resumen` lee el JSON de `score`, agrupa por el prefijo de la etiqueta hasta el
primer guion (`vodka-7996` es vodka), promedia cada metrica y dibuja una tarjeta
PNG con una columna por proyecto y la mejor captura de cada uno.

```bash
gfxcompare resumen out/score_tres.json --out out/informe_tres.png \
  --title 'CALIDAD GRAFICA' --subtitle 'KELVAROQ COMO REFERENCIA'
```

La tarjeta mide 1440 px de ancho y crece en alto segun las filas y los paneles.
No necesita navegador ni fuentes del sistema: el texto va con una fuente 5x7
incluida en el binario.

| Metrica | Que mide | Formula en el codigo | Mejor |
|---|---|---|---|
| `sharpness` | bordes definidos y microcontraste | desviacion del laplaciano / 255 | alto |
| `detail` | variedad de tonos, informacion en la imagen | entropia de luminancia / 8 | alto |
| `contrast` | rango dinamico, de negros a blancos | desviacion tipica de luma / 128 | alto |
| `colorfulness` | saturacion y variedad cromatica | Hasler y Susstrunk: (std + 0.3 x media) / 128 | alto |
| `aliasing` | dientes de sierra en zonas planas | alta frecuencia donde el gradiente < 6, / 32 | bajo |
| `banding` | escalones y posterizacion | proporcion de pixeles contiguos con luma identica | bajo |
| `blockiness` | artefactos de compresion | (gradiente en bordes 8x8 / interior - 1) / 4 | bajo |
| `composite` | resumen 0..100 | ver abajo | alto |

Todas las metricas van de 0 a 1; solo `composite` va de 0 a 100. Ninguna es un
porcentaje. El aliasing solo cuenta pixeles donde el gradiente local es menor que
6, de modo que un borde real de geometria no se confunde con un diente de sierra.

El compuesto se forma asi:

```
positivo  = 0.35 x nitidez + 0.25 x detalle + 0.20 x contraste + 0.20 x color
negativo  = 0.45 x aliasing + 0.30 x banding + 0.25 x blockiness
composite = (positivo - 0.5 x negativo) x 100
```

Con los promedios reales la aritmetica cuadra: kelvaroq 0.3962 - 0.5 x 0.1276 =
0.3324, que por 100 da 33.24.

Tres salvedades que conviene tener presentes:

- **Los pesos son una eleccion, no una ley.** Si se priorizara nitidez sobre
  banding, larp subiria y vodka bajaria.
- **Banding y nitidez se oponen.** El banding cuenta pixeles contiguos con luma
  identica, y una imagen borrosa tambien los tiene. Por eso larp, el menos
  nitido, es el que mas banding marca.
- **El indice depende de la escena.** kelvaroq-z5 saca 25.56 y kelvaroq-z2 saca
  36.78 con el mismo render, solo por lo que hay en cuadro. Por eso se promedian
  varias capturas por proyecto y se comparan grupos comparables (dia con dia).

La tarjeta PNG repite estas notas al pie, asi que la imagen se explica sola sin
el README.

### Descartar pantallas de carga

`LARP_CAPTURE_WORLD` ancla la captura al primer frame de 500 dibujos o mas, pero
antes de ese ancla guarda uno de cada 16 frames: menus, logos y barras de carga.
Puntuarlos hunde el indice de un proyecto sin que su render tenga nada que ver.

`score --skip-loading` los descarta y dice cuales y por que:

```bash
gfxcompare score out/capturas/*.png --skip-loading --out out/score.json
```

`frames` hace solo la clasificacion, sobre una carpeta o capturas sueltas:

```bash
gfxcompare frames out/capturas --out out/frames.json
```

```
captura                            veredicto confianza dominante compuesto
frame-16.png                       CARGA     1.00       92%     4.12
frame-512.png                      mundo     0.00       11%    36.78

2 capturas: 1 de mundo, 1 de carga o menu
```

Un frame se descarta cuando la confianza acumulada llega a 0.5. Suman: imagen
plana (detalle bajo y sin bordes, 0.45), color dominante por encima del 60 %
(0.30), casi negro o casi blanco (0.25), contraste plano (0.20), casi sin color
(0.20), detalle bajo con bordes (0.15) y ausencia de bordes (0.10). La regla de
plano exige las dos condiciones a la vez: un tablero de ajedrez tiene entropia
baja y no es una pantalla de carga.

Verificado sobre las capturas reales: las 12 de kelvaroq y las 2 de larp salen
como mundo, sin falsos positivos, incluida la nocturna con compuesto 6.37.

### Resultado sobre las capturas disponibles

12 capturas de kelvaroq y 2 de larp, agrupadas por iluminacion:

| Grupo | n | Compuesto | Nitidez | Aliasing | Banding | Contraste | Detalle | Color |
|---|---|---|---|---|---|---|---|---|
| kelvaroq dia | 5 | 33.24 | 0.0722 | 0.0259 | 0.3424 | 0.4609 | 0.9345 | 0.2255 |
| larp | 2 | 25.87 | 0.0584 | 0.0199 | 0.4324 | 0.3978 | 0.7864 | 0.1571 |
| kelvaroq noche | 7 | 15.70 | 0.0487 | 0.0147 | 0.5758 | 0.1980 | 0.7113 | 0.1296 |

Comparando dia con dia, kelvaroq supera a larp en nitidez (+24 %), detalle
(+19 %), contraste (+16 %) y color (+44 %), con menos banding (0.342 frente a
0.432). larp tiene menos aliasing (0.0199 frente a 0.0259). vodka no tiene
capturas de juego en disco, asi que queda fuera de esta tabla.

## Uso sin terminal

El binario se puede usar sin escribir comandos.

**Doble clic** en `gfxcompare.exe` abre un menu numerado:

```
  1. Puntuar capturas y rankear proyectos
  2. Comparar dos capturas del mismo encuadre
  3. Comprobar si dos proyectos son comparables
  4. Plan para igualar ajustes a kelvaroq
  5. Descargar capturas de kelvaroq
  6. Inventario grafico de un proyecto
  7. Comparar shaders de dos proyectos
  8. Filtrar pantallas de carga en una carpeta de capturas
  0. Salir
```

Cada opcion pide las rutas con un valor por defecto entre corchetes; Enter lo
acepta. La opcion 4 encadena plan, seleccion y escritura con copia de seguridad.
La opcion 1 y el arrastrar y soltar ya descartan pantallas de carga.

**Arrastrar y soltar** capturas sobre el `.exe`:

| Sueltas | Hace |
|---|---|
| 2 capturas | `compare --normalize` y escribe artefactos en `out/comparacion` |
| 3 o mas | `score` y escribe `out/score.json` con el ranking |

Los subcomandos siguen disponibles para automatizar y para CI.

## Captura de frames en larp, vodka y SHADDER

`LARP_CAPTURE` es una **variable de entorno**, no un archivo de configuracion: se
define al lanzar el juego, no se edita en `H:\`.

```bat
set LARP_CAPTURE=H:\capturas\larp
set LARP_CAPTURE_FULLRES=1
H:\Larp\bin\larp.exe
```

| Variable | Efecto | larp | vodka | SHADDER |
|---|---|---|---|---|
| `LARP_CAPTURE=<carpeta>` | guarda `frame-<n>.png` de cada frame potencia de dos | si | si | si |
| `LARP_CAPTURE_FRAMES=<n>` o lista | frames concretos, con sus draws trazados | si | si | si |
| `LARP_CAPTURE_WORLD=1` | ademas los frames 2, 6, 30 y 80 tras el primero con 500+ draws | si | si | si |
| `LARP_CAPTURE_FULLRES=1` | captura a resolucion completa en vez de media | **no** | si | si |
| `LARP_CAPTURE_SCENE=1` | lee el plano de escena sin HUD | **no** | si | si |

Tambien se captura a demanda con la tecla F7 (builds con diagnostico) o creando
un archivo llamado `now` dentro de la carpeta de captura.

Antes del ancla de mundo, `LARP_CAPTURE_WORLD` guarda uno de cada 16 frames: son
menus, logos y barras de carga. `gfxcompare frames` los marca y
`score --skip-loading` los descarta, asi que la carpeta puede quedar tal cual la
escribio el juego.

Consecuencia practica: el larp de `H:\Larp\bin` solo escribe a media resolucion.
Para comparar contra vodka o SHADDER hay que dejarlos tambien en media resolucion
(sin `FULLRES`) o usar `compare --normalize`. El larp parcheado en
`G:\larp-fullres` si escribe a resolucion nativa.

Los lanzadores `capturar_larp.ps1`, `capturar_vodka.ps1` y `capturar_shadder.ps1`
arman las variables y aceptan `-Check` para revisarlas sin arrancar el juego.

## Soporte de SHADDER v10

SHADDER (`shadder6/SHADDER`, tag `v10.0`, GPL-3.0) deriva de larp: mismo
workspace `crates/larp-*` y `apps/larp`, con HLSL propio. Eso hace que casi todo
funcione sin cambios, y conviene saber exactamente que si y que no.

Funciona sin tocar nada:

| Pieza | Por que |
|---|---|
| `scan` | `.hlsl` y `.hlsli` ya estan en `SHADER_EXT`; los sidecars `.interface` y `.views` no se cuentan como shaders |
| `shaders` | compara por ruta relativa, asi que `shaders/replace/` y `shaders/disabled/` se cruzan con larp |
| `fairness` | hereda el ini con seccion `[picture]` |
| `score`, `compare`, `frames`, `resumen` | no dependen del proyecto |

Lo que se anadio para SHADDER:

| Pieza | Detalle |
|---|---|
| `capturar_shadder.ps1` | arranca `shadder-v10-engine.exe` con `LARP_CAPTURE` y `LARP_CAPTURE_FULLRES=1`, sin `WORLD` ni `SCENE` |
| Pruebas | `scan_lee_el_layout_de_shadder_y_ignora_los_sidecars` y `fairness_lee_los_ajustes_de_shadder` |

Diferencias con larp que importan al capturar:

- El binario se llama `shadder-v10-engine.exe` (el paquete sigue siendo `larp`),
  y el lanzador grafico es `Shadder.exe`.
- Trae `LARP_CAPTURE_FULLRES` y `LARP_CAPTURE_SCENE`, igual que vodka, asi que
  captura a resolucion nativa sin decimado.
- Los datos van a `%LOCALAPPDATA%\larp\data` salvo que se fije `LARP_DATA_DIR`;
  el lanzador lo fija a `G:\shadder\data`.

Divergencia medida contra larp (`out/shaders_larp_vs_shadder.json`, 2026-12-16):

| Concepto | Valor |
|---|---|
| Shaders en larp | 122 |
| Shaders en SHADDER | 119 |
| Solo en larp | 3 |
| Solo en SHADDER | 31 |
| Modificados | 86 |
| Identicos | 2 |
| Divergencia | 98 % (120 de 122) |

SHADDER no es larp con otro nombre: reescribe casi todo el apartado de shaders.
Por eso su calidad se mide aparte y no se hereda de larp.

### Estado de la verificacion

Lo que esta comprobado y lo que no, para no dar por hecho mas de lo que hay:

| Pieza | Estado |
|---|---|
| `scan` sobre el repo clonado | comprobado: 119 shaders, 0 binarios, 0 ajustes |
| `shaders` contra larp | comprobado: 98 % de divergencia |
| `fairness` con el ini de SHADDER | comprobado por prueba automatizada |
| Sidecars `.interface` y `.views` | comprobado por prueba automatizada |
| `capturar_shadder.ps1 -Check` | comprobado: exit 0 |
| Compilar SHADDER | **no hecho**: requiere `dxc` y varios minutos |
| Capturar frames de SHADDER | **no hecho**: no hay capturas en disco |
| `score` de SHADDER | **no hecho**: sin capturas no hay nada que puntuar |

Por eso SHADDER no aparece en el ranking de calidad: la tabla comparativa sigue
con kelvaroq, vodka y larp. Cuando haya capturas, entra con el mismo comando que
los demas:

```powershell
.\target\release\gfxcompare.exe score G:\capturas\shadder\*.png --skip-loading --out out\score_shadder.json
```

Para compilar SHADDER hace falta el compilador de shaders; sin el,
`apps/larp/build.rs` aborta con `dxc (dxc) did not start`:

```powershell
$env:DXC = 'D:\Windows Kits\10\bin\10.0.26100.0\x64\dxc.exe'
cargo build --release -p larp
```

## Metricas y umbrales

| Metrica | Significado |
|---|---|
| SSIM | similitud estructural sobre luminancia, ventana 8x8, C1/C2 estandar |
| PSNR | dB; `null` en JSON cuando las imagenes son identicas |
| MAE / RMSE | error por canal en niveles de 8 bits |
| Delta E CIE76 | distancia perceptual en Lab (D65), media y p95 |
| Pixeles cambiados | porcentaje con diferencia por canal > `--threshold` |
| Peor bloque | bloque 16x16 con mayor MAE |

Veredicto:

| SSIM | Delta E medio | Veredicto |
|---|---|---|
| >= 0.995 | <= 1.0 | sin diferencia perceptible |
| >= 0.98 | <= 3.0 | diferencia menor |
| >= 0.90 | — | diferencia visible |
| < 0.90 | — | divergencia grave |

Las capturas deben tener el mismo tamano; si no, la herramienta falla con un
mensaje explicito en lugar de recortar en silencio.

## Sistema de pruebas

```bash
cargo test
```

- `src/**` unitarias: color (Lab, Delta E), metricas, mapas, inventario,
  extraccion de cadenas, informes, deteccion de pantallas de carga y parser de
  la CLI.
- `tests/metrics_golden.rs`: valores analiticamente conocidos (MAE exacto,
  PSNR 0 dB negro/blanco, SSIM 1.0 identicas, contraste invertido).
- `tests/cli.rs`: ejecuta el binario real de punta a punta sobre fixtures
  temporales y comprueba artefactos, JSON y codigos de salida.
- `tests/kelvaroq_mcp.rs`: lanza un servidor MCP falso como proceso real y
  comprueba handshake, descarga de capturas, emparejamiento y degradacion
  cuando el CLI no existe o cierra la conexion.

Ninguna prueba lee de la entrada estandar ni abre una ventana: `cargo test`
termina solo, sin seleccionar opciones ni pedir confirmacion. Los procesos hijos
se lanzan con `CREATE_NO_WINDOW` y con la entrada y la salida canalizadas, asi que
la suite se puede ejecutar en CI o en segundo plano.

## Integracion con kelvaroq

kelvaroq no publica fuente: se compara en modo `binary` y, sobre todo, por
capturas. Su servidor MCP permite obtener los PNG de una corrida sin salir de la
herramienta, pero **es opcional**: sin `kelvaroq-cli.exe` todo lo demas sigue
funcionando con capturas locales.

```bash
gfxcompare kelvaroq shots run:20261216-101500 --out-dir out/shots
gfxcompare kelvaroq compare run:20261216-101500 run:20261216-111500 --out-dir out/kelvaroq
```

Localizacion del CLI, en este orden: `--cli <ruta>`, la variable `KELVAROQ_CLI`,
la variable `KELVAROQ_HOME` (directorio que contiene el ejecutable),
`C:\Program Files\Kelvaroq\kelvaroq-cli.exe`,
`C:\Program Files (x86)\Kelvaroq\kelvaroq-cli.exe` y `H:\Kelvaroq\kelvaroq-cli.exe`.
Si no aparece, el comando falla con un mensaje que remite a `gfxcompare compare`.

Detalles del protocolo que implementa `src/mcp.rs`:

| Aspecto | Comportamiento |
|---|---|
| Transporte | stdio, un mensaje JSON-RPC 2.0 por linea |
| Handshake | `initialize` con `2025-06-18` y notificacion `initialized` |
| Herramientas | `list_shots` y `get_shot` |
| Respuesta | se prefiere `structuredContent`; si falta, se parsea el bloque de texto |
| Forma de `list_shots` | `{"items": [...], "result": {...}}`; tambien se acepta `shots` y un array |
| Imagen | JPEG en base64, ancho pedido con `--max-width` (160 a 1568) |
| Errores | `isError` con `{code, reason_id, message}`; se muestra el motivo |
| Proceso | `CREATE_NO_WINDOW` en Windows: el servidor no abre ni hereda consola |

`kelvaroq compare` empareja las capturas por nombre, descarga las dos, aplica las
mismas metricas que `compare` y escribe un subdirectorio por captura con
`diff.png`, `heatmap.png`, `montage.png`, `metrics.json` e `informe.md`.

### Interpretar dos corridas del mismo proyecto

Dos corridas distintas comparten camara y escenario (la ruta es determinista),
pero no el contenido dinamico: peatones, vehiculos, nubes y el aliasing de la
vegetacion cambian entre pasadas. Por eso un SSIM bajo entre dos corridas mide
**reproducibilidad de contenido**, no calidad de render. El veredicto
`divergencia grave` en ese caso es correcto como medida y enganoso como juicio.

Para juzgar calidad grafica, compara capturas del **mismo** punto entre
**proyectos** distintos (kelvaroq frente a larp o vodka), o dos corridas que solo
cambien un ajuste concreto. El `diff.png` y el `heatmap.png` muestran donde se
concentra la diferencia: si esta en objetos moviles y vegetacion, es contenido; si
esta en sombras, reflejos o bordes de geometria estatica, es render.

Requisitos del lado de kelvaroq: Settings › AI agents › Allow AI agents activado
y Show the captures to the agent encendido. Sin lo segundo, `get_shot` devuelve
el codigo 7 (`consent_refused`) y la herramienta lo reporta tal cual.

La comparacion de shaders en modo binario solo indica que un PE contiene codigo de
render, no que la imagen sea mejor: el veredicto visual siempre sale de las
capturas.
