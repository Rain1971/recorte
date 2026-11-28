# Recorte

**Capturas de pantalla con recorte y anotaciones para Hyprland, con barra de cristal.** Congela todas las pantallas al instante, te deja elegir una zona o una ventana, dibujar encima y copiarla al portapapeles con una sola tecla. Al estilo de `Win+Mayús+S`, pero pensado para Wayland y para varios monitores.

Está escrito en Rust con GTK 4 y `gtk4-layer-shell`.

---

## Índice

- [Características](#características)
- [Requisitos](#requisitos)
- [Compilación e instalación](#compilación-e-instalación)
- [Integración con Hyprland](#integración-con-hyprland)
- [Uso](#uso)
- [Herramientas de anotación](#herramientas-de-anotación)
- [Atajos de teclado](#atajos-de-teclado)
- [Dónde se guardan las capturas](#dónde-se-guardan-las-capturas)
- [Cómo funciona](#cómo-funciona)
- [Estructura del código](#estructura-del-código)
- [Solución de problemas](#solución-de-problemas)
- [Autor](#autor)

---

## Características

- **Pantallas congeladas**: captura todos los monitores con `grim` *antes* de mostrar nada, así que los menús y las ventanas emergentes salen en la captura tal como estaban.
- **Multimonitor y HiDPI**: cada pantalla se cubre con su propia capa y se respeta su escala, de modo que la captura sale a resolución física real.
- **Selección inteligente**:
  - Arrastra para elegir una zona.
  - Un clic sin arrastrar elige la **ventana** que hay debajo del puntero (o la pantalla entera si no hay ventana).
  - `Intro` o `Espacio` antes de seleccionar toma la pantalla completa en la que está el ratón.
  - Asas en esquinas y bordes para ajustar; arrastra dentro de la selección para moverla.
- **Lupa con píxeles** junto al cursor mientras seleccionas, para afinar al píxel, y medidas de la selección en tiempo real.
- **Fuera de la selección**, el resto de la pantalla se oscurece; la barra de herramientas es de **cristal esmerilado**, desenfocando la propia captura.
- **Anotaciones** con nueve herramientas, siete colores y tres grosores.
- **Deshacer y rehacer** ilimitados.
- **Entrega**: copia la imagen al portapapeles como PNG, la guarda en la carpeta de capturas y muestra una notificación con la miniatura.
- **Modo instantáneo** (`--pantalla`): captura la pantalla enfocada sin interfaz.

---

## Requisitos

### Obligatorios
| Herramienta     | Para qué |
|-----------------|----------|
| **Hyprland**    | Disposición de monitores y posición de las ventanas (`hyprctl`) |
| **GTK 4.16+**   | Interfaz |
| **gtk4-layer-shell** | Capas a pantalla completa sobre cada monitor |
| **grim**        | Captura de las pantallas |
| **wl-clipboard** (`wl-copy`) | Copiar al portapapeles |
| **Rust 1.85+**  | Compilar (edición 2024) |

### Opcional
| Herramienta     | Para qué |
|-----------------|----------|
| `notify-send` (libnotify) | Notificación con la miniatura al terminar |

### Paquetes en Ubuntu / Debian
```bash
sudo apt install build-essential pkg-config libgtk-4-dev libgtk4-layer-shell-dev grim wl-clipboard libnotify-bin
```

### Paquetes en Arch
```bash
sudo pacman -S base-devel gtk4 gtk4-layer-shell grim wl-clipboard libnotify
```

---

## Compilación e instalación

```bash
git clone https://github.com/Rain1971/recorte.git
cd recorte
cargo build --release
install -Dm755 target/release/recorte ~/.local/bin/recorte
```

Asegúrate de que `~/.local/bin` está en tu `PATH`.

---

## Integración con Hyprland

Ejemplo para `~/.config/hypr/hyprland.conf`:

```ini
$mod = SUPER

# Recortar y anotar
bind = $mod SHIFT, S, exec, ~/.local/bin/recorte
bind = , Print,       exec, ~/.local/bin/recorte

# Pantalla enfocada al instante, sin interfaz
bind = SHIFT, Print,  exec, ~/.local/bin/recorte --pantalla
```

Recarga con `hyprctl reload`.

---

## Uso

| Orden                | Efecto |
|----------------------|--------|
| `recorte`            | Modo interactivo: congela las pantallas, eliges zona, anotas y copias |
| `recorte --pantalla` | Captura al instante la pantalla enfocada, la copia y la guarda |

### Flujo habitual
1. Pulsa el atajo: todas las pantallas se congelan y se oscurecen.
2. Arrastra para elegir la zona, o haz clic sobre una ventana.
3. Aparece la barra de cristal. Elige una herramienta y dibuja.
4. Pulsa `Intro` (o el botón de copiar): la imagen queda en el portapapeles y guardada en disco.
5. `Esc` en cualquier momento cancela sin guardar nada.

### Modo demostración
La variable `RECORTE_DEMO` abre el editor en estados predefinidos, útil para hacer capturas del propio programa o probar cambios.

---

## Herramientas de anotación

| Herramienta         | Tecla | Descripción |
|---------------------|:-----:|-------------|
| Ajustar selección   | `V`   | Mover y redimensionar la zona, también desde los bordes |
| Lápiz               | `P`   | Trazo libre |
| Marcador            | `M`   | Trazo ancho y translúcido, para resaltar |
| Flecha              | `A`   | Flecha con punta |
| Rectángulo          | `R`   | Recuadro |
| Elipse              | `E`   | Óvalo o círculo |
| Texto               | `T`   | Haz clic y escribe; `Mayús+Intro` para salto de línea |
| Pixelar             | `X`   | Oculta información sensible pixelando la zona |
| Numerar pasos       | `N`   | Círculos numerados 1, 2, 3… para explicar pasos |

**Colores** (teclas `1`–`7`): rojo, naranja, amarillo, verde, azul, violeta y blanco.

**Grosor**: tres niveles, con el botón de la barra o la rueda del ratón.

---

## Atajos de teclado

### Durante la selección
| Tecla               | Acción |
|---------------------|--------|
| `Intro` / `Espacio` | Seleccionar la pantalla completa bajo el puntero |
| `Esc`               | Cancelar |

### Durante la edición
| Tecla                | Acción |
|----------------------|--------|
| `V P M A R E T X N`  | Cambiar de herramienta |
| `1` … `7`            | Cambiar de color |
| Rueda del ratón      | Cambiar el grosor |
| `Ctrl+Z`             | Deshacer |
| `Ctrl+Y` / `Ctrl+Mayús+Z` | Rehacer |
| `Intro` / `Ctrl+C`   | Copiar al portapapeles (y guardar) y cerrar |
| `Ctrl+S`             | Guardar en la carpeta de capturas |
| `Esc`                | Cancelar |

### Escribiendo texto
| Tecla          | Acción |
|----------------|--------|
| `Intro`        | Terminar el texto |
| `Mayús+Intro`  | Nueva línea |
| `Retroceso`    | Borrar |
| `Esc`          | Terminar el texto |

---

## Dónde se guardan las capturas

En la subcarpeta `Capturas` de tu carpeta de imágenes (`XDG_PICTURES_DIR`), normalmente `~/Imágenes/Capturas/` o `~/Pictures/Capturas/`.

Los archivos se llaman `captura_AAAA-MM-DD_HH-MM-SS.png`; si ya existe uno con el mismo nombre se añade un número.

---

## Cómo funciona

1. **Congelado**: antes de crear ninguna ventana, `recorte` lee la disposición de monitores y las ventanas visibles con `hyprctl -j monitors` / `clients` y captura cada monitor con `grim` en formato PPM.
2. **Capas**: crea una capa *overlay* de `gtk4-layer-shell` por monitor que muestra su captura congelada. Todo se pinta a mano con GSK y cairo en un único widget por pantalla.
3. **Cristal**: para la barra se genera una versión de la captura reducida 8× y desenfocada con tres pasadas de desenfoque de caja, sobre la que se dibuja la barra translúcida.
4. **Composición**: al terminar, se recorta la zona elegida de la captura a resolución física, se pintan encima las anotaciones con cairo (escaladas al factor de la pantalla) y se codifica a PNG.
5. **Entrega**: se oculta la interfaz, se pasa el PNG a `wl-copy`, se guarda en disco y se lanza `notify-send` con la miniatura.

---

## Estructura del código

```
src/
├── main.rs     Aplicación, capas por monitor, selección, ratón, teclado y dibujo de la interfaz
├── pintura.rs  Modelo de las anotaciones, su dibujo con cairo y los iconos de la barra
└── captura.rs  Captura con grim, lectura de Hyprland y entrega (archivo, portapapeles, aviso)
```

---

## Solución de problemas

**«no se pudo capturar ninguna pantalla».** Comprueba que `grim` está instalado y funciona: `grim /tmp/prueba.png`.

**No se copia al portapapeles.** Instala `wl-clipboard`. En algunas aplicaciones hay que pegar como imagen.

**El clic no elige la ventana correcta.** La posición de las ventanas se lee de Hyprland; las ventanas flotantes o en otro espacio de trabajo pueden no coincidir. Arrastra para seleccionar a mano.

**No aparece la notificación.** Instala `libnotify` / `libnotify-bin` y un demonio de notificaciones (mako, dunst, swaync…).

---

## Autor

**Rafael Salas**

---

## Licencia

Distribuido bajo la licencia MIT. Consulta el archivo [LICENSE](LICENSE).
