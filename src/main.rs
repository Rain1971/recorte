//! «recorte»: captura de pantalla con recorte y anotaciones, al estilo Win+Shift+S.
//! Congela todas las pantallas, deja elegir una zona (o una ventana con un clic) y dibujar
//! encima con una barra de cristal. Intro copia al portapapeles (y guarda en Capturas).
//!
//! Uso: `recorte` (interactivo) · `recorte --pantalla` (pantalla enfocada al instante)
mod captura;
mod pintura;

use gtk::prelude::*;
use gtk::subclass::prelude::*;
use gtk::{cairo, gdk, glib, graphene, gsk, pango};
use gtk4_layer_shell::{Edge, KeyboardMode, Layer, LayerShell};
use pintura::{Anot, Boton, Forma, Herr, R};
use std::cell::{Cell, OnceCell, RefCell};
use std::rc::Rc;

const ACENTO: (f64, f64, f64) = (0.80, 0.65, 0.97);
const SOMBRA_FUERA: (f64, f64, f64, f64) = (0.03, 0.02, 0.08, 0.55);

fn rgba(c: (f64, f64, f64), a: f64) -> gdk::RGBA {
    gdk::RGBA::new(c.0 as f32, c.1 as f32, c.2 as f32, a as f32)
}
fn rect(r: R) -> graphene::Rect {
    graphene::Rect::new(r.x as f32, r.y as f32, r.w as f32, r.h as f32)
}
fn rr(r: R, radio: f64) -> gsk::RoundedRect {
    gsk::RoundedRect::from_rect(rect(r), radio as f32)
}

// ── Pantallas congeladas ─────────────────────────────────────────────────────

pub struct Mon {
    p: captura::Pantalla,
    textura: gdk::Texture,
    borroso: gdk::Texture,
    fondo: cairo::ImageSurface,
    e: f64,
}

impl Mon {
    fn nuevo(p: captura::Pantalla) -> Option<Mon> {
        let stride = (p.pw * 4) as usize;
        let textura = gdk::MemoryTexture::new(p.pw, p.ph, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from(&p.pix[..]), stride).upcast();
        let fondo = cairo::ImageSurface::create_for_data(p.pix.clone(), cairo::Format::ARgb32, p.pw, p.ph, stride as i32).ok()?;
        let borroso = desenfocar(&p.pix, p.pw, p.ph);
        let e = p.pw as f64 / p.w.max(1.0);
        Some(Mon { p, textura, borroso, fondo, e })
    }
    fn ventana_en(&self, x: f64, y: f64) -> Option<R> {
        self.p.ventanas.iter().find(|v| v.contiene(x, y)).copied()
    }
    fn entera(&self) -> R {
        R { x: 0.0, y: 0.0, w: self.p.w, h: self.p.h }
    }
}

/// Versión muy desenfocada de la pantalla (para el cristal esmerilado): reduce 8×
/// promediando y aplica tres pasadas de desenfoque de caja.
fn desenfocar(pix: &[u8], pw: i32, ph: i32) -> gdk::Texture {
    let f = 8usize;
    let (w, h) = ((pw as usize / f).max(1), (ph as usize / f).max(1));
    let mut a = vec![0f32; w * h * 3];
    for y in 0..h {
        for x in 0..w {
            let mut s = [0f32; 3];
            for dy in 0..f {
                let fila = (y * f + dy).min(ph as usize - 1) * pw as usize;
                for dx in 0..f {
                    let i = (fila + (x * f + dx).min(pw as usize - 1)) * 4;
                    s[0] += pix[i] as f32;
                    s[1] += pix[i + 1] as f32;
                    s[2] += pix[i + 2] as f32;
                }
            }
            let n = (f * f) as f32;
            let o = (y * w + x) * 3;
            a[o] = s[0] / n;
            a[o + 1] = s[1] / n;
            a[o + 2] = s[2] / n;
        }
    }
    let rad = 3i32;
    let mut b = a.clone();
    for _ in 0..3 {
        // horizontal a → b
        for y in 0..h {
            for x in 0..w {
                let mut s = [0f32; 3];
                for k in -rad..=rad {
                    let xx = (x as i32 + k).clamp(0, w as i32 - 1) as usize;
                    let i = (y * w + xx) * 3;
                    s[0] += a[i];
                    s[1] += a[i + 1];
                    s[2] += a[i + 2];
                }
                let o = (y * w + x) * 3;
                let n = (2 * rad + 1) as f32;
                b[o] = s[0] / n;
                b[o + 1] = s[1] / n;
                b[o + 2] = s[2] / n;
            }
        }
        // vertical b → a
        for y in 0..h {
            for x in 0..w {
                let mut s = [0f32; 3];
                for k in -rad..=rad {
                    let yy = (y as i32 + k).clamp(0, h as i32 - 1) as usize;
                    let i = (yy * w + x) * 3;
                    s[0] += b[i];
                    s[1] += b[i + 1];
                    s[2] += b[i + 2];
                }
                let o = (y * w + x) * 3;
                let n = (2 * rad + 1) as f32;
                a[o] = s[0] / n;
                a[o + 1] = s[1] / n;
                a[o + 2] = s[2] / n;
            }
        }
    }
    let mut out = Vec::with_capacity(w * h * 4);
    for p in a.chunks_exact(3) {
        out.extend_from_slice(&[p[0] as u8, p[1] as u8, p[2] as u8, 255]);
    }
    gdk::MemoryTexture::new(w as i32, h as i32, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from_owned(out), w * 4).upcast()
}

// ── Estado compartido ────────────────────────────────────────────────────────

#[derive(Clone, Copy)]
enum Arr {
    /// Nueva selección desde un punto; guarda la anterior por si es un simple clic
    Nueva(f64, f64, Option<R>),
    Mover(f64, f64, R),
    Asa(bool, bool, bool, bool),
    Dibujo,
}

enum Accion {
    Nada,
    Salir,
    Copiar,
    Guardar,
}

pub struct Estado {
    mons: Vec<Mon>,
    vistas: Vec<Lienzo>,
    app: gtk::Application,
    editando: bool,
    mon: usize,
    sel: R,
    arr: Option<Arr>,
    ini: (f64, f64),
    ptr: Option<(usize, f64, f64)>,
    herr: Herr,
    color: usize,
    grosor: usize,
    anots: Vec<Anot>,
    rehacer: Vec<Anot>,
    actual: Option<Anot>,
    texto: Option<((f64, f64), String)>,
    hover: Option<Boton>,
    cerrando: bool,
}

