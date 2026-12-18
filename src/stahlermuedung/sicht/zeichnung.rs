use super::*;
use egui::{pos2, vec2, Align2, Color32, FontId, Painter, Pos2, Rect, Sense, Stroke};

pub(super) fn profil(ui: &mut Ui, q: &Brandprofil, d: &mut Detail) {
    let text = ui.visuals().text_color();
    let bg = ui.visuals().panel_fill;
    let linie = ui.visuals().hyperlink_color;
    let ort = ui.visuals().warn_fg_color;
    let (a, p) = ui.allocate_painter(
        vec2(ui.available_width().clamp(125., 550.), 185.),
        Sense::click(),
    );
    let c = a.rect.center();
    let m = ((a.rect.width() - 44.) / q.b_mm as f32).min(151. / q.h_mm as f32);
    let xy = |y: f64, z: f64| c + vec2(y as f32, -(z as f32)) * m;
    let b = q.b_mm / 2.;
    let h = q.h_mm / 2.;
    let t = q.steg_mm;
    let f = q.gurt_mm;
    let r = q.radius_mm;
    let farbe = linie.gamma_multiply(0.65);
    let rechteck = |y: f64, z: f64, b: f64, h: f64, r: f64, f: Color32| {
        p.rect_filled(
            Rect::from_two_pos(xy(y, z), xy(b, h)),
            (m * r as f32).round() as u8,
            f,
        );
    };
    if q.i_profil {
        rechteck(-b, h - f, b, h, 0., farbe);
        rechteck(-b, -h, b, -h + f, 0., farbe);
        rechteck(-t / 2., -h + f, t / 2., h - f, 0., farbe);
        if r > 0. {
            for i in [-1., 1.] {
                for j in [-1., 1.] {
                    let y = t / 2. + r;
                    let z = h - f - r;
                    rechteck(i * t / 2., j * (h - f), i * y, j * z, 0., farbe);
                    p.circle_filled(xy(y * i, z * j), m * r as f32, bg);
                }
            }
        }
    } else if q.rund {
        p.circle_filled(c, b as f32 * m, farbe);
        p.circle_filled(c, (b - t) as f32 * m, bg);
    } else {
        rechteck(-b, -h, b, h, r, farbe);
        if q.hohl {
            rechteck(-b + t, -h + t, b - t, h - t, q.innenradius_mm, bg)
        }
    }
    for (x, label) in [
        (xy(b + 6. / m as f64, 0.), "y"),
        (xy(0., h + 6. / m as f64), "z"),
    ] {
        p.line_segment([c, x], Stroke::new(0.8_f32, text));
        p.text(
            x,
            Align2::CENTER_CENTER,
            label,
            FontId::proportional(11.),
            text,
        );
    }
    if a.clicked() {
        if let Some(x) = a.interact_pointer_pos() {
            d.y_mm = (((x.x - c.x) / m * 10.).round() / 10.) as f64;
            d.z_mm = (((c.y - x.y) / m * 10.).round() / 10.) as f64;
        }
    }
    let punkt = xy(d.y_mm, d.z_mm);
    if a.rect.contains(punkt) {
        p.circle_filled(punkt, 4., ort);
        p.circle_stroke(punkt, 5.5, Stroke::new(1.0_f32, text));
    }
    ui.small(format!(
        "{} · Prüfort im Schnitt anklicken oder in mm eingeben.",
        q.form
    ));
}

fn achsen(ui: &mut Ui, sinn: Sense) -> (egui::Response, Painter, Rect, Color32, Color32, Color32) {
    let text = ui.visuals().text_color();
    let blau = ui.visuals().hyperlink_color;
    let gelb = ui.visuals().warn_fg_color;
    let (a, p) = ui.allocate_painter(vec2(ui.available_width().clamp(160., 770.), 202.), sinn);
    let r = Rect::from_min_max(a.rect.min + vec2(48., 12.), a.rect.max - vec2(11., 25.));
    (a, p, r, text, blau, gelb)
}

