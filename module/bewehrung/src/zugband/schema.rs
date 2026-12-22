//! Feldreihenfolge des STRUCT-Vertrags EC2-stm-1.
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
    pub beleg: String,
    pub probe: bool,
    pub regeln: Regeln,
    pub modelle: Vec<Modell>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Regeln {
    pub gc: f64,
    pub gs: f64,
    pub acc: f64,
    pub act: f64,
    pub nu: [f64; 3],
    pub knoten: [f64; 3],
    pub verbund: f64,
    pub quer: f64,
    pub ohne_spalt: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Modell {
    pub name: String,
    pub bauteil: String,
    pub konsole: bool,
    pub geometrie: String,
    pub bewehrung: String,
    pub details: String,
    pub fachlich: bool,
    pub fck: f64,
    pub fctk: f64,
    pub fyk: f64,
    pub ecm: f64,
    pub dicke: f64,
    pub deckung: f64,
    pub korn: f64,
    pub knoten: Vec<Knoten>,
    pub staebe: Vec<Stab>,
    pub oeffnungen: Vec<[f64; 4]>,
    pub fem: bool,
    pub null: Punkt,
    pub x: Punkt,
    pub y: Punkt,
    pub quellen: Vec<Quelle>,
    pub faelle: Vec<Lastfall>,
    pub stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Knoten {
    pub name: String,
    pub p: P,
    pub fest: [bool; 2],
    pub anker: bool,
    pub pressung: Option<Platte>,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Platte {
    pub normal: P,
    pub breite: P,
    pub ex: P,
    pub verteilung: P,
    pub tiefe: f64,
    pub spalt: P,
    pub spaltbedarf: P,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Stab {
    pub a: usize,
    pub b: usize,
    pub zug: bool,
    pub breite: P,
    pub risse: usize,
    pub quer_as: P,
    pub ausbreitung: f64,
    pub hoehe: f64,
    pub h_at: f64,
    pub anzahl: usize,
    pub d: f64,
    pub laenge: P,
    pub gut: bool,
    pub querzug: bool,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Quelle {
    pub ziel: usize,
    pub paar: Option<usize>,
    pub schnitt: bool,
    pub lager: usize,
    pub ort: Punkt,
    pub id: String,
    pub station: f64,
    pub links: bool,
    pub umkehren: bool,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lastfall {
    pub name: String,
    pub beleg: String,
    pub lasten: Vec<Last>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Last {
    pub ziel: usize,
    pub f: P,
}
