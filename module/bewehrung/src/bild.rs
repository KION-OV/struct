//! Stabachsen der Detailplanung. Linien kommen aus der Verlegung, nicht aus Bildschirmkoordinaten.
use super::{Bereich, Plan, Stand};
type P = [f64; 3];
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lage {
    Laengs,
    Buegel,
    MinusX,
    MinusY,
    PlusX,
    PlusY,
    Rand,
    Spannstahl,
}
#[derive(Debug)]
pub struct Linie {
    pub teil: String,
    pub partner: Option<String>,
    /// Teilmodell oder Anschluss innerhalb genau dieses Fachstands.
    pub liste: Option<usize>,
    pub bereich: Bereich,
    pub position: String,
    pub lage: Lage,
    pub d: f64,
    pub punkte_m: Vec<P>,
}
#[derive(Default, Debug)]
pub struct Bild {
    pub eisen: Vec<Linie>,
    pub offen: Vec<String>,
    segmente: usize,
}
impl Bild {
    pub(crate) fn problem(&mut self, teil: &str, hinweis: impl AsRef<str>) {
        if self.offen.len() < 80 {
            self.offen.push(format!("{teil} · {}", hinweis.as_ref()))
        }
    }
    pub(crate) fn stab(
        &mut self,
        teil: &str,
        bereich: Bereich,
        position: String,
        lage: Lage,
        d: f64,
        mut punkte: Vec<P>,
    ) {
        if self.segmente >= 300000 {
            return;
        }
        punkte.dedup_by(|a, b| a.iter().zip(b.iter()).all(|(x, y)| (x - y).abs() < 1e-10));
        if teil.trim().is_empty()
            || !(1.0..=500.).contains(&d)
            || !(2..=8192).contains(&punkte.len())
            || punkte
                .iter()
                .flatten()
                .any(|x| !x.is_finite() || x.abs() > 1e7)
        {
            self.problem(teil, format!("{position} · Lage oder Durchmesser offen."));
            return;
        }
        self.segmente += punkte.len() - 1;
        if self.segmente >= 300000 {
            self.problem(
                teil,
                "Anzeigegrenze 300.000 Segmente erreicht. Darstellung unvollständig.",
            );
            return;
        }
        self.eisen.push(Linie {
            partner: None,
            liste: None,
            teil: teil.into(),
            bereich,
            position,
            lage,
            d,
            punkte_m: punkte,
        })
    }
}
impl Stand {
    pub fn bild(&self, p: &Plan, run: &str) -> Bild {
        let mut b = Bild::default();
        for z in Bereich::ALLE {
            if self.laeufe(z).iter().any(|x| *x != run) {
                b.problem(
                    z.titel(),
                    "Veralteter Lauf. Bewehrung vor Anzeige neu zuordnen.",
                );
                continue;
            }
            match z {
                Bereich::Traeger => {
                    for t in self.fach.alle() {
                        if let Err(e) = crate::kollision::bild(t, &mut b) {
                            b.problem(&t.quelle.plan.member_id, e)
                        }
                    }
                }
                Bereich::Flaechen => {
                    if let Err(e) = crate::flaechen::plattenanschluss::bild(
                        p,
                        &self.flaechen,
                        &self.plattenanschluesse,
                        &mut b,
                    ) {
                        b.problem("Plattenanschlüsse", e)
                    }
                    for f in &self.flaechen {
                        if let Err(e) = f.bild(&mut b) {
                            b.problem(f.kennung(), e)
                        }
                    }
                }
                Bereich::Stuetzen => {
                    if let Some(v) = &self.stuetzenkorb {
                        v.bild(p, &mut b)
                    }
                }
                Bereich::Fundamente => {
                    if let Some(v) = &self.fundament {
                        v.bild(&mut b)
                    }
                }
                Bereich::Pfahlkopf => {
                    if let Some(v) = &self.pfahlkopf {
                        v.bild(&mut b)
                    }
                }
                Bereich::Spannstahl => {
                    if let Some(v) = &self.spannstahl {
                        v.bild(&mut b)
                    }
                }
                Bereich::Zugband => {
                    if let Some(v) = &self.zugband {
                        v.bild(p, &mut b)
                    }
                }
            }
        }
        b
    }
}