pub(super) fn verlauf(ui: &mut Ui, p: &Programm, r: &Verlauf, wahl: &mut usize) {
    ui.strong("Gleichzeitige Spannungen [MPa]");
    let (a, maler, f, text, blau, gelb) = achsen(ui, Sense::click_and_drag());
    let n = r.punkte.len();
    let min = r.betrieb_min[0].min(r.betrieb_min[1]).min(0.);
    let max = r.betrieb_max[0].max(r.betrieb_max[1]).max(0.).max(min + 1.);
    let dy = (max - min).max(0.01);
    let ort = |i: usize, x: f64| {
        pos2(
            f.left() + f.width() * i as f32 / (n - 1).max(1) as f32,
            f.bottom() - f.height() * ((x - min) / dy) as f32,
        )
    };
    let font = FontId::proportional(10.);
    for i in 0..=4 {
        let v = min + dy * i as f64 / 4.;
        let a = ort(0, v);
        maler.line_segment(
            [a, ort(n - 1, v)],
            Stroke::new(0.55_f32, text.gamma_multiply(0.35)),
        );
        maler.text(
            a - vec2(5., 0.),
            Align2::RIGHT_CENTER,
            format!("{v:.1}"),
            font.clone(),
            text,
        );
    }
    maler.line_segment([ort(0, 0.), ort(n - 1, 0.)], Stroke::new(0.85_f32, text));
    *wahl = (*wahl).min(n - 1);
    if let Some(pt) = a.interact_pointer_pos() {
        *wahl = (((pt.x - f.left()) / f.width()).clamp(0., 1.) * (n - 1) as f32).round() as usize;
    }
    let x = ort(*wahl, min).x;
    maler.line_segment(
        [pos2(x, f.top()), pos2(x, f.bottom())],
        Stroke::new(0.85_f32, text),
    );
    let mut vorher: Option<[Pos2; 2]> = None;
    let mut letzte_marke = f32::NEG_INFINITY;
    for (i, punkt) in r.punkte.iter().enumerate() {
        let xy = std::array::from_fn::<_, 2, _>(|j| ort(i, punkt.spannung_mpa[j]));
        if let Some([l, h]) = vorher {
            for (j, a) in [l, h].into_iter().enumerate() {
                maler.line_segment([a, xy[j]], Stroke::new(1.7_f32, [blau, gelb][j]));
            }
        }
        vorher = Some(xy);
        if punkt.schritt == 0 && xy[0].x - letzte_marke > 48. {
            let xr = xy[0].x;
            let z = &p.folge[punkt.phase];
            maler.text(
                pos2(xr, f.bottom() + 4.),
                Align2::LEFT_TOP,
                format!("P{} ×{}", punkt.phase + 1, z.anzahl),
                font.clone(),
                text,
            );
            letzte_marke = xr;
        }
        if *wahl == i || n <= 60 {
            for j in 0..2 {
                maler.circle_filled(xy[j], if *wahl == i { 4. } else { 2. }, [blau, gelb][j]);
            }
        }
    }
    let z = &r.punkte[*wahl];
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(blau, format!("σ {:+.3}", z.spannung_mpa[0]));
        ui.colored_label(gelb, format!("τ {:+.3}", z.spannung_mpa[1]));
        ui.label("MPa");
    });
    ui.small("Jede Phase ist einmal dargestellt. Die Zählung berücksichtigt alle Wiederholungen und Übergänge. Punkt anklicken oder im Verlauf ziehen.");
    ui.horizontal_wrapped(|ui| {
        if *wahl > 0 && ui.small_button("‹").clicked() {
            *wahl -= 1
        }
        ui.label(format!(
            "{} · {} · {}",
            *wahl + 1,
            p.folge[z.phase].name,
            z.name
        ));
        if *wahl + 1 < n && ui.small_button("›").clicked() {
            *wahl += 1
        }
    });
    let [n, vy, vz, t, my, mz] = z.kraft;
    ui.small(format!(
        "N {n:+.3} · Vy {vy:+.3} · Vz {vz:+.3} kN\nMt {t:+.3} · My {my:+.3} · Mz {mz:+.3} kNm"
    ));
}

