//! EC5-1-2, Bauteilberechnung nach 2.4.2 (1) für Normbrandbeanspruchung.
//! Die mechanischen Einwirkungen stammen aus der außergewöhnlichen
//! Kombination am unveränderten Gesamtmodell zum Zeitpunkt t = 0.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    holzbau::feld::{Pol, Segment},
    norm::{Ansatz, Art},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

mod abbrand;
mod anschluss;
mod ansicht;
mod lauf;
#[cfg(test)]
mod pruefung;
mod tragwerk;
mod zeichnung;
use abbrand::{Beflammung, Schicht, Seite, Verlauf};
use anschluss::{Anschluss, Anschlusswert};
pub use ansicht::Sicht;
use lauf::{rechnen, Ergebnis};
use tragwerk::{Kapazitaet, Nachweis, Querschnitt};

pub type Liste = BTreeMap<String, Eingabe>;
const DE: &str = "DIN EN 1995-1-2:2010-12 + DIN EN 1995-1-2/NA:2010-12";
const AT: &str = "ÖNORM EN 1995-1-2:2011-09-01 + ÖNORM B 1995-1-2:2011-09-01";
const UMFANG:&str="R unter Einheits-Temperaturzeitkurve · gerader Rechteckstab aus Nadelholz, EC5 Generation 1. Keine Heißbemessung des Gesamtsystems. Raumabschluss E, Wärmedämmung I und thermische Zwängungen gesondert untersuchen.";
const SEITEN: [&str; 4] = ["−y", "＋y", "−z", "＋z"];
const EPS: f64 = 1e-8;

