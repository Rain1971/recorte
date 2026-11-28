//! Congelar las pantallas (grim), leer su disposición y ventanas (hyprctl) y entregar el
//! resultado (archivo + portapapeles + notificación).
use crate::pintura::R;
use gtk::glib;
use serde_json::Value;
use std::io::Write;
use std::path::PathBuf;
use std::process::{Command, Stdio};

#[allow(dead_code)]
pub struct Pantalla {
    pub nombre: String,
    /// Posición y tamaño lógicos (coordenadas globales de Hyprland)
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub enfocada: bool,
    /// Ventanas visibles en coordenadas locales lógicas, la de arriba primero
    pub ventanas: Vec<R>,
    /// Imagen en píxeles físicos, BGRA premultiplicado (formato ARGB32 de cairo)
    pub pw: i32,
    pub ph: i32,
    pub pix: Vec<u8>,
}

fn hyprctl(args: &[&str]) -> Value {
    Command::new("hyprctl")
        .args(args)
        .output()
        .ok()
        .and_then(|o| serde_json::from_slice(&o.stdout).ok())
        .unwrap_or(Value::Null)
}

fn num(v: &Value) -> f64 {
    v.as_f64().unwrap_or(0.0)
}

/// Captura una salida con grim en formato PPM (rápido de generar y de leer)
fn grim(nombre: &str) -> Option<(i32, i32, Vec<u8>)> {
    let out = Command::new("grim").args(["-o", nombre, "-t", "ppm", "-"]).output().ok()?;
    if !out.status.success() {
        return None;
    }
    let d = out.stdout;
    // Cabecera: P6 <blancos> ancho <blancos> alto <blancos> 255 <un blanco> datos
    let mut campos = vec![];
    let mut i = 0;
    while campos.len() < 4 && i < d.len() {
        while i < d.len() && d[i].is_ascii_whitespace() {
            i += 1;
        }
        let ini = i;
        while i < d.len() && !d[i].is_ascii_whitespace() {
            i += 1;
        }
        campos.push(String::from_utf8_lossy(&d[ini..i]).to_string());
    }
    i += 1;
    if campos.first().map(|s| s.as_str()) != Some("P6") {
        return None;
    }
    let w: i32 = campos[1].parse().ok()?;
    let h: i32 = campos[2].parse().ok()?;
    let rgb = d.get(i..i + (w * h * 3) as usize)?;
    let mut pix = Vec::with_capacity((w * h * 4) as usize);
    for p in rgb.chunks_exact(3) {
        pix.extend_from_slice(&[p[2], p[1], p[0], 255]);
    }
    Some((w, h, pix))
}

pub fn pantallas() -> Vec<Pantalla> {
    let mons = hyprctl(&["monitors", "-j"]);
    let clientes = hyprctl(&["clients", "-j"]);
    let mons = mons.as_array().cloned().unwrap_or_default();
    let clientes = clientes.as_array().cloned().unwrap_or_default();

    // Capturas en paralelo para congelar todas las pantallas a la vez
    let hilos: Vec<_> = mons
        .iter()
        .map(|m| {
            let n = m["name"].as_str().unwrap_or("").to_string();
            std::thread::spawn(move || grim(&n))
        })
        .collect();
    let capturas: Vec<_> = hilos.into_iter().map(|h| h.join().ok().flatten()).collect();

    let mut res = vec![];
    for (m, cap) in mons.iter().zip(capturas) {
        let Some((pw, ph, pix)) = cap else { continue };
        let escala = num(&m["scale"]).max(0.1);
        let rotada = m["transform"].as_i64().unwrap_or(0) % 2 == 1;
        let (fw, fh) = if rotada { (num(&m["height"]), num(&m["width"])) } else { (num(&m["width"]), num(&m["height"])) };
        let (x, y, w, h) = (num(&m["x"]), num(&m["y"]), (fw / escala).round(), (fh / escala).round());
        let activo = m["activeWorkspace"]["id"].as_i64().unwrap_or(i64::MIN);
        let especial = m["specialWorkspace"]["id"].as_i64().unwrap_or(0);

        let mut vis: Vec<&Value> = clientes
            .iter()
            .filter(|c| c["mapped"].as_bool().unwrap_or(false) && !c["hidden"].as_bool().unwrap_or(false))
            .filter(|c| {
                let ws = c["workspace"]["id"].as_i64().unwrap_or(i64::MAX);
                ws == activo || (especial != 0 && ws == especial)
            })
            .collect();
        // Primero el escritorio especial, luego las flotantes y después por uso reciente
        vis.sort_by_key(|c| {
            let ws = c["workspace"]["id"].as_i64().unwrap_or(0);
            (ws != especial || especial == 0, !c["floating"].as_bool().unwrap_or(false), c["focusHistoryID"].as_i64().unwrap_or(99))
        });
        let ventanas = vis
            .iter()
            .filter_map(|c| {
                let r = R { x: num(&c["at"][0]) - x, y: num(&c["at"][1]) - y, w: num(&c["size"][0]), h: num(&c["size"][1]) };
                let r = r.ajustar(w, h);
                (r.w >= 8.0 && r.h >= 8.0).then_some(r)
            })
            .collect();

        res.push(Pantalla {
            nombre: m["name"].as_str().unwrap_or("").to_string(),
            x,
            y,
            w,
            h,
            enfocada: m["focused"].as_bool().unwrap_or(false),
            ventanas,
            pw,
            ph,
            pix,
        });
    }
    res
}

