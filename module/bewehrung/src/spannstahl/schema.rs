//! Feldreihenfolge aus dem STRUCT-Vertrag EC2-pt-1.
use super::*;
pub(super) const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
pub(super) const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Basis {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub quelle: String,
    pub regeln: Regeln,
    pub traeger: Vec<Träger>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regeln {
    pub press: [f64; 2],
    pub sofort: [f64; 2],
    pub streu: [f64; 2],
    pub druck: [f64; 2],
    pub spann: f64,
    pub passiv: f64,
    pub spannfall: String,
    pub deko: f64,
    pub gc: f64,
    pub gs: f64,
    pub acc: f64,
}
impl Regeln {
    pub(super) fn de() -> Self {
        Self {
            press: [0.8, 0.9],
            sofort: [0.75, 0.85],
            streu: [0.9, 1.1],
            druck: [0.6, 0.45],
            spann: 0.65,
            passiv: 0.8,
            spannfall: "SLS_QP".into(),
            deko: 100.,
            gc: 1.5,
            gs: 1.15,
            acc: 0.85,
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Gruppe {
    pub name: String,
    pub paar: bool,
    pub seite: f64,
    pub von_b: bool,
    pub kraft: f64,
    pub schlupf: Option<f64>,
}
impl Gruppe {
    pub(super) fn anzahl(&self) -> f64 {
        if self.paar {
            2.
        } else {
            1.
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Träger {
    pub id: String,
    pub stand: String,
    pub uebergabe: String,
    pub dauer: String,
    pub lastbeleg: String,
    pub zulassung: String,
    pub beton: String,
    pub verlust: String,
    pub exposition: String,
    pub frei: bool,
    pub fck: f64,
    pub fct: f64,
    pub ec: f64,
    pub ec0: f64,
    pub fc0: f64,
    pub fcm0: f64,
    pub minimum: f64,
    pub fyk: f64,
    pub stahl: [f64; 2],
    pub abstand: [f64; 2],
    pub fpk: f64,
    pub fp01: f64,
    pub ep: f64,
    pub ap: f64,
    pub rohr: f64,
    pub rand: f64,
    pub licht: f64,
    pub radius: f64,
    pub anker: f64,
    pub achse: f64,
    pub anker_rand: f64,
    pub profil: [f64; 3],
    pub mu: f64,
    pub k: Option<f64>,
    pub phi: f64,
    pub schwinden: f64,
    pub stunden: f64,
    pub rho: f64,
    pub gruppen: Vec<Gruppe>,
}