impl Estado {
    fn redibujar(&self) {
        for v in &self.vistas {
            v.queue_draw();
        }
    }
    fn confirmar_texto(&mut self) {
        if let Some((p, s)) = self.texto.take() {
            if !s.trim().is_empty() {
                self.anots.push(Anot { forma: Forma::Texto(p, s), color: self.color, grosor: self.grosor });
                self.rehacer.clear();
            }
        }
    }
    fn editar(&mut self, i: usize, sel: R) {
        if i != self.mon {
            self.anots.clear();
            self.rehacer.clear();
        }
        self.mon = i;
        self.sel = sel;
        self.editando = true;
    }
    fn pantalla_bajo_puntero(&self) -> usize {
        self.ptr.map(|p| p.0).unwrap_or_else(|| self.mons.iter().position(|m| m.p.enfocada).unwrap_or(0))
    }
    fn barra(&self) -> (R, Vec<(Boton, R)>, Vec<f64>) {
        let m = &self.mons[self.mon];
        let (bw, bc, hueco, sep, pad, alto) = (34.0, 26.0, 2.0, 15.0, 7.0, 34.0);
        let lista = Boton::barra();
        let mut ancho = pad * 2.0;
        for b in &lista {
            ancho += match b {
                None => sep,
                Some(Boton::Color(_)) => bc + hueco,
                Some(_) => bw + hueco,
            };
        }
        let h = alto + pad * 2.0;
        let s = self.sel;
        let x = (s.x + s.w / 2.0 - ancho / 2.0).clamp(10.0, (m.p.w - ancho - 10.0).max(10.0));
        let y = if s.b() + 14.0 + h <= m.p.h - 10.0 {
            s.b() + 14.0
        } else if s.y - 14.0 - h >= 10.0 {
            s.y - 14.0 - h
        } else {
            (s.b() - h - 14.0).max(10.0)
        };
        let mut bots = vec![];
        let mut seps = vec![];
        let mut cx = x + pad;
        for b in lista {
            match b {
                None => {
                    seps.push(cx + sep / 2.0 - hueco / 2.0);
                    cx += sep;
                }
                Some(b) => {
                    let w = if matches!(b, Boton::Color(_)) { bc } else { bw };
                    bots.push((b, R { x: cx, y: y + pad, w, h: alto }));
                    cx += w + hueco;
                }
            }
        }
        (R { x, y, w: ancho, h }, bots, seps)
    }
    fn boton_en(&self, x: f64, y: f64) -> Option<Boton> {
        let (_, bots, _) = self.barra();
        bots.iter().find(|(_, r)| r.contiene(x, y)).map(|(b, _)| *b)
    }
    /// Asa de la selección bajo el puntero: (izq, arriba, der, abajo)
    fn asa_en(&self, x: f64, y: f64, bordes: bool) -> Option<(bool, bool, bool, bool)> {
        let s = self.sel;
        let tol = 9.0;
        let cerca = |a: f64, b: f64| (a - b).abs() <= tol;
        let xs = [s.x, s.x + s.w / 2.0, s.r()];
        let ys = [s.y, s.y + s.h / 2.0, s.b()];
        for (ix, hx) in xs.iter().enumerate() {
            for (iy, hy) in ys.iter().enumerate() {
                if (ix, iy) != (1, 1) && cerca(x, *hx) && cerca(y, *hy) {
                    return Some((ix == 0, iy == 0, ix == 2, iy == 2));
                }
            }
        }
        if bordes {
            let dentro_v = y > s.y - tol && y < s.b() + tol;
            let dentro_h = x > s.x - tol && x < s.r() + tol;
            let a = (cerca(x, s.x) && dentro_v, cerca(y, s.y) && dentro_h, cerca(x, s.r()) && dentro_v, cerca(y, s.b()) && dentro_h);
            if a.0 || a.1 || a.2 || a.3 {
                return Some(a);
            }
        }
        None
    }
    fn deshacer(&mut self) {
        if self.texto.take().is_some() {
            return;
        }
        if let Some(a) = self.anots.pop() {
            self.rehacer.push(a);
        }
    }
    fn rehacer(&mut self) {
        if let Some(a) = self.rehacer.pop() {
            self.anots.push(a);
        }
    }
    fn elegir_herr(&mut self, h: Herr) {
        self.confirmar_texto();
        self.herr = h;
    }
}

fn nombre_cursor(asa: (bool, bool, bool, bool)) -> &'static str {
    match asa {
        (true, true, _, _) | (_, _, true, true) => "nwse-resize",
        (_, true, true, _) | (true, _, _, true) => "nesw-resize",
        (true, _, _, _) | (_, _, true, _) => "ew-resize",
        _ => "ns-resize",
    }
}

// ── Entrada ──────────────────────────────────────────────────────────────────

