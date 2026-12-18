//! Ansicht von vorn in der lokalen Ebene der PLAN-Wand.
use super::*;
use eframe::egui::{self, vec2, Align2, Color32, FontId, Rect, Stroke};
pub(super) fn zeichnen(
    ui: &mut egui::Ui,
    w: &Wand,
    g: &Geometrie,
    ergebnis: Option<&Value>,
    seite: usize,
    daten: &Value,
) {
    let [_, b, _, h] = g.grenzen;
    let breite = ui.available_width().clamp(170., 910.);
    let hoehe = ((breite as f64 - 50.) * h / b + 80.).clamp(165., 440.) as f32;
    let (a, p) = ui.allocate_painter(vec2(breite, hoehe), egui::Sense::hover());
    let sk = ((breite as f64 - 40.) / b).min((hoehe as f64 - 76.) / h);
    let ort = |x: f64, z: f64| {
        a.rect.center() + vec2(((x - 0.5 * b) * sk) as f32, ((0.5 * h - z) * sk) as f32)
    };
    let text = ui.visuals().text_color();
    let holz = Color32::from_rgb(194, 145, 82);
    let zug = Color32::from_rgb(218, 100, 54);
    let druck = Color32::from_rgb(44, 144, 194);
    let rahmen = |x: f64, y: f64, z: f64, q: f64, c: Color32| {
        if x.is_finite() && y.is_finite() && z.is_finite() && q.is_finite() {
            p.rect_filled(Rect::from_two_pos(ort(x, z), ort(y, q)), 0., c);
        }
    };
    let label = |xy, s: String, c| {
        p.text(xy, Align2::CENTER_CENTER, s, FontId::proportional(11.), c);
    };
    for t in &g.felder {
        for j in 0..3 {
            let [x, z] = t.dreieck[j];
            let [y, q] = t.dreieck[(j + 1) % 3];
            p.line_segment(
                [ort(x, z), ort(y, q)],
                Stroke::new(0.65_f32, text.gamma_multiply(0.18)),
            );
        }
    }
    for a in &g.ringe {
        for (x, y) in a.iter().zip(a.iter().cycle().skip(1)) {
            p.line_segment(
                [ort(x[0], x[1]), ort(y[0], y[1])],
                Stroke::new(1.2_f32, text),
            );
        }
    }
    for a in &w.aussparungen {
        rahmen(a[0], a[1], a[2], a[3], zug.gamma_multiply(0.47))
    }
    let oben = (w.rahmen_mm[0] * 0.001).clamp(0., h);
    let unten = (w.rahmen_mm[1] * 0.001).clamp(0., h);
    rahmen(0., b, h - oben, h, holz);
    for (i, t) in w.tafeln.iter().enumerate() {
        let x = t.von_m;
        let y = t.bis_m;
        if x < 0.
            || y > b + EPS
            || x >= y
            || ![x, y, t.rand_mm, t.innen_mm].iter().all(|v| v.is_finite())
        {
            continue;
        }
        let rb = t.rand_mm * 0.001;
        let a = t.seiten[seite].as_ref();
        if a.is_some() {
            rahmen(
                x,
                y,
                0.,
                h,
                Color32::from_rgba_unmultiplied(44, 149, 137, 55),
            )
        }
        rahmen(x, y, 0., unten, holz);
        for z in [x, y - rb] {
            rahmen(z, z + rb, unten, h - oben, holz)
        }
        for &u in &t.mitte_mm {
            let a = x + (u - 0.5 * t.innen_mm) * 0.001;
            rahmen(a, a + t.innen_mm * 0.001, unten, h - oben, holz)
        }
        let eingriff = ergebnis
            .map(|r| &r["weiterleitung"]["schub_kn"][i])
            .and_then(Value::as_f64)
            .unwrap_or(0.);
        let moment = ergebnis
            .map(|r| &r["weiterleitung"]["momentenpaar_kn"][i])
            .and_then(Value::as_f64)
            .unwrap_or(0.);
        if a.is_some() {
            // Rand- und Zwischenreihen mit den tatsächlichen Mindestabständen aus der Berechnung.
            if let Some(v) = daten[i]["seiten"]
                .as_array()
                .and_then(|v| v.iter().find(|r| r["seite"].as_u64() == Some(seite as u64)))
            {
                let rand_x = v["reihen"][0]["start_mm"].as_f64().unwrap_or(0.) * 0.001;
                let rand_z = v["reihen"][1]["start_mm"].as_f64().unwrap_or(0.) * 0.001;
                let reihe = |j: usize, xy: &dyn Fn(f64) -> egui::Pos2| {
                    let r = &v["reihen"][j];
                    let n = r["anzahl"].as_u64().unwrap_or(0);
                    let a = r["start_mm"].as_f64().unwrap_or(0.);
                    let s = r["schritt_mm"].as_f64().unwrap_or(0.);
                    for k in (0..n).step_by((n.div_ceil(125) as usize).max(1)) {
                        p.circle_filled(xy((a + s * k as f64) * 0.001), 1., text);
                    }
                };
                for z in [rand_z, h - rand_z] {
                    reihe(0, &|d| ort(x + d, z))
                }
                for p in [x + rand_x, y - rand_x] {
                    reihe(1, &|d| ort(p, d))
                }
                for j in &t.mitte_mm {
                    reihe(2, &|d| ort(x + j * 0.001, unten + d))
                }
            }
        }
        let mitte = (x + y) * 0.5;
        let kurz = sk * (y - x) < 78.;
        label(
            ort(mitte, h * 0.56),
            if kurz {
                format!("{}", i + 1)
            } else {
                t.name.clone()
            },
            text,
        );
        if eingriff.abs() > EPS {
            let laenge = (0.55 * (y - x) * sk).min(78.) as f32 * eingriff.signum() as f32;
            let v = vec2(laenge, 0.);
            let p0 = ort(mitte, h * 0.77);
            p.arrow(p0 - v * 0.5, v, Stroke::new(1.7_f32, text));
            if !kurz {
                label(
                    ort(mitte, h * 0.77) - vec2(0., 11.),
                    format!("{eingriff:+.2} kN"),
                    text,
                )
            }
        }
        for (j, m) in [x + 0.5 * rb, y - 0.5 * rb].into_iter().enumerate() {
            let v = ergebnis
                .and_then(|r| r["tragend"]["tafeln"][i]["staender"].as_array())
                .and_then(|v| if j == 0 { v.first() } else { v.last() })
                .and_then(|v| v["n_ed_kn"].as_f64())
                .unwrap_or(if j == 0 { moment } else { -moment });
            let c = if !t.enden[j].direkt {
                ui.visuals().error_fg_color
            } else if v > EPS {
                zug
            } else if v < -EPS {
                druck
            } else {
                text
            };
            let o = ort(m, 0.);
            p.circle_filled(o, 3., c);
            if v.abs() > EPS {
                p.arrow(
                    o + vec2(0., -13.),
                    vec2(0., -20. * v.signum() as f32),
                    Stroke::new(1.7_f32, c),
                );
            }
            if !kurz {
                label(
                    o + vec2(if j == 0 { 8. } else { -8. }, 15.),
                    format!("{v:+.1}"),
                    c,
                )
            }
        }
    }
    label(
        ort(b * 0.5, h) - vec2(0., 20.),
        format!("{b:.3} × {h:.3} m · Seite {}", ["−n", "+n"][seite]),
        text,
    );
    label(
        ort(0.5 * b, 0.) + vec2(0., 30.),
        "x →    ·    z ↑".into(),
        text,
    );
    ui.small("Orange zeigt Zug, Blau Druck. Die Zahlen an den Randständern sind Kräfte in kN. Im GZG zeigen die Pfeile nur das Kräftepaar aus der Scheibenlast.");
}
