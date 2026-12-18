//! Eigenformen im Grundriss und maßgebende Lastpositionen.
use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Stroke, Ui};
pub(super) fn zeichnen(ui: &mut Ui, g: &Ergebnis, index: &mut usize, global: bool, m: &Netz) {
    let d = if global {
        &g.fem
    } else {
        g.feld.as_ref().map_or(&g.fem, |a| &a.antwort)
    };
    ui.strong(&d.verfahren);
    ui.label(format!(
        "f₁ = {:.3} Hz · {} Moden bis 40 Hz",
        d.frequenz_hz, d.anzahl_bis_40
    ));
    let p = &d.punktlast_mm_kn;
    let v = &d.impuls_m_ns2;
    ui.label(format!("Punktlast · {:.4} mm/kN · {}", p.wert, p.bezug));
    ui.label(format!("Impuls · {:.6} m/(Ns²) · {}", v.wert, v.bezug));
    *index = (*index).min(d.moden.len() - 1);
    egui::ComboBox::from_id_salt(("schwingform", global))
        .selected_text(format!(
            "Eigenform {} · {:.3} Hz",
            *index + 1,
            d.moden[*index].hz
        ))
        .show_ui(ui, |ui| {
            for (i, u) in d.moden.iter().enumerate() {
                ui.selectable_value(index, i, format!("{} · {:.3} Hz", i + 1, u.hz));
            }
        });
    let mode = &d.moden[*index];
    let a = &g.balken[0];
    let [ex, ey, _] = crate::stabschnitt::achsen(minus(a.ende, a.anfang));
    let xy = |x: Punkt| {
        let v = minus(x, a.anfang);
        [skalar(v, ex), skalar(v, ey)]
    };
    let mut lo = [0_f64; 2];
    let mut hi = [0_f64; 2];
    for ort in g
        .balken
        .iter()
        .flat_map(|u| [u.anfang, u.ende])
        .chain([p.ort, v.ort])
    {
        let q = xy(ort);
        for i in 0..2 {
            lo[i] = lo[i].min(q[i]);
            hi[i] = hi[i].max(q[i])
        }
    }
    if let Some(q) = &g.feld {
        lo[1] = lo[1].min(-q.abstand_m / 2.);
        hi[1] = hi[1].max(q.breite_m - q.abstand_m / 2.)
    }
    let w = ui.available_width().clamp(170., 820.);
    let h = ((w - 36.) as f64 * (hi[1] - lo[1]) / (hi[0] - lo[0]) + 58.).clamp(130., 360.) as f32;
    let (a, t) = ui.allocate_painter(vec2(w, h), egui::Sense::hover());
    let farbe = ui.visuals().text_color();
    let sk = ((w - 42.) as f64 / (hi[0] - lo[0])).min((h - 46.) as f64 / (hi[1] - lo[1]).max(0.01));
    let pos = |x: Punkt| {
        let [x, y] = xy(x);
        a.rect.center()
            + vec2(
                ((x - (lo[0] + hi[0]) / 2.) * sk) as f32,
                (-(y - (lo[1] + hi[1]) / 2.) * sk) as f32,
            )
    };
    let blau = Color32::from_rgb(39, 134, 208);
    let rot = Color32::from_rgb(217, 101, 47);
    for balken in &g.balken {
        let l = pos(balken.anfang);
        let r = pos(balken.ende);
        t.line_segment([l, r], Stroke::new(1.5_f32, farbe.gamma_multiply(0.45)));
        t.circle_filled(l, 2., farbe);
        t.circle_filled(r, 2., farbe);
    }
    let mut hoch = 0_f64;
    let mut punkte = vec![];
    if d.punkte_je_balken > 0 {
        for (x, q) in d.ortsliste.iter().zip(&mode.knoten) {
            punkte.push((pos(*x), *q));
            hoch = hoch.max(q.abs())
        }
    } else {
        for &i in g.balken.iter().flat_map(|a| &a.knoten) {
            let ort = m.punkte[i];
            if let Ok(j) = d.knoten_ids.binary_search(&i) {
                let z = mode.knoten[j];
                hoch = hoch.max(z.abs());
                punkte.push((pos(ort), z));
            }
        }
    }
    for (x, z) in punkte {
        let u = (z.abs() / hoch.max(1e-14)) as f32;
        t.circle_filled(
            x,
            1. + 3. * u,
            if z >= 0. { blau } else { rot }.gamma_multiply(0.2 + 0.8 * u),
        );
    }
    for (punkt, name, dy) in [(p.ort, "F", 15_f32), (v.ort, "I", -15_f32)] {
        let ort = pos(punkt);
        t.circle_stroke(ort, 6., Stroke::new(1.3_f32, farbe));
        t.text(
            pos2(ort.x, ort.y + dy),
            Align2::CENTER_CENTER,
            name,
            FontId::proportional(11.),
            farbe,
        );
    }
    ui.small("Grundriss · Blau und Orange zeigen das Vorzeichen der Eigenform. F bezeichnet die Punktlast, I den Impuls.");
    ui.small(format!(
        "Vertikal wirksame Modalmasse {:.2} kg · Eigenrest {:.2e} · Orthogonalitätsfehler {:.2e}",
        mode.effektive_masse_kg, d.gleichgewicht, d.orthogonalitaet
    ));
}
