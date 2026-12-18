//! Klickbares Beulfeldschema und wirksame Blechbreiten bei starkachsiger Biegung.
use super::*;

pub(super) fn bild(ui: &mut Ui, v: &Traeger, r: &Ergebnis, k: &Kombination, wahl: &mut usize) {
    let breit = ui.available_width().clamp(150., 920.);
    let (a, p) = ui.allocate_painter(vec2(breit, 205.), Sense::click());
    let stift = ui.visuals().text_color();
    let akzent = ui.visuals().hyperlink_color;
    let warn = ui.visuals().error_fg_color;
    let hell = stift.gamma_multiply(0.35);
    let oben = a.rect.top() + 42.;
    let unten = oben + 59.;
    let start = a.rect.left() + 16.;
    let l = breit - 32.;
    let ort = |x: f64| start + l * (x / r.grundlagen.laenge_m) as f32;
    let label = FontId::proportional(11.);
    for (i, (f, z)) in r.felder.iter().zip(&k.felder).enumerate() {
        let x = ort(f.von_m);
        let y = ort(f.bis_m);
        let rechteck = egui::Rect::from_min_max(pos2(x, oben), pos2(y, unten));
        let farbe = if z.intervallgrenze > 1. { warn } else { akzent };
        if a.clicked()
            && a.interact_pointer_pos()
                .is_some_and(|t| rechteck.contains(t))
        {
            *wahl = i;
        }
        p.rect_filled(
            rechteck,
            0.,
            farbe.gamma_multiply(if *wahl == i { 0.24 } else { 0.06 }),
        );
        if y - x > 26. {
            p.text(
                rechteck.center(),
                Align2::CENTER_CENTER,
                format!("{}", i + 1),
                label.clone(),
                farbe,
            );
        }
        if y - x > 50. {
            p.text(
                rechteck.center() + vec2(0., 15.),
                Align2::CENTER_CENTER,
                format!("{:.3}", z.intervallgrenze),
                label.clone(),
                farbe,
            );
        }
    }
    for y in [oben, unten] {
        p.line_segment(
            [pos2(start, y), pos2(start + l, y)],
            Stroke::new(2_f32, stift),
        );
    }
    for st in &k.steifen {
        let x = ort(st.x_m);
        let c = if st.ausnutzung > 1. { warn } else { stift };
        p.line_segment([pos2(x, oben), pos2(x, unten)], Stroke::new(1.6_f32, c));
        if st.a_min_paar_mm2 > 0. {
            let d = if st.x_m < TOL { -4. } else { 4. };
            p.line_segment(
                [pos2(x + d, oben), pos2(x + d, unten)],
                Stroke::new(1.6_f32, c),
            );
        }
    }
    for z in &k.knoten {
        let x = ort(z.x_m);
        for (f, y, d) in [(z.oben_kn, oben, 1.), (z.unten_kn, unten, -1.)] {
            if f <= TOL {
                continue;
            }
            p.arrow(
                pos2(x, y - 22. * d),
                vec2(0., 19. * d),
                Stroke::new(1.35_f32, akzent),
            );
        }
    }
    let sx = a.rect.left() + 39.;
    let sy = unten + 34.;
    let q = &r.blech;
    let f = (62. / q.hoehe_mm).min(64. / q.breite_mm) as f32;
    let h = q.hoehe_mm as f32 * f;
    let b = q.breite_mm as f32 * f;
    let tw = (q.steg_mm as f32 * f).max(1.6);
    let tf = (q.gurt_mm as f32 * f).max(2.);
    let steg = |von: f32, bis: f32, c| {
        p.line_segment([pos2(sx, von), pos2(sx, bis)], Stroke::new(tw, c));
    };
    steg(sy, sy + h, hell);
    let first = sy + tf + (r.grundlagen.profil.radius_mm + q.steg_my.rand1_mm) as f32 * f;
    let last = first + (q.steg_my.druckbreite_mm - q.steg_my.wirksam_mm) as f32 * f;
    steg(sy, first, akzent);
    steg(last, sy + h, akzent);
    for (y, af) in [(sy, q.af_druck_mm2), (sy + h, q.af_zug_mm2)] {
        let bw = (af / q.gurt_mm) as f32 * f;
        for (w, c) in [(b, hell), (bw, akzent)] {
            p.line_segment(
                [pos2(sx - w * 0.5, y), pos2(sx + w * 0.5, y)],
                Stroke::new(tf, c),
            );
        }
    }
    let tx = sx + 40.;
    for (i, line) in [
        format!("L = {:.3} m", r.grundlagen.laenge_m),
        format!("{} Innensteifen", v.innen.len()),
        "Biegung My".to_owned(),
        "Farbe = wirksam".to_owned(),
    ]
    .iter()
    .enumerate()
    {
        p.text(
            pos2(tx, sy + 7. + 14. * i as f32),
            Align2::LEFT_CENTER,
            line,
            label.clone(),
            stift,
        );
    }
    p.text(
        pos2(start, oben - 33.),
        Align2::LEFT_CENTER,
        "A",
        label.clone(),
        stift,
    );
    p.text(
        pos2(start + l, oben - 33.),
        Align2::RIGHT_CENTER,
        "B",
        label,
        stift,
    );
    ui.small("Feld zum Öffnen anklicken. Pfeile zeigen die Druckseite, doppelte Striche einen starren Endpfosten. Stegdicken und Pfeillängen sind schematisch.");
}