fn pulsar(st: &mut Estado, i: usize, x: f64, y: f64) -> Accion {
    st.arr = None;
    if st.editando && i == st.mon {
        let (barra, _, _) = st.barra();
        if barra.contiene(x, y) {
            return match st.boton_en(x, y) {
                Some(Boton::Herr(h)) => {
                    st.elegir_herr(h);
                    Accion::Nada
                }
                Some(Boton::Color(c)) => {
                    st.color = c;
                    Accion::Nada
                }
                Some(Boton::Grosor) => {
                    st.grosor = (st.grosor + 1) % 3;
                    Accion::Nada
                }
                Some(Boton::Deshacer) => {
                    st.deshacer();
                    Accion::Nada
                }
                Some(Boton::Rehacer) => {
                    st.rehacer();
                    Accion::Nada
                }
                Some(Boton::Guardar) => Accion::Guardar,
                Some(Boton::Copiar) => Accion::Copiar,
                Some(Boton::Cerrar) => Accion::Salir,
                None => Accion::Nada,
            };
        }
        st.confirmar_texto();
        if let Some(a) = st.asa_en(x, y, st.herr == Herr::Ajustar) {
            st.arr = Some(Arr::Asa(a.0, a.1, a.2, a.3));
            return Accion::Nada;
        }
        let nuevo = |forma| Some(Anot { forma, color: st.color, grosor: st.grosor });
        let p = (x, y);
        match st.herr {
            Herr::Ajustar => {
                st.arr = Some(if st.sel.contiene(x, y) { Arr::Mover(x - st.sel.x, y - st.sel.y, st.sel) } else { Arr::Nueva(x, y, Some(st.sel)) });
            }
            Herr::Texto => {
                let tam = [16.0, 24.0, 36.0][st.grosor];
                st.texto = Some(((x, y - tam * 0.62), String::new()));
            }
            Herr::Numero => {
                let n = st.anots.iter().filter(|a| matches!(a.forma, Forma::Numero(..))).count() as u32 + 1;
                st.anots.extend(nuevo(Forma::Numero(p, n)));
                st.rehacer.clear();
            }
            h => {
                st.actual = nuevo(match h {
                    Herr::Lapiz => Forma::Trazo(vec![p]),
                    Herr::Marcador => Forma::Marcador(vec![p]),
                    Herr::Flecha => Forma::Flecha(p, p),
                    Herr::Rect => Forma::Rect(p, p),
                    Herr::Elipse => Forma::Elipse(p, p),
                    _ => Forma::Pixel(p, p),
                });
                st.arr = Some(Arr::Dibujo);
            }
        }
        return Accion::Nada;
    }
    // Selección nueva (en cualquier pantalla)
    st.confirmar_texto();
    st.arr = Some(Arr::Nueva(x, y, None));
    if i != st.mon {
        st.anots.clear();
        st.rehacer.clear();
    }
    st.mon = i;
    st.editando = false;
    st.sel = R { x, y, w: 0.0, h: 0.0 };
    Accion::Nada
}

fn arrastrar(st: &mut Estado, x: f64, y: f64, mayus: bool) {
    let m = &st.mons[st.mon];
    let (w, h) = (m.p.w, m.p.h);
    let (x, y) = (x.clamp(0.0, w), y.clamp(0.0, h));
    match st.arr {
        Some(Arr::Nueva(x0, y0, _)) => {
            st.sel = R::de_puntos((x0, y0), (x, y));
            st.editando = false;
        }
        Some(Arr::Mover(ox, oy, s0)) => {
            st.sel = R { x: (x - ox).clamp(0.0, w - s0.w), y: (y - oy).clamp(0.0, h - s0.h), ..s0 };
        }
        Some(Arr::Asa(l, t, r, b)) => {
            let s = st.sel;
            let x1 = if l { x } else { s.x };
            let x2 = if r { x } else { s.r() };
            let y1 = if t { y } else { s.y };
            let y2 = if b { y } else { s.b() };
            st.sel = R::de_puntos((x1, y1), (x2, y2));
            // Si se cruza un borde, el asa pasa a ser la del lado contrario
            st.arr = Some(Arr::Asa((l && x <= x2) || (r && x < x1), (t && y <= y2) || (b && y < y1), (r && x >= x1) || (l && x > x2), (b && y >= y1) || (t && y > y2)));
        }
        Some(Arr::Dibujo) => {
            if let Some(a) = st.actual.as_mut() {
                match &mut a.forma {
                    Forma::Trazo(v) | Forma::Marcador(v) => {
                        if mayus && v.len() >= 1 {
                            // Mayúsculas: línea recta desde el primer punto
                            let p0 = v[0];
                            *v = vec![p0, (x, y)];
                        } else if v.last().map(|p| (p.0 - x).hypot(p.1 - y) > 1.2).unwrap_or(true) {
                            v.push((x, y));
                        }
                    }
                    Forma::Flecha(p0, _) | Forma::Rect(p0, _) | Forma::Elipse(p0, _) | Forma::Pixel(p0, _) => {
                        let p = *p0;
                        let es_flecha = matches!(a.forma, Forma::Flecha(..));
                        let (mut dx, mut dy) = (x - p.0, y - p.1);
                        if mayus {
                            if es_flecha {
                                // ángulos de 45°
                                let ang = (dy.atan2(dx) / (std::f64::consts::PI / 4.0)).round() * std::f64::consts::PI / 4.0;
                                let l = dx.hypot(dy);
                                (dx, dy) = (l * ang.cos(), l * ang.sin());
                            } else {
                                let l = dx.abs().max(dy.abs());
                                (dx, dy) = (l * dx.signum(), l * dy.signum());
                            }
                        }
                        if let Forma::Flecha(_, q) | Forma::Rect(_, q) | Forma::Elipse(_, q) | Forma::Pixel(_, q) = &mut a.forma {
                            *q = (p.0 + dx, p.1 + dy);
                        }
                    }
                    _ => {}
                }
            }
        }
        None => {}
    }
}

fn soltar(st: &mut Estado, i: usize, x: f64, y: f64) {
    match st.arr.take() {
        Some(Arr::Nueva(_, _, previa)) => {
            if st.sel.w < 4.0 || st.sel.h < 4.0 {
                // Clic: ventana bajo el puntero o pantalla entera (o deja la selección previa)
                match previa {
                    Some(p) => st.sel = p,
                    None => {
                        let m = &st.mons[i];
                        let sel = m.ventana_en(x, y).unwrap_or(m.entera());
                        st.editar(i, sel);
                    }
                }
            }
            st.editando = true;
        }
        Some(Arr::Dibujo) => {
            if let Some(a) = st.actual.take() {
                let valida = match &a.forma {
                    Forma::Trazo(_) | Forma::Marcador(_) => true,
                    Forma::Flecha(p, q) => (p.0 - q.0).hypot(p.1 - q.1) > 4.0,
                    Forma::Rect(p, q) | Forma::Elipse(p, q) | Forma::Pixel(p, q) => (p.0 - q.0).abs() > 2.0 && (p.1 - q.1).abs() > 2.0,
                    _ => true,
                };
                if valida {
                    st.anots.push(a);
                    st.rehacer.clear();
                }
            }
        }
        _ => {}
    }
}

