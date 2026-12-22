//! Vollständige translatorische Verschiebungsvektoren der überlagerten
//! Schalen. Insbesondere ||u2−u1||, nicht die Differenz der Beträge.
//! Knoten, Elementkreuzungen und Flächenmittel gelten im selben XYZ-System.
use super::*;
use crate::polygon::dot;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Wegfeld {
    pub area_m2: f64,
    pub cells: usize,
    #[serde(skip)]
    integral: [f64; 3],
    pub reference_rms_mm: f64,
    pub refined_rms_mm: f64,
    pub difference_rms_mm: f64,
    pub reference_peak_mm: f64,
    pub refined_peak_mm: f64,
    pub max_difference_mm: f64,
    pub at_m: Punkt,
    pub elements: [usize; 2],
    pub reference_mm: Punkt,
    pub refined_mm: Punkt,
    pub difference_mm: Punkt,
    pub rms_limit_mm: Option<f64>,
    pub max_limit_mm: Option<f64>,
    pub rms_exceeded: Option<bool>,
    pub max_exceeded: Option<bool>,
}

impl Wegfeld {
    pub(super) fn integrieren(
        &mut self,
        ort: [Punkt; 3],
        werte: [[Punkt; 2]; 3],
        area: f64,
        e: [usize; 2],
    ) -> f64 {
        let mut summe = [[0.; 3]; 3];
        let mut quadrat = [0.; 3];
        let mut maximum = 0_f64;
        for (i, [a, b]) in werte.into_iter().enumerate() {
            let d = minus(b, a);
            let betrag = norm(d);
            self.reference_peak_mm = self.reference_peak_mm.max(norm(a));
            self.refined_peak_mm = self.refined_peak_mm.max(norm(b));
            maximum = maximum.max(betrag);
            if self.cells == 0 && i == 0 || betrag > self.max_difference_mm {
                self.max_difference_mm = betrag;
                self.at_m = ort[i];
                self.elements = e;
                self.reference_mm = a;
                self.refined_mm = b;
                self.difference_mm = d;
            }
            for (j, u) in [a, b, d].into_iter().enumerate() {
                quadrat[j] += dot(u, u);
                for (s, x) in summe[j].iter_mut().zip(u) {
                    *s += x;
                }
            }
        }
        // Exaktes ∫ |u|² dA über die gemeinsame, affine Zelle.
        for j in 0..3 {
            self.integral[j] += area * (quadrat[j] + dot(summe[j], summe[j])) / 12.;
        }
        self.area_m2 += area;
        self.cells += 1;
        maximum
    }
    pub(super) fn auswerten(
        &mut self,
        id: &str,
        fall: &str,
        gruppe: &'static str,
        ziel: &mut ziel::Pruefung,
        gesamt: bool,
    ) -> R<()> {
        let [a, b, d] = self.integral.map(|v| (v / self.area_m2).sqrt());
        if self.cells == 0
            || self.area_m2 <= 0.
            || ![
                self.area_m2,
                a,
                b,
                d,
                self.max_difference_mm,
                self.reference_peak_mm,
                self.refined_peak_mm,
            ]
            .into_iter()
            .all(f64::is_finite)
        {
            return Err(format!(
                "{id} · {fall} · Verformungsfeld im Netzvergleich unvollständig."
            ));
        }
        self.reference_rms_mm = a;
        self.refined_rms_mm = b;
        self.difference_rms_mm = d;
        let limit = |x, y| ziel.limits.as_ref().map(|g| g.limit(x, y, "mm"));
        self.rms_limit_mm = limit(a, b);
        self.max_limit_mm = limit(self.reference_peak_mm, self.refined_peak_mm);
        self.rms_exceeded = self.rms_limit_mm.map(|v| d > v);
        self.max_exceeded = self.max_limit_mm.map(|v| self.max_difference_mm > v);
        if gesamt {
            for (titel, komponente, delta, grenze) in [
                (
                    "Wegvektor · Fläche",
                    "RMS der Vektordifferenz",
                    d,
                    self.rms_limit_mm,
                ),
                (
                    "Wegvektor · Maximum",
                    "Größte Vektordifferenz",
                    self.max_difference_mm,
                    self.max_limit_mm,
                ),
            ] {
                ziel.zaehlen(
                    false, gruppe, titel, "mm", id, fall, komponente, delta, grenze,
                );
                if let Some(g) = grenze.filter(|g| delta > *g) {
                    ziel.offen.entry(id.into()).or_insert_with(||format!("{fall} · {titel} · {delta:.5} mm über Ziel {g:.5} mm. Netz und Lagerannahmen prüfen."));
                }
            }
        }
        Ok(())
    }
}

#[test]
fn richtungswechsel_mit_gleichen_betraegen() {
    // An allen Stellen ist |u1| gleich |u2|. Nur die Richtung ändert
    // sich. Für u1=N2 ex und u2=−N2 ex ist ∫|Δu|² / A = 4/6.
    let mut h = Wegfeld::default();
    let x = [[1., 3., 5.], [3., 3., 5.], [1., 6., 5.]];
    let mut u = [[[0.; 3]; 2]; 3];
    u[1] = [[1., 0., 0.], [-1., 0., 0.]];
    assert_eq!(h.integrieren(x, u, 3., [15, 18]), 2.);
    let mut p = ziel::Pruefung::default();
    h.auswerten("W", "Q", "BASIS", &mut p, true).unwrap();
    assert_eq!(h.max_exceeded, None);
    assert_eq!(h.rms_exceeded, None);
    assert_eq!(h.at_m, x[1]);
    assert_eq!(h.elements, [15, 18]);
    assert_eq!(h.difference_mm, [-2., 0., 0.]);
    assert!((h.difference_rms_mm.powi(2) - 2. / 3.).abs() < 1e-12);
    let mut p = ziel::Pruefung {
        limits: Some(schnitte::Grenzen {
            weg_mm: 1.,
            relativ_prozent: 1.,
            ..Default::default()
        }),
        ..Default::default()
    };
    h.auswerten("W", "Q", "BASIS", &mut p, true).unwrap();
    assert_eq!(h.max_exceeded, Some(true));
    assert_eq!(h.rms_exceeded, Some(false));
    assert_eq!(p.exceeded, 1);
    assert_eq!(p.comparisons, 2);
}
