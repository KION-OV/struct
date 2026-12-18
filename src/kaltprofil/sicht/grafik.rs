use super::*;
const BLAU: Color32 = Color32::from_rgb(35, 144, 211);
const ORANGE: Color32 = Color32::from_rgb(218, 128, 26);
const GRUEN: Color32 = Color32::from_rgb(16, 157, 126);
pub(super) fn profil(ui: &mut Ui, g: &Geometrie, w: Option<&wirksam::Zustand>) {
    let (r, _) = ui.allocate_exact_size(vec2(ui.available_width().max(85.), 185.), Sense::hover());
    let p = ui.painter_at(r);
    let farbe = ui.visuals().text_color();
    let ymin = g.ys.min(g.vorzeichen * g.b).min(0.);
    let ymax = g.ys.max(g.vorzeichen * g.b).max(0.);
    let k =
        (((r.width() - 55.) as f64 / (ymax - ymin)).min((r.height() - 26.) as f64 / g.h)).max(0.01);
    let ort =
        |[y, z]: Ort| r.center() + vec2(((y - 0.5 * (ymax + ymin)) * k) as f32, (-z * k) as f32);
    let linie = |a: Ort, b: Ort| {
        p.line_segment(
            [ort(a), ort(b)],
            Stroke::new(1_f32, farbe.gamma_multiply(0.32)),
        );
    };
    linie([g.brutto.y, -g.h / 2.], [g.brutto.y, g.h / 2.]);
    linie([ymin, 0.], [ymax, 0.]);
    let blech = |f: &profil::Platte, a: f64, b: f64, d: f64, farbe| {
        let punkte = (0..=120)
            .map(|i| ort(f.ort(a + (b - a) * i as f64 / 120.)))
            .collect();
        p.add(egui::Shape::line(
            punkte,
            Stroke::new(((g.t * k).max(3.) * d) as f32, farbe),
        ));
    };
    for f in &g.teile {
        blech(
            f,
            0.,
            f.bp,
            1.,
            if w.is_some() {
                farbe.gamma_multiply(0.27)
            } else {
                BLAU
            },
        );
    }
    if let Some(z) = w {
        for b in &z.teile {
            for s in &b.streifen {
                blech(
                    g.platte(b.teil),
                    s.von,
                    s.bis,
                    s.faktor,
                    if s.faktor < 1. { ORANGE } else { BLAU },
                );
            }
        }
        let a = ort([z.q.y, z.q.z]);
        p.circle_stroke(a, 5., Stroke::new(1.7_f32, GRUEN));
    }
    p.circle_filled(ort([g.brutto.y, 0.]), 2.8, farbe);
    let s = ort([g.ys, 0.]);
    for a in [vec2(4., 4.), vec2(-4., 4.)] {
        p.line_segment([s - a, s + a], Stroke::new(1.5_f32, farbe));
    }
    p.text(
        s - vec2(0., 8.),
        Align2::CENTER_BOTTOM,
        "S",
        FontId::proportional(11.),
        farbe,
    );
    p.text(
        r.right_top() - vec2(5., -4.),
        Align2::RIGHT_TOP,
        "z ↑   y →",
        FontId::proportional(11.),
        farbe,
    );
    ui.small("Punkt am Bruttoschwerpunkt · S am Schubmittelpunkt");
    if w.is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.colored_label(BLAU, "Wirksam");
            ui.colored_label(ORANGE, "Dickenreduktion");
            ui.colored_label(GRUEN, "Wirksamer Schwerpunkt");
        });
    } else {
        ui.small(format!(
            "Kern {} mm · Bemessung {} mm · Abwicklung {} mm",
            fmt(g.t_cor),
            fmt(g.t),
            fmt(g.laenge)
        ));
        ui.small(format!(
            "FEM · A {} cm² · Iy {} cm⁴ · Iz {} cm⁴ · J {} cm⁴",
            fmt(g.fem[0] * 1e4),
            fmt(g.fem[1] * 1e8),
            fmt(g.fem[2] * 1e8),
            fmt(g.fem[3] * 1e8)
        ));
    }
}

pub(super) fn verlauf(
    ui: &mut Ui,
    titel: &str,
    werte: impl Iterator<Item = (f64, f64)>,
    grenze: Option<f64>,
) {
    let daten = werte
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .collect::<Vec<_>>();
    let Some(&(laenge, _)) = daten.last() else {
        return;
    };
    if laenge <= 0. {
        return;
    }
    let mut oben = grenze.unwrap_or(0.).max(0.);
    let mut unten = 0_f64;
    let mut max = (0_f64, 0_f64);
    for &(x, y) in &daten {
        oben = oben.max(y);
        unten = unten.min(y);
        if y.abs() > max.1.abs() {
            max = (x, y)
        }
    }
    if oben - unten < 1e-10 {
        oben = 1.
    }
    ui.strong(titel);
    let (r, antwort) =
        ui.allocate_exact_size(vec2(ui.available_width().max(100.), 135.), Sense::hover());
    let farbe = ui.visuals().text_color();
    let p = ui.painter_at(r);
    let a = r.shrink2(vec2(9., 19.));
    let ort = |x: f64, y: f64| {
        pos2(
            a.left() + a.width() * (x / laenge) as f32,
            a.top() + a.height() * ((oben - y) / (oben - unten)) as f32,
        )
    };
    for i in 0..=4 {
        let x = laenge * i as f64 / 4.;
        p.line_segment(
            [ort(x, unten), ort(x, oben)],
            Stroke::new(1_f32, farbe.gamma_multiply(0.15)),
        );
    }
    p.line_segment(
        [ort(0., 0.), ort(laenge, 0.)],
        Stroke::new(1_f32, farbe.gamma_multiply(0.45)),
    );
    if let Some(w) = grenze {
        p.line_segment([ort(0., w), ort(laenge, w)], Stroke::new(1.2_f32, ORANGE));
    }
    p.add(egui::Shape::line(
        daten.iter().map(|&(x, y)| ort(x, y)).collect(),
        Stroke::new(1.9_f32, BLAU),
    ));
    let markiert = antwort
        .hover_pos()
        .and_then(|pos| {
            let dist = |(x, y): &(f64, f64)| ort(*x, *y).distance_sq(pos);
            daten
                .iter()
                .min_by(|a, b| dist(a).total_cmp(&dist(b)))
                .copied()
        })
        .unwrap_or(max);
    let m = ort(markiert.0, markiert.1);
    p.circle_filled(m, 3., BLAU);
    for (pt, ecke, text) in [
        (r.left_top(), Align2::LEFT_TOP, fmt(oben)),
        (r.left_bottom(), Align2::LEFT_BOTTOM, fmt(unten)),
        (
            r.right_bottom(),
            Align2::RIGHT_BOTTOM,
            format!("{} m", fmt(laenge)),
        ),
        (
            r.right_top(),
            Align2::RIGHT_TOP,
            format!("{} bei {} m", fmt(markiert.1), fmt(markiert.0)),
        ),
    ] {
        p.text(pt, ecke, text, FontId::proportional(11.), farbe);
    }
}
