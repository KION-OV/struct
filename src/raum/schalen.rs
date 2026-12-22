//! Kennwerte je Ausgangselement. Dieselbe Auswertung für Farbfeld, Fallhülle,
//! Messstelle und Extremwertsuche. Bei Vergleichswerten kennzeichnet der
//! Schwerpunkt das Bezugsdreieck, nicht den physischen Ort einer Einzelkraft.
use super::*;

pub(super) fn quelle(j: usize) -> &'static str {
    match j {
        10 => "Maximaler Betrag an den Dreiecksecken",
        11 => "RMS der Vektordifferenz · je Ausgangsdreieck",
        12 => "Max. räumliche Wegdifferenz · je Ausgangsdreieck",
        13 => "Q* aus Kantengleichgewicht · größter Betrag je Dreieck",
        14 => "RMS der Vektordifferenz Q* − FEM im Dreieck",
        15 => "Größte Vektordifferenz Q* − FEM im Dreieck",
        16 => "Größter Hauptmomentenbetrag · Kantenmitten",
        17 | 18 => "Q* aus Kantengleichgewicht · lokal in Elementmitte",
        _ => "Elementmitte · lokal",
    }
}

#[derive(Clone, Copy)]
pub(super) struct Kennwert {
    pub wert: f64,
    pub ecke: Option<usize>,
    pub kante: Option<[usize; 2]>,
    v: [f64; 8],
    diagnose: Option<([f64; 2], f64, f64, f64, bool)>,
    vergleich: Option<[f64; 4]>,
}
pub(super) fn lesen(m: &Netz, f: &Fall, i: usize, j: usize) -> Option<Kennwert> {
    let mut v = *f.mitte.get(i)?;
    let mut ecke = None;
    let mut kante = None;
    let mut diagnose = None;
    let vergleich = f.netzvergleich.as_ref().and_then(|a| a.get(i)).copied();
    let wert = match j {
        0..=9 => crate::fem::schalenwert(&v, j),
        10 => {
            let feld = crate::fem::Verlauf::neu(m, f, i).ok()?;
            let mut max = -1.;
            for &k in &m.schalen.get(i)?.0 {
                let q = feld.bei(*m.punkte.get(k)?);
                let b = q[6].hypot(q[7]);
                if b > max {
                    max = b;
                    ecke = Some(k);
                    v = q
                }
            }
            max
        }
        11 | 12 => vergleich?[j - 9],
        13..=15 | 17..=18 => {
            let h = f.schubfeld.as_ref()?.get(i)?.as_ref()?;
            let mut eq = h.bei([1. / 3.; 3]);
            let mut max = if j == 14 {
                h.abstand
            } else if j >= 17 {
                eq[j - 17]
            } else {
                -1.
            };
            if matches!(j, 13 | 15) {
                let feld = crate::fem::Verlauf::neu(m, f, i).ok()?;
                for (ix, &k) in m.schalen.get(i)?.0.iter().enumerate() {
                    let r = feld.bei(m.punkte[k]);
                    let [x, y] = h.ecken[ix];
                    let vgl = if j == 13 {
                        x.hypot(y)
                    } else {
                        (x - r[6]).hypot(y - r[7])
                    };
                    if vgl > max {
                        max = vgl;
                        eq = [x, y];
                        ecke = Some(k);
                        v = r;
                    }
                }
            }
            diagnose = Some((eq, h.abstand, h.sternlast, h.eckanteil, h.sprung > 1e-7));
            max
        }
        16 if m.innenrotation => {
            let feld = crate::fem::Verlauf::neu(m, f, i).ok()?;
            let q = &m.schalen.get(i)?.0;
            let mut max = -1.;
            for h in 0..3 {
                let [a, b] = [q[h], q[(h + 1) % 3]];
                let r = feld.bei(mitte(m.punkte[a], m.punkte[b]));
                let d = crate::fem::schalenwert(&r, 8);
                if d > max {
                    max = d;
                    kante = Some([a, b]);
                    v = r;
                }
            }
            max
        }
        _ => return None,
    };
    wert.is_finite().then_some(Kennwert {
        wert,
        ecke,
        kante,
        diagnose,
        v,
        vergleich,
    })
}
impl Kennwert {
    pub fn detail(&self) -> String {
        let mut text = if let Some(i) = self.ecke {
            format!("K{i} · einseitig · Qx, Qy {:.5?} kN/m", &self.v[6..])
        } else {
            String::new()
        };
        if let Some([a, b]) = self.kante {
            text.push_str(&format!(
                "Mitte K{a}–K{b} · Mx/My/Mxy {:+.4?} kNm/m",
                &self.v[3..6]
            ));
        }
        if let Some((q, d, innen, eck, sprung)) = self.diagnose {
            text.push_str(&format!(
                "\nFEM {:+.4?} kN/m · Q* {q:+.4?} kN/m · RMS Abstand {d:.4} kN/m",
                &self.v[6..]
            ));
            if innen > 1e-7 {
                text.push_str("\nProjizierte Knotenlast im Dreieck.");
            }
            if sprung {
                text.push_str("\nLastübertragung über eine Kante. Ufer getrennt beurteilen.");
            }
            if eck > 1e-7 {
                text.push_str("\nEcke oder Nahtverzweigung. Wirkung nicht eindeutig aufteilbar.");
            }
        }
        if let Some([a, b, d, w]) = self.vergleich {
            if !text.is_empty() {
                text.push('\n')
            }
            text.push_str(&format!("RMS von Q {:.4} → {:.4} kN/m · RMS von ΔQ {:.4} kN/m\nGrößter Abstand der Wegvektoren {:.5} mm",a,b,d,w));
        }
        text
    }
    pub fn ort(&self, m: &Netz, f: &Fall, fall: usize, i: usize, j: usize) -> extrem::Ort {
        let (q, _, name) = &m.schalen[i];
        let lage = |p: &[Punkt]| {
            if let Some([a, b]) = self.kante {
                return mitte(p[a], p[b]);
            }
            self.ecke.map_or_else(
                || {
                    mal(
                        q.iter().map(|&a| p[a]).fold([0.; 3], plus),
                        1. / q.len() as f64,
                    )
                },
                |k| p[k],
            )
        };
        let v = self.v;
        let ort = if let Some(k) = self.ecke {
            format!("Eckknoten K{k}")
        } else {
            quelle(j).into()
        };
        let mut info = String::new();
        if j < 11 {
            info = format!(
                "Lokal · Nx, Ny, Nxy {:.5?} kN/m\nMx, My, Mxy {:.5?} kNm/m\nQx, Qy {:.5?} kN/m\n",
                &v[..3],
                &v[3..6],
                &v[6..]
            );
        }
        info.push_str(&self.detail());
        extrem::Ort {
            wert: self.wert,
            fall,
            id: Some(name.clone()),
            ort: lage(&m.punkte),
            u: lage(&f.u),
            text: format!("{name} · Schale {i} · {ort}"),
            info,
        }
    }
}
