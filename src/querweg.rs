//! Gleichzeitige Querverschiebung im Stab. Die gekoppelten Grenzwerte
//! sind ausschließlich ausdrücklich belegte Projektvorgaben.
use crate::{fem::biegelinie::Linie, system::R};
use eframe::egui::{self, Ui};
use serde::{Deserialize, Serialize};

#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Ziel {
    ellipse: bool,
    mm: f64,
    beleg: String,
}
impl Ziel {
    pub(crate) fn pruefen(&self) -> R<()> {
        if self.beleg.trim().chars().count() < 8
            || self.beleg.len() > 2048
            || !self.ellipse && !(1e-5..=1e5).contains(&self.mm)
        {
            return Err("Querweg · Projektquelle mit Abschnitt und positive Grenze für den Betrag oder Ellipse aus Einzelgrenzen eintragen.".into());
        }
        Ok(())
    }
    fn achsen(&self, werte: [f64; 2]) -> [f64; 2] {
        if self.ellipse {
            werte
        } else {
            [self.mm; 2]
        }
    }
    #[cfg(test)]
    pub(crate) fn probe(x: f64) -> Self {
        Self {
            ellipse: false,
            mm: x,
            beleg: "Synthetische Prüfgrenze ohne normative Wirkung".into(),
        }
    }
}
pub(crate) fn eingabe(ui: &mut Ui, bez: &str, v: &mut Option<Ziel>) {
    let mut an = v.is_some();
    if ui
        .checkbox(&mut an, format!("{bez} · Querweg gemeinsam begrenzen"))
        .changed()
    {
        *v = an.then(Ziel::default);
    }
    if let Some(q) = v {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut q.ellipse, false, "Betrag");
            ui.selectable_value(&mut q.ellipse, true, "Ellipse aus y und z");
            if !q.ellipse {
                ui.add(egui::DragValue::new(&mut q.mm).speed(0.1).suffix(" mm"));
            }
        });
        ui.small(if q.ellipse {
            "(y / yzul)² + (z / zzul)² ≤ 1 am selben Ort."
        } else {
            "√(y² + z²) in mm am selben Ort."
        });
        ui.add(
            egui::TextEdit::singleline(&mut q.beleg)
                .hint_text("Eigene Projektvorgabe mit Abschnitt")
                .desired_width(f32::INFINITY),
        );
    }
}

