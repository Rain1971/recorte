//! Anotaciones (modelo y dibujo con cairo) e iconos de la barra.
//! Todo se dibuja en coordenadas lógicas de la pantalla; `escala` pasa a píxeles físicos.
use gtk::{cairo, pango};
use std::f64::consts::PI;

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct R {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}
impl R {
    pub fn de_puntos(a: (f64, f64), b: (f64, f64)) -> R {
        R { x: a.0.min(b.0), y: a.1.min(b.1), w: (a.0 - b.0).abs(), h: (a.1 - b.1).abs() }
    }
    pub fn r(&self) -> f64 {
        self.x + self.w
    }
    pub fn b(&self) -> f64 {
        self.y + self.h
    }
    pub fn contiene(&self, x: f64, y: f64) -> bool {
        x >= self.x && x <= self.r() && y >= self.y && y <= self.b()
    }
    /// Recorta el rectángulo a la pantalla 0..w × 0..h
    pub fn ajustar(&self, w: f64, h: f64) -> R {
        let x0 = self.x.clamp(0.0, w);
        let y0 = self.y.clamp(0.0, h);
        let x1 = self.r().clamp(0.0, w);
        let y1 = self.b().clamp(0.0, h);
        R { x: x0, y: y0, w: x1 - x0, h: y1 - y0 }
    }
    pub fn crecer(&self, d: f64) -> R {
        R { x: self.x - d, y: self.y - d, w: self.w + 2.0 * d, h: self.h + 2.0 * d }
    }
}

