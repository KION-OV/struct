//! Physische Beobachtungslinien im selben globalen Modell. Ein Knotenschnitt
//! prüft das diskrete Gleichgewicht. Die Schnittlinie integriert Spannungs-
//! resultierende auf der vereinbarten Strecke. Beides bleibt unterscheidbar.
use super::{familie, minus, norm, plus, Lauf, Netz, Punkt, System, R};
use crate::{
    fem::{Fall, Verlauf},
    polygon::dot,
    system::{einheit, kreuz},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicBool, Ordering};

mod bauwerk;
pub(crate) mod geschoss;
mod lastgrenze;
pub(crate) mod linie;
mod naht;
pub(crate) mod raum;
pub(crate) mod schub;
mod sicht;
mod ufer;
pub(crate) mod wandufer;
pub(crate) use sicht::eingabe;
pub(crate) use ufer::netzlinien;
#[cfg(test)]
mod tests;

pub type Kraft = [f64; 6];
const EPS: f64 = 1e-8;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, default)]
pub struct Plan {
    pub ebenen: Vec<Ebene>,
    pub linien: Vec<Linie>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wege: Vec<geschoss::Messung>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub grenzen: Option<Grenzen>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Grenzen {
    pub relativ_prozent: f64,
    pub kraft_kn: f64,
    pub moment_knm: f64,
    pub weg_mm: f64,
    pub kraft_kn_m: f64,
    pub moment_knm_m: f64,
    pub quelle: String,
}
impl Default for Grenzen {
    fn default() -> Self {
        Self {
            relativ_prozent: 0.,
            kraft_kn: 0.,
            moment_knm: 0.,
            weg_mm: 0.,
            kraft_kn_m: 0.,
            moment_knm_m: 0.,
            quelle: String::new(),
        }
    }
}
impl Grenzen {
    fn pruefen(&self) -> R<()> {
        if self.quelle.trim().is_empty()
            || !(0. ..100.).contains(&self.relativ_prozent)
            || [
                self.kraft_kn,
                self.moment_knm,
                self.weg_mm,
                self.kraft_kn_m,
                self.moment_knm_m,
            ]
            .iter()
            .any(|v| !v.is_finite() || *v < 0. || (*v == 0. && self.relativ_prozent == 0.))
        {
            return Err("Numerische Ziele · Herkunft, 0 bis unter 100 % relative Toleranz und nichtnegative absolute Anteile eintragen. Mindestens ein Anteil je Einheit muss positiv sein.".into());
        }
        Ok(())
    }
    pub(crate) fn limit(&self, a: f64, b: f64, e: &str) -> f64 {
        let absolut = match e {
            "mm" => self.weg_mm,
            "kN" => self.kraft_kn,
            "kNm" => self.moment_knm,
            "kN/m" => self.kraft_kn_m,
            "kNm/m" => self.moment_knm_m,
            _ => 0.,
        };
        absolut + 0.01 * self.relativ_prozent * a.abs().max(b.abs())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Ebene {
    pub name: String,
    pub punkt: Punkt,
    pub normale: Punkt,
    /// Bei einer geschlossenen Kontrolle ist der Punkt die Mitte und die
    /// Normale die erste Achse. Sonst bleibt der negative Halbraum erhalten.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub kasten: Option<raum::Kasten>,
    /// Knoten auf der Schnittebene gehören zur negativen Seite.
    pub einschliessen: bool,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Linie {
    pub name: String,
    pub id: String,
    pub a: Punkt,
    pub b: Punkt,
    pub positive_seite: bool,
    /// Streifen auf beiden Seiten der Linie in Richtung der Schnittnormalen.
    pub band: [f64; 2],
    pub anschluss: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub netzkante: bool,
    /// Freie, physisch feste Abschnittsgrenzen entlang A → B.
    /// Kein Einfluss auf die Knoten und die Lasten des Rechenmodells.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub stationen_m: Vec<f64>,
}
fn mal(p: Punkt, a: f64) -> Punkt {
    p.map(|x| a * x)
}
fn mitte(a: Punkt, b: Punkt) -> Punkt {
    plus(a, mal(minus(b, a), 0.5))
}
fn summe(a: &mut Kraft, b: Kraft) {
    for (v, w) in a.iter_mut().zip(b) {
        *v += w
    }
}
fn transport(f: Punkt, m: Punkt, r: Punkt) -> Kraft {
    let t = plus(m, kreuz(r, f));
    [f[0], f[1], f[2], t[0], t[1], t[2]]
}
fn zerlege(v: Kraft) -> [Punkt; 2] {
    [[v[0], v[1], v[2]], [v[3], v[4], v[5]]]
}
fn lokal(v: Kraft, basis: [Punkt; 3]) -> Kraft {
    let [f, m] = zerlege(v).map(|p| basis.map(|t| dot(p, t)));
    [f[0], f[1], f[2], m[0], m[1], m[2]]
}
pub(crate) fn addiere(dst: &mut Kraft, v: Kraft, r: Punkt, faktor: f64) {
    let [f, m] = zerlege(v);
    summe(dst, transport(mal(f, faktor), mal(m, faktor), r));
}
fn abbrechen(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Relaxed) {
        Err("Auswertung der Schnitte abgebrochen.".into())
    } else {
        Ok(())
    }
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bericht {
    schema: &'static str,
    run: String,
    pub(crate) cuts: Vec<bauwerk::Schnitt>,
    pub(crate) lines: Vec<linie::Strecke>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) movement_pairs: Vec<geschoss::Daten>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub(crate) pads: Vec<crate::polster::Daten>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) shear_recovery: Option<schub::Kontrolle>,
}
impl Bericht {
    pub(crate) fn neu(s: &System, run: &str, m: &Netz, l: &Lauf, stop: &AtomicBool) -> R<Self> {
        let mut b = Self {
            schema: "kionov.section-balance/1",
            run: run.into(),
            pads: crate::polster::bericht(s, m, l, stop)?,
            shear_recovery: schub::Kontrolle::neu(s, run, m, l, stop)?,
            ..Default::default()
        };
        if let Some(plan) = &s.schnitte {
            if l.faelle.len() != m.faelle.len() {
                return Err("Schnittprüfung · Fälle unvollständig.".into());
            }
            for p in &plan.ebenen {
                abbrechen(stop)?;
                b.cuts
                    .push(p.rechnen(s, m, l, b.shear_recovery.as_ref(), stop)?)
            }
            for p in &plan.linien {
                abbrechen(stop)?;
                let mut linie = p.rechnen(s, m, l, stop)?;
                if let Some(q) = b.shear_recovery.as_ref() {
                    schub::zonen::auswerten(&mut linie, q, s, m, l, stop)?;
                }
                b.lines.push(linie);
            }
            b.movement_pairs = geschoss::auswerten(&plan.wege, s, m, l, stop)?;
        }
        if let Some(q) = &mut b.shear_recovery {
            for z in &mut q.cases {
                z.schnitt.clear();
            }
        }
        Ok(b)
    }
}
impl Plan {
    pub fn pruefen(&self, s: &System, m: &Netz) -> R<()> {
        let mut namen = BTreeSet::new();
        if self.ebenen.len() + self.linien.len() + self.wege.len() > 128 {
            return Err(
                "Bis zu 128 Kontrollschnitte und Messpaare zusammen je Entwurf angeben.".into(),
            );
        }
        for name in self
            .ebenen
            .iter()
            .map(|x| &x.name)
            .chain(self.linien.iter().map(|x| &x.name))
            .chain(self.wege.iter().map(|x| &x.name))
        {
            if name.trim().is_empty()
                || name.trim() != name
                || name.len() > 160
                || !namen.insert(name.to_lowercase())
            {
                return Err(
                    "Schnitte mit eindeutigen Namen ohne Leerzeichen am Rand kennzeichnen.".into(),
                );
            }
        }
        if let Some(g) = &self.grenzen {
            g.pruefen()?;
        }
        if !self.ebenen.is_empty()
            && m.verhalten
                .values()
                .any(|v| *v == crate::system::Verhalten::ZweiteOrdnung)
        {
            return Err("Räumlicher Knotenschnitt · Stäbe nach Theorie II. Ordnung erfordern Gleichgewicht in verformter Lage. Hier nur lineare Kinematik, ggf. mit Kontakt oder Ausfall. Schalenlinien bleiben möglich.".into());
        }
        // Die Geometrie liegt genau einmal am Schnitt. Die Mittelwerte
        // werden nacheinander je Fall gebildet. Keine Kopie des Streifens
        // und keine Fallmatrix an den Quadraturpunkten im Speicher.
        let mut aufwand = 0usize;
        let mut streifen = 0usize;
        let mut flaechen = 0usize;
        for v in &self.ebenen {
            v.seiten(m)?;
            if v.kasten.is_some() {
                let raum = v.raum()?;
                aufwand += raum.anzahl(m);
            }
            aufwand += s.teile.len();
        }
        for v in &self.linien {
            if !v.stationen_m.is_empty() && !s.schubkontrolle && !s.innenrotation {
                return Err(format!("{} · Für feste Messabschnitte die Schubkontrolle einschalten oder die Zwischenstationen entfernen.",v.name));
            }
            v.stationierung()?;
            let feld = v.geometrie(m).map_err(|e| format!("{} · {e}", v.name))?;
            aufwand += feld.anzahl_pro_fall();
            streifen += feld.streifen.len();
            flaechen += feld.elemente_im_band();
            aufwand += 4 * v.stationen_m.len();
        }
        geschoss::pruefen(&self.wege, m)?;
        aufwand += self.wege.len() * 2;
        let faelle = m.faelle.len();
        let plaetze = aufwand.saturating_mul(faelle).saturating_add(streifen);
        if plaetze > 500_000 {
            return Err(format!("{streifen} Streifengewichte und {aufwand} Anteile × {faelle} Fälle überschreiten 500.000 Einträge. Schnittumfang prüfen."));
        }
        let grenze = crate::system::MAX_ANTWORTEN;
        if flaechen.saturating_mul(faelle) > grenze {
            return Err(format!("{flaechen} Streifenelemente × {faelle} Fälle überschreiten {grenze} Feldauswertungen. Überlappende Messbänder prüfen."));
        }
        Ok(())
    }
}
