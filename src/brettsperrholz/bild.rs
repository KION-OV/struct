//! Querschnitt und lokale Elementkarte. Die Fläche bleibt auch an
//! Aussparungen ungeglättet. Das gezeigte Dreieck ist abfragbar.
use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Shape, Stroke, Ui};
const HELL: Color32 = Color32::from_rgb(220, 179, 128);
const DUNKEL: Color32 = Color32::from_rgb(172, 121, 73);

pub(super) fn querschnitt(ui: &mut Ui, a: &Aufbau) {
    let h = a.hoehe();
    if a.lagen.is_empty()
        || a.lagen.len() > 18
        || !ok(h, 10., 600.)
        || a.lagen.iter().any(|q| !ok(q.dicke_mm, 1., 100.))
    {
        return;
    }
    let w = ui.available_width().clamp(140., 760.);
    let hh = (a.lagen.len() as f32 * 25.).clamp(132., 380.);
    let (r, p) = ui.allocate_painter(vec2(w, hh + 34.), egui::Sense::hover());
    let x0 = r.rect.left() + 15.;
    let x1 = r.rect.right() - 82.;
    let y0 = r.rect.top() + 16.;
    let y1 = y0 + hh;
    let c = ui.visuals().text_color();
    let mut z = 0.;
    let label = |x, y, t: String| {
        p.text(
            pos2(x, y),
            Align2::LEFT_CENTER,
            t,
            FontId::proportional(11.),
            c,
        );
    };
    for (i, l) in a.lagen.iter().enumerate() {
        let yb = y1 - hh * (z / h) as f32;
        z += l.dicke_mm;
        let yt = y1 - hh * (z / h) as f32;
        let fill = if l.quer { DUNKEL } else { HELL };
        p.rect_filled(Rect::from_min_max(pos2(x0, yt), pos2(x1, yb)), 0., fill);
        let linie = Stroke::new(0.65_f32, Color32::from_black_alpha(92));
        if l.quer {
            let mut x = x0 + 13.;
            while x < x1 {
                p.line_segment([pos2(x, yt), pos2(x, yb)], linie);
                x += 13.;
            }
        } else {
            for r in [0.25, 0.5, 0.75] {
                let y = yt + (yb - yt) * r;
                p.line_segment([pos2(x0, y), pos2(x1, y)], linie);
            }
        }
        p.line_segment(
            [pos2(x0, yt), pos2(x1, yt)],
            Stroke::new(0.9_f32, Color32::from_black_alpha(145)),
        );
        if yb - yt > 11. {
            label(
                x1 + 5.,
                (yb + yt) / 2.,
                format!(
                    "{}  {}  {:.1}",
                    i + 1,
                    if l.quer { "y" } else { "x" },
                    l.dicke_mm
                ),
            );
        }
    }
    p.line_segment(
        [pos2(x0 - 8., y0 + hh / 2.), pos2(x1 + 4., y0 + hh / 2.)],
        Stroke::new(1.3_f32, Color32::from_rgb(31, 94, 153)),
    );
    label(x0, y0 - 8., "+z".into());
    label(x0, y1 + 9., format!("−z    h = {h:.1} mm"));
    label(x1 + 5., y0 - 8., "Lage · mm".into());
}
pub(super) fn karte(
    ui: &mut Ui,
    g: &netz::Feld,
    werte: &Value,
    p: &Platte,
    auswahl: &mut Option<usize>,
) {
    let mut xmax = 0_f64;
    let mut ymax = 0_f64;
    for &[x, y] in g.knoten_m.values() {
        xmax = xmax.max(x);
        ymax = ymax.max(y);
    }
    if xmax <= EPS || ymax <= EPS {
        return;
    }
    let w = ui.available_width().clamp(160., 850.);
    let h = ((w as f64 - 53.) * ymax / xmax + 66.).clamp(156., 410.) as f32;
    let (r, paint) = ui.allocate_painter(vec2(w, h), egui::Sense::click());
    let sk = ((w as f64 - 46.) / xmax).min((h as f64 - 68.) / ymax);
    let ort = |[x, y]: [f64; 2]| {
        r.rect.center()
            + vec2(
                ((x - 0.5 * xmax) * sk) as f32,
                ((0.5 * ymax - y) * sk) as f32,
            )
    };
    let c = ui.visuals().text_color();
    let eta = werte.as_array();
    let farbe = |v: f64| {
        if v > 1. {
            Color32::from_rgb(209, 69, 57)
        } else {
            let t = v.clamp(0., 1.);
            Color32::from_rgb(
                (45. + 197. * t) as u8,
                (130. + 28. * t) as u8,
                (172. - 117. * t) as u8,
            )
        }
    };
    let hover = r.hover_pos();
    let mut ziel = None;
    let mut markiert = None;
    for (i, z) in g.dreiecke.iter().enumerate() {
        let pts = z.knoten.map(|i| ort(g.knoten_m[&i]));
        let wert = eta.and_then(|e| e.get(i)).and_then(Value::as_f64);
        let fill = wert.map_or(HELL, farbe);
        paint.add(Shape::convex_polygon(
            pts.to_vec(),
            fill,
            Stroke::new(0.55_f32, c.gamma_multiply(0.4)),
        ));
        if let Some(q) = hover {
            let innen = (0..3).all(|k| {
                let d = pts[(k + 1) % 3] - pts[k];
                let v = q - pts[k];
                d.x * v.y - d.y * v.x <= 0.01
            });
            if innen {
                ziel = Some((z.index, wert));
                if r.clicked() {
                    *auswahl = Some(z.index);
                }
            }
        }
        if *auswahl == Some(z.index) {
            markiert = Some(pts);
        }
    }
    if let Some(pts) = markiert {
        paint.add(Shape::closed_line(
            pts.to_vec(),
            Stroke::new(2.0_f32, Color32::WHITE),
        ));
    }
    if let Some((i, v)) = ziel {
        r.clone().on_hover_text(v.map_or_else(
            || format!("Element {}", i + 1),
            |u| format!("Element {} · η = {u:.4}", i + 1),
        ));
    }
    for rand in &g.rand_m {
        paint.add(Shape::closed_line(
            rand.iter().copied().map(ort).collect(),
            Stroke::new(1.4_f32, c),
        ));
    }
    for &i in &g.gehalten {
        paint.circle_filled(ort(g.knoten_m[&i]), 2.3, c);
    }
    for j in 0..2 {
        for &u in &p.gzg.zwischenauflager_m[j] {
            if !ok(u, 0., [xmax, ymax][j]) {
                continue;
            }
            let [a, b] = if j == 0 {
                [[u, 0.], [u, ymax]]
            } else {
                [[0., u], [xmax, u]]
            };
            paint.line_segment(
                [ort(a), ort(b)],
                Stroke::new(1.5_f32, Color32::from_rgb(176, 65, 123)),
            );
        }
    }
    let label = |y, t: String| {
        paint.text(
            pos2(r.rect.center().x, y),
            Align2::CENTER_CENTER,
            t,
            FontId::proportional(11.),
            c,
        );
    };
    label(r.rect.top() + 12., format!("y ↑  {ymax:.3} m"));
    label(
        r.rect.bottom() - 13.,
        format!("x →  {xmax:.3} m · {:.3} m²", g.flaeche_m2),
    );
    ui.small("x folgt der Decklage. Punkte markieren in Normalenrichtung gehaltene Knoten. Magenta zeigt Zwischenlinien.");
    if eta.is_some() {
        ui.horizontal_wrapped(|ui| {
            for v in [0., 0.5, 1., 1.01] {
                ui.colored_label(
                    farbe(v),
                    if v > 1. {
                        "■ über 1".into()
                    } else {
                        format!("■ η {v:.2}")
                    },
                );
            }
        });
    }
}
