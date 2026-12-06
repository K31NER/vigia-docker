//! Lector mínimo de trazos SVG (el atributo `d`) a caminos de tiny-skia, sin librerías: solo hace falta para
//! los logos de los lenguajes. Entiende M L H V C S Q T A Z en absoluto y relativo, y los números pegados
//! («1.5.5», «-1-2», banderas de arco sin espacios).

use tiny_skia::{Path, PathBuilder};

struct Lector<'a> {
    b: &'a [u8],
    i: usize,
}

impl Lector<'_> {
    fn saltar(&mut self) {
        while self.i < self.b.len() && (self.b[self.i].is_ascii_whitespace() || self.b[self.i] == b',') {
            self.i += 1;
        }
    }

    /// ¿Lo que sigue es un número (y no un comando)?
    fn hay_numero(&mut self) -> bool {
        self.saltar();
        self.b.get(self.i).is_some_and(|c| c.is_ascii_digit() || matches!(c, b'-' | b'+' | b'.'))
    }

    fn numero(&mut self) -> Option<f32> {
        self.saltar();
        let inicio = self.i;
        if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
            self.i += 1;
        }
        let mut punto = false;
        while let Some(&c) = self.b.get(self.i) {
            if c.is_ascii_digit() {
                self.i += 1;
            } else if c == b'.' && !punto {
                punto = true;
                self.i += 1;
            } else {
                break;
            }
        }
        if matches!(self.b.get(self.i), Some(b'e' | b'E')) {
            self.i += 1;
            if matches!(self.b.get(self.i), Some(b'-' | b'+')) {
                self.i += 1;
            }
            while self.b.get(self.i).is_some_and(u8::is_ascii_digit) {
                self.i += 1;
            }
        }
        std::str::from_utf8(&self.b[inicio..self.i]).ok()?.parse().ok()
    }

    /// Las banderas de los arcos son un solo dígito, aunque vengan pegadas al número siguiente.
    fn bandera(&mut self) -> Option<bool> {
        self.saltar();
        let c = *self.b.get(self.i)?;
        self.i += 1;
        match c {
            b'0' => Some(false),
            b'1' => Some(true),
            _ => None,
        }
    }
}

pub fn camino(d: &str) -> Option<Path> {
    let mut r = Lector { b: d.as_bytes(), i: 0 };
    let mut pb = PathBuilder::new();
    let (mut x, mut y, mut x0, mut y0) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
    // Último punto de control (para S y T, que lo reflejan).
    let (mut cx, mut cy) = (0.0f32, 0.0f32);
    let mut previo = b' ';
    let mut cmd = b' ';
    loop {
        r.saltar();
        let Some(&c) = r.b.get(r.i) else { break };
        if c.is_ascii_alphabetic() {
            cmd = c;
            r.i += 1;
        } else if cmd == b' ' {
            return None;
        }
        let rel = cmd.is_ascii_lowercase();
        let (bx, by) = if rel { (x, y) } else { (0.0, 0.0) };
        match cmd.to_ascii_uppercase() {
            b'M' => {
                x = bx + r.numero()?;
                y = by + r.numero()?;
                pb.move_to(x, y);
                (x0, y0) = (x, y);
                // Los pares que siguen a un M son líneas.
                cmd = if rel { b'l' } else { b'L' };
            }
            b'L' => {
                x = bx + r.numero()?;
                y = by + r.numero()?;
                pb.line_to(x, y);
            }
            b'H' => {
                x = bx + r.numero()?;
                pb.line_to(x, y);
            }
            b'V' => {
                y = (if rel { y } else { 0.0 }) + r.numero()?;
                pb.line_to(x, y);
            }
            b'C' => {
                let (x1, y1, x2, y2) = (bx + r.numero()?, by + r.numero()?, bx + r.numero()?, by + r.numero()?);
                (x, y) = (bx + r.numero()?, by + r.numero()?);
                pb.cubic_to(x1, y1, x2, y2, x, y);
                (cx, cy) = (x2, y2);
            }
            b'S' => {
                let (x1, y1) = if matches!(previo, b'C' | b'S') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) };
                let (x2, y2) = (bx + r.numero()?, by + r.numero()?);
                (x, y) = (bx + r.numero()?, by + r.numero()?);
                pb.cubic_to(x1, y1, x2, y2, x, y);
                (cx, cy) = (x2, y2);
            }
            b'Q' => {
                let (x1, y1) = (bx + r.numero()?, by + r.numero()?);
                (x, y) = (bx + r.numero()?, by + r.numero()?);
                pb.quad_to(x1, y1, x, y);
                (cx, cy) = (x1, y1);
            }
            b'T' => {
                let (x1, y1) = if matches!(previo, b'Q' | b'T') { (2.0 * x - cx, 2.0 * y - cy) } else { (x, y) };
                (x, y) = (bx + r.numero()?, by + r.numero()?);
                pb.quad_to(x1, y1, x, y);
                (cx, cy) = (x1, y1);
            }
            b'A' => {
                let (rx, ry, giro) = (r.numero()?, r.numero()?, r.numero()?);
                let (grande, horario) = (r.bandera()?, r.bandera()?);
                let (nx, ny) = (bx + r.numero()?, by + r.numero()?);
                arco(&mut pb, (x, y), (rx, ry), giro, grande, horario, (nx, ny));
                (x, y) = (nx, ny);
            }
            b'Z' => {
                pb.close();
                (x, y) = (x0, y0);
            }
            _ => return None,
        }
        previo = cmd.to_ascii_uppercase();
        // Z no lleva números; el resto puede repetirse sin volver a escribir la letra.
        if previo == b'Z' {
            cmd = b' ';
            if r.hay_numero() {
                return None;
            }
        }
    }
    pb.finish()
}