pub const COLORES: [(f64, f64, f64); 7] = [
    (1.00, 0.23, 0.19), // rojo
    (1.00, 0.58, 0.00), // naranja
    (1.00, 0.84, 0.04), // amarillo
    (0.20, 0.78, 0.35), // verde
    (0.04, 0.52, 1.00), // azul
    (0.75, 0.35, 0.95), // violeta
    (1.00, 1.00, 1.00), // blanco
];
pub const NOMBRES_COLOR: [&str; 7] = ["Rojo", "Naranja", "Amarillo", "Verde", "Azul", "Violeta", "Blanco"];
pub const TRAZO: [f64; 3] = [2.5, 4.5, 8.0];
const MARCADOR: [f64; 3] = [12.0, 20.0, 30.0];
const TEXTO: [f64; 3] = [16.0, 24.0, 36.0];
const NUMERO: [f64; 3] = [11.0, 14.0, 19.0];

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Herr {
    Ajustar,
    Lapiz,
    Marcador,
    Flecha,
    Rect,
    Elipse,
    Texto,
    Pixelar,
    Numero,
}
impl Herr {
    pub const TODAS: [Herr; 9] = [Herr::Ajustar, Herr::Lapiz, Herr::Marcador, Herr::Flecha, Herr::Rect, Herr::Elipse, Herr::Texto, Herr::Pixelar, Herr::Numero];
    pub fn nombre(self) -> &'static str {
        match self {
            Herr::Ajustar => "Ajustar selección",
            Herr::Lapiz => "Lápiz",
            Herr::Marcador => "Marcador",
            Herr::Flecha => "Flecha",
            Herr::Rect => "Rectángulo",
            Herr::Elipse => "Elipse",
            Herr::Texto => "Texto",
            Herr::Pixelar => "Pixelar",
            Herr::Numero => "Numerar pasos",
        }
    }
    pub fn tecla(self) -> char {
        match self {
            Herr::Ajustar => 'v',
            Herr::Lapiz => 'p',
            Herr::Marcador => 'm',
            Herr::Flecha => 'a',
            Herr::Rect => 'r',
            Herr::Elipse => 'e',
            Herr::Texto => 't',
            Herr::Pixelar => 'x',
            Herr::Numero => 'n',
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Boton {
    Herr(Herr),
    Color(usize),
    Grosor,
    Deshacer,
    Rehacer,
    Guardar,
    Copiar,
    Cerrar,
}
impl Boton {
    pub fn ayuda(self) -> String {
        match self {
            Boton::Herr(h) => format!("{} <span alpha='60%'>{}</span>", h.nombre(), h.tecla().to_ascii_uppercase()),
            Boton::Color(c) => format!("{} <span alpha='60%'>{}</span>", NOMBRES_COLOR[c], c + 1),
            Boton::Grosor => "Grosor <span alpha='60%'>rueda del ratón</span>".into(),
            Boton::Deshacer => "Deshacer <span alpha='60%'>Ctrl+Z</span>".into(),
            Boton::Rehacer => "Rehacer <span alpha='60%'>Ctrl+Y</span>".into(),
            Boton::Guardar => "Guardar en Capturas <span alpha='60%'>Ctrl+S</span>".into(),
            Boton::Copiar => "Copiar y cerrar <span alpha='60%'>Intro · Ctrl+C</span>".into(),
            Boton::Cerrar => "Cancelar <span alpha='60%'>Esc</span>".into(),
        }
    }
    /// Botones de la barra; `None` es un separador
    pub fn barra() -> Vec<Option<Boton>> {
        let mut v: Vec<Option<Boton>> = Herr::TODAS.iter().map(|&h| Some(Boton::Herr(h))).collect();
        v.push(None);
        v.extend((0..COLORES.len()).map(|c| Some(Boton::Color(c))));
        v.push(Some(Boton::Grosor));
        v.push(None);
        v.extend([Some(Boton::Deshacer), Some(Boton::Rehacer), None, Some(Boton::Guardar), Some(Boton::Copiar), Some(Boton::Cerrar)]);
        v
    }
}

type P = (f64, f64);

#[derive(Clone, Debug)]
pub enum Forma {
    Trazo(Vec<P>),
    Marcador(Vec<P>),
    Flecha(P, P),
    Rect(P, P),
    Elipse(P, P),
    Pixel(P, P),
    Texto(P, String),
    Numero(P, u32),
}

#[derive(Clone, Debug)]
pub struct Anot {
    pub forma: Forma,
    pub color: usize,
    pub grosor: usize,
}

fn rr(cr: &cairo::Context, x: f64, y: f64, w: f64, h: f64, r: f64) {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    cr.new_sub_path();
    cr.arc(x + w - r, y + r, r, -PI / 2.0, 0.0);
    cr.arc(x + w - r, y + h - r, r, 0.0, PI / 2.0);
    cr.arc(x + r, y + h - r, r, PI / 2.0, PI);
    cr.arc(x + r, y + r, r, PI, 1.5 * PI);
    cr.close_path();
}

/// Trazo suavizado: curvas por los puntos medios
fn camino_suave(cr: &cairo::Context, pts: &[P]) {
    let Some(&p0) = pts.first() else { return };
    cr.move_to(p0.0, p0.1);
    if pts.len() == 1 {
        cr.line_to(p0.0 + 0.01, p0.1);
        return;
    }
    let mut actual = p0;
    for i in 1..pts.len() - 1 {
        let q = pts[i];
        let m = ((q.0 + pts[i + 1].0) / 2.0, (q.1 + pts[i + 1].1) / 2.0);
        let c1 = (actual.0 + 2.0 / 3.0 * (q.0 - actual.0), actual.1 + 2.0 / 3.0 * (q.1 - actual.1));
        let c2 = (m.0 + 2.0 / 3.0 * (q.0 - m.0), m.1 + 2.0 / 3.0 * (q.1 - m.1));
        cr.curve_to(c1.0, c1.1, c2.0, c2.1, m.0, m.1);
        actual = m;
    }
    let u = pts[pts.len() - 1];
    cr.line_to(u.0, u.1);
}

fn flecha(cr: &cairo::Context, a: P, b: P, w: f64) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo = (dx * dx + dy * dy).sqrt();
    if largo < 2.0 {
        return;
    }
    let (ux, uy) = (dx / largo, dy / largo);
    let (nx, ny) = (-uy, ux);
    let cabeza = (w * 4.2 + 8.0).min(largo * 0.9);
    let ala = cabeza * 0.5;
    let base = (b.0 - ux * cabeza * 0.82, b.1 - uy * cabeza * 0.82);
    let punta_ala = (b.0 - ux * cabeza, b.1 - uy * cabeza);
    let pts = [
        (a.0 + nx * w * 0.25, a.1 + ny * w * 0.25),
        (base.0 + nx * w * 0.6, base.1 + ny * w * 0.6),
        (punta_ala.0 + nx * ala, punta_ala.1 + ny * ala),
        b,
        (punta_ala.0 - nx * ala, punta_ala.1 - ny * ala),
        (base.0 - nx * w * 0.6, base.1 - ny * w * 0.6),
        (a.0 - nx * w * 0.25, a.1 - ny * w * 0.25),
    ];
    cr.move_to(pts[0].0, pts[0].1);
    for p in &pts[1..] {
        cr.line_to(p.0, p.1);
    }
    cr.close_path();
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(1.2);
    let _ = cr.fill_preserve();
    let _ = cr.stroke();
}

fn pixelar(cr: &cairo::Context, r: R, fondo: &cairo::ImageSurface, e: f64) {
    if r.w < 2.0 || r.h < 2.0 {
        return;
    }
    let bloque = 9.0;
    let sw = ((r.w / bloque).ceil() as i32).max(1);
    let sh = ((r.h / bloque).ceil() as i32).max(1);
    let Ok(pequena) = cairo::ImageSurface::create(cairo::Format::Rgb24, sw, sh) else { return };
    if let Ok(c) = cairo::Context::new(&pequena) {
        c.scale(sw as f64 / (r.w * e), sh as f64 / (r.h * e));
        if c.set_source_surface(fondo, -r.x * e, -r.y * e).is_ok() {
            c.source().set_filter(cairo::Filter::Good);
            let _ = c.paint();
        }
    }
    cr.save().ok();
    cr.rectangle(r.x, r.y, r.w, r.h);
    cr.clip();
    cr.translate(r.x, r.y);
    cr.scale(r.w / sw as f64, r.h / sh as f64);
    if cr.set_source_surface(&pequena, 0.0, 0.0).is_ok() {
        cr.source().set_filter(cairo::Filter::Nearest);
        let _ = cr.paint();
    }
    cr.restore().ok();
}

fn capa_texto(cr: &cairo::Context, s: &str, tam: f64, negrita: bool) -> pango::Layout {
    let l = pangocairo::functions::create_layout(cr);
    let mut fd = pango::FontDescription::from_string(if negrita { "Ubuntu Sans Bold" } else { "Ubuntu Sans Medium" });
    fd.set_absolute_size(tam * pango::SCALE as f64);
    l.set_font_description(Some(&fd));
    l.set_text(s);
    l
}

/// Texto con contorno oscuro para que se lea sobre cualquier fondo
pub fn texto(cr: &cairo::Context, p: P, s: &str, color: usize, grosor: usize, cursor: bool) {
    let tam = TEXTO[grosor.min(2)];
    let c = COLORES[color];
    let l = capa_texto(cr, s, tam, true);
    cr.save().ok();
    cr.move_to(p.0, p.1);
    pangocairo::functions::layout_path(cr, &l);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_line_width(tam * 0.16 + 1.5);
    let oscuro = c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11 > 0.75;
    if oscuro {
        cr.set_source_rgba(0.05, 0.05, 0.08, 0.85);
    } else {
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.92);
    }
    let _ = cr.stroke_preserve();
    cr.set_source_rgb(c.0, c.1, c.2);
    let _ = cr.fill();
    if cursor {
        let (pos, _) = l.cursor_pos(s.len() as i32);
        let s = pango::SCALE as f64;
        let (cx, cy, ch) = (p.0 + pos.x() as f64 / s, p.1 + pos.y() as f64 / s, pos.height() as f64 / s);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
        cr.rectangle(cx + 1.0, cy + ch * 0.1, 2.0, ch * 0.8);
        let _ = cr.fill();
        // Caja discontinua alrededor del texto que se está escribiendo
        let (_, log) = l.pixel_extents();
        let caja = R { x: p.0 + log.x() as f64, y: p.1 + log.y() as f64, w: (log.width() as f64).max(8.0) + 4.0, h: log.height() as f64 }.crecer(5.0);
        cr.set_dash(&[4.0, 3.0], 0.0);
        cr.set_line_width(1.0);
        cr.set_source_rgba(1.0, 1.0, 1.0, 0.7);
        cr.rectangle(caja.x, caja.y, caja.w, caja.h);
        let _ = cr.stroke();
    }
    cr.restore().ok();
}