/// Movimiento del puntero: hover de la barra y cursor. Devuelve si hay que redibujar.
fn mover(st: &mut Estado, i: usize, x: f64, y: f64) -> bool {
    st.ptr = Some((i, x, y));
    if !st.editando {
        st.vistas[i].set_cursor_from_name(Some("crosshair"));
        return true;
    }
    let mut cursor = "crosshair";
    let antes = st.hover;
    st.hover = None;
    if i == st.mon && st.arr.is_none() {
        if st.barra().0.contiene(x, y) {
            cursor = "default";
            st.hover = st.boton_en(x, y);
            if st.hover.is_some() {
                cursor = "pointer";
            }
        } else if let Some(a) = st.asa_en(x, y, st.herr == Herr::Ajustar) {
            cursor = nombre_cursor(a);
        } else {
            cursor = match st.herr {
                Herr::Ajustar if st.sel.contiene(x, y) => "move",
                Herr::Texto => "text",
                _ => "crosshair",
            };
        }
    }
    st.vistas[i].set_cursor_from_name(Some(cursor));
    antes != st.hover
}

fn tecla(st: &mut Estado, k: gdk::Key, mods: gdk::ModifierType) -> Accion {
    let ctrl = mods.contains(gdk::ModifierType::CONTROL_MASK);
    let mayus = mods.contains(gdk::ModifierType::SHIFT_MASK);
    if let Some((_, s)) = st.texto.as_mut() {
        match k {
            gdk::Key::Escape => st.confirmar_texto(),
            gdk::Key::Return | gdk::Key::KP_Enter if !mayus => st.confirmar_texto(),
            gdk::Key::Return | gdk::Key::KP_Enter => s.push('\n'),
            gdk::Key::BackSpace => {
                s.pop();
            }
            _ if ctrl => {}
            _ => {
                if let Some(c) = k.to_unicode().filter(|c| !c.is_control()) {
                    s.push(c);
                }
            }
        }
        return Accion::Nada;
    }
    match k {
        gdk::Key::Escape => return Accion::Salir,
        gdk::Key::Return | gdk::Key::KP_Enter if st.editando => return Accion::Copiar,
        gdk::Key::Return | gdk::Key::KP_Enter | gdk::Key::space if !st.editando => {
            let i = st.pantalla_bajo_puntero();
            let s = st.mons[i].entera();
            st.arr = None;
            st.editar(i, s);
            return Accion::Nada;
        }
        _ => {}
    }
    if !st.editando {
        return Accion::Nada;
    }
    if ctrl {
        match k.to_lower() {
            gdk::Key::c => return Accion::Copiar,
            gdk::Key::s => return Accion::Guardar,
            gdk::Key::z if mayus => st.rehacer(),
            gdk::Key::z => st.deshacer(),
            gdk::Key::y => st.rehacer(),
            _ => {}
        }
        return Accion::Nada;
    }
    if let Some(c) = k.to_lower().to_unicode() {
        if let Some(h) = Herr::TODAS.iter().find(|h| h.tecla() == c) {
            st.elegir_herr(*h);
        } else if let Some(d) = c.to_digit(10) {
            if (1..=pintura::COLORES.len() as u32).contains(&d) {
                st.color = d as usize - 1;
            }
        }
    }
    Accion::Nada
}

fn componer(st: &Estado) -> Option<(Vec<u8>, i32, i32)> {
    let m = &st.mons[st.mon];
    let e = m.e;
    let s = st.sel;
    let (x0, y0) = ((s.x * e).round() as i32, (s.y * e).round() as i32);
    let pw = ((s.r() * e).round() as i32 - x0).max(1);
    let ph = ((s.b() * e).round() as i32 - y0).max(1);
    let mut sup = cairo::ImageSurface::create(cairo::Format::ARgb32, pw, ph).ok()?;
    {
        let cr = cairo::Context::new(&sup).ok()?;
        cr.translate(-x0 as f64, -y0 as f64);
        cr.set_source_surface(&m.fondo, 0.0, 0.0).ok()?;
        cr.paint().ok()?;
        cr.scale(e, e);
        pintura::pintar(&cr, &st.anots, &m.fondo, e);
    }
    sup.flush();
    let stride = sup.stride() as usize;
    let datos = sup.data().ok()?.to_vec();
    let tex = gdk::MemoryTexture::new(pw, ph, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from_owned(datos), stride);
    Some((tex.save_to_png_bytes().to_vec(), pw, ph))
}

fn ejecutar(est: &Rc<RefCell<Estado>>, acc: Accion) {
    let copiar = match acc {
        Accion::Nada => return,
        Accion::Salir => {
            est.borrow().app.quit();
            return;
        }
        Accion::Copiar => true,
        Accion::Guardar => false,
    };
    let (res, app) = {
        let mut st = est.borrow_mut();
        if st.cerrando || !st.editando {
            return;
        }
        st.cerrando = true;
        st.confirmar_texto();
        (componer(&st), st.app.clone())
    };
    // Ocultar con el estado ya liberado: al desaparecer, las ventanas emiten eventos
    // (el puntero «sale») cuyos manejadores vuelven a pedirlo.
    for w in app.windows() {
        w.set_visible(false);
    }
    // Deja que las ventanas desaparezcan antes de entregar
    glib::timeout_add_local_once(std::time::Duration::from_millis(40), move || {
        let Some((png, w, h)) = res else {
            app.quit();
            return;
        };
        captura::entregar(&png, copiar, w, h);
        if !copiar {
            app.quit();
            return;
        }
        // Vigila un momento el portapapeles: si otra aplicación lo pisa al recuperar
        // el foco, se vuelve a copiar la captura.
        vigilar_portapapeles(app, png, 0);
    });
}

/// Comprueba a los 250, 600 y 1200 ms que la captura sigue en el portapapeles
fn vigilar_portapapeles(app: gtk::Application, png: Vec<u8>, paso: usize) {
    const ESPERAS: [u64; 3] = [250, 350, 600];
    let Some(&ms) = ESPERAS.get(paso) else {
        app.quit();
        return;
    };
    glib::timeout_add_local_once(std::time::Duration::from_millis(ms), move || {
        if !captura::portapapeles_tiene_imagen() {
            captura::copiar_portapapeles(&png);
        }
        vigilar_portapapeles(app, png, paso + 1);
    });
}

