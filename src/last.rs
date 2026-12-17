//! Lastverteilung und unabhängige Kontrollfälle. Keine Bemessung.
use crate::{anzeige::*, design::*, fem::Netz};
use eframe::egui::*;

enum Last {
    Punkt(f64),
    Linie { q: f64, l: f64 },
    Flaeche { q: f64, a: f64, b: f64 },
}
impl Last {
    fn verteilen(self) -> Vec<f64> {
        match self {
            Self::Punkt(f) => vec![f],
            Self::Linie { q, l } => vec![q * l / 2.; 2],
            Self::Flaeche { q, a, b } => vec![q * a * b / 4.; 4],
        }
    }
}
pub fn flaeche(q: f64, a: f64, b: f64) -> f64 {
    Last::Flaeche { q, a, b }.verteilen()[0]
}
fn traeger(q: f64, l: f64) -> (f64, f64) {
    (Last::Linie { q, l }.verteilen()[0], q * l * l / 8.)
}

// Regelmäßige, randkonforme Rechtecke mit einer inneren Öffnung.
fn platte() -> Vec<[[usize; 2]; 4]> {
    let mut zellen = vec![];
    for x in 0..12 {
        for y in 0..8 {
            if (4..8).contains(&x) && (3..5).contains(&y) {
                continue;
            }
            zellen.push([[x, y], [x + 1, y], [x + 1, y + 1], [x, y + 1]]);
        }
    }
    zellen
}
pub fn anzeigen(ui: &mut Ui, m: &Netz) {
    ui.label("P27 · global XYZ · T1 in −Z, T2 in +X · ohne Eigengewicht");
    ui.label(txt("Decke-1 · 2 kN/m²   /   Decke-2 · 1 kN/m². Punktlasten am First und Dachrand. Faktoren beziehen sich auf beide vollständigen Lastfälle."));
    ui.collapsing("Punktlasten am Gebäude", |ui| {
        for &(i, d, z, k) in &m.lasten {
            ui.label(format!(
                "T{} · K{i} · {} {:+.2} kN",
                k + 1,
                ["X", "Y", "Z"][d],
                Last::Punkt(z).verteilen()[0]
            ));
        }
    });
    band(ui, "Separate Kontrollen · ohne Einfluss auf P27");
    let (r, moment) = traeger(20., 6.);
    ui.label(format!(
        "R-01 · Einfeldträger 6 m · 20 kN/m · je {r} kN Lagerkraft · {moment} kNm in Feldmitte"
    ));
    let f = Last::Flaeche {
        q: 3.,
        a: 6.,
        b: 4.,
    }
    .verteilen();
    ui.label(format!(
        "6 × 4 m · 3 kN/m² · vier Eckkräfte zu {} kN · Summe {} kN",
        f[0],
        f.iter().sum::<f64>()
    ));
    let z = platte();
    ui.label(format!(
        "Netzprobe · 6 × 4 m mit Öffnung 2 × 1 m · {} Zellen · freie Innenkante",
        z.len()
    ));
    let w = ui.available_width().min(360.);
    let (rect, _) = ui.allocate_exact_size(vec2(w, w * 2. / 3.), Sense::hover());
    for q in z {
        let punkt = |[i, j]: [usize; 2]| rect.left_top() + vec2(i as f32, j as f32) * w / 12.;
        ui.painter().rect_filled(
            Rect::from_two_pos(punkt(q[0]), punkt(q[2])).shrink(0.65),
            1.,
            AQUA,
        );
    }
}
#[test]
fn kontrollfaelle() {
    assert_eq!(traeger(20., 6.), (60., 90.));
    assert_eq!(4. * flaeche(3., 6., 4.), 72.);
    assert_eq!(platte().len(), 88);
    assert!(!platte().iter().any(|q| q.contains(&[6, 4])));
}
