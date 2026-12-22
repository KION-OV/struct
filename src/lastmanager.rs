//! Vom Raumbuch in das gekoppelte Tragwerk. Der Entwurf und die wirklich
//! übernommenen Lastzeilen sind getrennt und werden vor jedem Lauf verglichen.
use crate::{
    bilanz::Rolle,
    fem::{Netz, Punkt},
    norm::Art,
    plan::{raumdaten::Raum as Planraum, Plan},
    system::{hash, Körper, Last, System, R},
};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod ableitung;
mod bericht;
pub(crate) mod eingang;
mod serien;
mod stellung;
pub(crate) use serien::vorbelegen;
pub(crate) mod feld;
mod planbezug;
mod sicht;
pub(crate) use bericht::bericht;
pub(crate) use sicht::Sicht;
#[cfg(test)]
pub(crate) mod tests;
pub type XY = [f64; 2];

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Buch {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub vorgaben: Option<serien::Vorgaben>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) belegungen: BTreeMap<String, stellung::Stand>,
    pub land: String,
    pub beleg: String,
    pub aufbauten: Vec<Aufbau>,
    pub klassen: Vec<Nutzung>,
    pub raeume: Vec<Raum>,
    pub abgrenzung: String,
    pub abgleich: String,
    pub eigenfall: String,
    pub eigenbeleg: String,
    pub eigen: BTreeSet<String>,
    pub ersetzt: Vec<Last>,
    pub stand: String,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Aufbau {
    pub name: String,
    pub fall: String,
    pub beleg: String,
    pub lagen: Vec<Lage>,
    pub plan: Option<planbezug::Vorlage>,
    pub abweichung: String,
    /// Je m² geneigter realer Fläche, sonst je m² Horizontalprojektion.
    pub geneigt: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lage {
    pub material: String,
    pub dicke_mm: f64,
    pub wichte: f64,
    pub direkt: Option<f64>,
    pub beleg: String,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Nutzung {
    pub name: String,
    pub fall: String,
    pub kategorie: String,
    pub herkunft: String,
    pub qk: Option<f64>,
    pub einzelkn: Option<f64>,
    pub beleg: String,
    pub bedingungen: String,
    pub tabelle: String,
    pub grenze: Option<f64>,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Raum {
    pub nummer: String,
    pub name: String,
    pub geschoss: String,
    pub nutzung: String,
    pub rand: Vec<XY>,
    pub traeger: BTreeSet<String>,
    pub plan: Option<Ursprung>,
    pub aufbau: String,
    pub klasse: String,
    pub stellung: String,
    pub ergaenzung: Vec<Extra>,
    pub begruendung: String,
    pub lokal: String,
    pub ausgenommen: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ursprung {
    pub key: String,
    pub slot: String,
    pub revision: String,
    pub digest: String,
    pub raumstand: String,
    pub waende: Vec<String>,
    pub belag: String,
    pub flaeche: f64,
}
#[derive(Default, Clone, Copy, Debug, PartialEq, Serialize, Deserialize, Eq)]
pub enum Form {
    #[default]
    Raum,
    Teilflaeche,
    Einzelkraft,
    Rechteck,
    Kategorie,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Extra {
    pub name: String,
    pub fall: String,
    pub art: Art,
    pub form: Form,
    pub quelle: String,
    pub wert: f64,
    pub rand: Vec<XY>,
    pub ort: XY,
    pub abmessung: XY,
    pub winkel: f64,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pos {
    /// Horizontale Projektion, Null nur bei echter Einzelkraft.
    pub flaeche: f64,
    pub schwerpunkt: Punkt,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stempel {
    pub raum: String,
    pub geschoss: String,
    pub index: Option<usize>,
    pub herkunft: String,
    pub art: Art,
    pub nutzanteil: bool,
    pub einzelpruefung: bool,
    pub kontur: Vec<XY>,
    pub lage: Pos,
    pub quelle: String,
    pub rechnung: String,
    pub gesamt_kn: f64,
}
#[derive(Default, Clone, Debug, Serialize)]
pub(crate) struct Bilanz {
    pub zeilen: Vec<Last>,
    pub raeume: Vec<Saldo>,
    pub decken: BTreeMap<String, Deckung>,
    /// Vergleich des zurückgestellten Ansatzes auf der aktuellen Fläche.
    /// Bei abweichendem Ansatz oder fehlendem Empfänger bleibt er offen.
    pub zurueckgestellt_kn: Vec<Option<f64>>,
    pub faelle: BTreeMap<String, Eintrag>,
    pub alternativ: BTreeSet<(String, String)>,
    pub hinweise: Vec<String>,
    pub konflikt: Vec<String>,
    pub stand: String,
}
#[derive(Default, Clone, Debug, Serialize)]
pub(crate) struct Saldo {
    pub raum: String,
    pub geschoss: String,
    pub brutto: f64,
    pub netto: f64,
    pub abzug: f64,
    pub ausgeschlossen: bool,
    pub faelle: BTreeMap<String, f64>,
}
#[derive(Default, Clone, Debug, Serialize)]
pub(crate) struct Deckung {
    pub platte: f64,
    /// Reale Plattenfläche ohne Aussparungen, gegebenenfalls geneigt.
    pub oberflaeche: f64,
    /// Ausschließlich diese Raumzuweisungen, ohne Eigengewicht und freie Ansätze.
    pub raum_kn: BTreeMap<String, f64>,
    pub zugeordnet: f64,
    pub frei: f64,
}
#[derive(Default, Clone, Debug, Serialize)]
pub(crate) struct Eintrag {
    pub art: Art,
    pub klasse: String,
    pub summe_kn: f64,
    pub positionen: usize,
    pub lokal: bool,
}
fn name(text: &str) -> bool {
    !text.is_empty()
        && text.trim() == text
        && text.len() <= 256
        && !text.chars().any(char::is_control)
}
fn beleg(text: &str) -> bool {
    text.trim().chars().count() >= 5 && text.len() < 8192
}
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0. && x <= 1e7
}
impl Lage {
    fn g(&self) -> R<f64> {
        if !name(&self.material) {
            return Err("Schicht oder Bauteil benennen.".into());
        }
        match self.direkt {
            Some(q) if pos(q) => Ok(q),
            None if pos(self.dicke_mm) && pos(self.wichte) => {
                Ok(self.dicke_mm * self.wichte / 1000.)
            }
            _ => Err(format!(
                "{} · Dicke in mm und Wichte in kN/m³ oder Flächengewicht in kN/m² ergänzen.",
                self.material
            )),
        }
    }
}
impl Aufbau {
    pub fn berechnen(&self) -> R<f64> {
        if self.lagen.is_empty() || self.lagen.len() > 128 {
            return Err("1 bis 128 Aufbauschichten eingeben.".into());
        }
        let mut g = 0.;
        for l in &self.lagen {
            g += l.g()?
        }
        if pos(g) {
            Ok(g)
        } else {
            Err("Flächengewicht des Aufbaus prüfen.".into())
        }
    }
}
impl Ursprung {
    fn neu(p: &Plan, r: &Planraum) -> Self {
        Self {
            key: r.key.clone(),
            slot: r.slot.clone(),
            revision: p.bezug.revision.clone(),
            digest: p.bezug.digest.clone(),
            raumstand: hash(&(
                &r.key, &r.slot, &r.name, &r.nummer, &r.nutzung, &r.punkte, &r.achsen, &r.waende,
                &r.offen, &r.belag,
            )),
            waende: r.waende.clone(),
            belag: r.belag.clone(),
            flaeche: r.flaeche,
        }
    }
}
impl Raum {
    pub fn aus_plan(p: &Plan, r: &Planraum, s: &System) -> Self {
        let geschoss = p.ebenen.get(r.geschoss).cloned().unwrap_or_default();
        let mut q = Self {
            nummer: r.nummer.clone(),
            name: r.name.clone(),
            geschoss,
            nutzung: r.nutzung.clone(),
            rand: r.punkte.clone(),
            plan: Some(Ursprung::neu(p, r)),
            ..Self::default()
        };
        if r.offen.is_empty() {
            q.vorschlag(s, p.geschosse.get(r.geschoss).map(|g| g.platte.as_str()));
        }
        q
    }
    fn vorschlag(&mut self, s: &System, bevorzugt: Option<&str>) {
        let Ok(g) = feld::Gebiet::neu(&self.rand) else {
            return;
        };
        let moeglich = s
            .teile
            .iter()
            .filter(|t| t.geschoss == self.geschoss && t.flaeche && t.rolle == Rolle::Tragend)
            .filter_map(|t| {
                let b = feld::Platte::neu(t).ok()?;
                let (_, pos) = b.schnitt(&g)?;
                Some((t.id.clone(), pos.flaeche, pos.schwerpunkt[2]))
            })
            .collect::<Vec<_>>();
        let mut z = moeglich
            .iter()
            .filter(|(k, _, _)| Some(k.as_str()) == bevorzugt);
        if let Some((id, _, _)) = z.next() {
            if z.next().is_none() {
                self.traeger.insert(id.clone());
                return;
            }
        }
        if moeglich.len() == 1 {
            self.traeger.insert(moeglich[0].0.clone());
        }
    }
    pub fn titel(&self) -> String {
        format!("{} · {} {}", self.geschoss, self.nummer, self.name)
            .trim()
            .to_owned()
    }
    fn pruefe_quelle(&self, p: &Plan) -> R<()> {
        if let Some(a) = &self.plan {
            let mut treffer = p.raeume.iter().filter(|q| q.key == a.key);
            let q = treffer
                .next()
                .filter(|_| treffer.next().is_none())
                .ok_or("Raum nicht eindeutig in PLAN. Raumbuch abgleichen oder manuell lösen.")?;
            if *a != Ursprung::neu(p, q) {
                return Err(
                    "PLAN-Raum neu abgleichen. Bisherige Lastzuordnung bleibt erhalten.".into(),
                );
            }
            if (!q.offen.is_empty()
                || self.rand != q.punkte
                || p.ebenen.get(q.geschoss) != Some(&self.geschoss))
                && !beleg(&self.lokal)
                && !self.ausgenommen
            {
                return Err("Abweichende Lastfläche oder unklaren Innenrand im Vergleich mit PLAN begründen.".into());
            }
        }
        Ok(())
    }
}
impl Stempel {
    pub fn anzeige(&self, fall: &str) -> String {
        format!(
            "{} · {fall} · {} · {} · {:.3} kN",
            self.geschoss, self.raum, self.herkunft, self.gesamt_kn
        )
    }
    pub(crate) fn netz(&self, id: &str, m: &Netz) -> R<BTreeMap<usize, f64>> {
        feld::gewichte_fem(self, id, m)
    }
}
pub fn pruefen(s: &System, p: &Plan) -> R<()> {
    pruefstand(s, p).map(|_| ())
}
pub(crate) fn pruefstand(s: &System, p: &Plan) -> R<Option<Bilanz>> {
    if let Some(b) = &s.raumlasten {
        return b.pruefen(s, p).map(Some);
    } else if s.lasten.iter().any(|l| l.raum.is_some()) {
        return Err("Raumlast ohne Lastmanager. Ausgangsstand wiederherstellen.".into());
    }
    Ok(None)
}

const PALETTE: [[u8; 3]; 7] = [
    [19, 142, 159],
    [51, 112, 173],
    [132, 109, 166],
    [50, 148, 110],
    [193, 134, 64],
    [122, 156, 76],
    [70, 105, 179],
];
pub(crate) fn raumfarbe(k: &str) -> [u8; 3] {
    if k.is_empty() {
        return [195, 125, 93];
    }
    PALETTE[k
        .bytes()
        .fold(0usize, |x, b| (x * 31 + b as usize) % PALETTE.len())]
}
