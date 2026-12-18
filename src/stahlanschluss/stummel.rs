//! Grundkomponente Plattenbiegung mit zwei Schrauben je Reihe.
//! EN 1993-1-8, 6.2.4, Tabelle 6.2, Verfahren 1 ohne Verstärkungsblech.
use super::{belegt, im_bereich, Blech, Eingabe, EPS, R};
use serde::{Deserialize, Serialize};
use std::f64::consts::PI;

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(super) enum Ansatz {
    #[default]
    Offen,
    Flansch,
    Vorgabe,
    Extern,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Gruppe {
    pub von: usize,
    pub bis: usize,
    pub m_mm: f64,
    pub e_min_mm: f64,
    pub leff_mm: [f64; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Stummel {
    pub ansatz: Ansatz,
    pub m_mm: f64,
    pub e_min_mm: f64,
    pub beleg: String,
    pub gruppen: Vec<Gruppe>,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Versagen {
    pub blech: usize,
    pub von: usize,
    pub bis: usize,
    pub leff_mm: [f64; 2],
    pub m_mm: f64,
    pub n_mm: f64,
    pub lb_grenz_mm: f64,
    pub abstuetzung: bool,
    pub m_pl_knm: [f64; 2],
    pub zug_kn: f64,
    pub ft1_kn: f64,
    pub ft2_kn: Option<f64>,
    pub ft3_kn: f64,
    pub ft_rd_kn: f64,
    pub grad: f64,
}

impl Stummel {
    pub fn gruppen_vorbereiten(&mut self, anzahl: usize) {
        if !(1..=16).contains(&anzahl) {
            return;
        }
        let alt = std::mem::take(&mut self.gruppen);
        for von in 1..=anzahl {
            for bis in von..=anzahl {
                let s = alt
                    .iter()
                    .find(|a| a.von == von && a.bis == bis)
                    .cloned()
                    .unwrap_or(Gruppe {
                        von,
                        bis,
                        m_mm: self.m_mm,
                        e_min_mm: self.e_min_mm,
                        ..Default::default()
                    });
                self.gruppen.push(s);
            }
        }
    }
    fn wirksam(&self, v: &Eingabe, b: &Blech, von: usize, bis: usize) -> R<Gruppe> {
        if self.ansatz == Ansatz::Vorgabe {
            let mut gruppen = self.gruppen.iter().filter(|a| a.von == von && a.bis == bis);
            let gruppe = gruppen
                .next()
                .ok_or_else(|| format!("Wirksame Längen für die Reihen {von} bis {bis} fehlen."))?;
            if gruppen.next().is_some() {
                return Err("Reihengruppe mehrfach angegeben.".into());
            }
            return Ok(gruppe.clone());
        }
        let d = &v.schrauben;
        let m = self.m_mm;
        let p = d.teilung_mm[1];
        let e = (b.b_mm - d.teilung_mm[0]) / 2.;
        if b.versatz_mm[0].abs() > 1e-6 || m >= d.teilung_mm[0] / 2. || self.e_min_mm > e + 1e-6 {
            return Err("Für Tabelle 6.4 den mittigen, ungestützten Flansch mit passendem m und emin prüfen.".into());
        }
        let e1 = |j: usize| {
            let v = d.punkt(0, j - 1)[1];
            b.h_mm / 2. - (v - b.versatz_mm[1]).abs()
        };
        // Tabelle 6.4. Bei einer Teilgruppe werden ihre äußersten Reihen
        // als Randreihen betrachtet. Beide freien Enden begrenzen e1.
        let (mut cp, mut nc) = (0., 0.);
        for j in von..=bis {
            let (kreis, andere) = if von == bis {
                (
                    (2. * PI * m).min(PI * m + 2. * e1(j)),
                    (4. * m + 1.25 * e).min(2. * m + 0.625 * e + e1(j)),
                )
            } else if j == von || j == bis {
                (
                    (PI * m + p).min(2. * e1(j) + p),
                    (2. * m + 0.625 * e + 0.5 * p).min(e1(j) + 0.5 * p),
                )
            } else {
                (2. * p, p)
            };
            cp += kreis;
            nc += andere;
        }
        Ok(Gruppe {
            von,
            bis,
            m_mm: m,
            e_min_mm: self.e_min_mm,
            leff_mm: [cp.min(nc), nc],
        })
    }

    pub fn pruefen(
        &self,
        v: &Eingabe,
        seite: usize,
        zug: &[f64],
        ft_rd: f64,
        offen: &mut Vec<String>,
    ) -> R<Vec<Versagen>> {
        let d = &v.schrauben;
        let b = &v.bleche[seite];
        let [nu, nv] = d.anzahl;
        if !zug.iter().any(|&a| a > EPS) {
            return Ok(Vec::new());
        }
        if self.ansatz == Ansatz::Offen || !belegt(&self.beleg) {
            return Err(format!(
                "Blech {} · Verfahren und Beleg für die Plattenbiegung unter Zug fehlen.",
                seite + 1
            ));
        }
        if self.ansatz == Ansatz::Extern {
            offen.push(format!("Blech {} · Druck- und Zugkomponenten, Abstützkräfte und Plattenbiegung nach externem Nachweis kontrollieren.",seite+1));
            return Ok(Vec::new());
        }
        if nu != 2 {
            return Err("Der T-Stummel erfordert zwei Schrauben je Reihe in u-Richtung.".into());
        }
        if self.ansatz == Ansatz::Vorgabe && self.gruppen.len() != nv * (nv + 1) / 2 {
            return Err("Für jede Einzelreihe und jede Gruppe benachbarter Reihen einen Satz wirksamer Längen angeben.".into());
        }
        let mut ergebnisse = Vec::new();
        for von in 1..=nv {
            for bis in von..=nv {
                let gruppe = self.wirksam(v, b, von, bis)?;
                let [l1, l2] = gruppe.leff_mm;
                let m = gruppe.m_mm;
                let e = gruppe.e_min_mm;
                if !im_bereich(m, 0.01, 1e4)
                    || !im_bereich(e, 0.01, 1e4)
                    || !im_bereich(l1, 0.01, 1e5)
                    || !im_bereich(l2, l1, 1e5)
                {
                    return Err(format!("Blech {} · m, emin und wirksame Längen der Reihen {von} bis {bis} prüfen. Für Modus 1 gilt ℓeff,1 ≤ ℓeff,2.",seite+1));
                }
                let nb = (bis - von + 1) as f64;
                let n = e.min(1.25 * m);
                let lb_grenz_mm = 8.8 * m.powi(3) * d.as_mm2 * nb / (l1 * b.t_mm.powi(3));
                let abstuetzung = d.dehnlaenge_mm <= lb_grenz_mm;
                // Die Tragfähigkeit des T-Stummels bezieht sich auf die
                // äußere Zugkraft. Q ist nur für die Schraube hinzuzurechnen.
                let a = &zug[(von - 1) * nu..bis * nu];
                let zug_kn = a.iter().sum::<f64>();
                if zug_kn > EPS && abstuetzung && d.zugfaktor <= 1. {
                    return Err(format!("Blech {} · Abstützkräfte können in den Reihen {von} bis {bis} auftreten. Einen belegten Zuschlag für die Schraubenzugkraft eingeben.",seite+1));
                }
                let m_pl_knm = gruppe
                    .leff_mm
                    .map(|l| 0.25 * l * b.t_mm.powi(2) * b.stahl.fy_mpa / v.basis.gamma0 * 1e-6);
                let ft3_kn = 2. * nb * ft_rd;
                let ft1_kn = if abstuetzung { 4. } else { 2. } * m_pl_knm[0] * 1000. / m;
                let ft2_kn =
                    abstuetzung.then_some((2. * m_pl_knm[1] * 1000. + n * ft3_kn) / (m + n));
                let ft_rd_kn = ft1_kn.min(ft2_kn.unwrap_or(ft3_kn)).min(ft3_kn);
                let grad = zug_kn / ft_rd_kn;
                ergebnisse.push(Versagen {
                    blech: seite + 1,
                    von,
                    bis,
                    leff_mm: gruppe.leff_mm,
                    m_mm: m,
                    n_mm: n,
                    lb_grenz_mm,
                    abstuetzung,
                    m_pl_knm,
                    zug_kn,
                    ft1_kn,
                    ft2_kn,
                    ft3_kn,
                    ft_rd_kn,
                    grad,
                });
            }
        }
        Ok(ergebnisse)
    }
}
