//! Explizite Verbindung zwischen zwei Punkten des Gebäudemodells.
//! Stabenden und Randpunkte folgen der Bauteilgeometrie einschließlich Versatz.
use crate::{
    bilanz::Rolle,
    fem::{norm, Arm, Netz, Punkt},
    system::{minus, plus, Körper, System, R},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Stelle {
    #[default]
    Anfang,
    Ende,
    Ecke(usize),
    Global(Punkt),
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Anschluss {
    pub id: String,
    pub stelle: Stelle,
    pub ziel: String,
    pub bezug: Stelle,
}
impl Stelle {
    pub fn ort(&self, teile: &[Körper], id: &str) -> R<Punkt> {
        let t = if id.is_empty() {
            None
        } else {
            Some(
                teile
                    .iter()
                    .find(|t| t.id == id && t.rolle == Rolle::Tragend)
                    .ok_or_else(|| format!("{id} · tragendes Bauteil fehlt"))?,
            )
        };
        let p = match (self, t) {
            (Self::Global(p), _) => *p,
            (Self::Ecke(i), Some(t)) if t.flaeche => {
                let rand = if t.kontur.is_empty() {
                    crate::polygon::rechteck(t.punkte.ok_or("Flächenrand fehlt")?)
                } else {
                    t.kontur.clone()
                };
                plus(
                    *rand.get(*i).ok_or("Randpunkt fehlt")?,
                    t.versatz.ok_or("Versatz fehlt")?,
                )
            }
            (Self::Anfang | Self::Ende, Some(t)) if !t.flaeche => {
                let achse = t.punkte.ok_or("Stabachse fehlt")?;
                plus(
                    achse[usize::from(matches!(self, Self::Ende))],
                    t.versatz.ok_or("Versatz fehlt")?,
                )
            }
            _ => return Err("Ende am Stab, Ecke an der Fläche oder globalen Punkt wählen".into()),
        };
        if p.iter().any(|v| !v.is_finite() || v.abs() > 1e6) {
            return Err("Anschlusskoordinate ungültig".into());
        }
        Ok(p)
    }
}
impl Anschluss {
    pub fn punkte(&self, teile: &[Körper]) -> R<[Punkt; 2]> {
        if self.id.is_empty() {
            return Err("Bauteil am Armende auswählen".into());
        }
        if self.id == self.ziel {
            return Err("Der Arm darf das eigene Bauteil nicht kurzschließen".into());
        }
        let a = self.bezug.ort(teile, &self.ziel)?;
        let b = self.stelle.ort(teile, &self.id)?;
        if norm(minus(b, a)) < 1e-8 {
            return Err("Arm ohne Länge · gemeinsamen Knoten verwenden".into());
        }
        Ok([a, b])
    }
}
impl System {
    pub(crate) fn anker(&self) -> R<Vec<[Punkt; 2]>> {
        if self.arme.len() > 6000 {
            return Err("Zu viele starre Anschlüsse".into());
        }
        self.arme
            .iter()
            .enumerate()
            .map(|(i, a)| {
                a.punkte(&self.teile)
                    .map_err(|e| format!("Arm {} · {} · {e}", i + 1, a.id))
            })
            .collect()
    }
    pub(crate) fn koppeln(&self, m: &mut Netz, orte: &[[Punkt; 2]]) -> R<()> {
        for (i, (a, &[p, q])) in self.arme.iter().zip(orte).enumerate() {
            let bezug = m.knoten(p);
            let ende = m.knoten(q);
            let auf = |id: &str, k| {
                m.staebe
                    .iter()
                    .any(|(x, y, _, _, s)| s == id && (*x == k || *y == k))
                    || m.schalen
                        .iter()
                        .any(|(punkte, _, s)| s == id && punkte.contains(&k))
            };
            if !auf(&a.id, ende) {
                return Err(format!(
                    "Arm {} · Punkt {q:?} liegt nicht auf {} oder in einer Öffnung",
                    i + 1,
                    a.id
                ));
            }
            if a.ziel.is_empty() {
                crate::polster::einzelwert(m, bezug)?;
                if !m.lager.contains(&bezug) {
                    return Err(format!("Arm {} · kein Lager am Bezugspunkt {p:?}", i + 1));
                }
            } else if !auf(&a.ziel, bezug) {
                return Err(format!(
                    "Arm {} · Bezugspunkt {p:?} liegt nicht auf {}",
                    i + 1,
                    a.ziel
                ));
            }
            m.arme.push(Arm {
                id: a.id.clone(),
                ziel: a.ziel.clone(),
                bezug,
                ende,
                vektor: minus(m.punkte[ende], m.punkte[bezug]),
            });
        }
        m.pruefen()
    }
}
