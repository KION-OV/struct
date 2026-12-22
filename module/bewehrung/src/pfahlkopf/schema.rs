use super::*;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Basis {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub gruppen: Vec<Gruppe>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Gruppe {
    pub id: String,
    pub ort: Punkt,
    pub platte: [f64; 3],
    pub wichte: f64,
    pub rand: f64,
    pub abstand: f64,
    pub gutachten: String,
    pub steifigkeit: String,
    pub lastbeleg: String,
    pub block: String,
    pub toleranz: String,
    pub modell: bool,
    pub knoten: BTreeMap<usize, Punkt>,
    pub bindung: String,
    pub stand: String,
    pub typen: Vec<Typ>,
    pub pfaehle: Vec<Pfahl>,
    pub paare: Vec<Paar>,
    pub faelle: Vec<Ansatz>,
    pub grenzen: [f64; 4],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Typ {
    pub name: String,
    pub d: f64,
    pub l: f64,
    pub kz: f64,
    pub kh: f64,
    pub quelle: String,
    pub versuche: Vec<f64>,
    pub xi: [f64; 2],
    pub rb: f64,
    pub rs: f64,
    pub rt: f64,
    pub rh: f64,
    pub beton: String,
    pub innen: [f64; 4],
    pub hebel: f64,
    pub schaft: String,
    pub negativ: Vec<Zone>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Zone {
    pub oben: f64,
    pub unten: f64,
    pub tau: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pfahl {
    pub id: String,
    pub typ: String,
    pub xy: [f64; 2],
    pub frei: Option<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Paar {
    pub a: String,
    pub b: String,
    pub az: f64,
    pub ah: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ansatz {
    pub name: String,
    pub situation: String,
    pub beleg: String,
    pub vorlage: String,
    pub geo: bool,
    pub faktoren: BTreeMap<String, f64>,
    pub beton: f64,
    pub negativ: Option<f64>,
    pub zusatz: Option<f64>,
    pub widerstand: [f64; 5],
    pub gruppe: [f64; 3],
    pub reduktion: [f64; 3],
}
