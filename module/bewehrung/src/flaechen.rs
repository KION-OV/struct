//! Platten und Wände mit gemeinsamem Bezug zum STRUCT-Gesamtlauf.
use crate::{
    flaechenstahl::{self as ec2, Eingabe, Last},
    plan::Plan,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
mod ausgabe;
mod daten;
mod gebaeude;
mod geometrie;
mod import;
mod lagenwahl;
#[path = "plattenanschluss.rs"]
pub(crate) mod plattenanschluss;
#[path = "plattenschub.rs"]
mod plattenschub;
pub(crate) mod randstahl;
mod sicht;
#[cfg(test)]
mod tests;
mod varianten;
pub use ausgabe::export;
pub use sicht::Sicht;
type R<T> = Result<T, String>;
type Punkt = [f64; 2];
type Ort = [f64; 3];
const MAX_LASTEN: usize = 131_072;
const LAGEN: [&str; 4] = ["Unterseite X", "Unterseite Y", "Oberseite X", "Oberseite Y"];
const SEITEN: [&str; 4] = ["−Z · X", "−Z · Y", "+Z · X", "+Z · Y"];
const FAMILIEN: [&str; 4] = ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"];

fn hex(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}
fn hash(v: &impl Serialize) -> String {
    hex(&serde_json::to_vec(v).expect("Fachwerte serialisierbar"))
}
fn dot(a: Ort, b: Ort) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn kreuz(a: Ort, b: Ort) -> Ort {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn minus(a: Ort, b: Ort) -> Ort {
    std::array::from_fn(|i| a[i] - b[i])
}
fn einheit(a: Ort) -> R<Ort> {
    let len = dot(a, a).sqrt();
    if len < 1e-8 || !len.is_finite() {
        return Err("Entartete Richtung.".into());
    }
    Ok(a.map(|x| x / len))
}
fn gleich(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-7 * (1. + x.abs().max(y.abs()))
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Element {
    id: usize,
    punkte: [Punkt; 3],
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Herkunft {
    id: String,
    quelle: String,
    modell: String,
    snapshot: String,
    lauf: String,
    bericht: String,
    land: String,
    region: String,
    regel: String,
    probe: bool,
    geprueft: bool,
    stoff: String,
    stand: String,
    kombinationen: BTreeMap<String, BTreeMap<String, f64>>,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Feld {
    id: String,
    land: String,
    region: String,
    grundlage: String,
    dicke_mm: f64,
    nullpunkt_m: Ort,
    achsen: [Ort; 3],
    ringe_mm: Vec<Vec<Punkt>>,
    netz: daten::Liste<Element>,
    #[serde(with = "daten::paket")]
    lasten: daten::Liste<Last>,
    #[serde(skip)]
    merkmal: daten::Merkmal,
    winkel_grad: f64,
    herkunft: Option<Herkunft>,
    quelle: String,
    eingabe: Eingabe,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    durchstanzen: Option<crate::durchstanzen::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deckung: Option<crate::deckung::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    randstahl: Option<randstahl::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    plattenschub: Option<plattenschub::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verformung: Option<crate::plattenverformung::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wandabgleich: Option<crate::wandabgleich::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wandanschluss: Option<crate::wandanschluss::Eingabe>,
    stahl: String,
    dichte: f64,
    betrachter: String,
    bestaetigt: String,
    #[serde(default)]
    randstart: [Option<f64>; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    rastergrenze: Option<[f64; 4]>,
    #[serde(default)]
    lagerlaenge_mm: Option<f64>,
}
impl Default for Feld {
    fn default() -> Self {
        Self {
            id: String::new(),
            land: String::new(),
            region: String::new(),
            grundlage: String::new(),
            dicke_mm: 0.,
            nullpunkt_m: [0.; 3],
            achsen: [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]],
            ringe_mm: vec![vec![[0.; 2]; 4]],
            netz: vec![].into(),
            lasten: vec![].into(),
            merkmal: Default::default(),
            winkel_grad: 0.,
            herkunft: None,
            quelle: String::new(),
            eingabe: Eingabe::default(),
            durchstanzen: None,
            deckung: None,
            randstahl: None,
            plattenschub: None,
            verformung: None,
            wandabgleich: None,
            wandanschluss: None,
            stahl: String::new(),
            dichte: 0.,
            betrachter: String::new(),
            bestaetigt: String::new(),
            randstart: [None; 4],
            rastergrenze: None,
            lagerlaenge_mm: None,
        }
    }
}
impl Feld {
    fn quelle_hash(&self) -> String {
        let herkunft = self.herkunft.as_ref().map(|h| {
            (
                &h.id,
                &h.quelle,
                &h.modell,
                &h.snapshot,
                &h.lauf,
                &h.bericht,
                &h.land,
                &h.region,
                &h.regel,
                h.probe,
                h.geprueft,
                &h.stoff,
                &h.kombinationen,
            )
        });
        let kurz = hash(&(
            &self.id,
            &self.land,
            &self.region,
            &self.grundlage,
            self.dicke_mm,
            self.nullpunkt_m,
            self.achsen,
            &self.ringe_mm,
            &herkunft,
        ));
        let basis = self.merkmal.wert(kurz, &self.netz, &self.lasten, || {
            hash(&(
                &self.id,
                &self.land,
                &self.region,
                &self.grundlage,
                self.dicke_mm,
                self.nullpunkt_m,
                self.achsen,
                &self.ringe_mm,
                &self.netz,
                &self.lasten,
                herkunft,
            ))
        });
        if let Some(q) = &self.wandabgleich {
            hash(&("Wandabschnitte", &basis, q.kennung()))
        } else {
            basis
        }
    }
    fn stand(&self) -> String {
        let mut stand = hash(&(
            self.quelle_hash(),
            &self.eingabe,
            self.winkel_grad,
            &self.stahl,
            self.dichte,
            &self.quelle,
            &self.betrachter,
            self.randstart,
            self.lagerlaenge_mm,
        ));
        if let Some(v) = &self.durchstanzen {
            stand = hash(&(&stand, v));
        }
        if let Some(v) = &self.rastergrenze {
            stand = hash(&(&stand, v));
        }
        if let Some(v) = &self.deckung {
            stand = hash(&("Betondeckung", &stand, v));
        }
        if let Some(v) = &self.randstahl {
            stand = hash(&("Randstahl", &stand, v));
        }
        if let Some(v) = &self.verformung {
            stand = hash(&("Plattenverformung", &stand, v));
        }
        if let Some(v) = &self.wandabgleich {
            stand = hash(&("Wandabgleich", &stand, v));
        }
        if let Some(v) = &self.wandanschluss {
            stand = hash(&("Wandanschluss", &stand, v));
        }
        if let Some(v) = &self.plattenschub {
            stand = hash(&("Plattenschub/1", &stand, v));
        }
        stand
    }
    fn anschlussbezug(&self) -> R<crate::wandanschluss::Bezug<'_>> {
        let b = self.wandbezug()?;
        let h = self.herkunft.as_ref().ok_or("STRUCT-Wand fehlt.")?;
        let stoff = self.eingabe.material();
        Ok(crate::wandanschluss::Bezug {
            name: b.id,
            id: b.quell_id,
            lauf: b.lauf,
            bericht: b.bericht,
            snapshot: &h.snapshot,
            land: b.land,
            region: b.region,
            probe: b.probe,
            dicke: b.h,
            achsen: b.achsen,
            ursprung: b.nullpunkt_m,
            kontur: b.ringe_mm,
            faelle: self
                .lasten
                .iter()
                .filter(|l| l.art == "ULS_STR")
                .map(|l| l.fall.clone())
                .collect(),
            fck: stoff[0],
            fyk: stoff[1],
        })
    }
    fn zusatzstaebe(
        &self,
        plan: &geometrie::Verlegung,
        nachweis: Option<&ec2::Ergebnis>,
    ) -> R<(
        Option<randstahl::Ergebnis>,
        Option<crate::wandanschluss::Ergebnis>,
    )> {
        let rand = self
            .randstahl
            .as_ref()
            .map(|v| randstahl::rechnen(v, self, plan))
            .transpose()?;
        let Some(v) = &self.wandanschluss else {
            return Ok((rand, None));
        };
        let w = self
            .wandabgleich
            .as_ref()
            .ok_or("Anschlüsse benötigen einen aktuellen Wandabgleich.")?;
        let null = Default::default();
        let k = crate::wandanschluss::Kontext {
            b: self.anschlussbezug()?,
            stahl: &self.eingabe,
            lagen: ec2::lagen(&self.eingabe, self.dicke_mm)?,
            grund: Self::wandstaebe(plan),
            zusatz: rand
                .as_ref()
                .map(|q| q.staebe.as_slice())
                .unwrap_or_default(),
            haken: w.haken(),
            dichte: self.dichte,
            lager: self.lagerlaenge_mm,
            spannung: nachweis.map(|n| &n.anschluss).unwrap_or(&null),
            vollstaendig: nachweis.is_some_and(|n| {
                n.ohne_bedarf.is_empty()
                    && !n.ungesichert
                    && n.fehler.is_empty()
                    && !n.je_element.is_empty()
            }),
            zusatz_sigma: self
                .randstahl
                .as_ref()
                .map_or(0., |q| q.anschlussspannung()),
        };
        let a = crate::wandanschluss::rechnen(v, &k)?;
        let neu = randstahl::anschliessen(self, self.randstahl.as_ref(), rand, &a)?;
        Ok((Some(neu), Some(a)))
    }
    fn wandbezug(&self) -> R<crate::wandabgleich::Bezug<'_>> {
        let h = self
            .herkunft
            .as_ref()
            .ok_or("Wandabschnitt ohne STRUCT-Bezug.")?;
        if !self.eingabe.wand || self.achsen[1][2] < 1. - 1e-8 || self.winkel_grad.abs() > 1e-9 {
            return Err("Für den STRUCT-Wandabgleich die lotrechte Y-Achse und unveränderte Lagenrichtungen beibehalten.".into());
        }
        Ok(crate::wandabgleich::Bezug {
            id: &h.id,
            quell_id: &h.quelle,
            lauf: &h.lauf,
            bericht: &h.bericht,
            land: &self.land,
            region: &self.region,
            material: &h.stoff,
            probe: h.probe,
            h: self.dicke_mm,
            achsen: self.achsen,
            nullpunkt_m: self.nullpunkt_m,
            ringe_mm: &self.ringe_mm,
            netz: self.netz.iter().map(|e| (e.id, e.punkte)).collect(),
            lasten: &self.lasten,
        })
    }
    fn wandstaebe(plan: &geometrie::Verlegung) -> Vec<crate::wandabgleich::Grundstab> {
        plan.staebe
            .iter()
            .map(|s| crate::wandabgleich::Grundstab {
                lage: s.lage,
                pos: s.pos,
                d: s.d,
                a: s.a,
                b: s.b,
                start_m: s.start_m,
                ende_m: s.ende_m,
            })
            .collect()
    }
    fn wandpruefung(
        &self,
        v: &crate::wandabgleich::Eingabe,
        plan: &geometrie::Verlegung,
        rand: Option<&randstahl::Ergebnis>,
        deckung_geprueft: bool,
        bedarf: &BTreeMap<usize, [f64; 4]>,
    ) -> R<crate::wandabgleich::Ergebnis> {
        self.wandpruefung_mit(v, plan, rand, deckung_geprueft, bedarf, None)
    }
    fn wandpruefung_mit(
        &self,
        v: &crate::wandabgleich::Eingabe,
        plan: &geometrie::Verlegung,
        rand: Option<&randstahl::Ergebnis>,
        deckung_geprueft: bool,
        bedarf: &BTreeMap<usize, [f64; 4]>,
        anschluss: Option<&crate::wandanschluss::Ergebnis>,
    ) -> R<crate::wandabgleich::Ergebnis> {
        let lagen = ec2::lagen(&self.eingabe, self.dicke_mm)?;
        let (ersatzbreite, kanten) = if rand.is_some() {
            self.randstahl
                .as_ref()
                .map(|v| v.wanddetails())
                .unwrap_or_default()
        } else {
            Default::default()
        };
        let k = crate::wandabgleich::Ausfuehrung {
            anschluss,
            h: self.dicke_mm,
            lagen,
            abstand: plan.abstand_mm,
            material: self.eingabe.material(),
            gzg: self.eingabe.gzg_material(),
            dg: self.eingabe.groesstkorn(),
            wk: self.eingabe.wand_rissgrenze(),
            deckung: self.eingabe.deckung_mm,
            aussen_v: self.eingabe.aussen_y,
            rand_mm: self.eingabe.rand_mm,
            licht: lagen.map(|l| self.eingabe.min_licht_fuer_mm(l[0])),
            staebe: Self::wandstaebe(plan),
            kanten: anschluss
                .map(|a| {
                    a.raender
                        .iter()
                        .map(|r| crate::wandabgleich::Kante {
                            ring: r.ring,
                            kante: r.kante,
                            art: r.art.clone(),
                            beleg: r.beleg.clone(),
                            teilung: r.teilung_mm,
                            as_seite: r.as_mm2,
                        })
                        .collect()
                })
                .unwrap_or(kanten),
            ersatzbreite,
            zusatz: rand
                .map(|r| {
                    r.staebe
                        .iter()
                        .map(|s| crate::wandabgleich::Zusatz {
                            ring: s.ring,
                            kante: s.kante,
                            pos: s.pos,
                            d: s.d,
                            form: s.form.clone(),
                            lokal: s.lokal_mm.clone(),
                            lbd: s.lbd_mm,
                        })
                        .collect()
                })
                .unwrap_or_default(),
            rand_fehler: rand.map(|r| r.fehler.as_slice()).unwrap_or_default(),
            rand_offen: rand.map(|r| r.offen.as_slice()).unwrap_or_default(),
            deckung_geprueft,
            bedarf,
        };
        crate::wandabgleich::rechnen(v, &self.wandbezug()?, &k)
    }
    fn verformungskontext<'a>(
        &'a self,
        plan: &geometrie::Verlegung,
        lasten: &'a [Last],
    ) -> R<crate::plattenverformung::Kontext<'a>> {
        Ok(crate::plattenverformung::Kontext {
            land: &self.land,
            region: &self.region,
            h: self.dicke_mm,
            eben: !self.eingabe.wand && self.achsen[2][2] >= 1. - 1e-8,
            fck: self.eingabe.material()[0],
            fyk: self.eingabe.material()[1],
            gzg: self.eingabe.gzg_material(),
            lagen: ec2::lagen(&self.eingabe, self.dicke_mm)?,
            ringe: self.grundriss(),
            netz: self
                .netz
                .iter()
                .map(|t| (t.id, t.punkte.map(|x| self.lokal(x))))
                .collect(),
            staebe: plan
                .staebe
                .iter()
                .map(|s| crate::plattenverformung::Stab {
                    lage: s.lage,
                    pos: s.pos,
                    d: s.d,
                    a: s.a,
                    b: s.b,
                })
                .collect(),
            lasten,
        })
    }
    fn durchstanzdaten(&self, plan: &geometrie::Verlegung) -> R<Stanzdaten> {
        if self.eingabe.wand || self.achsen[2][2] < 1. - 1e-8 {
            return Err(
                "Für den Durchstanznachweis ist eine horizontale Platte erforderlich.".into(),
            );
        }
        let mut lagen = ec2::lagen(&self.eingabe, self.dicke_mm)?;
        for (i, q) in lagen.iter_mut().enumerate() {
            q[1] = plan.abstand_mm[i]
                .ok_or("Durchstanzen erfordert je Lage mindestens zwei Stabachsen.")?;
        }
        let faelle: Vec<_> = self
            .lasten
            .iter()
            .filter(|l| l.art == "ULS_STR")
            .map(|l| l.fall.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        if faelle.is_empty() {
            return Err("Die Platte hat keine STR-Kombination.".into());
        }
        Ok(Stanzdaten {
            land: self.land.clone(),
            region: self.region.clone(),
            dicke: self.dicke_mm,
            ringe: self.grundriss(),
            lagen,
            faelle,
        })
    }
    fn lagnamen(&self) -> [&'static str; 4] {
        if self.eingabe.wand {
            SEITEN
        } else {
            LAGEN
        }
    }
    fn lokal(&self, x: Punkt) -> Punkt {
        let (s, c) = self.winkel_grad.to_radians().sin_cos();
        [c * x[0] + s * x[1], -s * x[0] + c * x[1]]
    }
    fn global(&self, p: Punkt, z: f64) -> Ort {
        let (s, c) = self.winkel_grad.to_radians().sin_cos();
        let [u, v] = [c * p[0] - s * p[1], s * p[0] + c * p[1]];
        std::array::from_fn(|i| {
            self.nullpunkt_m[i]
                + (u * self.achsen[0][i] + v * self.achsen[1][i] + z * self.achsen[2][i]) * 1e-3
        })
    }
    fn grundriss(&self) -> Vec<Vec<Punkt>> {
        self.ringe_mm
            .iter()
            .map(|r| r.iter().map(|&q| self.lokal(q)).collect())
            .collect()
    }
    fn bezug(&self, p: &Plan) -> R<()> {
        if let Some(a) = &self.wandanschluss {
            a.bindung(p, &self.anschlussbezug()?)?;
        }
        if let Some(h) = &self.herkunft {
            let b = &p.bezug;
            let aktuell =
                crate::planauftrag::snapshot(&b.projekt_id, &h.modell, &b.revision, &b.digest);
            if p.eigen()
                || b.beispiel
                || p.modell.as_ref().is_some_and(|id| id != &h.modell)
                || !quelle_vorhanden(p, &h.quelle)
                || aktuell != h.snapshot
                || self.id != h.id
                || h.stand != self.quelle_hash()
                || self.region != h.region
                || self.land != h.land
                || self.grundlage != h.regel
            {
                return Err(format!(
                    "{} · Die Fläche passt nicht zum PLAN- und STRUCT-Stand. Erneut importieren.",
                    self.id
                ));
            }
            gebaeude::planplatte(p, self, &h.quelle)?;
        }
        Ok(())
    }
    fn vorbereiten(&self) -> R<(geometrie::Verlegung, Vec<Last>)> {
        if self.id.trim().is_empty()
            || self.id.len() > 256
            || self.betrachter.trim().is_empty()
            || self.quelle.trim().len() < 5
            || self.grundlage.trim().is_empty()
            || !matches!(self.land.as_str(), "AT" | "DE")
            || self.region.trim().is_empty()
        {
            return Err("Kennung, Land, Bundesland, Bemessungsgrundlage, Eingabequelle und Bearbeitung ergänzen.".into());
        }
        if self.stahl.trim().is_empty() || !(6000.0..=9000.0).contains(&self.dichte) {
            return Err("Stahlsorte und Dichte in kg/m³ angeben.".into());
        }
        if !(40.0..=5000.0).contains(&self.dicke_mm)
            || self.winkel_grad.abs() > 360.
            || !self.winkel_grad.is_finite()
        {
            return Err("Dicke oder Verlegerichtung außerhalb des Rechenbereichs.".into());
        }
        if self.eingabe.wand && (self.achsen[1][2] < 1. - 1e-8 || self.winkel_grad.abs() > 1e-9) {
            return Err(
                "Wände benötigen die vertikale Y-Richtung und unverdrehte Bewehrungsachsen.".into(),
            );
        }
        if !self.eingabe.wand && self.achsen[2][2].abs() < 1e-7 {
            return Err("Senkrechte Fläche als Wand behandeln.".into());
        }
        if self.herkunft.is_some() && self.netz.is_empty() {
            return Err("STRUCT-Netz fehlt.".into());
        }
        if self.herkunft.is_none() && !self.netz.is_empty() {
            return Err("Netz ohne STRUCT-Herkunft.".into());
        }
        if self.lasten.is_empty() || self.lasten.len() > MAX_LASTEN {
            return Err(format!(
                "Zwischen 1 und {MAX_LASTEN} Schnittgrößensätze erforderlich."
            ));
        }
        let ids = self.netz.iter().map(|e| e.id).collect::<BTreeSet<_>>();
        let mut schluessel = BTreeSet::new();
        let mut arten = BTreeMap::new();
        let mut werte = self.lasten.to_vec();
        let feld = werte[0].feld.is_some();
        if feld && self.herkunft.is_none() || werte.iter().any(|l| l.feld.is_some() != feld) {
            return Err(
                "Feldverlauf nur vollständig aus einer zugeordneten STRUCT-Fläche übernehmen."
                    .into(),
            );
        }
        let (s, c) = self.winkel_grad.to_radians().sin_cos();
        for f in &mut werte {
            if !FAMILIEN.contains(&f.art.as_str())
                || f.fall.trim().is_empty()
                || !schluessel.insert((f.element, f.fall.trim().to_owned()))
                || arten
                    .insert(f.fall.trim().to_owned(), f.art.clone())
                    .is_some_and(|a| a != f.art)
                || !f.werte.iter().all(|v| v.is_finite() && v.abs() < 1e10)
                || (self.herkunft.is_some() && !ids.contains(&f.element))
                || (self.herkunft.is_none() && f.element != 0)
            {
                return Err(
                    "Je Element und eindeutiger Kombination genau einen gültigen Satz eingeben."
                        .into(),
                );
            }
            f.werte = drehen(f.werte, c, s, 1.);
            if let Some(d) = f.feld.as_deref_mut() {
                *d = felddrehung(*d, c, s, 1., 1.);
            }
        }
        if !werte.iter().any(|f| f.art == "ULS_STR") {
            return Err("Tragfähigkeitskombination ULS_STR fehlt.".into());
        }
        if self.herkunft.is_some() && werte.len() != ids.len() * arten.len() {
            return Err("Unvollständige Abdeckung der Schalenkombinationen.".into());
        }
        let lagen = ec2::lagen(&self.eingabe, self.dicke_mm)?;
        let plan = geometrie::verlegen(self, lagen)?;
        Ok((plan, werte))
    }
    fn rechnen(&self) -> R<Ergebnis> {
        let stand = self.stand();
        if self.bestaetigt != stand {
            return Err(format!(
                "{} · Eingaben und Bezugsachsen für diesen Stand bestätigen.",
                self.id
            ));
        }
        self.details(Some(stand))
    }
    // Ein Variantenlauf erhält weder einen bestätigten Eingabestand noch
    // eine zum Planexport passende Ergebniskennung.
    fn details(&self, bestaetigung: Option<String>) -> R<Ergebnis> {
        let (plan, lasten) = self.vorbereiten()?;
        let berechnen = if bestaetigung.is_some() {
            ec2::rechnen_mit_raster
        } else {
            ec2::vorbemessen
        };
        let stand = bestaetigung.unwrap_or_default();
        let nachweis = berechnen(
            &self.eingabe,
            self.dicke_mm,
            &self.land,
            &self.region,
            &lasten,
            plan.abstand_mm,
        )?;
        let mut offen = plan.offen.clone();
        if let Some(h) = &self.herkunft {
            if h.probe {
                offen.push("Synthetische Einwirkungen aus STRUCT.".into())
            }
            if !h.geprueft {
                offen.push("Der STRUCT-Lauf ist als ungeprüft gekennzeichnet.".into())
            }
        } else {
            offen.push("Manuelle Flächenwerte gelten für die gesamte Fläche. Vollständigkeit gesondert beurteilen.".into())
        }
        let verformung = if let Some(v) = &self.verformung {
            let k = self.verformungskontext(&plan, &lasten)?;
            let q = crate::plattenverformung::rechnen(v, &k, &nachweis.je_element)?;
            offen.extend(q.offen.iter().cloned());
            offen.push("Die Streifen gelten für die gewählten Achsen. Abdeckung der Auflagerstreifen und globale Plattenverformung gesondert nachweisen.".into());
            Some(q)
        } else {
            if !self.eingabe.wand {
                offen.push("Auflagerstreifen und Durchbiegung gesondert untersuchen.".into())
            }
            None
        };
        let (randstahl, mut wandanschluss) = self.zusatzstaebe(&plan, Some(&nachweis))?;
        let plattenschub = if let Some(v) = &self.plattenschub {
            let q = plattenschub::rechnen(v, self, &plan, &lasten, &nachweis, randstahl.as_ref())?;
            offen.extend(q.offen.iter().cloned());
            Some(q)
        } else {
            None
        };
        if let Some(e) = &randstahl {
            offen.extend(e.offen.iter().cloned())
        }
        let deckung = if let Some(v) = &self.deckung {
            let g = geometrie::deckung(self, &plan, randstahl.as_ref())?;
            let e = g.pruefen(
                v,
                &self.land,
                &self.region,
                &self.id,
                self.eingabe.material()[0],
                Some(self.eingabe.groesstkorn()),
            )?;
            offen.extend(e.offen.iter().cloned());
            Some(e)
        } else {
            offen.push("Exposition, Dauerhaftigkeit und Betondeckung der Verlegung prüfen.".into());
            None
        };
        let wandabgleich = if let Some(v) = &self.wandabgleich {
            let geprueft = deckung
                .as_ref()
                .is_some_and(|s| s.offen.is_empty() && s.fehler.is_empty());
            let q = self.wandpruefung_mit(
                v,
                &plan,
                randstahl.as_ref(),
                geprueft,
                &nachweis.je_element,
                wandanschluss.as_ref(),
            )?;
            if let Some(a) = &mut wandanschluss {
                v.horizontal(&q, a);
                offen.extend(a.offen.iter().cloned());
            }
            offen.extend(q.offen.iter().cloned());
            Some(q)
        } else {
            if self.eingabe.wand {
                offen.push("Keine zugeordneten STRUCT-Wandabschnitte. Längskräfte, Stabilität, Randbedingungen und Querabstützung gesondert untersuchen.".into());
            }
            None
        };
        let durchstanzen = if let Some(v) = &self.durchstanzen {
            let k = self.durchstanzdaten(&plan)?;
            if self.eingabe.material() != [v.fck, v.fyk, v.gamma_c, v.gamma_s, v.alpha_cc] {
                return Err("Durchstanzen und Flächenbemessung müssen dieselben Materialwerte und Teilsicherheiten verwenden.".into());
            }
            if self
                .lasten
                .iter()
                .any(|l| l.art == "ULS_STR" && l.werte[..3].iter().any(|x| x.abs() > 1e-6))
            {
                return Err("Das Durchstanzmodell gilt ohne Membrankräfte. Diese Fläche benötigt einen gesonderten Nachweis.".into());
            }
            let d = crate::durchstanzen::rechnen(v, &k.kontext())?;
            offen.extend(d.offen.iter().cloned());
            Some(d)
        } else {
            if !self.eingabe.wand {
                offen.push("Erfordernis und Nachweis für Durchstanzen prüfen.".into())
            }
            None
        };
        offen.push(
            "Verankerung, Rand- und Anschlussbewehrung sowie konstruktive Details prüfen.".into(),
        );
        offen.extend(nachweis.offen.iter().cloned());
        Ok(Ergebnis {
            stand,
            plan,
            nachweis,
            durchstanzen,
            deckung,
            randstahl,
            plattenschub,
            verformung,
            wandabgleich,
            wandanschluss,
            offen,
        })
    }
}
fn quelle_vorhanden(p: &Plan, id: &str) -> bool {
    p.index(id).is_some()
        || p.hoehen
            .iter()
            .any(|e| e.platte.as_deref() == Some(id) || e.dach.as_deref() == Some(id))
        || p.koerper
            .iter()
            .any(|k| k.token.as_deref() == Some(id) || k.bezug == id)
}
pub fn pruefe_zuordnung(felder: &[Feld], p: &Plan) -> R<()> {
    if felder.len() > 2048 {
        return Err("Höchstens 2048 Flächen je Projekt.".into());
    }
    let mut ids = BTreeSet::new();
    let mut lauf = None;
    for f in felder {
        if !ids.insert(&f.id) {
            return Err("Flächenkennung mehrfach vergeben.".into());
        }
        if f.lasten.len() > MAX_LASTEN
            || f.ringe_mm.iter().map(Vec::len).sum::<usize>() > 1500
            || f.netz.len() > MAX_LASTEN
        {
            return Err("Flächendaten überschreiten den unterstützten Umfang.".into());
        }
        f.bezug(p)?;
        if let Some(h) = &f.herkunft {
            if lauf.replace(&h.lauf).is_some_and(|l| l != &h.lauf) {
                return Err("Flächen beziehen sich auf verschiedene STRUCT-Läufe. Vor dem Sichern gemeinsam aktualisieren.".into());
            }
        }
    }
    Ok(())
}
#[derive(Serialize)]
struct Ergebnis {
    stand: String,
    plan: geometrie::Verlegung,
    nachweis: ec2::Ergebnis,
    #[serde(skip_serializing_if = "Option::is_none")]
    durchstanzen: Option<crate::durchstanzen::Ergebnis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    deckung: Option<crate::deckung::Ergebnis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    randstahl: Option<randstahl::Ergebnis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    plattenschub: Option<plattenschub::Ergebnis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    verformung: Option<crate::plattenverformung::Ergebnis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wandabgleich: Option<crate::wandabgleich::Ergebnis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    wandanschluss: Option<crate::wandanschluss::Ergebnis>,
    offen: Vec<String>,
}
impl Ergebnis {
    fn kg(&self) -> f64 {
        self.plan.kg
            + self.plattenschub.as_ref().map_or(0., |r| r.kg)
            + self.randstahl.as_ref().map_or(0., |r| r.kg)
    }
    fn anzahl(&self) -> usize {
        self.plan.staebe.len()
            + self.plattenschub.as_ref().map_or(0, |r| r.staebe.len())
            + self.randstahl.as_ref().map_or(0, |r| r.staebe.len())
    }
    fn positionen(&self) -> usize {
        self.plan.positionen.len()
            + self.plattenschub.as_ref().map_or(0, |r| r.anzahl())
            + self.randstahl.as_ref().map_or(0, |r| {
                r.staebe
                    .iter()
                    .map(|s| s.pos)
                    .collect::<BTreeSet<_>>()
                    .len()
            })
    }
    fn fehlerzahl(&self) -> usize {
        self.nachweis.fehler.len()
            + self.plattenschub.as_ref().map_or(0, |v| v.fehler.len())
            + self.durchstanzen.as_ref().map_or(0, |v| v.fehler.len())
            + self.deckung.as_ref().map_or(0, |v| v.fehler.len())
            + self.randstahl.as_ref().map_or(0, |v| v.fehler.len())
            + self.verformung.as_ref().map_or(0, |v| v.fehler.len())
            + self.wandabgleich.as_ref().map_or(0, |v| v.fehler.len())
            + self.wandanschluss.as_ref().map_or(0, |v| v.fehler.len())
    }
    fn hinweise(&self) -> impl Iterator<Item = &String> {
        self.offen.iter().filter(|v| {
            !self.nachweis.offen.contains(v)
                && !self
                    .plattenschub
                    .as_ref()
                    .is_some_and(|s| s.offen.contains(v))
                && !self
                    .wandanschluss
                    .as_ref()
                    .is_some_and(|q| q.offen.contains(v))
                && !self.randstahl.as_ref().is_some_and(|s| s.offen.contains(v))
                && !self
                    .wandabgleich
                    .as_ref()
                    .is_some_and(|s| s.offen.contains(v))
                && !self
                    .verformung
                    .as_ref()
                    .is_some_and(|s| s.offen.contains(v))
                && !self.deckung.as_ref().is_some_and(|s| s.offen.contains(v))
                && !self
                    .durchstanzen
                    .as_ref()
                    .is_some_and(|s| s.offen.contains(v))
        })
    }
}
struct Stanzdaten {
    land: String,
    region: String,
    dicke: f64,
    ringe: Vec<Vec<Punkt>>,
    lagen: [[f64; 3]; 4],
    faelle: Vec<String>,
}
impl Stanzdaten {
    fn kontext(&self) -> crate::durchstanzen::Kontext<'_> {
        crate::durchstanzen::Kontext {
            land: &self.land,
            region: &self.region,
            dicke_mm: self.dicke,
            ringe_mm: &self.ringe,
            lagen: self.lagen,
            faelle: &self.faelle,
        }
    }
}

/// Ebenenwechsel. Bei umgekehrter Flächennormale wechselt die positive
/// Bezugsseite von M und der Richtungssinn von Q. N bleibt seitenunabhängig.
fn drehen(v: [f64; 8], c: f64, s: f64, seite: f64) -> [f64; 8] {
    let mut w = [0.; 8];
    for (i, k) in [(0, 1.), (3, seite)] {
        w[i] = k * (c * c * v[i] + s * s * v[i + 1] + 2. * c * s * v[i + 2]);
        w[i + 1] = k * (s * s * v[i] + c * c * v[i + 1] - 2. * c * s * v[i + 2]);
        w[i + 2] = seite * k * (c * s * (v[i + 1] - v[i]) + (c * c - s * s) * v[i + 2]);
    }
    w[6] = seite * (c * v[6] + s * v[7]);
    w[7] = -s * v[6] + c * v[7];
    w
}

fn felddrehung(
    d: gleichungen::feld::Randwerte,
    c: f64,
    s: f64,
    seite: f64,
    m: f64,
) -> gleichungen::feld::Randwerte {
    d.map(|[x, y, xy, qx, qy]| {
        let w = drehen([0., 0., 0., m * x, m * y, m * xy, qx, qy], c, s, seite);
        [w[3], w[4], w[5], w[6], w[7]]
    })
}

impl Feld {
    pub(crate) fn kennung(&self) -> &str {
        &self.id
    }
    pub(crate) fn bezugsstand(&self) -> (String, &str) {
        (self.stand(), &self.bestaetigt)
    }
    /// Für den bauteilbezogenen Arbeitsstand. Es gelten dieselben Sperren
    /// wie bei der Ausgabe des Verlegeplans.
    pub(crate) fn kurzbericht(&self, run: &str, aktuell: bool) -> serde_json::Value {
        use serde_json::json;
        let block = |x: &str| json!({"memberId":self.id,"blocked":x,"wall":self.eingabe.wand});
        let Some(q) = &self.herkunft else {
            return block("Manuelle Flächenwerte ohne Bezug zum Gebäudelauf.");
        };
        if !aktuell || q.lauf != run || q.stand != self.quelle_hash() {
            return block("Flächenstand, Berechnung oder zugeordnete Quelle haben sich geändert. Fläche neu abgleichen.");
        }
        let e = match self.rechnen() {
            Ok(x) => x,
            Err(x) => return block(&x),
        };
        let a = &e.nachweis;
        let spitzen = a
            .massgebend()
            .map(|(titel, eta, l)| {
                json!({
                    "criterion":titel,"case":l.fall,"kind":l.art,"element":l.element,
                    "ratio":eta,"actions":l.werte,"factors":q.kombinationen.get(&l.fall)
                })
            })
            .collect::<Vec<_>>();
        let faelle = self
            .lasten
            .iter()
            .map(|l| (&l.fall, &l.art))
            .collect::<BTreeMap<_, _>>()
            .into_iter()
            .map(|(fall, art)| json!({"case":fall,"kind":art}))
            .collect::<Vec<_>>();
        json!({"memberId":self.id,"inputKey":e.stand,"wall":self.eingabe.wand,"country":self.land,"region":self.region,"evaluatedCases":faelle,
            "generation":1,"synthetic":q.probe,"sourceReviewed":q.geprueft,"issues":e.offen,"failureCount":e.fehlerzahl(),
            "fieldFailures":a.fehler,"missingDemand":a.ohne_bedarf,"stations":a.stationen,"maxRequired":a.maxima,"provided":a.vorhanden,
            "peaks":spitzen,"ratiosAndStations":a,"shear":e.plattenschub,"deformation":e.verformung,
            "wallCheck":e.wandabgleich,"punching":e.durchstanzen,"cover":e.deckung,"edge":e.randstahl,"connection":e.wandanschluss,
            "designApproved":false})
    }
    pub(crate) fn laufkennung(&self) -> Option<&str> {
        self.herkunft.as_ref().map(|h| h.lauf.as_str())
    }
}

pub(crate) fn uebertrag(alt: &[Feld], p: &Plan, bytes: &[u8]) -> R<Vec<Feld>> {
    let mut neu = import::lesen(bytes, p)?.felder;
    neu.retain(|f| {
        alt.iter().any(|a| {
            f.id == a.id
                && a.herkunft.is_some()
                && f.land == a.land
                && f.region == a.region
                && f.eingabe.wand == a.eingabe.wand
        })
    });
    for f in &mut neu {
        let a = alt
            .iter()
            .find(|f0| f0.id == f.id)
            .ok_or("Flächenkennung fehlt.")?;
        f.abgleichen(a);
    }
    pruefe_zuordnung(&neu, p)?;
    Ok(neu)
}

impl Feld {
    pub(crate) fn bild(&self, b: &mut crate::bild::Bild) -> R<()> {
        use crate::{bild::Lage, Bereich};
        let plan = geometrie::verlegen(self, ec2::lagen(&self.eingabe, self.dicke_mm)?)?;
        let id = &self.id;
        for s in &plan.staebe {
            let lage = [Lage::MinusX, Lage::MinusY, Lage::PlusX, Lage::PlusY][s.lage];
            b.stab(
                id,
                Bereich::Flaechen,
                format!("{} · Pos. {}", self.lagnamen()[s.lage], s.pos),
                lage,
                s.d,
                vec![s.start_m, s.ende_m],
            );
        }
        if let Some(q) = &self.randstahl {
            match randstahl::rechnen(q, self, &plan) {
                Ok(t) => {
                    for r in t.staebe {
                        b.stab(
                            id,
                            Bereich::Flaechen,
                            format!("Rand {} · {}", r.pos, r.form),
                            Lage::Rand,
                            r.d,
                            r.punkte_m,
                        )
                    }
                }
                Err(e) => b.problem(id, e),
            }
        }
        if self.plattenschub.is_some() {
            match self.details(None) {
                Ok(t) => {
                    if let Some(q) = t.plattenschub {
                        for r in q.staebe {
                            b.stab(
                                id,
                                Bereich::Flaechen,
                                format!("Querkraft {} · {}", r.pos, r.form),
                                Lage::Buegel,
                                r.d,
                                r.punkte_m,
                            )
                        }
                    }
                }
                Err(e) => b.problem(id, e),
            }
        }
        Ok(())
    }
}
