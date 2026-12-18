//! Aluminiumstäbe im bestätigten Gesamtmodell · EC9 Generation 1.
use crate::{
    bilanz::Rolle,
    fem::{norm, Lauf, Netz},
    stabschnitt,
    system::{hash, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;
mod nachweis;
mod profil;
mod sicht;
#[cfg(test)]
mod tests;
mod verformung;
use profil::*;
pub use sicht::Sicht;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
const DE: &str = "DIN EN 1999-1-1:2014-03 + DIN EN 1999-1-1/NA:2021-03";
const AT: &str = "ÖNORM EN 1999-1-1:2014-04-01 + ÖNORM B 1999-1-1:2017-11-01";
const E: f64 = 70000.;
const G: f64 = 27000.;
const GZG: [&str; 3] = ["SLS_CHAR", "SLS_FREQ", "SLS_QP"];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub parameter: String,
    pub probe: bool,
    pub gamma1: f64,
    pub gamma2: f64,
    pub staebe: Vec<Stab>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stab {
    pub id: String,
    pub zeugnis: String,
    pub werkstoff: Legierung,
    pub naehte: Vec<Naht>,
    pub schweissbeleg: String,
    pub auslagerung: Option<f64>,
    pub temperatur_ok: bool,
    pub knick: [f64; 2],
    pub gehalten: bool,
    pub mcr: f64,
    pub lagerung: String,
    pub gzg: String,
    pub grenzen: [[f64; 3]; 3],
    pub absolut: bool,
    pub national: bool,
    pub details: bool,
    pub stabil: bool,
    pub stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Legierung {
    pub aw: String,
    pub zustand: String,
    pub produkt: String,
    pub klasse: String,
    pub bis: f64,
    pub f0: f64,
    pub fu: f64,
    pub f0w: f64,
    pub fuw: f64,
    pub katalog: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Naht {
    pub laengs: bool,
    pub wig: bool,
    pub x: f64,
    pub zwischen: Option<f64>,
    pub partner: f64,
    pub beleg: String,
}
#[derive(Clone, Debug, Serialize)]
struct Zone {
    index: usize,
    von: f64,
    bis: f64,
    breite: f64,
    r0: f64,
    ru: f64,
    laengs: bool,
}
fn positiv(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn offen(x: &str) -> bool {
    x.trim().is_empty()
}
impl Stab {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut v = self.clone();
        v.stand.clear();
        hash(&(
            "EC9-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.parameter,
            e.probe,
            e.gamma1,
            e.gamma2,
            v,
        ))
    }
    fn basis<'a>(&self, e: &Eingabe, s: &'a System, run: &str) -> R<(&'a Körper, Profil)> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Aktuelle EN-1990-Kombinationen erforderlich")?;
        if offen(run)
            || s.bestaetigt != run
            || s.iteration.is_some()
            || n.country != e.land
            || n.region != e.region
            || n.generation != 1
            || n.probe && !e.probe
            || !matches!(e.land.as_str(), "AT" | "DE")
            || e.norm != if e.land == "DE" { DE } else { AT }
        {
            return Err("Bestätigten linearen Stand der ersten Generation, Land, Region und Prüfstatus abgleichen".into());
        }
        if [
            &e.region,
            &e.geltung,
            &e.parameter,
            &self.zeugnis,
            &self.lagerung,
            &self.gzg,
        ]
        .iter()
        .any(|a| offen(a))
            || ![e.gamma1, e.gamma2].iter().all(|v| (1.0..=3.).contains(v))
            || e.gamma2 < e.gamma1
        {
            return Err("Geltung, Parameter mit Abschnitt, Materialzeugnis, Stabilitäts- und GZG-Belege sowie γM1, γM2 prüfen".into());
        }
        if self.knick.iter().any(|&v| !positiv(v))
            || self.grenzen.iter().flatten().any(|&v| !positiv(v))
        {
            return Err(
                "Beide Knicklängen und alle Gebrauchstauglichkeitsgrenzen positiv eingeben".into(),
            );
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Aluminiumstab auswählen")?;
        if e.staebe.iter().filter(|v| v.id == self.id).count() != 1
            || t.flaeche
            || t.bogen.is_some()
            || t.gesperrt
            || t.verhalten.is_some()
            || t.rolle != Rolle::Tragend
        {
            return Err(
                "Eindeutiger gerader tragender Stab ohne Sonderverhalten erforderlich".into(),
            );
        }
        let p = Profil::lesen(t)?;
        let material = t.material.to_uppercase();
        let passt = |v: &str| {
            material
                .split(|c: char| !c.is_ascii_alphanumeric())
                .any(|x| x == v)
        };
        if !passt(&self.werkstoff.aw)
            || !self.werkstoff.zustand.to_uppercase().split('/').any(passt)
        {
            return Err("Legierung und Zustand im Materialnamen des Modellstabs abgleichen, z. B. EN AW-6082 T6".into());
        }
        if t.g_gpa != Some(27.)
            || t.e_gpa * 1000. != E
            || (t.stabwerte()?[4] - G * 1000.).abs() > 1e-4
        {
            return Err(
                "Im Stab E = 70 GPa und G = 27 GPa explizit einstellen und neu rechnen".into(),
            );
        }
        if s.lasten.iter().any(|a| a.id == self.id && a.eigengewicht)
            && !t.wichte.is_some_and(|v| (25.0..=29.).contains(&v))
        {
            return Err("Eigengewicht mit Aluminiumwichte abgleichen".into());
        }
        self.werkstoff.pruefen(&p)?;
        Ok((t, p))
    }
    fn zonen(&self, p: &Profil) -> R<Vec<Zone>> {
        let w = &self.werkstoff;
        if self.naehte.len() > 128 {
            return Err("Maximal 128 Nähte je Stab".into());
        }
        if !self.naehte.is_empty() {
            if offen(&self.schweissbeleg) || !self.temperatur_ok {
                return Err("Schweißanweisung, Temperaturführung und WEZ-Nachweis belegen".into());
            }
            let tage = match w.aw.chars().next() {
                Some('6') => 3.,
                Some('7') => 30.,
                _ => 0.,
            };
            if !self.auslagerung.is_some_and(|x| x >= tage) {
                return Err(format!(
                    "Haltedauer über 10 °C nach Schweißen mindestens {tage} Tage"
                ));
            }
        }
        let mut out = vec![];
        for (index, a) in self.naehte.iter().enumerate() {
            if offen(&a.beleg) || !positiv(a.partner) || !a.laengs && !(0.0..=p.l).contains(&a.x) {
                return Err(format!(
                    "Naht {} · Station, Partnerdicke und Nahtbeleg prüfen",
                    index + 1
                ));
            }
            let temp = a
                .zwischen
                .filter(|t| (0.0..=120.).contains(t))
                .ok_or("Zwischenlagentemperatur bis 120 °C belegen")?;
            let dicke = p.d.max(a.partner);
            if dicke > 15.
                || dicke > 2. * a.partner.min(p.duenn)
                || a.wig && (dicke > 6. || temp > 60.)
            {
                return Err("WEZ außerhalb des Bereichs · MIG bis 15 mm, WIG bis 6 mm und 60 °C, bei großem Dickensprung Härteprofil erforderlich".into());
            }
            let basis = if a.wig {
                30.
            } else if dicke <= 6. {
                20.
            } else if dicke <= 12. {
                30.
            } else {
                35.
            };
            let aus = if w.aw.starts_with('7') { 1.5 } else { 1. };
            let breite = basis * (1. + aus * (temp - 60.).max(0.) / 120.);
            let faktor = if a.wig && (w.aw.starts_with('6') || w.aw.starts_with('7')) {
                0.8
            } else {
                1.
            };
            let (von, bis) = if a.laengs {
                (0., p.l)
            } else {
                (
                    (a.x - breite / 1000.).max(0.),
                    (a.x + breite / 1000.).min(p.l),
                )
            };
            out.push(Zone {
                index,
                von,
                bis,
                breite,
                r0: w.f0w * faktor / w.f0,
                ru: w.fuw * faktor / w.fu,
                laengs: a.laengs,
            });
        }
        Ok(out)
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows: Vec<_> = e
        .staebe
        .iter()
        .map(|t| {
            let mut v = t
                .rechnen(e, s, run, Some((m, l)))
                .unwrap_or_else(|x| json!({"blocked":x,"criteriaMet":false}));
            v["id"] = json!(t.id);
            v
        })
        .collect();
    json!({"schema":"kionov.aluminium/1","generation":1,"run":run,"input":e,"members":rows,"units":"m für Achse und Knicklängen, mm für Profil und WEZ, kN, kNm, MPa, Verschiebungen mm, Drillwinkel mrad","designApproved":false,"scope":"Doppelsymmetrisch, linear, elastische Widerstände ohne plastische Reserve. WEZ über ganzen Querschnitt. Schweißgut, Detailanschlüsse, Stegkrüppeln und Ermüdung separat."})
}