// ── Dibujo ───────────────────────────────────────────────────────────────────

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct Lienzo {
        pub est: OnceCell<Rc<RefCell<Estado>>>,
        pub mon: Cell<usize>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for Lienzo {
        const NAME: &'static str = "RecorteLienzo";
        type Type = super::Lienzo;
        type ParentType = gtk::Widget;
    }
    impl ObjectImpl for Lienzo {}
    impl WidgetImpl for Lienzo {
        fn snapshot(&self, s: &gtk::Snapshot) {
            if let Some(e) = self.est.get() {
                if let Ok(st) = e.try_borrow() {
                    dibujar(&self.obj(), &st, self.mon.get(), s);
                }
            }
        }
    }
}
glib::wrapper! {
    pub struct Lienzo(ObjectSubclass<imp::Lienzo>) @extends gtk::Widget, @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

/// Panel de cristal: desenfoque de lo que hay detrás, tinte, brillo superior, borde y sombra
fn vidrio(s: &gtk::Snapshot, m: &Mon, r: R, radio: f64) {
    let forma = rr(r, radio);
    s.append_outset_shadow(&forma, &gdk::RGBA::new(0.0, 0.0, 0.03, 0.5), 0.0, 10.0, 0.0, 30.0);
    s.push_rounded_clip(&forma);
    s.append_scaled_texture(&m.borroso, gsk::ScalingFilter::Linear, &rect(m.entera()));
    s.append_color(&gdk::RGBA::new(0.09, 0.08, 0.15, 0.50), &rect(r));
    s.append_linear_gradient(
        &rect(r),
        &graphene::Point::new(r.x as f32, r.y as f32),
        &graphene::Point::new(r.x as f32, r.b() as f32),
        &[
            gsk::ColorStop::new(0.0, gdk::RGBA::new(1.0, 1.0, 1.0, 0.16)),
            gsk::ColorStop::new(0.5, gdk::RGBA::new(1.0, 1.0, 1.0, 0.04)),
            gsk::ColorStop::new(1.0, gdk::RGBA::new(1.0, 1.0, 1.0, 0.0)),
        ],
    );
    s.pop();
    let b = gdk::RGBA::new(1.0, 1.0, 1.0, 0.20);
    s.append_border(&forma, &[1.0; 4], &[b; 4]);
}

fn capa(w: &Lienzo, markup: &str, fuente: &str) -> (pango::Layout, f64, f64) {
    let l = w.create_pango_layout(None);
    l.set_font_description(Some(&pango::FontDescription::from_string(fuente)));
    l.set_markup(markup);
    let (a, b) = l.pixel_size();
    (l, a as f64, b as f64)
}

/// Pastilla de cristal con texto. `(x, y)` es la esquina superior izquierda.
fn pastilla(w: &Lienzo, s: &gtk::Snapshot, m: &Mon, x: f64, y: f64, markup: &str, fuente: &str) -> R {
    let (l, tw, th) = capa(w, markup, fuente);
    let r = R { x, y, w: tw + 24.0, h: th + 12.0 };
    vidrio(s, m, r, r.h / 2.0);
    s.save();
    s.translate(&graphene::Point::new((x + 12.0) as f32, (y + 6.0) as f32));
    s.append_layout(&l, &gdk::RGBA::new(1.0, 1.0, 1.0, 0.95));
    s.restore();
    r
}

fn medir(w: &Lienzo, markup: &str, fuente: &str) -> (f64, f64) {
    let (_, a, b) = capa(w, markup, fuente);
    (a + 24.0, b + 12.0)
}

fn oscurecer_fuera(s: &gtk::Snapshot, r: R, w: f64, h: f64) {
    let c = gdk::RGBA::new(SOMBRA_FUERA.0 as f32, SOMBRA_FUERA.1 as f32, SOMBRA_FUERA.2 as f32, SOMBRA_FUERA.3 as f32);
    for z in [
        R { x: 0.0, y: 0.0, w, h: r.y },
        R { x: 0.0, y: r.b(), w, h: h - r.b() },
        R { x: 0.0, y: r.y, w: r.x, h: r.h },
        R { x: r.r(), y: r.y, w: w - r.r(), h: r.h },
    ] {
        if z.w > 0.0 && z.h > 0.0 {
            s.append_color(&c, &rect(z));
        }
    }
}

fn punto_asa(s: &gtk::Snapshot, x: f64, y: f64) {
    let f = rr(R { x: x - 5.0, y: y - 5.0, w: 10.0, h: 10.0 }, 5.0);
    s.append_outset_shadow(&f, &gdk::RGBA::new(0.0, 0.0, 0.0, 0.45), 0.0, 1.0, 0.0, 4.0);
    s.push_rounded_clip(&f);
    s.append_color(&gdk::RGBA::WHITE, &rect(R { x: x - 5.0, y: y - 5.0, w: 10.0, h: 10.0 }));
    s.pop();
    s.append_border(&f, &[2.0; 4], &[rgba(ACENTO, 1.0); 4]);
}

fn lupa(w: &Lienzo, s: &gtk::Snapshot, m: &Mon, x: f64, y: f64) {
    let n = 15i32;
    let celda = 8.0;
    let tam = n as f64 * celda;
    let (pw, ph) = (m.p.pw, m.p.ph);
    let px = ((x * m.e).floor() as i32).clamp(0, pw - 1);
    let py = ((y * m.e).floor() as i32).clamp(0, ph - 1);
    let x0 = (px - n / 2).clamp(0, (pw - n).max(0));
    let y0 = (py - n / 2).clamp(0, (ph - n).max(0));
    let mut buf = Vec::with_capacity((n * n * 4) as usize);
    for fila in 0..n {
        let ini = (((y0 + fila) * pw + x0) * 4) as usize;
        buf.extend_from_slice(&m.p.pix[ini..ini + (n * 4) as usize]);
    }
    let tex = gdk::MemoryTexture::new(n, n, gdk::MemoryFormat::B8g8r8a8Premultiplied, &glib::Bytes::from_owned(buf), (n * 4) as usize);

    let info_alto = 34.0;
    let mut lx = x + 26.0;
    let mut ly = y + 26.0;
    if lx + tam > m.p.w - 8.0 {
        lx = x - 26.0 - tam;
    }
    if ly + tam + info_alto + 8.0 > m.p.h - 8.0 {
        ly = y - 26.0 - tam - info_alto;
    }
    let zona = R { x: lx, y: ly, w: tam, h: tam };
    let circulo = rr(zona, tam / 2.0);
    s.append_outset_shadow(&circulo, &gdk::RGBA::new(0.0, 0.0, 0.0, 0.5), 0.0, 8.0, 0.0, 24.0);
    s.push_rounded_clip(&circulo);
    s.append_scaled_texture(&tex, gsk::ScalingFilter::Nearest, &rect(zona));
    // retícula suave y píxel central
    let rejilla = gdk::RGBA::new(1.0, 1.0, 1.0, 0.07);
    for k in 1..n {
        let d = k as f64 * celda;
        s.append_color(&rejilla, &rect(R { x: lx + d, y: ly, w: 0.6, h: tam }));
        s.append_color(&rejilla, &rect(R { x: lx, y: ly + d, w: tam, h: 0.6 }));
    }
    let (cx, cy) = (lx + (px - x0) as f64 * celda, ly + (py - y0) as f64 * celda);
    s.append_border(&rr(R { x: cx - 1.0, y: cy - 1.0, w: celda + 2.0, h: celda + 2.0 }, 1.0), &[1.5; 4], &[gdk::RGBA::WHITE; 4]);
    s.pop();
    s.append_border(&circulo, &[2.5; 4], &[gdk::RGBA::new(1.0, 1.0, 1.0, 0.9); 4]);
    s.append_border(&rr(zona.crecer(2.5), tam / 2.0 + 2.5), &[1.0; 4], &[rgba(ACENTO, 0.8); 4]);

    let i = ((py * pw + px) * 4) as usize;
    let (b, g, r) = (m.p.pix[i], m.p.pix[i + 1], m.p.pix[i + 2]);
    let texto = format!("     <span alpha='70%'>{px}, {py}</span>   <b>#{r:02X}{g:02X}{b:02X}</b>");
    let fuente = "Ubuntu Sans Mono 9.5";
    let (iw, _) = medir(w, &texto, fuente);
    let pr = pastilla(w, s, m, lx + tam / 2.0 - (iw + 14.0) / 2.0 + 14.0, ly + tam + 10.0, &texto, fuente);
    // muestra del color
    let muestra = R { x: pr.x + 10.0, y: pr.y + pr.h / 2.0 - 7.0, w: 14.0, h: 14.0 };
    s.append_outset_shadow(&rr(muestra, 4.0), &gdk::RGBA::new(0.0, 0.0, 0.0, 0.4), 0.0, 2.0, 0.0, 6.0);
    s.push_rounded_clip(&rr(muestra, 4.0));
    s.append_color(&gdk::RGBA::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0), &rect(muestra));
    s.pop();
    s.append_border(&rr(muestra, 4.0), &[1.0; 4], &[gdk::RGBA::new(1.0, 1.0, 1.0, 0.6); 4]);
}

