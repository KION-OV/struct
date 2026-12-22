//! Produktdaten und Wichten fehlen in der Regel in PLAN. Übernommen werden
//! die Dicken und die Herkunft. Erst belegte Eingaben ergeben Eigenlasten.
use super::feld::{toleranz, Gebiet, Platte};
use super::*;
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vorlage {
    pub id: String,
    pub platte: String,
    pub titel: String,
    pub revision: String,
    pub digest: String,
    pub lagen_mm: Vec<(String, f64)>,
}
impl Vorlage {
    pub(super) fn anlegen(&self) -> Aufbau {
        Aufbau {
            name: self.titel.clone(),
            plan: Some(self.clone()),
            lagen: self
                .lagen_mm
                .iter()
                .map(|(material, dicke_mm)| Lage {
                    material: material.clone(),
                    dicke_mm: *dicke_mm,
                    ..Default::default()
                })
                .collect(),
            ..Default::default()
        }
    }
    pub(super) fn entspricht(&self, g: &Aufbau) -> bool {
        self.lagen_mm.len() == g.lagen.len()
            && self
                .lagen_mm
                .iter()
                .zip(&g.lagen)
                .all(|((_, d), l)| (d - l.dicke_mm).abs() < 1e-5)
    }
    pub(super) fn beschreibung(&self) -> String {
        self.lagen_mm
            .iter()
            .map(|(n, d)| format!("{n} {d:.2} mm"))
            .collect::<Vec<_>>()
            .join(" · ")
    }
}
pub(super) fn vorlagen(p: &Plan) -> (Vec<Vorlage>, Vec<String>) {
    let mut v = vec![];
    let mut hinweise = vec![];
    for t in &p.teile {
        let geschoss = p
            .ebenen
            .get(t.geschoss)
            .map(String::as_str)
            .unwrap_or_default();
        let basis = |platte: String, titel: String, lagen_mm: Vec<(String, f64)>| Vorlage {
            id: t.token.clone(),
            platte,
            titel,
            lagen_mm,
            revision: p.bezug.revision.clone(),
            digest: p.bezug.digest.clone(),
        };
        if t.art == "Bodenaufbau" {
            let Some(g) = p.geschosse.get(t.geschoss) else {
                continue;
            };
            let Some(lagen) = g.bodenlagen else {
                hinweise.push(format!("{geschoss} · Gesamtaufbau {:.2} mm. Einzeldicken in PLAN fehlen oder widersprechen der Gesamtdicke. Aufbau selbst belegen.",g.aufbau*1000.));
                continue;
            };
            let lagen_mm = ["Belag", "Estrich", "Trittschalldämmung"]
                .into_iter()
                .zip(lagen)
                .filter(|(_, m)| *m > 1e-8)
                .map(|(n, m)| (n.into(), m * 1000.))
                .collect::<Vec<_>>();
            if !lagen_mm.is_empty() {
                v.push(basis(
                    g.platte.clone(),
                    format!("Fußboden · {geschoss}"),
                    lagen_mm,
                ));
            }
        } else if t.art == "Decke" {
            let Some(raw) = &t.fach.bim else { continue };
            let Some(f) = t.fach.bim_faktor.filter(|x| *x > 0.) else {
                continue;
            };
            let Ok(a) = serde_json::from_value::<crate::plan::bim::Decke>(raw.clone()) else {
                continue;
            };
            let lagen = &a.typ.schichten;
            if !a.gefaelle.is_empty()
                || !a.raender.is_empty()
                || a.oeffnungen.iter().any(|o| o.schichten.is_some())
                || lagen.iter().filter(|l| l.rolle == "tragschicht").count() != 1
                || lagen.iter().any(|l| !pos(l.dicke * f))
            {
                hinweise.push(format!("{geschoss} · BIM-12 {} · getrennte Schichtränder, Öffnungen, Gefälle oder Tragschichten manuell beurteilen.",a.id));
                continue;
            }
            // BIM-12 zählt von der Unterkante aufwärts. Die Lastliste zählt von oben.
            let lagen_mm = lagen
                .iter()
                .rev()
                .filter(|l| l.rolle != "tragschicht")
                .map(|l| {
                    (
                        if l.stoff.trim().is_empty() {
                            l.rolle.clone()
                        } else {
                            format!("{} · {}", l.rolle, l.stoff)
                        },
                        l.dicke * f * 1000.,
                    )
                })
                .collect::<Vec<_>>();
            if !lagen_mm.is_empty() {
                v.push(basis(
                    t.token.clone(),
                    format!("BIM-12 {} · {geschoss}", a.id),
                    lagen_mm,
                ));
            }
        }
    }
    (v, hinweise)
}
impl Buch {
    pub(super) fn schichten_pruefen(&self, p: &Plan) -> R<()> {
        if self.aufbauten.iter().all(|a| a.plan.is_none()) {
            return Ok(());
        }
        let (vorlagen, _) = vorlagen(p);
        for g in &self.aufbauten {
            let Some(a) = &g.plan else { continue };
            let mut r = self
                .raeume
                .iter()
                .filter(|r| !r.ausgenommen && r.aufbau == g.name)
                .peekable();
            if r.peek().is_none() {
                continue;
            }
            if !vorlagen.contains(a) {
                return Err(format!("{} · Schichtbezug aus PLAN fehlt oder ist veraltet. Dicken prüfen und Aufbau neu verknüpfen.",g.name));
            }
            if (!a.entspricht(g)
                || r.any(|r| r.traeger.len() != 1 || !r.traeger.contains(&a.platte)))
                && !beleg(&g.abweichung)
            {
                return Err(format!(
                    "{} · andere Schichtdicken oder Empfänger gegenüber PLAN begründen.",
                    g.name
                ));
            }
        }
        Ok(())
    }
}
impl Raum {
    /// Eine geschlossene Wandachse darf nur ausdrücklich als Vorlage für eine
    /// fehlende Platte dienen. Es werden weder Öffnungen erfunden noch Lager ergänzt.
    pub(super) fn platte_vorschlagen(&self, s: &System, p: &Plan) -> R<Körper> {
        let a = self
            .plan
            .as_ref()
            .ok_or("Aktueller PLAN-Raum erforderlich.")?;
        self.pruefe_quelle(p)?;
        if !self.traeger.is_empty() {
            return Err("Bereits ein Empfänger zugeordnet.".into());
        }
        let v = p
            .raeume
            .iter()
            .find(|r| r.key == a.key && r.offen.is_empty())
            .ok_or("Wandachsen sind mehrdeutig.")?;
        let g = p.geschosse.get(v.geschoss).ok_or("PLAN-Geschoss fehlt.")?;
        let eg = p.ebenen.get(v.geschoss).ok_or("Geschossbezug fehlt.")?;
        if self.geschoss != *eg {
            return Err("Die Geschosszuordnung weicht von PLAN ab.".into());
        }
        let feld = Gebiet::neu(&v.achsen)?;
        let raum = Gebiet::neu(&self.rand)?;
        if (feld.gemeinsam(&raum) - raum.flaeche).abs() > toleranz(raum.flaeche) {
            return Err("Raumbereich liegt nicht vollständig im geschlossenen Wandzug.".into());
        }
        let vorlage = s
            .teile
            .iter()
            .find(|t| t.id == g.platte && t.rolle == Rolle::Tragend && t.flaeche)
            .ok_or("Kontrollierte Geschossplatte als Höheneingabe erforderlich.")?;
        if s.schichtplatten.contains_key(&vorlage.id) || vorlage.b <= 0. || !vorlage.b.is_finite() {
            return Err("Für Sonderquerschnitte die neue Platte manuell konstruieren.".into());
        }
        let pl = Platte::neu(vorlage)?;
        let z = pl.heben(v.achsen[0])[2];
        if pl.neigung() < 1. - 1e-8 || (z - g.mitte).abs() > 1e-6 {
            return Err("Geschossplatte ohne eindeutige horizontale PLAN-Mittellage. Fläche manuell konstruieren.".into());
        }
        for t in s
            .teile
            .iter()
            .filter(|t| t.flaeche && t.rolle == Rolle::Tragend)
        {
            let Ok(q) = Platte::neu(t) else { continue };
            if q.schnitt(&feld).is_some_and(|(_, o)| {
                let [x, y, _] = o.schwerpunkt;
                let nah = |z2: f64| (z - z2).abs() < 0.5 * (vorlage.b + t.b) + 1e-6;
                nah(q.heben([x, y])[2])
                    || v.achsen.iter().any(|&p| nah(q.heben(p)[2]))
                    || t.geschoss == self.geschoss && q.neigung() < 1. - 1e-8
            }) {
                return Err(format!("Wandachsen überdecken Platte {}. Keine weitere Steifigkeit einfügen. Empfänger und Aussparungen prüfen.",t.id));
            }
        }
        let id = format!("Lokal · Platte {} · {}", self.geschoss, self.nummer);
        if s.teile.iter().any(|t| t.id == id) {
            return Err("Lokale Plattenkennung bereits vorhanden.".into());
        }
        let kontur = v.achsen.iter().map(|&[x, y]| [x, y, z]).collect::<Vec<_>>();
        let t=Körper{id,geschoss:self.geschoss.clone(),rolle:Rolle::Tragend,flaeche:true,kontur,
            b:vorlage.b,material:vorlage.material.clone(),e_gpa:vorlage.e_gpa,nu:vorlage.nu,wichte:vorlage.wichte,
            versatz:Some([0.;3]),gelenke:Some([false;2]),gesperrt:true,
            grund:format!("Lokale Ergänzung über Achsen des Raums {} · {}. Referenz für Lage, Dicke und Material {}. Keine PLAN-Platte.",a.key,a.revision,g.platte),
            offen:"Lokale Platte · Anschlüsse, tatsächliche Ausdehnung, Öffnungen, Lagerung, Steifigkeit und Eigengewicht prüfen.".into(),
            ..Default::default()};
        Platte::neu(&t)?;
        Ok(t)
    }
}
