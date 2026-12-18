//! Maßstäbliche Draufsicht in u/v. Klick auf Schraube oder Naht öffnet
//! den zugehörigen Satz von Nachweisgrößen.
use super::{Ebene, Eingabe, Fall, Profil};
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, StrokeKind, Ui};

#[derive(Default, Copy, Clone, PartialEq)]
pub(super) enum Wahl {
    #[default]
    Automatisch,
    Schraube(usize),
    Naht(usize),
}
fn mass(x: f64) -> String {
    format!("{x:.1}").replace('.', ",")
}

pub(super) fn zeichnen(
    ui: &mut Ui,
    v: &Eingabe,
    q: Option<&Profil>,
    fall: Option<&Fall>,
    wahl: &mut Wahl,
) {
    let schrauben = v.art.schrauben();
    let naehte = v.art.naehte();
    let platten = &v.bleche[..if schrauben { 2 } else { 1 }];
    if platten.iter().any(|b| {
        b.b_mm <= 0.
            || b.h_mm <= 0.
            || b.b_mm > 1e4
            || b.h_mm > 1e4
            || b.versatz_mm.iter().any(|x| x.abs() > 1e4)
    }) {
        return;
    }
    let mut lo = [0_f64; 2];
    let mut hi = [0_f64; 2];
    for b in platten {
        for j in 0..2 {
            let d = [b.b_mm, b.h_mm][j] * 0.5;
            lo[j] = lo[j].min(b.versatz_mm[j] - d);
            hi[j] = hi[j].max(b.versatz_mm[j] + d);
        }
    }
    let breite = ui.available_width().clamp(155., 840.);
    let hoehe = (breite * 0.78).clamp(215., 445.);
    let (a, p) = ui.allocate_painter(vec2(breite, hoehe), Sense::click());
    let rect = a.rect;
    let s = ((breite - 72.) as f64 / (hi[0] - lo[0])).min((hoehe - 68.) as f64 / (hi[1] - lo[1]));
    if !s.is_finite() || !(1e-5..=100.).contains(&s) {
        return;
    }
    let z = rect.center() + vec2(-7., -4.);
    let xy = |x: f64, y: f64| {
        z + vec2(
            ((x - (lo[0] + hi[0]) * 0.5) * s) as f32,
            ((-y + (lo[1] + hi[1]) * 0.5) * s) as f32,
        )
    };
    let farbe = ui.visuals().text_color();
    let akzent = ui.visuals().hyperlink_color;
    let hell = farbe.gamma_multiply(0.38);
    let label = FontId::proportional(11.);
    let krit = ui.visuals().error_fg_color;
    let naht = Color32::from_rgb(211, 137, 47);
    let mut klick = a.interact_pointer_pos().filter(|_| a.clicked());
    let punkt = |p: [f64; 2]| xy(p[0], p[1]);
    for (i, b) in platten.iter().enumerate().rev() {
        let [u, w] = b.versatz_mm;
        let r = Rect::from_center_size(xy(u, w), vec2((b.b_mm * s) as f32, (b.h_mm * s) as f32));
        let f = if i == 0 { akzent } else { farbe };
        p.rect_filled(r, 0., f.gamma_multiply(0.09));
        p.rect_stroke(r, 0., Stroke::new(1.3_f32, f), StrokeKind::Inside);
    }
    let b = &platten[0];
    let [u, w] = b.versatz_mm;
    let oben = xy(u - b.b_mm * 0.5, hi[1]) - vec2(0., 13.);
    let rechts = xy(u + b.b_mm * 0.5, hi[1]) - vec2(0., 13.);
    let masslinie = Stroke::new(1.0_f32, hell);
    p.line_segment([oben, rechts], masslinie);
    for o in [oben, rechts] {
        p.line_segment([o - vec2(0., 4.), o + vec2(0., 4.)], masslinie);
    }
    p.text(
        oben.lerp(rechts, 0.5) - vec2(0., 2.),
        Align2::CENTER_BOTTOM,
        format!("{} mm", mass(b.b_mm)),
        label.clone(),
        farbe,
    );
    let r1 = xy(hi[0], w - b.h_mm / 2.) + vec2(7., 0.);
    let r2 = xy(hi[0], w + b.h_mm / 2.) + vec2(7., 0.);
    p.line_segment([r1, r2], masslinie);
    for h in [r1, r2] {
        p.line_segment([h - vec2(4., 0.), h + vec2(4., 0.)], masslinie);
    }
    p.text(
        r1.lerp(r2, 0.5) + vec2(3., 0.),
        Align2::LEFT_CENTER,
        mass(b.h_mm),
        label.clone(),
        farbe,
    );
    if let Some(q) = q.filter(|_| naehte && v.ebene == Ebene::YZ) {
        let mitte = xy(v.hebel_mm[0], v.hebel_mm[1]);
        let boxen = |b: f64, h: f64, offset: f64| {
            let r = Rect::from_center_size(
                mitte - vec2(0., (offset * s) as f32),
                vec2((b * s) as f32, (h * s) as f32),
            );
            p.rect_filled(r, 0., farbe.gamma_multiply(0.18));
            p.rect_stroke(r, 0., masslinie, StrokeKind::Inside);
        };
        if q.i_profil {
            for sign in [1., -1.] {
                boxen(q.b_mm, q.gurt_mm, sign * (q.h_mm - q.gurt_mm) / 2.);
            }
            boxen(q.steg_mm, q.h_mm - 2. * q.gurt_mm, 0.);
        } else if q.hohl {
            let r = Rect::from_center_size(mitte, vec2((q.b_mm * s) as f32, (q.h_mm * s) as f32));
            p.rect_stroke(
                r,
                0.,
                Stroke::new((q.steg_mm * s) as f32, hell),
                StrokeKind::Inside,
            );
        } else {
            boxen(q.b_mm, q.h_mm, 0.);
        }
    }
    p.line_segment([xy(lo[0], 0.), xy(hi[0], 0.)], masslinie);
    p.line_segment([xy(0., lo[1]), xy(0., hi[1])], masslinie);
    if naehte {
        for (i, n) in v.naehte.linien.iter().take(64).enumerate() {
            if n.von.iter().chain(&n.bis).any(|x| x.abs() > 1e4) {
                continue;
            }
            let (a, b) = (punkt(n.von), punkt(n.bis));
            let l = b - a;
            if l.length() < 0.1 {
                continue;
            }
            let e = l.normalized();
            let links = if n.links { 1. } else { -1. };
            let quer = vec2(e.y, -e.x) * links;
            let mitte = a.lerp(b, 0.5);
            let grad = fall
                .and_then(|f| f.naht.as_ref())
                .and_then(|f| f.endpunkte.get(i * 2..i * 2 + 2))
                .map_or(0., |pair| pair[0].ausnutzung.max(pair[1].ausnutzung));
            let farbe = if grad > 1. {
                krit
            } else if *wahl == Wahl::Naht(i) {
                akzent
            } else {
                naht
            };
            let dicke = (n.a_mm * s).clamp(1.5, 12.) as f32;
            let abzug = if n.volle_enden {
                0.
            } else {
                (n.a_mm * s).clamp(0., l.length() as f64 * 0.5) as f32
            };
            let r = quer * dicke * 0.5;
            p.line_segment([a, b], Stroke::new(1.0_f32, hell));
            p.line_segment(
                [a + r + e * abzug, b + r - e * abzug],
                Stroke::new(dicke, farbe),
            );
            if l.length() > 17. {
                p.text(
                    mitte + quer * (dicke + 7.),
                    Align2::CENTER_CENTER,
                    format!("N{}", i + 1),
                    label.clone(),
                    farbe,
                );
            }
            if klick.is_some_and(|x| {
                let d = x - a;
                d.dot(quer).abs() < 9. && d.dot(e) >= 0. && d.dot(e) <= l.length()
            }) {
                *wahl = Wahl::Naht(i);
                klick = None;
            }
        }
    }
    let d = &v.schrauben;
    if schrauben && d.raster_ok() {
        let daten = fall.and_then(|f| f.schrauben.as_ref());
        let max = daten.map_or(0., |f| {
            f.punkte.iter().map(|x| x.abscherung_kn).fold(0., f64::max)
        });
        for j in 0..d.anzahl[1] {
            for i in 0..d.anzahl[0] {
                let nummer = j * d.anzahl[0] + i;
                let ort = punkt(d.punkt(i, j));
                let radius = (s * d.d0_mm / 2.).clamp(2., 40.) as f32;
                let wert = daten.and_then(|f| f.punkte.get(nummer));
                let rand = if wert.is_some_and(|x| x.ausnutzung > 1.) {
                    krit
                } else {
                    farbe
                };
                p.circle_filled(ort, radius, ui.visuals().panel_fill);
                p.circle_stroke(ort, radius, Stroke::new(1.4_f32, rand));
                if *wahl == Wahl::Schraube(nummer) {
                    p.circle_stroke(ort, radius + 3., Stroke::new(2.0_f32, akzent));
                }
                if radius > 6. {
                    p.text(
                        ort,
                        Align2::CENTER_CENTER,
                        (nummer + 1).to_string(),
                        label.clone(),
                        rand,
                    );
                }
                if let Some(wert) = wert.filter(|x| max > 1e-7 && x.abscherung_kn > 1e-7) {
                    let [u, w, _] = wert.kraft_kn;
                    let a = vec2((u / max) as f32, (-w / max) as f32);
                    p.arrow(
                        ort + a.normalized() * radius,
                        21. * a,
                        Stroke::new(1.45_f32, akzent),
                    );
                }
                if klick.is_some_and(|x| x.distance(ort) < radius.max(9.) + 2.) {
                    *wahl = Wahl::Schraube(nummer);
                    klick = None;
                }
            }
        }
    }
    let last = xy(v.hebel_mm[0], v.hebel_mm[1]);
    p.circle_stroke(last, 3., Stroke::new(1.3_f32, akzent));
    let achse = pos2(rect.left() + 12., rect.bottom() - 13.);
    for (dir, name) in [(vec2(22., 0.), "u"), (vec2(0., -22.), "v")] {
        p.arrow(achse, dir, Stroke::new(1.2_f32, farbe));
        p.text(
            achse + 1.35 * dir,
            Align2::CENTER_CENTER,
            name,
            label.clone(),
            farbe,
        );
    }
    let [u, vv, w] = v.achsen();
    p.text(
        rect.center_bottom() - vec2(0., 4.),
        Align2::CENTER_BOTTOM,
        format!("u = {u}   v = {vv}   w = {w}"),
        label,
        farbe,
    );
    ui.small("Ansicht in der Anschlussebene. Profilradien sind vereinfacht dargestellt. Schraube oder Naht für Einzelwerte anklicken.");
    ui.horizontal_wrapped(|ui| {
        for (i, b) in platten.iter().enumerate() {
            ui.small(format!(
                "Blech {} · {} × {} × {} mm",
                i + 1,
                mass(b.b_mm),
                mass(b.h_mm),
                mass(b.t_mm)
            ));
        }
        if schrauben {
            ui.small(format!(
                "{} × {} Schrauben · Ø {} mm · d₀ {} mm",
                d.anzahl[0],
                d.anzahl[1],
                mass(d.d_mm),
                mass(d.d0_mm)
            ));
        }
        if naehte {
            ui.colored_label(naht, "N = Kehlnaht");
        }
    });
}
