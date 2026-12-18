//! Lochleibung, Nettoschnitte und Blockversagen für ein rechtwinkliges,
//! nicht versetztes Raster. Die Blechkanten liegen parallel zu u und v.
use super::{
    schrauben::{Kategorie, Punkt, Schraubendaten},
    Blech, Eingabe, EPS, R,
};
use serde::Serialize;

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Abstand {
    pub rand_mm: [[f64; 2]; 2],
    pub min_rand_mm: f64,
    pub max_rand_mm: Option<f64>,
    pub max_teilung_mm: Option<f64>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Lagerdruck {
    pub alpha_b: f64,
    pub k1: f64,
    pub begrenzt: bool,
    pub fb_rd_kn: f64,
    pub grad: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Block {
    pub rand: usize,
    pub tiefe: usize,
    pub erste_reihe: usize,
    pub letzte_reihe: usize,
    pub scherflaechen: usize,
    pub seitlicher_rand: Option<usize>,
    pub ant_mm2: f64,
    pub anv_mm2: f64,
    pub mittig: bool,
    pub kraft_kn: f64,
    pub veff_rd_kn: f64,
    pub grad: f64,
}
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Schnitt {
    pub achse: usize,
    pub kraft_kn: f64,
    pub brutto_mm2: f64,
    pub netto_mm2: f64,
    pub npl_rd_kn: f64,
    pub nu_rd_kn: f64,
    pub nnet_rd_kn: f64,
    pub grad: f64,
    pub block: Block,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Plattenfall {
    pub blech: usize,
    pub richtungen: [Schnitt; 2],
    pub grad_profil: f64,
    pub grad_block: f64,
    pub grad_gruppe: f64,
    pub grad_lochleibung: f64,
    pub grad_durchstanzen: f64,
    pub ausnutzung: f64,
}
impl Blech {
    pub fn abstand(&self, d: &Schraubendaten) -> R<Abstand> {
        let min = 1.2 * d.d0_mm;
        let mut rand = [[0.; 2]; 2];
        let max_rand_mm = d.bewittert.then_some(4. * self.t_mm + 40.);
        let max_teilung_mm = (d.bewittert || d.druck).then_some((14. * self.t_mm).min(200.));
        for j in 0..2 {
            let halbe =
                ([self.b_mm, self.h_mm][j] - (d.anzahl[j] - 1) as f64 * d.teilung_mm[j]) / 2.;
            rand[j] = [halbe - self.versatz_mm[j], halbe + self.versatz_mm[j]];
            if rand[j]
                .iter()
                .any(|&a| a < min - EPS || max_rand_mm.is_some_and(|x| a > x + EPS))
            {
                return Err(format!("Randabstand in {} prüfen. Mindestens {min:.2} mm, bei Bewitterung höchstens 4t + 40 mm.",["u","v"][j]));
            }
            if d.anzahl[j] > 1 && max_teilung_mm.is_some_and(|x| d.teilung_mm[j] > x + EPS) {
                return Err(
                    "Für Druck oder Bewitterung den maximalen Abstand min(14t, 200 mm) prüfen."
                        .into(),
                );
            }
        }
        Ok(Abstand {
            rand_mm: rand,
            min_rand_mm: min,
            max_rand_mm,
            max_teilung_mm,
        })
    }

    pub fn lochleibung(
        &self,
        v: &Eingabe,
        abstand: &Abstand,
        index: [usize; 2],
        achse: usize,
        kraft: f64,
    ) -> Lagerdruck {
        let d = &v.schrauben;
        let [i, j] = [achse, 1 - achse];
        let n = d.anzahl;
        let p = d.teilung_mm;
        let d0 = d.d0_mm;
        // Für die belastete Seite zählt nur der vor der Schraube liegende
        // Rand. Für die quer liegenden Kanten gilt das ungünstigere Maß.
        let rand = usize::from(kraft > 0.);
        let endschraube = index[i] == rand * (n[i] - 1);
        let ad = if endschraube {
            abstand.rand_mm[i][rand] / (3. * d0)
        } else {
            p[i] / (3. * d0) - 0.25
        };
        let alpha_b = ad.min(d.klasse.fub() / self.stahl.fu_mpa).min(1.);
        let mut k1 = 2.5_f64;
        if n[j] > 1 {
            k1 = k1.min(1.4 * p[j] / d0 - 1.7);
        }
        for seite in 0..2 {
            if index[j] == seite * (n[j] - 1) {
                k1 = k1.min(2.8 * abstand.rand_mm[j][seite] / d0 - 1.7);
            }
        }
        let begrenzt = !d.zwei && n.contains(&1);
        let faktor = (alpha_b * k1).min(if begrenzt { 1.5 } else { 2.5 });
        let fb_rd_kn = faktor * self.stahl.fu_mpa * d.d_mm * self.t_mm / v.basis.gamma2 * 1e-3;
        Lagerdruck {
            alpha_b,
            k1,
            begrenzt,
            fb_rd_kn,
            grad: kraft.abs() / fb_rd_kn,
        }
    }

    fn schnitt(
        &self,
        v: &Eingabe,
        a: &Abstand,
        seite: usize,
        schrauben: &[Punkt],
        achse: usize,
    ) -> Schnitt {
        let d = &v.schrauben;
        let n = d.anzahl;
        let p = d.teilung_mm;
        let (i, j) = (achse, 1 - achse);
        let (tiefe, breite) = (n[i], n[j]);
        let d0 = d.d0_mm;
        let t = self.t_mm;
        let fu = self.stahl.fu_mpa;
        let fy = self.stahl.fy_mpa;
        let g0 = v.basis.gamma0;
        let g2 = v.basis.gamma2;
        let gn = v.basis.gamma_netto;
        let vorzeichen = if seite == 0 {
            -1.
        } else if d.zwei {
            0.5
        } else {
            1.
        };
        let f = |k: usize, j: usize| {
            let pos = if i == 0 { j * n[0] + k } else { k * n[0] + j };
            vorzeichen * schrauben[pos].kraft_kn[i]
        };
        // Bei gegenläufigen Komponenten darf sich ein Drehmoment nicht
        // durch eine algebraische Summe aus dem Plattennachweis aufheben.
        let kraft_kn = schrauben
            .iter()
            .map(|s| (vorzeichen * s.kraft_kn[i]).abs())
            .sum::<f64>();
        let brutto_mm2 = [self.b_mm, self.h_mm][j] * t;
        let netto_mm2 = brutto_mm2 - breite as f64 * d0 * t;
        let npl_rd_kn = brutto_mm2 * fy / g0 * 1e-3;
        let nu_rd_kn = 0.9 * netto_mm2 * fu / gn * 1e-3;
        let nnet_rd_kn = netto_mm2 * fy / g0 * 1e-3;
        let rd = if d.kategorie == Kategorie::C {
            nnet_rd_kn
        } else {
            npl_rd_kn.min(nu_rd_kn)
        };
        let mut block = Block::default();
        let gleich = schrauben.iter().all(|s| {
            (s.kraft_kn[i] - schrauben[0].kraft_kn[i]).abs() < EPS && s.kraft_kn[j].abs() < EPS
        }) && self.versatz_mm[j].abs() < EPS
            && v.hebel_mm[j].abs() < EPS;
        // Rechteckige Ausbruchpfade zu beiden Kanten. Für jede Tiefe
        // werden alle zusammenhängenden Teilgruppen betrachtet. Ein Pfad
        // zur seitlichen Kante hat nur eine statt zweier Scherflächen.
        for rand in 0..2 {
            let richtung = if rand == 0 { -1. } else { 1. };
            let mut spalten = vec![0.; breite];
            for reihe in 0..tiefe {
                let k = if rand == 0 { reihe } else { tiefe - 1 - reihe };
                for (j, x) in spalten.iter_mut().enumerate() {
                    *x += (richtung * f(k, j)).max(0.);
                }
                let laenge = a.rand_mm[i][rand] + reihe as f64 * p[i] - (reihe as f64 + 0.5) * d0;
                for anfang in 0..breite {
                    let mut kraft = 0.;
                    for (ende, &x) in spalten.iter().enumerate().skip(anfang) {
                        kraft += x;
                        let quer = (ende - anfang) as f64 * (p[j] - d0);
                        let mut pruefe = |seitlicher_rand: Option<usize>| {
                            let mittig = gleich
                                && seitlicher_rand.is_none()
                                && anfang == 0
                                && ende + 1 == breite;
                            let scherflaechen = if seitlicher_rand.is_some() { 1 } else { 2 };
                            let anv_mm2 = laenge * t * scherflaechen as f64;
                            let ant_mm2 = t
                                * (quer
                                    + seitlicher_rand.map_or(0., |r| a.rand_mm[j][r] - 0.5 * d0));
                            let veff_rd_kn = ((if mittig { 1. } else { 0.5 }) * fu * ant_mm2 / g2
                                + fy * anv_mm2 / (3_f64.sqrt() * g0))
                                * 1e-3;
                            let grad = kraft / veff_rd_kn;
                            if block.tiefe == 0 || grad > block.grad {
                                block = Block {
                                    rand,
                                    tiefe: reihe + 1,
                                    erste_reihe: anfang + 1,
                                    letzte_reihe: ende + 1,
                                    scherflaechen,
                                    seitlicher_rand,
                                    ant_mm2,
                                    anv_mm2,
                                    mittig,
                                    kraft_kn: kraft,
                                    veff_rd_kn,
                                    grad,
                                };
                            }
                        };
                        if ende > anfang {
                            pruefe(None);
                        }
                        if anfang == 0 {
                            pruefe(Some(0));
                        }
                        if ende + 1 == breite {
                            pruefe(Some(1));
                        }
                    }
                }
            }
        }
        Schnitt {
            achse: i,
            kraft_kn,
            brutto_mm2,
            netto_mm2,
            npl_rd_kn,
            nu_rd_kn,
            nnet_rd_kn,
            grad: kraft_kn / rd,
            block,
        }
    }
    pub fn nachweise(
        &self,
        v: &Eingabe,
        a: &Abstand,
        seite: usize,
        punkte: &[Punkt],
    ) -> Plattenfall {
        let richtungen = std::array::from_fn(|i| self.schnitt(v, a, seite, punkte, i));
        let grad_profil = richtungen.iter().map(|s| s.grad).sum::<f64>();
        let grad_block = richtungen.iter().map(|s| s.block.grad).sum::<f64>();
        let grad_lochleibung = punkte
            .iter()
            .map(|p| p.loch[seite].iter().map(|x| x.grad).sum::<f64>())
            .fold(0., f64::max);
        let grad_durchstanzen = punkte.iter().map(|p| p.stanzgrad[seite]).fold(0., f64::max);
        // Konservative Gruppenuntergrenze nach 3.7. Die Kapazitäten
        // werden nicht über Schrauben mit höherer Tragfähigkeit umverteilt.
        let grad_gruppe = richtungen
            .iter()
            .map(|s| {
                let min = punkte
                    .iter()
                    .map(|p| p.loch[seite][s.achse].fb_rd_kn)
                    .fold(f64::INFINITY, f64::min);
                s.kraft_kn / (min * punkte.len() as f64)
            })
            .sum::<f64>();
        let ausnutzung = grad_profil
            .max(grad_block)
            .max(grad_lochleibung)
            .max(grad_durchstanzen)
            .max(grad_gruppe);
        Plattenfall {
            blech: seite + 1,
            richtungen,
            grad_profil,
            grad_block,
            grad_gruppe,
            grad_lochleibung,
            grad_durchstanzen,
            ausnutzung,
        }
    }
}