fn trazos(cr: &cairo::Context, a: &Anot, rgba: (f64, f64, f64, f64)) {
    let w = TRAZO[a.grosor.min(2)];
    cr.set_source_rgba(rgba.0, rgba.1, rgba.2, rgba.3);
    cr.set_line_width(w);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    match &a.forma {
        Forma::Trazo(pts) => {
            camino_suave(cr, pts);
            let _ = cr.stroke();
        }
        Forma::Flecha(p, q) => flecha(cr, *p, *q, w),
        Forma::Rect(p, q) => {
            let r = R::de_puntos(*p, *q);
            rr(cr, r.x, r.y, r.w, r.h, 3.0 + w * 0.5);
            let _ = cr.stroke();
        }
        Forma::Elipse(p, q) => {
            let r = R::de_puntos(*p, *q);
            if r.w > 0.5 && r.h > 0.5 {
                cr.save().ok();
                cr.translate(r.x + r.w / 2.0, r.y + r.h / 2.0);
                cr.scale(r.w / 2.0, r.h / 2.0);
                cr.arc(0.0, 0.0, 1.0, 0.0, 2.0 * PI);
                cr.restore().ok();
                let _ = cr.stroke();
            }
        }
        Forma::Numero(p, _) => {
            let rad = NUMERO[a.grosor.min(2)];
            cr.arc(p.0, p.1, rad, 0.0, 2.0 * PI);
            let _ = cr.fill();
        }
        _ => {}
    }
}