#[derive(Default, Debug, Serialize)]
pub(crate) struct Spitze {
    ort_m: f64,
    element: usize,
    xi: f64,
    yz_mm: [f64; 2],
    betrag_mm: f64,
    eta: Option<f64>,
}
#[derive(Default, Debug, Serialize)]
pub(crate) struct Paar {
    betrag: Spitze,
    massgebend: Option<Spitze>,
    grenzen_mm: Option<[f64; 2]>,
    ziel: Option<Ziel>,
    pub(crate) abgleich_mm: f64,
    #[serde(skip)]
    aktiv: bool,
}
impl Paar {
    pub(crate) fn eta(&self) -> Option<f64> {
        self.massgebend.as_ref()?.eta
    }
    pub(crate) fn merke(
        &mut self,
        element: usize,
        x: f64,
        l: f64,
        [y, z]: [[f64; 5]; 2],
        ziel: Option<&Ziel>,
        grenzen: [f64; 2],
    ) -> R<()> {
        if y.iter().chain(&z).any(|w| !w.is_finite()) || !x.is_finite() || !l.is_finite() || l <= 0.
        {
            return Err("Ungültiges Querwegfeld.".into());
        }
        let normal = Linie::paar(y, z, l);
        let mut kandidaten = normal.innen(0);
        if let Some(v) = ziel {
            v.pruefen()?;
            let [a, b] = v.achsen(grenzen);
            if [a, b].iter().any(|q| !q.is_finite() || *q <= 0.) {
                return Err("Beide Grenzwege der Ellipse in mm angeben.".into());
            }
            if self.aktiv && (self.grenzen_mm != Some([a, b]) || self.ziel.as_ref() != ziel) {
                return Err(
                    "Querweg · Die Projektgrenze wechselt innerhalb desselben Felds.".into(),
                );
            }
            if !self.aktiv {
                self.ziel = Some(v.clone());
            }
            self.grenzen_mm = Some([a, b]);
            let ellipse = Linie::paar(y.map(|q| q / a), z.map(|q| q / b), l);
            kandidaten.extend(ellipse.innen(0));
        } else if self.ziel.is_some() {
            return Err("Querweg · Grenze fehlt in einem Teil des Felds.".into());
        }
        for xi in kandidaten.into_iter().chain([0., 1.]) {
            let [_, u, v] = normal.u(xi);
            let betrag_mm = u.hypot(v);
            let eta = self.grenzen_mm.map(|[a, b]| (u / a).hypot(v / b));
            if !betrag_mm.is_finite() || eta.is_some_and(|x| !x.is_finite()) {
                return Err("Gekoppelter Verformungswert nicht endlich.".into());
            }
            let ort = || Spitze {
                ort_m: x + xi * l,
                element,
                xi,
                yz_mm: [u, v],
                betrag_mm,
                eta,
            };
            if !self.aktiv || betrag_mm > self.betrag.betrag_mm {
                self.betrag = ort();
            }
            if eta.is_some_and(|v| self.eta().is_none_or(|a| v > a)) {
                self.massgebend = Some(ort());
            }
            self.aktiv = true;
        }
        Ok(())
    }
    pub(crate) fn zeigen(&self, ui: &mut Ui) {
        let s = &self.betrag;
        ui.label(format!(
            "Größter Querweg {:.4} mm bei x = {:.4} m · y {:+.4} und z {:+.4} mm",
            s.betrag_mm, s.ort_m, s.yz_mm[0], s.yz_mm[1]
        ));
        if let Some(q) = &self.massgebend {
            ui.label(format!(
                "Gemeinsame Projektgrenze · {:.1} % bei {:.4} m · y {:+.4} und z {:+.4} mm",
                100. * q.eta.unwrap(),
                q.ort_m,
                q.yz_mm[0],
                q.yz_mm[1]
            ));
        }
        ui.small(format!(
            "Maximale Differenz zum Biegefeld der FEM {:.3e} mm",
            self.abgleich_mm
        ));
    }
}
/// Vergleich ganzer Polynome einschließlich innerer Extremstellen.
/// Nur der elastische Biegeanteil wird mit dem Euler-Bernoulli-Feld verglichen.
pub(crate) fn abgleich(ist: [f64; 5], soll: [f64; 5], l: f64) -> R<f64> {
    let delta = Linie::paar(std::array::from_fn(|i| ist[i] - soll[i]), [0.; 5], l).maximum();
    let max = Linie::paar(soll, [0.; 5], l).maximum();
    if ist.iter().chain(&soll).any(|v| !v.is_finite())
        || !delta.is_finite()
        || delta > 1e-5 + 2e-6 * max
    {
        return Err(format!("Biegung aus Schnittgrößen und globaler FEM-Verformung weichen um {delta:.5e} mm voneinander ab. Material und Achsen prüfen."));
    }
    Ok(delta)
}

#[test]
fn richtungen_nur_gleichzeitig_vergleichen() {
    // Zwei Parabeln. Aus den Komponentenmaxima zusammen ergäben sich √2 mm.
    let y = [0.9375, 0.5, -1., 0., 0.];
    let z = [0.4375, 1.5, -1., 0., 0.];
    let mut q = Paar::default();
    let ziel = Ziel {
        ellipse: true,
        ..Ziel::probe(0.)
    };
    q.merke(0, 1., 2., [y, z], Some(&ziel), [0.9, 1.2]).unwrap();
    assert!((q.betrag.ort_m - 2.).abs() < 1e-9);
    assert!((q.betrag.betrag_mm - 0.9375 * 2f64.sqrt()).abs() < 1e-9);
    assert!(q.massgebend.as_ref().unwrap().ort_m < 2.);
    assert!(q.eta().unwrap() > 1.);
    assert!(abgleich(y, z, 1.).is_err());
}