pub fn carpeta() -> PathBuf {
    let base = glib::user_special_dir(glib::UserDirectory::Pictures).unwrap_or_else(|| glib::home_dir().join("Imágenes"));
    base.join("Capturas")
}

fn nombre_archivo() -> PathBuf {
    let fecha = glib::DateTime::now_local().ok().and_then(|d| d.format("%Y-%m-%d_%H-%M-%S").ok()).map(|s| s.to_string()).unwrap_or_else(|| "captura".into());
    let dir = carpeta();
    let _ = std::fs::create_dir_all(&dir);
    let mut ruta = dir.join(format!("captura_{fecha}.png"));
    let mut n = 2;
    while ruta.exists() {
        ruta = dir.join(format!("captura_{fecha}_{n}.png"));
        n += 1;
    }
    ruta
}

pub fn copiar_portapapeles(png: &[u8]) {
    if let Ok(mut hijo) = Command::new("wl-copy").args(["--type", "image/png"]).stdin(Stdio::piped()).spawn() {
        if let Some(mut entrada) = hijo.stdin.take() {
            let _ = entrada.write_all(png);
        }
        let _ = hijo.wait();
    }
}

/// ¿Sigue la imagen en el portapapeles? Algunas aplicaciones que sincronizan el suyo
/// (escritorios remotos, sobre todo) lo pisan al recuperar el foco.
pub fn portapapeles_tiene_imagen() -> bool {
    Command::new("wl-paste")
        .arg("--list-types")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).lines().any(|l| l.trim() == "image/png"))
        .unwrap_or(true)
}

/// Guarda el PNG, opcionalmente lo copia y avisa
pub fn entregar(png: &[u8], copiar: bool, w: i32, h: i32) {
    let ruta = nombre_archivo();
    let guardado = std::fs::write(&ruta, png).is_ok();
    if copiar {
        copiar_portapapeles(png);
    }
    let titulo = match (copiar, guardado) {
        (true, _) => "Captura copiada",
        (false, true) => "Captura guardada",
        (false, false) => "No se pudo guardar la captura",
    };
    let archivo = ruta.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
    let cuerpo = if copiar { format!("{w} × {h} · lista para pegar\n{archivo}") } else { format!("{w} × {h}\n{archivo}") };
    let _ = Command::new("notify-send").args(["-a", "Recorte", "-i", &ruta.to_string_lossy(), titulo, &cuerpo]).spawn();
}

/// Modo rápido: pantalla enfocada completa, sin editor
pub fn pantalla_completa() {
    let mons = hyprctl(&["monitors", "-j"]);
    let nombre = mons
        .as_array()
        .and_then(|v| v.iter().find(|m| m["focused"].as_bool() == Some(true)).or(v.first()))
        .and_then(|m| m["name"].as_str())
        .unwrap_or("")
        .to_string();
    let Ok(out) = Command::new("grim").args(["-o", &nombre, "-"]).output() else { return };
    if out.status.success() && !out.stdout.is_empty() {
        let (w, h) = png_tamano(&out.stdout);
        entregar(&out.stdout, true, w, h);
    }
}

fn png_tamano(png: &[u8]) -> (i32, i32) {
    let leer = |i: usize| png.get(i..i + 4).map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]) as i32).unwrap_or(0);
    (leer(16), leer(20))
}
