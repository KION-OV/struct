//! Längsschnitt mit maßstäblichen Detailausschnitten.
use super::*;
use eframe::egui::{
    self, pos2, vec2, Align2, Color32, FontId, Rect, Shape, Stroke, StrokeKind, Ui,
};
pub(super) fn zeichnen(ui: &mut Ui, b: &Basis, v: &Stab, auswahl: &mut usize) {
    let anfang = -v.ueberstand_mm[0];
    let ende = b.l + v.ueberstand_mm[1];
    let mut teile = vec![("Ganzer Träger".to_owned(), [anfang, ende])];
    for (i, k) in v.enden.iter().enumerate() {
        if let Some(k) = k {
            if let Ok(p) = k.lager(b, i) {
                let e = k.ende(b, p, i);
                teile.push((
                    format!("Ausklinkung {}", um(i == 0, "A", "B")),
                    if i == 0 {
                        [anfang, e + b.h]
                    } else {
                        [e - b.h, ende]
                    },
                ));
            }
        }
    }
    for (i, h) in v.oeffnungen.iter().enumerate() {
        let [l, r] = h.rand();
        teile.push((format!("Öffnung {}", i + 1), [l - b.h, r + b.h]));
    }
    for (i, q) in v.quer.iter().enumerate() {
        let [l, r] = q.bereich();
        teile.push((format!("Queranschluss {}", i + 1), [l - b.h, r + b.h]));
    }
    *auswahl = (*auswahl).min(teile.len() - 1);
    egui::ComboBox::from_id_salt("detailansicht")
        .selected_text(&teile[*auswahl].0)
        .show_ui(ui, |ui| {
            for (i, (name, _)) in teile.iter().enumerate() {
                ui.selectable_value(auswahl, i, name);
            }
        });
    let [l, r] = teile[*auswahl].1;
    let (l, r) = (l.max(anfang), r.min(ende));
    if r <= l || !r.is_finite() || !l.is_finite() {
        return;
    }
    let w = ui.available_width().clamp(170., 900.);
    let h = ((w as f64 - 38.) * b.h / (r - l) + 86.).clamp(139., 314.) as f32;
    let (a, p) = ui.allocate_painter(vec2(w, h), egui::Sense::hover());
    let sk = (((w - 36.) as f64 / (r - l)).min((h - 76.) as f64 / b.h)) as f32;
    let mitte = a.rect.center();
    let pos = |x: f64, z: f64| {
        pos2(
            mitte.x + (x - 0.5 * (l + r)) as f32 * sk,
            mitte.y - (z - 0.5 * b.h) as f32 * sk,
        )
    };
    let rect = |x: f64, y: f64, z: f64, w: f64| Rect::from_two_pos(pos(x, z), pos(y, w));
    let f = ui.visuals().text_color();
    let holz = Color32::from_rgb(225, 183, 117);
    let stahl = Color32::from_rgb(33, 110, 163);
    let last = Color32::from_rgb(203, 86, 40);
    let bg = ui.visuals().panel_fill;
    let linie = Stroke::new(1.0_f32, f);
    let font = FontId::proportional(11.);
    p.rect_filled(a.rect, 0., bg);
    p.rect_filled(rect(anfang, ende, 0., b.h), 0., holz);
    let verst = |vs: &Verstaerkung, kante: f64, richtung: f64, z: f64, h: f64| {
        if vs.innen() {
            let x = kante + richtung * vs.a1c_mm;
            p.line_segment(
                [pos(x, 0.), pos(x, b.h)],
                Stroke::new((vs.dr_mm as f32 * sk).max(1.6), stahl),
            );
        } else if vs.aktiv() {
            let a = rect(kante, kante + richtung * vs.lr_mm, z, h);
            p.rect_filled(a, 0., stahl.gamma_multiply(0.38));
            p.rect_stroke(a, 0., Stroke::new(1.0_f32, stahl), StrokeKind::Inside);
        }
    };
    for (i, k) in v.enden.iter().enumerate() {
        if let Some(k) = k {
            if let Ok(lager) = k.lager(b, i) {
                let x = k.ecke(lager, i);
                let y = k.ende(b, lager, i);
                let a = if i == 0 { anfang } else { ende };
                let (z0, z1) = if lager.von_unten != k.gegenseite {
                    (0., b.h - k.hef_mm)
                } else {
                    (b.h, k.hef_mm)
                };
                let punkte = vec![pos(a, z0), pos(a, z1), pos(x, z1), pos(y, z0)];
                p.add(Shape::convex_polygon(punkte, bg, Stroke::NONE));
                verst(&k.verstaerkung, x, if i == 0 { 1. } else { -1. }, 0., b.h);
            }
        }
    }
    for lager in &b.auflager {
        let x = lager.x_mm;
        let mut z = if lager.von_unten { 0. } else { b.h };
        for k in v
            .enden
            .iter()
            .flatten()
            .filter(|k| k.kontakt == lager.name && !k.gegenseite)
        {
            z = if lager.von_unten {
                b.h - k.hef_mm
            } else {
                k.hef_mm
            };
        }
        let u = if lager.von_unten { 1. } else { -1. };
        let station = pos(x, z);
        let rand = 0.5 * lager.laenge_mm;
        p.line_segment(
            [pos(x - rand, z), pos(x + rand, z)],
            Stroke::new(2.0_f32, f),
        );
        p.add(Shape::convex_polygon(
            vec![
                station,
                station + vec2(-7., 10. * u),
                station + vec2(7., 10. * u),
            ],
            f,
            Stroke::NONE,
        ));
        p.text(
            station + vec2(0., 20. * u),
            Align2::CENTER_CENTER,
            &lager.name,
            font.clone(),
            f,
        );
    }
    for (i, h) in v.oeffnungen.iter().enumerate() {
        let [x, y] = h.rand();
        let z = h.unten_mm;
        let t = z + h.hd_mm;
        let zusatz = if h.verstaerkung.art == Art::Extern {
            b.h
        } else {
            h.verstaerkung.h1_mm
        };
        for (k, s) in [(x, -1.), (y, 1.)] {
            verst(
                &h.verstaerkung,
                k,
                s,
                (z - zusatz).max(0.),
                (t + zusatz).min(b.h),
            )
        }
        if h.verstaerkung.art == Art::Platte {
            for (za, zb) in [(z - zusatz, z), (t, t + zusatz)] {
                p.rect_filled(rect(x, y, za, zb), 0., stahl.gamma_multiply(0.38));
            }
        }
        let m = (x + y) / 2.;
        if h.form == Form::Rund {
            p.circle(pos(m, (z + t) / 2.), 0.5 * h.hd_mm as f32 * sk, bg, linie);
        } else {
            let radius = (h.radius_mm as f32 * sk).round().clamp(0., 255.) as u8;
            p.rect(rect(x, y, z, t), radius, bg, linie, StrokeKind::Inside);
        }
        p.text(
            pos(m, b.h) + vec2(0., -13.),
            Align2::CENTER_CENTER,
            format!("D{}", i + 1),
            font.clone(),
            f,
        );
    }
    for (i, q) in v.quer.iter().enumerate() {
        let x = q.station_m * 1000.;
        let halbe = q.breite_mm * 0.5;
        let (z, h, u) = if q.nach_oben {
            (b.h, b.h - q.he_mm, -1.)
        } else {
            (0., q.he_mm, 1.)
        };
        p.rect_filled(
            rect(x - halbe, x + halbe, z, h),
            0.,
            last.gamma_multiply(0.70),
        );
        for s in [-1., 1.] {
            verst(&q.verstaerkung, x + halbe * s, s, 0., b.h)
        }
        p.arrow(pos(x, z), vec2(0., 17. * u), Stroke::new(1.7_f32, last));
        p.text(
            pos(x, z) + vec2(0., 27. * u),
            Align2::CENTER_CENTER,
            format!("Q{}", i + 1),
            font.clone(),
            f,
        );
    }
    for (x, name) in [(0., "A"), (b.l, "B")] {
        p.text(
            pos(x, b.h / 2.) + vec2(if x == 0. { -9. } else { 9. }, 0.),
            Align2::CENTER_CENTER,
            name,
            font.clone(),
            f,
        );
    }
    ui.small("D · Durchbruch    Q · Queranschluss    Blau · Verstärkung    +z oben");
}