fn dibujar(w: &Lienzo, st: &Estado, i: usize, s: &gtk::Snapshot) {
    let m = &st.mons[i];
    let (ancho, alto) = (m.p.w, m.p.h);
    s.append_texture(&m.textura, &rect(m.entera()));
    let ptr = st.ptr.filter(|p| p.0 == i).map(|p| (p.1, p.2));
    let arrastrando_sel = matches!(st.arr, Some(Arr::Nueva(..)));
    let con_sel = i == st.mon && (st.editando || arrastrando_sel) && st.sel.w >= 1.0 && st.sel.h >= 1.0;

    if con_sel {
        let sel = st.sel;
        // Anotaciones, recortadas a la selección
        let cr = s.append_cairo(&rect(sel));
        pintura::pintar(&cr, &st.anots, &m.fondo, m.e);
        if let Some(a) = &st.actual {
            pintura::pintar_una(&cr, a, &m.fondo, m.e);
        }
        if let Some((p, t)) = &st.texto {
            pintura::texto(&cr, *p, t, st.color, st.grosor, true);
        }
        drop(cr);
        oscurecer_fuera(s, sel, ancho, alto);
        // Marco con brillo
        s.append_outset_shadow(&rr(sel, 0.0), &rgba(ACENTO, 0.45), 0.0, 0.0, 0.0, 14.0);
        s.append_border(&rr(sel.crecer(1.5), 1.5), &[1.5; 4], &[rgba(ACENTO, 1.0); 4]);
        for (hx, hy) in [
            (sel.x, sel.y),
            (sel.x + sel.w / 2.0, sel.y),
            (sel.r(), sel.y),
            (sel.r(), sel.y + sel.h / 2.0),
            (sel.r(), sel.b()),
            (sel.x + sel.w / 2.0, sel.b()),
            (sel.x, sel.b()),
            (sel.x, sel.y + sel.h / 2.0),
        ] {
            punto_asa(s, hx, hy);
        }
        // Tamaño en píxeles reales
        let txt = format!("<b>{}</b> <span alpha='60%'>×</span> <b>{}</b>", (sel.w * m.e).round(), (sel.h * m.e).round());
        let fuente = "Ubuntu Sans 10";
        let (_, ph) = medir(w, &txt, fuente);
        let py = if sel.y - ph - 10.0 >= 6.0 { sel.y - ph - 10.0 } else { sel.y + 10.0 };
        let px = if sel.y - ph - 10.0 >= 6.0 { sel.x } else { sel.x + 10.0 };
        pastilla(w, s, m, px.min(ancho - 120.0).max(6.0), py, &txt, fuente);
    } else {
        // Sin selección: resalta la ventana bajo el puntero
        let hueco = if !st.editando && st.arr.is_none() { ptr.and_then(|(x, y)| m.ventana_en(x, y)) } else { None };
        match hueco {
            Some(r) => {
                oscurecer_fuera(s, r, ancho, alto);
                s.append_color(&rgba(ACENTO, 0.06), &rect(r));
                s.append_border(&rr(r, 0.0), &[2.0; 4], &[rgba(ACENTO, 0.9); 4]);
            }
            None => {
                let c = SOMBRA_FUERA;
                s.append_color(&gdk::RGBA::new(c.0 as f32, c.1 as f32, c.2 as f32, c.3 as f32), &rect(m.entera()));
            }
        }
    }

    if st.editando && i == st.mon {
        let (barra, bots, seps) = st.barra();
        vidrio(s, m, barra, 16.0);
        for x in seps {
            s.append_color(&gdk::RGBA::new(1.0, 1.0, 1.0, 0.13), &rect(R { x, y: barra.y + 14.0, w: 1.0, h: barra.h - 28.0 }));
        }
        for (b, r) in &bots {
            let activo = matches!(b, Boton::Herr(h) if *h == st.herr);
            let hover = st.hover == Some(*b);
            let fondo = r.crecer(-1.0);
            let mut col = (1.0, 1.0, 1.0, 0.88);
            if *b == Boton::Copiar {
                s.push_rounded_clip(&rr(fondo, 10.0));
                s.append_linear_gradient(
                    &rect(fondo),
                    &graphene::Point::new(fondo.x as f32, fondo.y as f32),
                    &graphene::Point::new(fondo.x as f32, fondo.b() as f32),
                    &[gsk::ColorStop::new(0.0, rgba((0.88, 0.78, 1.0), 1.0)), gsk::ColorStop::new(1.0, rgba(ACENTO, if hover { 1.0 } else { 0.92 }))],
                );
                s.pop();
                col = (0.12, 0.06, 0.22, 1.0);
            } else if activo {
                s.push_rounded_clip(&rr(fondo, 10.0));
                s.append_color(&rgba(ACENTO, 0.30), &rect(fondo));
                s.pop();
                s.append_border(&rr(fondo, 10.0), &[1.0; 4], &[rgba(ACENTO, 0.75); 4]);
                col = (1.0, 1.0, 1.0, 1.0);
            } else if hover {
                s.push_rounded_clip(&rr(fondo, 10.0));
                s.append_color(&gdk::RGBA::new(1.0, 1.0, 1.0, 0.11), &rect(fondo));
                s.pop();
                col = (1.0, 1.0, 1.0, 1.0);
            }
            let cr = s.append_cairo(&rect(*r));
            pintura::icono(&cr, *b, r.x + r.w / 2.0, r.y + r.h / 2.0, col, st.color, st.grosor);
        }
        // Ayuda del botón bajo el puntero
        if let Some((b, r)) = bots.iter().find(|(b, _)| st.hover == Some(*b)) {
            let txt = b.ayuda();
            let fuente = "Ubuntu Sans 9.5";
            let (tw, th) = medir(w, &txt, fuente);
            let x = (r.x + r.w / 2.0 - tw / 2.0).clamp(6.0, ancho - tw - 6.0);
            let y = if barra.y > st.sel.y { if barra.b() + th + 14.0 < alto { barra.b() + 8.0 } else { barra.y - th - 8.0 } } else if barra.y - th - 8.0 > 0.0 { barra.y - th - 8.0 } else { barra.b() + 8.0 };
            pastilla(w, s, m, x, y, &txt, fuente);
        }
    }

    if !st.editando {
        if let Some((x, y)) = ptr {
            // Cruz guía y lupa
            let guia = gdk::RGBA::new(1.0, 1.0, 1.0, 0.28);
            s.append_color(&guia, &rect(R { x: 0.0, y: y.floor(), w: ancho, h: 1.0 }));
            s.append_color(&guia, &rect(R { x: x.floor(), y: 0.0, w: 1.0, h: alto }));
            lupa(w, s, m, x.clamp(0.0, ancho - 0.01), y.clamp(0.0, alto - 0.01));
        }
        let aqui = ptr.is_some() || (st.ptr.is_none() && m.p.enfocada);
        if aqui && st.arr.is_none() {
            let txt = "<b>Arrastra</b> para recortar   <span alpha='45%'>·</span>   <b>Clic</b> en una ventana   <span alpha='45%'>·</span>   <b>Espacio</b> pantalla entera   <span alpha='45%'>·</span>   <b>Esc</b> salir";
            let fuente = "Ubuntu Sans 10.5";
            let (tw, _) = medir(w, txt, fuente);
            pastilla(w, s, m, ancho / 2.0 - tw / 2.0, 26.0, txt, fuente);
        }
    }
}