pub fn pintar_una(cr: &cairo::Context, a: &Anot, fondo: &cairo::ImageSurface, e: f64) {
    let c = COLORES[a.color.min(COLORES.len() - 1)];
    match &a.forma {
        Forma::Pixel(p, q) => pixelar(cr, R::de_puntos(*p, *q), fondo, e),
        Forma::Marcador(pts) => {
            cr.save().ok();
            cr.set_source_rgba(c.0, c.1, c.2, 0.38);
            cr.set_line_width(MARCADOR[a.grosor.min(2)]);
            cr.set_line_cap(cairo::LineCap::Butt);
            cr.set_line_join(cairo::LineJoin::Round);
            camino_suave(cr, pts);
            let _ = cr.stroke();
            cr.restore().ok();
        }
        Forma::Texto(p, s) => texto(cr, *p, s, a.color, a.grosor, false),
        Forma::Numero(p, n) => {
            cr.save().ok();
            // sombra
            cr.translate(0.0, 1.5);
            trazos(cr, a, (0.0, 0.0, 0.0, 0.32));
            cr.translate(0.0, -1.5);
            trazos(cr, a, (c.0, c.1, c.2, 1.0));
            let rad = NUMERO[a.grosor.min(2)];
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
            cr.set_line_width(2.0);
            cr.arc(p.0, p.1, rad, 0.0, 2.0 * PI);
            let _ = cr.stroke();
            let l = capa_texto(cr, &n.to_string(), rad * 1.15, true);
            let (tw, th) = l.pixel_size();
            let claro = c.0 * 0.3 + c.1 * 0.59 + c.2 * 0.11 > 0.75;
            if claro {
                cr.set_source_rgb(0.08, 0.08, 0.1);
            } else {
                cr.set_source_rgb(1.0, 1.0, 1.0);
            }
            cr.move_to(p.0 - tw as f64 / 2.0, p.1 - th as f64 / 2.0);
            pangocairo::functions::show_layout(cr, &l);
            cr.restore().ok();
        }
        _ => {
            cr.save().ok();
            cr.translate(0.0, 1.5);
            trazos(cr, a, (0.0, 0.0, 0.0, 0.32));
            cr.restore().ok();
            cr.save().ok();
            trazos(cr, a, (c.0, c.1, c.2, 1.0));
            cr.restore().ok();
        }
    }
}

pub fn pintar(cr: &cairo::Context, anots: &[Anot], fondo: &cairo::ImageSurface, e: f64) {
    for a in anots {
        pintar_una(cr, a, fondo, e);
    }
}

