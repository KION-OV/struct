//! Maßstäbliche Anschlussansicht und Dickenaufbau. Der Stab ist rechts gekürzt.
use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Stroke, StrokeKind};
use nachweis::Fallwert;

pub(super) fn zeichnen(
    ui: &mut egui::Ui,
    v: &Eingabe,
    b: &Bild,
    a: Option<&Fallwert>,
    wahl: &mut usize,
) {
    let w = ui.available_width().clamp(152., 840.);
    let h = (w * 0.68).clamp(170., 350.);
    let (antwort, p) = ui.allocate_painter(vec2(w, h + 63.), egui::Sense::click());
    let r = antwort.rect;
    let farbe = ui.visuals().text_color();
    let akzent = ui.visuals().hyperlink_color;
    let fehler = ui.visuals().error_fg_color;
    let holz = Color32::from_rgba_unmultiplied(201, 150, 79, 75);
    let stahl = Color32::from_rgba_unmultiplied(108, 150, 195, 130);
    let punkt = |p: [f64; 2]| pos2(p[0] as f32, p[1] as f32);
    let x = b
        .haupt
        .punkte_mm
        .iter()
        .map(|x| x[0])
        .fold(b.achse_mm[0], f64::max);
    let l = (x + 0.25 * b.haupt.h_mm).min(b.haupt.l_mm);
    let s = (((w - 34.) as f64 / l).min((h - 45.) as f64 / b.haupt.h_mm)) as f32;
    let breite = l as f32 * s;
    let hoehe = b.haupt.h_mm as f32 * s;
    let ecke = pos2(r.center().x - breite / 2., r.top() + h / 2. + hoehe / 2.);
    let lokal = |q: [f64; 2]| {
        let z = punkt(q);
        ecke + vec2(z.x * s, -z.y * s)
    };
    let kontur = Rect::from_two_pos(ecke, lokal([l, b.haupt.h_mm]));
    p.rect_filled(kontur, 1., holz);
    p.rect_stroke(kontur, 1., Stroke::new(1.2_f32, farbe), StrokeKind::Inside);
    let y = lokal(b.achse_mm);
    p.line_segment(
        [pos2(kontur.left(), y.y), pos2(kontur.right(), y.y)],
        Stroke::new(1.0_f32, farbe.gamma_multiply(0.35)),
    );
    p.line_segment(
        [
            pos2(y.x, kontur.top() - 4.),
            pos2(y.x, kontur.bottom() + 4.),
        ],
        Stroke::new(1.0_f32, akzent),
    );
    p.rect_stroke(
        Rect::from_center_size(y, vec2(8., 8.)),
        0.,
        Stroke::new(1.0_f32, akzent),
        StrokeKind::Inside,
    );
    let font = FontId::proportional(11.);
    p.text(
        pos2(r.center().x, r.top() + 2.),
        Align2::CENTER_TOP,
        format!("{:?}  ·  ↑ v   {:.0} mm    u →", v.ende, b.haupt.h_mm),
        font.clone(),
        farbe,
    );
    let q = lokal(b.schwerpunkt_mm);
    let d = if gueltig(v.stift.d, 1., 100.) {
        v.stift.d as f32 * s * 0.5
    } else {
        2.
    };
    let radius = d.max(2.5);
    let fmax = a.map_or(0., |k| {
        k.stifte
            .iter()
            .map(|x| x.kraft_kn[0].hypot(x.kraft_kn[1]))
            .fold(0., f64::max)
    });
    let klick = antwort.interact_pointer_pos().filter(|_| antwort.clicked());
    let mut dist = f32::INFINITY;
    for (i, &xy) in b.haupt.punkte_mm.iter().enumerate() {
        let z = lokal(xy);
        let st = a.and_then(|k| k.stifte.get(i));
        let c = if st.is_some_and(|p| p.eta > 1.) {
            fehler
        } else if *wahl == i {
            akzent
        } else {
            farbe
        };
        if let Some(k) = klick {
            let d = k.distance(z);
            if d < dist && d < radius + 9. {
                *wahl = i;
                dist = d;
            }
        }
        p.circle_filled(z, radius, c);
        if *wahl == i {
            p.circle_stroke(z, radius + 2.5, Stroke::new(1.3_f32, akzent));
        }
        if b.haupt.punkte_mm.len() <= 25 {
            p.text(
                z + vec2(0., -radius - 2.),
                Align2::CENTER_BOTTOM,
                format!("{}", i + 1),
                font.clone(),
                farbe,
            );
        }
        if let Some(st) = st.filter(|_| fmax > EPS) {
            let t = punkt(st.kraft_kn);
            let dir = vec2(t.x, -t.y) * (16. / fmax as f32);
            if dir.length() > 1. {
                p.arrow(z, dir, Stroke::new(1.5_f32, c))
            }
        }
    }
    p.line_segment(
        [q - vec2(5., 5.), q + vec2(5., 5.)],
        Stroke::new(1.8_f32, farbe),
    );
    p.line_segment(
        [q - vec2(5., -5.), q + vec2(5., -5.)],
        Stroke::new(1.8_f32, farbe),
    );
    p.text(
        pos2(r.center().x, r.top() + h - 8.),
        Align2::CENTER_CENTER,
        format!(
            "×  S ({:.1} / {:.1}) mm",
            b.schwerpunkt_mm[0], b.schwerpunkt_mm[1]
        ),
        font.clone(),
        farbe,
    );
    let t = v.lasche.t_mm;
    let dick = b.haupt.t_mm;
    let schicht = if v.aufbau.holz() { holz } else { stahl };
    if gueltig(t, 0.1, 5000.) && v.aufbau != Aufbau::Offen {
        let stapel = match v.aufbau {
            Aufbau::BlechInnen => vec![(dick, holz), (v.lasche.schlitz_mm, stahl), (dick, holz)],
            Aufbau::HolzZwei | Aufbau::BlechAussen => {
                vec![(t, schicht), (dick, holz), (t, schicht)]
            }
            _ => vec![(dick, holz), (t, schicht)],
        };
        let summe = stapel.iter().map(|x| x.0).sum::<f64>();
        let mut links = r.left() + 22.;
        let mitte = r.bottom() - 36.;
        for (t, c) in stapel {
            let rechts = links + (t / summe) as f32 * (w - 44.);
            let rect = Rect::from_min_max(pos2(links, mitte - 11.), pos2(rechts, mitte + 11.));
            p.rect_filled(rect, 1., c);
            p.rect_stroke(rect, 1., Stroke::new(1.0_f32, farbe), StrokeKind::Inside);
            links = rechts;
        }
        let x = if v.stift.art == Mittel::Schraube
            && gueltig(v.stift.schraube.eindringung_mm, 0., dick)
        {
            (w - 44.) * ((dick - v.stift.schraube.eindringung_mm) / summe) as f32
        } else {
            -4.
        };
        p.line_segment(
            [
                pos2(r.left() + 22. + x, mitte),
                pos2(r.right() - 18., mitte),
            ],
            Stroke::new(3.0_f32, akzent),
        );
        p.text(
            pos2(r.center().x, r.bottom() - 3.),
            Align2::CENTER_BOTTOM,
            format!("Dickenaufbau {:.1} mm   ·   +w →", summe),
            font,
            farbe,
        );
    }
    ui.small("□ Achspunkt · × Schwerpunkt · Stift anklicken, um Einzelwerte zu sehen. Pfeile zeigen die Kraft am Holz.");
    if let Some(l) = &b.lasche {
        ui.small(format!(
            "Lasche {:.0} × {:.0} × {:.0} mm · Faserrichtung {:.1}°",
            l.l_mm, l.h_mm, l.t_mm, l.grad
        ));
    }
}