/// Estado de ejemplo para revisar el aspecto (RECORTE_DEMO=1 editor, =2 selección)
fn demo(st: &mut Estado) {
    let Ok(modo) = std::env::var("RECORTE_DEMO") else { return };
    let i = st.mon;
    let (w, h) = (st.mons[i].p.w, st.mons[i].p.h);
    if modo == "2" {
        st.ptr = Some((i, w * 0.45, h * 0.4));
        return;
    }
    if modo == "9" {
        st.ptr = Some((i, w * 0.45, h * 0.4));
        return;
    }
    let sel = R { x: w * 0.2, y: h * 0.15, w: w * 0.55, h: h * 0.55 };
    st.editar(i, sel);
    let p = |fx: f64, fy: f64| (sel.x + sel.w * fx, sel.y + sel.h * fy);
    let a = |forma, color, grosor| Anot { forma, color, grosor };
    st.anots = vec![
        a(Forma::Marcador(vec![p(0.08, 0.12), p(0.45, 0.12)]), 2, 1),
        a(Forma::Rect(p(0.05, 0.25), p(0.40, 0.55)), 0, 1),
        a(Forma::Flecha(p(0.75, 0.85), p(0.43, 0.5)), 0, 1),
        a(Forma::Elipse(p(0.55, 0.15), p(0.9, 0.4)), 4, 1),
        a(Forma::Pixel(p(0.55, 0.6), p(0.9, 0.75)), 0, 1),
        a(Forma::Trazo(vec![p(0.1, 0.8), p(0.15, 0.75), p(0.2, 0.85), p(0.25, 0.78), p(0.3, 0.88)]), 3, 1),
        a(Forma::Numero(p(0.05, 0.25), 1), 0, 1),
        a(Forma::Numero(p(0.55, 0.15), 2), 4, 1),
        a(Forma::Texto(p(0.48, 0.88), "Mira aquí".into()), 1, 1),
    ];
    st.herr = Herr::Flecha;
    st.hover = Some(Boton::Copiar);
}

// ── Arranque ─────────────────────────────────────────────────────────────────

