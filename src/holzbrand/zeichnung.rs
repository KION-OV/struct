//! Maßstäblicher Ausgangs-, Rest- und Bemessungsquerschnitt und
//! aus den gerechneten Zeitschritten aufgebaute Ausnutzungskurve.
use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontId, Rect, Stroke, StrokeKind, Ui};
pub(super) fn profil(ui: &mut Ui, q: &Querschnitt) {
    let w = ui.available_width().clamp(170., 720.);
    let h = (w * 0.66).clamp(186., 350.);
    let (a, p) = ui.allocate_painter(vec2(w, h), egui::Sense::hover());
    let f = ui.visuals().text_color();
    let kern = Color32::from_rgb(230, 189, 125);
    let kohle = Color32::from_rgb(68, 59, 57);
    let warm = Color32::from_rgb(188, 92, 49);
    let [b, h0] = q.anfang_mm;
    let s = (((w - 68.) as f64 / b).min((h - 58.) as f64 / h0)) as f32;
    let mitte = a.rect.center();
    let r = Rect::from_center_size(mitte, vec2(b as f32 * s, h0 as f32 * s));
    let rect = |[y, z]: [f64; 2], [b, h]: [f64; 2]| {
        Rect::from_center_size(
            mitte + vec2(y as f32 * s, -z as f32 * s),
            vec2(b as f32 * s, h as f32 * s),
        )
    };
    p.rect_filled(r, 0., kohle);
    let c = q.seiten.map(|u| u.dchar_n_mm);
    if q.rest_mm.iter().all(|&x| x > 0.) {
        p.rect_filled(
            rect([(c[0] - c[1]) / 2., (c[2] - c[3]) / 2.], q.rest_mm),
            0.,
            warm,
        );
    }
    if q.vorhanden() {
        let innen = rect(q.mitte_mm, q.wirksam_mm);
        p.rect_filled(innen, 0., kern);
        let z = innen.center();
        p.line_segment(
            [z - vec2(4., 4.), z + vec2(4., 4.)],
            Stroke::new(1.7_f32, kohle),
        );
        p.line_segment(
            [z + vec2(-4., 4.), z + vec2(4., -4.)],
            Stroke::new(1.7_f32, kohle),
        );
    } else {
        p.line_segment(
            [r.left_top(), r.right_bottom()],
            Stroke::new(2.0_f32, Color32::LIGHT_RED),
        );
        p.line_segment(
            [r.right_top(), r.left_bottom()],
            Stroke::new(2.0_f32, Color32::LIGHT_RED),
        );
    }
    p.rect_stroke(r, 0., Stroke::new(1.0_f32, f), StrokeKind::Inside);
    p.circle_stroke(
        mitte,
        6.,
        Stroke::new(1.3_f32, Color32::from_rgb(46, 125, 174)),
    );
    let font = FontId::proportional(11.);
    for (i, z) in [
        r.left_center() + vec2(-16., 0.),
        r.right_center() + vec2(16., 0.),
        r.center_bottom() + vec2(0., 13.),
        r.center_top() + vec2(0., -13.),
    ]
    .into_iter()
    .enumerate()
    {
        p.text(z, Align2::CENTER_CENTER, SEITEN[i], font.clone(), f);
    }
    ui.small("Holzfarben · wirksam     Rotbraun · ohne Tragwirkung     Dunkel · Abbrand");
    ui.small("○ Ausgangsachse     × Schwerpunkt des wirksamen Querschnitts");
}
pub(super) fn zeitachse(ui: &mut Ui, e: &Ergebnis, index: &mut usize) {
    let w = ui.available_width().clamp(170., 760.);
    let (a, p) = ui.allocate_painter(vec2(w, 112.), egui::Sense::click_and_drag());
    let r = a.rect.shrink2(vec2(8., 12.));
    let max_t = e.zeitreihe.last().unwrap().profil.zeit_min;
    let max_eta = e
        .zeitreihe
        .iter()
        .filter_map(|s| s.spitze.as_ref())
        .map(|x| x.eta)
        .fold(1.2, f64::max);
    let x = |t: f64| r.left() + r.width() * (t / max_t) as f32;
    let y = |eta: f64| r.bottom() - r.height() * (eta / max_eta) as f32;
    if let Some(pos) = a.interact_pointer_pos() {
        let zeit = ((pos.x - r.left()) / r.width()).clamp(0., 1.) as f64 * max_t;
        *index = e
            .zeitreihe
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                (a.profil.zeit_min - zeit)
                    .abs()
                    .total_cmp(&(b.profil.zeit_min - zeit).abs())
            })
            .map_or(0, |(i, _)| i);
    }
    let warn = ui.visuals().error_fg_color;
    let f = ui.visuals().text_color();
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0_f32, f));
    p.line_segment(
        [pos2(r.left(), y(1.)), pos2(r.right(), y(1.))],
        Stroke::new(0.9_f32, warn),
    );
    p.text(
        pos2(r.left(), y(1.) - 1.),
        Align2::LEFT_BOTTOM,
        "η = 1",
        FontId::proportional(11.),
        warn,
    );
    let mut davor = None;
    for s in &e.zeitreihe {
        let xi = x(s.profil.zeit_min);
        if let Some(a) = &s.spitze {
            let z = pos2(xi, y(a.eta));
            if let Some(d) = davor {
                p.line_segment(
                    [d, z],
                    Stroke::new(
                        1.8_f32,
                        if a.eta > 1. {
                            warn
                        } else {
                            ui.visuals().hyperlink_color
                        },
                    ),
                );
            }
            davor = Some(z);
        } else {
            p.rect_filled(
                Rect::from_min_max(pos2(xi, r.top()), r.right_bottom()),
                1.,
                warn.gamma_multiply(0.15),
            );
            break;
        }
    }
    let xt = x(e.zeitreihe[*index].profil.zeit_min);
    p.line_segment(
        [pos2(xt, r.top()), pos2(xt, r.bottom())],
        Stroke::new(1.3_f32, f),
    );
    p.text(
        pos2(r.left(), r.bottom()),
        Align2::LEFT_TOP,
        "0",
        FontId::proportional(11.),
        f,
    );
    p.text(
        r.right_bottom(),
        Align2::RIGHT_TOP,
        format!("{max_t:.1} min"),
        FontId::proportional(11.),
        f,
    );
}