fn belegt(x: &str) -> bool {
    (4..=1600).contains(&x.trim().len())
}
fn gueltig(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn laenge(t: &Körper) -> f64 {
    t.punkte.map_or(0., |[a, b]| norm(minus(b, a)))
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Bauart {
    #[default]
    Offen,
    Vollholz,
    Brettschichtholz,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Verfahren {
    #[default]
    Querschnitt,
    Eigenschaften,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum QArt {
    #[default]
    Offen,
    Wind,
    Sonstige,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Holz {
    art: Bauart,
    klasse: String,
    beleg: String,
    klebstoff: String,
    rho: f64,
    fm: [f64; 2],
    fc: f64,
    ft: f64,
    fv: f64,
    e: f64,
    g: f64,
    e05: f64,
    g05: f64,
}
impl Holz {
    fn klasse(gl: bool, de: bool) -> Self {
        if gl {
            Self {
                art: Bauart::Brettschichtholz,
                klasse: "GL24h".into(),
                beleg: "EN 14080:2013 · GL24h".into(),
                rho: 385.,
                fm: [24.; 2],
                fc: 24.,
                ft: 19.2,
                fv: 3.5,
                e: 11500.,
                g: 650.,
                e05: 9600.,
                g05: 540.,
                ..Default::default()
            }
        } else {
            Self {
                art: Bauart::Vollholz,
                klasse: "C24".into(),
                beleg: if de {
                    "EN 338:2016 · C24 · G05 nach DIN EN 1995-1-1/NA zu 3.2"
                } else {
                    "EN 338:2016 · C24, G05 ergänzen"
                }
                .into(),
                rho: 350.,
                fm: [24.; 2],
                fc: 21.,
                ft: 14.5,
                fv: 4.,
                e: 11000.,
                g: 690.,
                e05: 7400.,
                g05: if de { 460. } else { 0. },
                ..Default::default()
            }
        }
    }
    fn pruefen(&self, t: &Körper) -> R<()> {
        if self.art == Bauart::Offen
            || self.klasse.trim().is_empty()
            || !belegt(&self.beleg)
            || !belegt(&self.klebstoff)
            || !gueltig(self.rho, 290., 1000.)
            || !self
                .fm
                .into_iter()
                .chain([self.fc, self.ft, self.fv])
                .all(|x| gueltig(x, 0.1, 200.))
            || !gueltig(self.e, 1000., 50000.)
            || !gueltig(self.e05, 500., self.e)
            || !gueltig(self.g, 50., self.e)
            || !gueltig(self.g05, 10., self.g)
        {
            return Err("Holzklasse, Kennwerte, Klebefugen und Beleg für Nadelholz mit ρk ab 290 kg/m³ prüfen.".into());
        }
        if !t.e_gpa.is_finite()
            || (self.e - t.e_gpa * 1000.).abs() > 1e-5
            || t.g_gpa
                .is_none_or(|x| !x.is_finite() || (self.g - x * 1000.).abs() > 1e-5)
        {
            return Err(format!("Im Tragwerk dieses Bauteils E = {} GPa und G = {} GPa wie im Materialbeleg hinterlegen.",self.e*0.001,self.g*0.001));
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Parameter {
    gamma_m: f64,
    gamma_v: f64,
    kfi: f64,
    kfi_anschluss: f64,
    beta_n: f64,
    beta_0: f64,
    d0_mm: f64,
    kmod_fi: f64,
    beta_c: f64,
    km: f64,
    kcr: [f64; 3],
    /// In AT muss die Wahl der Gleichung für die Begleiteinwirkung
    /// durch das Projekt explizit bestätigt werden.
    psi1: Option<bool>,
    torsion_linear: bool,
    beleg: String,
    kombination: String,
    verfahren: String,
}
impl Parameter {
    fn de(h: &Holz) -> Self {
        let gl = h.art == Bauart::Brettschichtholz;
        let kcr = ((if gl { 2.5 } else { 2. }) / h.fv).min(1.);
        Self {
            gamma_m: 1.,
            gamma_v: 1.,
            kfi: if gl { 1.15 } else { 1.25 },
            kfi_anschluss: 1.15,
            beta_n: if gl { 0.7 } else { 0.8 },
            beta_0: 0.65,
            d0_mm: 7.,
            kmod_fi: 1.,
            beta_c: if gl { 0.1 } else { 0.2 },
            km: 0.7,
            kcr: [kcr, kcr, 1.],
            psi1: None,
            torsion_linear: true,
            beleg: "DE · EC5-1-2 2.3, Tabellen 2.1 und 3.1, DIN-NA zu 2.3".into(),
            kombination: "DIN EN 1991-1-2/NA zu 4.3.1(2), EC5-1-2 2.4.2(1)".into(),
            verfahren: "DIN EN 1995-1-2/NA zu 4.2.1 und DIN EN 1995-1-1/NA zu 6.1.7 bis 6.3.3"
                .into(),
        }
    }
    fn pruefen_at(&self, anschluss: bool) -> R<()> {
        if !belegt(&self.beleg)
            || !belegt(&self.kombination)
            || !belegt(&self.verfahren)
            || self.psi1.is_none()
            || !gueltig(self.gamma_m, 1., 3.)
            || !gueltig(self.kfi, 0.5, 2.)
            || !gueltig(self.beta_n, 0.1, 4.)
            || !gueltig(self.beta_0, 0.1, self.beta_n)
            || !gueltig(self.d0_mm, 1., 50.)
            || !gueltig(self.kmod_fi, 0.1, 1.)
            || !gueltig(self.beta_c, 0.01, 2.)
            || !gueltig(self.km, 0.1, 1.)
            || !self.kcr.iter().all(|&x| gueltig(x, 0.05, 1.))
            || (anschluss
                && (!gueltig(self.gamma_v, 1., 3.) || !gueltig(self.kfi_anschluss, 0.5, 2.)))
        {
            return Err("Österreichische Brand- und Stabilitätsparameter, Begleiteinwirkung und Fundstellen vervollständigen.".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Haltung {
    knicken_m: [f64; 2],
    /// Bei seitlich gehaltenem Druckrand und gesicherter Verdrehung
    /// kann der Kippnachweis entfallen.
    gehalten: bool,
    kippen_m: f64,
}
impl Haltung {
    fn pruefen(&self) -> R<()> {
        if !self.knicken_m.iter().all(|&x| gueltig(x, 0.01, 1e4))
            || !self.gehalten && !gueltig(self.kippen_m, 0.01, 1e4)
        {
            return Err(
                "Wirksame Knicklängen für beide Achsen sowie Kipplänge oder Halterung angeben."
                    .into(),
            );
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stabil {
    anfang: Haltung,
    ausfall_min: Option<f64>,
    danach: Haltung,
    beleg: String,
}
impl Stabil {
    fn pruefen(&self) -> R<()> {
        self.anfang.pruefen()?;
        if !belegt(&self.beleg) {
            return Err(
                "Lagerung, Verdrehbehinderung und Aussteifung über die Branddauer belegen.".into(),
            );
        }
        if let Some(t) = self.ausfall_min {
            self.danach.pruefen()?;
            if !gueltig(t, 0., 1440.)
                || self.danach.gehalten
                || (0..2).any(|i| self.danach.knicken_m[i] < self.anfang.knicken_m[i])
                || !self.anfang.gehalten && self.danach.kippen_m < self.anfang.kippen_m
            {
                return Err("Nach Ausfall der Aussteifung die ungestützten Längen ohne günstigere Lagerung ansetzen.".into());
            }
        }
        Ok(())
    }
    fn zum(&self, t: f64) -> &Haltung {
        if self.ausfall_min.is_some_and(|x| t + EPS >= x) {
            &self.danach
        } else {
            &self.anfang
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    land: String,
    region: String,
    regelwerk: String,
    geltung: String,
    brand: BTreeSet<String>,
    q: BTreeMap<String, QArt>,
    brandbeleg: String,
    dauer_min: f64,
    schritt_s: u16,
    verfahren: Verfahren,
    holz: Holz,
    at: Option<Parameter>,
    seiten: [Seite; 4],
    stabil: Stabil,
    anschluesse: Vec<Anschluss>,
    anschlussbeleg: String,
    grundlage: bool,
    bestaetigt: String,
}
impl Eingabe {
    fn neu(s: &System) -> Self {
        let mut v = Self {
            schritt_s: 60,
            ..Default::default()
        };
        if let Some(n) = &s.norm {
            v.abgleichen(n)
        }
        v
    }
    fn abgleichen(&mut self, n: &Ansatz) {
        if self.land != n.country || self.region != n.region {
            self.land = n.country.clone();
            self.region = n.region.clone();
            self.regelwerk = if n.country == "DE" { DE } else { AT }.into();
            self.at = (n.country == "AT").then(Parameter::default);
            self.geltung.clear();
            self.brandbeleg.clear();
            self.grundlage = false;
            self.brand.clear();
            self.q.clear();
            if n.country == "AT" && self.holz.klasse == "C24" {
                self.holz.g05 = 0.
            }
        }
        self.brand
            .retain(|x| n.aktionen.get(x).is_some_and(|a| a.art == Art::Ad));
        self.q
            .retain(|x, _| n.aktionen.get(x).is_some_and(|a| a.art == Art::Q));
        for (id, a) in &n.aktionen {
            if a.art == Art::Q {
                self.q.entry(id.clone()).or_default();
            }
        }
    }
    fn schluessel(&self, run: &str, id: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("ec5-brand-1", run, id, v))
    }
    fn parameter(&self) -> R<Parameter> {
        if self.land == "DE" && self.at.is_none() && self.regelwerk == DE {
            Ok(Parameter::de(&self.holz))
        } else if self.land == "AT" && self.regelwerk == AT {
            let p = self
                .at
                .as_ref()
                .ok_or("Österreichische Projektwerte angeben.")?;
            p.pruefen_at(!self.anschluesse.is_empty())?;
            if self.verfahren == Verfahren::Eigenschaften && (p.kmod_fi - 1.).abs() > EPS {
                return Err("Für die Methode mit reduzierten Eigenschaften muss kmod,fi zu Beginn gleich 1 sein.".into());
            }
            Ok(p.clone())
        } else {
            Err(
                "Normausgaben prüfen. Erste Generation für Deutschland oder Österreich auswählen."
                    .into(),
            )
        }
    }
    fn pruefen(&self, t: &Körper, s: &System) -> R<(Parameter, [Verlauf; 4])> {
        if t.rolle != Rolle::Tragend
            || t.flaeche
            || t.bogen.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || t.verhalten.is_some()
            || !t.loecher.is_empty()
            || !gueltig(t.b, 0.01, 5.)
            || !gueltig(t.h, 0.01, 5.)
            || !gueltig(laenge(t), 0.01, 1e4)
        {
            return Err(
                "Einen geraden tragenden Holzstab mit vollem Rechteckquerschnitt wählen.".into(),
            );
        }
        let n = s
            .norm
            .as_ref()
            .ok_or("Einwirkungsgrundlage und außergewöhnlichen Brandfall Ad anlegen.")?;
        if self.land != n.country
            || self.region != n.region
            || n.generation != 1
            || !belegt(&self.geltung)
        {
            return Err(
                "Land, Region und Geltung der ersten Normengeneration im Projekt prüfen.".into(),
            );
        }
        if self.brand.is_empty() || !belegt(&self.brandbeleg) {
            return Err(
                "Mindestens ein Brandereignis Ad wählen und ETK, Zwang und Brandabschnitt belegen."
                    .into(),
            );
        }
        if n.aktionen
            .iter()
            .any(|(id, a)| a.art == Art::Q && self.q.get(id).is_none_or(|x| *x == QArt::Offen))
            || self
                .q
                .keys()
                .any(|id| n.aktionen.get(id).is_none_or(|a| a.art != Art::Q))
        {
            return Err(
                "Veränderliche Einwirkungen als Wind oder sonstige Last klassifizieren.".into(),
            );
        }
        self.holz.pruefen(t)?;
        let p = self.parameter()?;
        for id in &self.brand {
            let ad = n
                .aktionen
                .get(id)
                .filter(|a| a.art == Art::Ad)
                .ok_or_else(|| format!("{id} · Kein gültiges Ad-Ereignis."))?;
            if ad.unfall.is_none() || !s.lasten.iter().any(|a| a.fall == *id) {
                return Err(format!(
                    "{id} · Brandereignis und Begleitregel bei den Lasten einrichten."
                ));
            }
            if self.land == "DE"
                && self.q.values().any(|x| *x == QArt::Wind)
                && ad.unfall == Some(false)
            {
                return Err(format!("{id} · Bei Wind als möglicher Leiteinwirkung ψ₁ für die führende Last ansetzen."));
            }
            if self.land == "AT" && ad.unfall != p.psi1 {
                return Err(format!(
                    "{id} · Wahl der Begleiteinwirkung weicht vom Projektbeleg ab."
                ));
            }
        }
        if !gueltig(self.dauer_min, 0.1, 240.) || !(1..=60).contains(&self.schritt_s) {
            return Err("Geforderte Dauer von 0,1 bis 240 Minuten und Auswertungsschritt von 1 bis 60 Sekunden wählen.".into());
        }
        let mut z = Vec::new();
        for (i, u) in self.seiten.iter().enumerate() {
            z.push(
                Verlauf::aus(u, &p, self.dauer_min).map_err(|e| format!("{} · {e}", SEITEN[i]))?,
            );
        }
        for (i, u) in z.iter().enumerate() {
            if u.art != Beflammung::Geschuetzt {
                continue;
            }
            let dicke = if i < 2 { 1000. * t.b } else { 1000. * t.h };
            let gegen = z[i ^ 1].bei(self.dauer_min.min(u.tf_min), &p);
            if u.lf_min_mm - u.dicke_mm + gegen.dchar_n_mm > dicke + EPS {
                return Err(format!("{} · Die gegenüberliegende Abbrandfront lässt keine ausreichende Verankerung der Schutzbekleidung zu.",SEITEN[i]));
            }
        }
        let beflammt = self
            .seiten
            .iter()
            .filter(|x| x.art != Beflammung::Abgewandt)
            .count();
        if beflammt == 0 {
            return Err("Die Beflammung an mindestens einer Oberfläche angeben.".into());
        }
        if self.verfahren == Verfahren::Eigenschaften
            && (beflammt < 3 || self.seiten.iter().any(|x| x.art == Beflammung::Geschuetzt))
        {
            return Err("Reduzierte Eigenschaften sind hier für drei oder vier ungeschützte beflammte Rechteckseiten verfügbar.".into());
        }
        self.stabil.pruefen()?;
        if !belegt(&self.anschlussbeleg) || self.anschluesse.len() > 2 {
            return Err("Auflager und Anschlüsse an beiden Enden beschreiben und bis zu zwei Anschlussprüfungen einrichten.".into());
        }
        if self.anschluesse.len() == 2 && self.anschluesse[0].ende == self.anschluesse[1].ende {
            return Err("Je Stabende höchstens eine symmetrische Anschlussgruppe zuordnen.".into());
        }
        for a in &self.anschluesse {
            a.pruefen(&p, self.dauer_min)?;
            if a.mittelblech {
                let (dicke, breite) = if a.ebene == anschluss::Ebene::XZ {
                    (t.b * 1000., t.h * 1000.)
                } else {
                    (t.h * 1000., t.b * 1000.)
                };
                if 2. * a.seite_mm + a.blechdicke_mm > dicke + EPS
                    || a.blechbreite_mm > breite + EPS
                {
                    return Err(format!("{:?} · Eingelassenes Mittelblech und Seitenhölzer müssen in den Stabquerschnitt passen.",a.ende));
                }
            }
        }
        if !self.grundlage {
            return Err(
                "Anwendungsbereich, Lastfälle und Randbedingungen für den Brandfall bestätigen."
                    .into(),
            );
        }
        Ok((
            p,
            z.try_into()
                .map_err(|_| "Vier Holzoberflächen erforderlich.")?,
        ))
    }
}

pub fn ausgabe(liste: &Liste, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let members = liste
        .iter()
        .map(|(id, v)| {
            let r = s
                .teile
                .iter()
                .find(|t| t.id == *id)
                .ok_or_else(|| "Holzstab fehlt.".to_string())
                .and_then(|t| rechnen(v, t, run, s, m, l));
            match r {
                Ok(wert) => json!({"memberId":id,"input":v,"result":wert}),
                Err(err) => json!({"memberId":id,"input":v,"blocked":err}),
            }
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-fire-design/1","run":run,"designApproved":false,"members":members,
        "scope":UMFANG,"sides":SEITEN,"units":{"time":"min","section":"mm","strength":"N/mm²","force":"kN","moment":"kNm","rate":"mm/min","temperature":"°C","station":"m"}})
}