fn main() -> glib::ExitCode {
    if std::env::args().any(|a| a == "--pantalla") {
        captura::pantalla_completa();
        return glib::ExitCode::SUCCESS;
    }
    // Congelar antes de que aparezca nada
    let pantallas = captura::pantallas();
    if pantallas.is_empty() {
        eprintln!("recorte: no se pudo capturar ninguna pantalla");
        return glib::ExitCode::FAILURE;
    }
    let pantallas = RefCell::new(Some(pantallas));

    let app = gtk::Application::builder().application_id("es.rsalas.recorte").build();
    app.connect_activate(move |app| {
        if !app.windows().is_empty() {
            return;
        }
        let Some(pantallas) = pantallas.borrow_mut().take() else { return };
        let disp = gdk::Display::default().unwrap();
        let gmons: Vec<gdk::Monitor> = disp.monitors().iter::<gdk::Monitor>().filter_map(|m| m.ok()).collect();
        let mut pares = vec![];
        for p in pantallas {
            let Some(g) = gmons.iter().find(|g| g.connector().map(|c| c == p.nombre.as_str()).unwrap_or(false)).cloned() else { continue };
            if let Some(m) = Mon::nuevo(p) {
                pares.push((m, g));
            }
        }
        if pares.is_empty() {
            app.quit();
            return;
        }
        let enfocada = pares.iter().position(|(m, _)| m.p.enfocada).unwrap_or(0);
        let (mons, gmons): (Vec<Mon>, Vec<gdk::Monitor>) = pares.into_iter().unzip();
        let est = Rc::new(RefCell::new(Estado {
            mons,
            vistas: vec![],
            app: app.clone(),
            editando: false,
            mon: enfocada,
            sel: R::default(),
            arr: None,
            ini: (0.0, 0.0),
            ptr: None,
            herr: Herr::Lapiz,
            color: 0,
            grosor: 1,
            anots: vec![],
            rehacer: vec![],
            actual: None,
            texto: None,
            hover: None,
            cerrando: false,
        }));
        demo(&mut est.borrow_mut());
        if std::env::var("RECORTE_DEMO").as_deref() == Ok("3") {
            let e = est.clone();
            glib::timeout_add_local_once(std::time::Duration::from_millis(800), move || ejecutar(&e, Accion::Copiar));
        }

        for (i, g) in gmons.iter().enumerate() {
            let win = gtk::ApplicationWindow::new(app);
            win.init_layer_shell();
            win.set_layer(Layer::Overlay);
            win.set_namespace(Some("recorte"));
            win.set_monitor(Some(g));
            for e in [Edge::Top, Edge::Bottom, Edge::Left, Edge::Right] {
                win.set_anchor(e, true);
            }
            win.set_exclusive_zone(-1);
            win.set_keyboard_mode(if i == enfocada { KeyboardMode::Exclusive } else { KeyboardMode::OnDemand });
            win.set_decorated(false);
            let v: Lienzo = glib::Object::new();
            v.set_hexpand(true);
            v.set_vexpand(true);
            v.set_cursor_from_name(Some("crosshair"));
            v.imp().mon.set(i);
            let _ = v.imp().est.set(est.clone());
            win.set_child(Some(&v));

            let arr = gtk::GestureDrag::new();
            arr.set_button(1);
            let e = est.clone();
            arr.connect_drag_begin(move |_, x, y| {
                let acc = {
                    let mut st = e.borrow_mut();
                    st.ini = (x, y);
                    st.ptr = Some((i, x, y));
                    let a = pulsar(&mut st, i, x, y);
                    st.redibujar();
                    a
                };
                ejecutar(&e, acc);
            });
            let e = est.clone();
            arr.connect_drag_update(move |g, dx, dy| {
                let mut st = e.borrow_mut();
                let (x, y) = (st.ini.0 + dx, st.ini.1 + dy);
                let mayus = g.current_event_state().contains(gdk::ModifierType::SHIFT_MASK);
                st.ptr = Some((i, x, y));
                arrastrar(&mut st, x, y, mayus);
                st.redibujar();
            });
            let e = est.clone();
            arr.connect_drag_end(move |_, dx, dy| {
                let mut st = e.borrow_mut();
                let (x, y) = (st.ini.0 + dx, st.ini.1 + dy);
                soltar(&mut st, i, x, y);
                mover(&mut st, i, x, y);
                st.redibujar();
            });
            v.add_controller(arr);

            let clic = gtk::GestureClick::new();
            clic.set_button(0);
            let e = est.clone();
            clic.connect_pressed(move |g, n, x, y| {
                let acc = {
                    let st = e.borrow();
                    if g.current_button() == 3 && !st.editando {
                        Accion::Salir
                    } else if g.current_button() == 1 && n == 2 && st.editando && st.herr == Herr::Ajustar && i == st.mon && st.sel.contiene(x, y) {
                        Accion::Copiar
                    } else {
                        Accion::Nada
                    }
                };
                ejecutar(&e, acc);
            });
            v.add_controller(clic);

            let mov = gtk::EventControllerMotion::new();
            let e = est.clone();
            mov.connect_motion(move |_, x, y| {
                let mut st = e.borrow_mut();
                if st.arr.is_some() {
                    return;
                }
                if mover(&mut st, i, x, y) || !st.editando {
                    st.redibujar();
                }
            });
            let e = est.clone();
            mov.connect_leave(move |_| {
                // Al ocultar las ventanas llega un «leave» con el estado aún prestado
                let Ok(mut st) = e.try_borrow_mut() else { return };
                if st.arr.is_none() && st.ptr.map(|p| p.0) == Some(i) {
                    st.ptr = None;
                    st.hover = None;
                    st.redibujar();
                }
            });
            v.add_controller(mov);

            let rueda = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL | gtk::EventControllerScrollFlags::DISCRETE);
            let e = est.clone();
            rueda.connect_scroll(move |_, _, dy| {
                let mut st = e.borrow_mut();
                if st.editando {
                    st.grosor = if dy < 0.0 { (st.grosor + 1).min(2) } else { st.grosor.saturating_sub(1) };
                    st.redibujar();
                }
                glib::Propagation::Stop
            });
            v.add_controller(rueda);

            let teclado = gtk::EventControllerKey::new();
            let e = est.clone();
            teclado.connect_key_pressed(move |_, k, _, mods| {
                let acc = {
                    let mut st = e.borrow_mut();
                    let a = tecla(&mut st, k, mods);
                    st.redibujar();
                    a
                };
                ejecutar(&e, acc);
                glib::Propagation::Stop
            });
            win.add_controller(teclado);

            est.borrow_mut().vistas.push(v);
            win.present();
        }
    });
    app.run_with_args::<&str>(&[])
}