pub(super) fn kurve(ui: &mut Ui, r: &woehler::Schaden, wahl: &mut usize) {
    ui.strong(format!("{} · Bemessungs-Wöhlerlinie und Kollektiv", r.typ));
    let (a, p, f, text, blau, gelb) = achsen(ui, Sense::click());
    let x0 = 0.;
    let x1 = r.spiele.max(1e8).log10().ceil();
    let y0 = (r.l_rd_mpa * 0.45).log10();
    let y1 = (r.maximum_ed_mpa.max(r.c_rd_mpa * 6.4) * 1.2).log10();
    let ort = |x: f64, y: f64| -> Pos2 {
        pos2(
            f.left() + f.width() * ((x.max(1.).log10() - x0) / (x1 - x0)) as f32,
            f.bottom() - f.height() * ((y.max(10f64.powf(y0)).log10() - y0) / (y1 - y0)) as f32,
        )
    };
    let font = FontId::proportional(10.);
    for i in (0..=x1 as i32).step_by(if f.width() < 220. { 4 } else { 2 }) {
        let x = ort(10f64.powi(i), r.c_rd_mpa).x;
        p.line_segment(
            [pos2(x, f.top()), pos2(x, f.bottom())],
            Stroke::new(0.65_f32, text.gamma_multiply(0.3)),
        );
        p.text(
            pos2(x, f.bottom() + 4.),
            Align2::CENTER_TOP,
            format!("1e{i}"),
            font.clone(),
            text,
        );
    }
    let mut ypos = f32::INFINITY;
    for v in [Some(r.l_rd_mpa), r.d_rd_mpa, Some(r.c_rd_mpa)]
        .into_iter()
        .flatten()
    {
        let a = ort(1., v);
        p.line_segment(
            [a, ort(10f64.powf(x1), v)],
            Stroke::new(0.55_f32, text.gamma_multiply(0.35)),
        );
        let y = a.y.min(ypos - 10.);
        ypos = y;
        p.text(
            pos2(a.x - 4., y),
            Align2::RIGHT_CENTER,
            format!("{v:.1}"),
            font.clone(),
            blau,
        );
    }
    let mut punkte = vec![
        ort(
            1e4,
            r.c_rd_mpa * 200f64.powf(if r.d_rd_mpa.is_some() { 1. / 3. } else { 0.2 }),
        ),
        ort(2e6, r.c_rd_mpa),
    ];
    if let Some(d) = r.d_rd_mpa {
        punkte.push(ort(5e6, d));
        if r.dauerfest {
            punkte.push(ort(10f64.powf(x1), d));
        }
    }
    if !r.dauerfest {
        punkte.push(ort(1e8, r.l_rd_mpa))
    }
    for x in punkte.windows(2) {
        p.line_segment([x[0], x[1]], Stroke::new(2_f32, blau));
    }
    for v in punkte {
        p.circle_filled(v, 2.4, blau);
    }
    let mut zuletzt: Option<Pos2> = None;
    let zeiger = a.interact_pointer_pos();
    let mut naechster = f32::INFINITY;
    for (i, z) in r.spektrum.iter().enumerate() {
        let q = ort(z.kumuliert, z.bemessung_mpa);
        let start = ort(z.kumuliert - z.spiele, z.bemessung_mpa);
        if let Some(v) = zuletzt {
            p.line_segment([v, start], Stroke::new(1_f32, gelb));
        }
        p.line_segment([start, q], Stroke::new(1.8_f32, gelb));
        zuletzt = Some(q);
        if let Some(x) = zeiger {
            let abstand = x.distance(pos2(x.x.clamp(start.x, q.x), q.y));
            if abstand < naechster {
                *wahl = i;
                naechster = abstand
            }
        }
        if *wahl == i {
            p.circle_filled(q, 3., gelb);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.colored_label(blau, "Widerstand über NR");
        ui.colored_label(gelb, "ΔEd über Σn");
    });
    ui.small("Logarithmisch · Spiele und MPa. Sehr kleine Bereiche und halbe Spiele liegen am Diagrammrand. Werte und Beiträge per Klick auswählen.");
}