/// Arco elíptico SVG como curvas cúbicas (conversión de extremos a centro, especificación SVG F.6.5).
#[allow(clippy::too_many_arguments)]
fn arco(pb: &mut PathBuilder, (x1, y1): (f32, f32), (rx, ry): (f32, f32), giro: f32, grande: bool, horario: bool, (x2, y2): (f32, f32)) {
    if (x1 - x2).abs() < 1e-6 && (y1 - y2).abs() < 1e-6 {
        return;
    }
    let (mut rx, mut ry) = (rx.abs(), ry.abs());
    if rx < 1e-6 || ry < 1e-6 {
        pb.line_to(x2, y2);
        return;
    }
    let (s, c) = giro.to_radians().sin_cos();
    let (dx, dy) = ((x1 - x2) / 2.0, (y1 - y2) / 2.0);
    let (px, py) = (c * dx + s * dy, -s * dx + c * dy);
    // Si el radio no alcanza, se agranda lo justo.
    let l = px * px / (rx * rx) + py * py / (ry * ry);
    if l > 1.0 {
        rx *= l.sqrt();
        ry *= l.sqrt();
    }
    let num = (rx * rx * ry * ry - rx * rx * py * py - ry * ry * px * px).max(0.0);
    let den = rx * rx * py * py + ry * ry * px * px;
    let mut k = (num / den).sqrt();
    if grande == horario {
        k = -k;
    }
    let (cxp, cyp) = (k * rx * py / ry, -k * ry * px / rx);
    let (cx, cy) = (c * cxp - s * cyp + (x1 + x2) / 2.0, s * cxp + c * cyp + (y1 + y2) / 2.0);
    let angulo = |ux: f32, uy: f32, vx: f32, vy: f32| {
        let a = (ux * vy - uy * vx).atan2(ux * vx + uy * vy);
        if a.is_nan() { 0.0 } else { a }
    };
    let t1 = angulo(1.0, 0.0, (px - cxp) / rx, (py - cyp) / ry);
    let mut dt = angulo((px - cxp) / rx, (py - cyp) / ry, (-px - cxp) / rx, (-py - cyp) / ry);
    let tau = std::f32::consts::TAU;
    if !horario && dt > 0.0 {
        dt -= tau;
    } else if horario && dt < 0.0 {
        dt += tau;
    }
    // Tramos de 90° como mucho, cada uno con una cúbica.
    let tramos = (dt.abs() / (tau / 4.0)).ceil().max(1.0) as usize;
    let paso = dt / tramos as f32;
    let a = 4.0 / 3.0 * (paso / 4.0).tan();
    let punto = |t: f32| {
        let (st, ct) = t.sin_cos();
        (cx + c * rx * ct - s * ry * st, cy + s * rx * ct + c * ry * st)
    };
    let derivada = |t: f32| {
        let (st, ct) = t.sin_cos();
        (-c * rx * st - s * ry * ct, -s * rx * st + c * ry * ct)
    };
    let mut t = t1;
    for _ in 0..tramos {
        let (p0, d0) = (punto(t), derivada(t));
        let (p3, d3) = (punto(t + paso), derivada(t + paso));
        pb.cubic_to(p0.0 + a * d0.0, p0.1 + a * d0.1, p3.0 - a * d3.0, p3.1 - a * d3.1, p3.0, p3.1);
        t += paso;
    }
}

#[cfg(test)]
mod pruebas {
    use super::camino;
    use crate::logos_datos::*;

    #[test]
    fn numeros_pegados_y_relativos() {
        let p = camino("M1.5.5l-1-2h3v4z").expect("camino");
        let b = p.bounds();
        assert!((b.left() - 0.5).abs() < 1e-4 && (b.top() + 1.5).abs() < 1e-4 && (b.right() - 3.5).abs() < 1e-4);
    }

    #[test]
    fn arco_de_media_vuelta() {
        // Semicírculo de radio 5 de (0,0) a (10,0): llega hasta y = ±5.
        let b = camino("M0 0a5 5 0 0 1 10 0").expect("camino").bounds();
        assert!((b.right() - 10.0).abs() < 1e-3 && (b.height() - 5.0).abs() < 0.05);
    }

    #[test]
    fn todos_los_logos_se_leen_y_caben_en_24() {
        for (n, d) in [
            ("python", PYTHON), ("node", NODE), ("go", GO), ("rust", RUST), ("java", JAVA), ("dotnet", DOTNET), ("php", PHP),
            ("ruby", RUBY), ("postgres", POSTGRES), ("mysql", MYSQL), ("redis", REDIS), ("mongo", MONGO), ("nginx", NGINX), ("docker", DOCKER),
        ] {
            let b = camino(d).unwrap_or_else(|| panic!("{n} no se pudo leer")).bounds();
            assert!(b.left() >= -1.0 && b.top() >= -1.0 && b.right() <= 25.0 && b.bottom() <= 25.0, "{n} se sale: {b:?}");
            assert!(b.width() > 10.0 || b.height() > 10.0, "{n} quedó muy pequeño: {b:?}");
        }
    }
}