// ── Iconos ──────────────────────────────────────────────────────────────────

pub fn icono(cr: &cairo::Context, b: Boton, cx: f64, cy: f64, col: (f64, f64, f64, f64), color_sel: usize, grosor: usize) {
    cr.set_line_width(1.7);
    cr.set_line_cap(cairo::LineCap::Round);
    cr.set_line_join(cairo::LineJoin::Round);
    cr.set_source_rgba(col.0, col.1, col.2, col.3);
    let trazar = || {
        let _ = cr.stroke();
    };
    match b {
        Boton::Herr(Herr::Ajustar) => {
            let s = 7.5;
            for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                cr.move_to(cx + sx * s, cy + sy * (s - 4.0));
                cr.line_to(cx + sx * s, cy + sy * s);
                cr.line_to(cx + sx * (s - 4.0), cy + sy * s);
            }
            cr.move_to(cx - 2.0, cy);
            cr.line_to(cx + 2.0, cy);
            cr.move_to(cx, cy - 2.0);
            cr.line_to(cx, cy + 2.0);
            trazar();
        }
        Boton::Herr(Herr::Lapiz) => {
            cr.save().ok();
            cr.translate(cx, cy);
            cr.rotate(-PI / 4.0);
            rr(cr, -8.5, -2.7, 12.0, 5.4, 1.2);
            cr.move_to(3.5, -2.7);
            cr.line_to(8.5, 0.0);
            cr.line_to(3.5, 2.7);
            cr.move_to(-5.0, -2.7);
            cr.line_to(-5.0, 2.7);
            cr.restore().ok();
            trazar();
        }
        Boton::Herr(Herr::Marcador) => {
            cr.save().ok();
            cr.translate(cx + 0.5, cy - 1.5);
            cr.rotate(-PI / 4.0);
            rr(cr, -7.0, -3.3, 9.0, 6.6, 1.2);
            cr.move_to(2.0, -3.3);
            cr.line_to(6.5, -1.8);
            cr.line_to(6.5, 1.8);
            cr.line_to(2.0, 3.3);
            cr.restore().ok();
            trazar();
            let c = COLORES[color_sel];
            cr.set_source_rgba(c.0, c.1, c.2, 0.85);
            rr(cr, cx - 8.0, cy + 6.0, 16.0, 3.0, 1.0);
            let _ = cr.fill();
        }
        Boton::Herr(Herr::Flecha) => {
            cr.move_to(cx - 6.5, cy + 6.5);
            cr.line_to(cx + 6.0, cy - 6.0);
            cr.move_to(cx - 0.5, cy - 6.5);
            cr.line_to(cx + 6.5, cy - 6.5);
            cr.line_to(cx + 6.5, cy + 0.5);
            trazar();
        }
        Boton::Herr(Herr::Rect) => {
            rr(cr, cx - 8.0, cy - 6.0, 16.0, 12.0, 2.5);
            trazar();
        }
        Boton::Herr(Herr::Elipse) => {
            cr.save().ok();
            cr.translate(cx, cy);
            cr.scale(8.5, 6.5);
            cr.arc(0.0, 0.0, 1.0, 0.0, 2.0 * PI);
            cr.restore().ok();
            trazar();
        }
        Boton::Herr(Herr::Texto) => {
            cr.move_to(cx - 6.5, cy - 5.5);
            cr.line_to(cx - 6.5, cy - 7.0);
            cr.line_to(cx + 6.5, cy - 7.0);
            cr.line_to(cx + 6.5, cy - 5.5);
            cr.move_to(cx, cy - 7.0);
            cr.line_to(cx, cy + 7.0);
            cr.move_to(cx - 2.5, cy + 7.0);
            cr.line_to(cx + 2.5, cy + 7.0);
            trazar();
        }
        Boton::Herr(Herr::Pixelar) => {
            for i in 0..3 {
                for j in 0..3 {
                    let a = if (i + j) % 2 == 0 { col.3 } else { col.3 * 0.35 };
                    cr.set_source_rgba(col.0, col.1, col.2, a);
                    rr(cr, cx - 7.8 + i as f64 * 5.4, cy - 7.8 + j as f64 * 5.4, 4.8, 4.8, 1.0);
                    let _ = cr.fill();
                }
            }
        }
        Boton::Herr(Herr::Numero) => {
            cr.arc(cx, cy, 8.0, 0.0, 2.0 * PI);
            trazar();
            let l = capa_texto(cr, "1", 11.0, true);
            let (tw, th) = l.pixel_size();
            cr.move_to(cx - tw as f64 / 2.0, cy - th as f64 / 2.0);
            pangocairo::functions::show_layout(cr, &l);
        }
        Boton::Color(c) => {
            let k = COLORES[c];
            cr.set_source_rgb(k.0, k.1, k.2);
            cr.arc(cx, cy, 7.0, 0.0, 2.0 * PI);
            let _ = cr.fill_preserve();
            cr.set_line_width(1.0);
            cr.set_source_rgba(1.0, 1.0, 1.0, 0.35);
            trazar();
            if c == color_sel {
                cr.set_line_width(2.0);
                cr.set_source_rgba(1.0, 1.0, 1.0, 0.95);
                cr.arc(cx, cy, 10.5, 0.0, 2.0 * PI);
                trazar();
            }
        }
        Boton::Grosor => {
            let k = COLORES[color_sel];
            let r = [2.5, 4.2, 6.5][grosor.min(2)];
            cr.set_source_rgb(k.0, k.1, k.2);
            cr.arc(cx, cy, r, 0.0, 2.0 * PI);
            let _ = cr.fill();
            cr.set_source_rgba(col.0, col.1, col.2, col.3 * 0.45);
            cr.set_line_width(1.2);
            cr.arc(cx, cy, 8.5, 0.0, 2.0 * PI);
            trazar();
        }
        Boton::Deshacer | Boton::Rehacer => {
            cr.save().ok();
            cr.translate(cx, cy);
            if b == Boton::Rehacer {
                cr.scale(-1.0, 1.0);
            }
            cr.move_to(-6.0, -3.0);
            cr.line_to(2.0, -3.0);
            cr.curve_to(8.0, -3.0, 8.0, 6.5, 2.0, 6.5);
            cr.line_to(-3.0, 6.5);
            cr.move_to(-2.5, -6.8);
            cr.line_to(-6.3, -3.0);
            cr.line_to(-2.5, 0.8);
            cr.restore().ok();
            trazar();
        }
        Boton::Guardar => {
            cr.move_to(cx, cy - 7.5);
            cr.line_to(cx, cy + 2.5);
            cr.move_to(cx - 4.0, cy - 1.5);
            cr.line_to(cx, cy + 2.5);
            cr.line_to(cx + 4.0, cy - 1.5);
            cr.move_to(cx - 7.5, cy + 1.5);
            cr.line_to(cx - 7.5, cy + 7.0);
            cr.line_to(cx + 7.5, cy + 7.0);
            cr.line_to(cx + 7.5, cy + 1.5);
            trazar();
        }
        Boton::Copiar => {
            cr.move_to(cx + 3.0, cy - 3.0);
            cr.line_to(cx + 3.0, cy - 6.0);
            cr.arc_negative(cx + 1.0, cy - 6.0, 2.0, 0.0, -PI / 2.0);
            cr.line_to(cx - 5.0, cy - 8.0);
            cr.arc_negative(cx - 5.0, cy - 6.0, 2.0, -PI / 2.0, -PI);
            cr.line_to(cx - 7.0, cy + 1.0);
            cr.arc_negative(cx - 5.0, cy + 1.0, 2.0, PI, PI / 2.0);
            cr.line_to(cx - 3.0, cy + 3.0);
            rr(cr, cx - 3.0, cy - 3.0, 10.0, 10.5, 2.0);
            trazar();
        }
        Boton::Cerrar => {
            cr.move_to(cx - 5.5, cy - 5.5);
            cr.line_to(cx + 5.5, cy + 5.5);
            cr.move_to(cx + 5.5, cy - 5.5);
            cr.line_to(cx - 5.5, cy + 5.5);
            trazar();
        }
    }
}
