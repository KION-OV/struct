//! Detailplanung von D-Bereichen im lokalen u/v/w-System, alle Längen in mm.
use crate::plan::{Bezug, Plan};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    f64::consts::PI,
    path::Path,
};
mod schema;
use schema::*;
mod ausgabe;
mod eisen;
mod import;
mod rechnen;
mod sicht;
pub use ausgabe::ausgeben;
pub use sicht::Sicht;
#[cfg(test)]
mod tests;
type Punkt = [f64; 3];
type P = [f64; 2];
type R<T> = Result<T, String>;
fn check(b: bool, text: &str) -> R<()> {
    if b {
        Ok(())
    } else {
        Err(text.into())
    }
}
fn hash(x: &impl Serialize) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(x).unwrap())
    )
}
fn da(s: &str) -> bool {
    !s.trim().is_empty() && s.len() < 4096
}
fn nah(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-6 + y.abs() * 1e-8
}
fn fl(d: f64) -> f64 {
    d * d * PI / 4.
}
fn plus(a: Punkt, b: Punkt, f: f64) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i] * f)
}
fn diff(a: Punkt, b: Punkt) -> Punkt {
    plus(a, b, -1.)
}
fn sk(a: Punkt, b: Punkt) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn len(a: Punkt) -> f64 {
    sk(a, a).sqrt()
}
fn ein(a: Punkt) -> Punkt {
    a.map(|x| x / len(a))
}
fn quer(a: Punkt) -> Punkt {
    [-a[1], a[0], 0.]
}
const W: Punkt = [0., 0., 1.];
fn ort(m: &Modell, i: usize) -> Punkt {
    let p = m.knoten[i].p;
    [p[0] * 1000., p[1] * 1000., m.dicke / 2.]
}
macro_rules! daten{($name:ident{$($k:ident:$t:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)] struct $name{$($k:$t,)*}
}}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    plan: Option<Bezug>,
    quelle: Value,
    pruefwert: String,
    details: Vec<Detail>,
}
daten!(Detail{rand:[f64;4],knoten:Vec<P>,beleg:String,regel:String,stahl:String,dichte:f64,licht:f64,form_min:f64,positionen:Vec<Gruppe>,netz:Option<Netz>,konsole:Option<Konsole>,schnitt:f64,massstab:f64,nummer:String,index:String,stand:String});
daten!(Netz {
    d: f64,
    s: f64,
    rand: f64,
    lage: f64,
    min: f64,
    beleg: String
});
daten!(Konsole {
    ac: f64,
    hc: f64,
    z: f64,
    k1: f64,
    k2: f64,
    vrd: f64,
    knoten: usize,
    zug: usize,
    beleg: String
});
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
enum Zweck {
    #[default]
    Frei,
    Zug(usize),
    Strebe(usize, usize),
    Knoten(usize, usize),
    Schlaufe(bool),
}
daten!(Gruppe{zweck:Zweck,d:f64,n:usize,teilung:f64,lage:f64,versatz:f64,abstand:f64,halb:f64,anfang:P,ende:P,haken:[Haken;2],ueber:Option<Stoss>,beleg:String});
daten!(Haken {
    winkel: i32,
    rolle: f64,
    schenkel: f64,
    wirksam: f64,
    ab: f64
});
daten!(Stoss {
    mitte: f64,
    laenge: f64,
    sprung: f64,
    min: f64,
    alpha6: f64,
    beleg: String
});
#[derive(Default, Serialize)]
struct Ergebnis {
    staebe: Vec<Eisen>,
    nachweis: Vec<String>,
    offen: BTreeSet<String>,
    fehler: BTreeSet<String>,
    kg: f64,
    bedarf: BTreeMap<String, f64>,
}
#[derive(Serialize)]
struct Eisen {
    pos: String,
    zuordnung: String,
    d: f64,
    form: String,
    achse: Vec<Punkt>,
    mm: f64,
    kg: f64,
    abweichung: f64,
}
impl Ergebnis {
    fn fehlt(&mut self, ok: bool, msg: impl Into<String>) {
        if !ok {
            self.offen.insert(msg.into());
        }
    }
    fn pruefe(&mut self, ok: bool, msg: impl Into<String>) {
        if !ok && self.fehler.len() < 200 {
            self.fehler.insert(msg.into());
        }
    }
    fn bedarf(&mut self, z: &Zweck, wert: f64, vorh: f64, fall: &str) {
        let name = z.name();
        let w = self.bedarf.entry(name.clone()).or_default();
        *w = w.max(wert);
        self.nachweis.push(format!(
            "{fall} · {name} · As erforderlich {wert:.2} / verlegt {vorh:.2} mm²"
        ));
        self.pruefe(
            vorh + 1e-7 >= wert,
            format!("{fall} · {name} · Stahlfläche zu klein"),
        );
    }
}
impl Zweck {
    fn name(&self) -> String {
        match self {
            Self::Frei => "Zusatz".into(),
            Self::Zug(i) => format!("Z{}", i + 1),
            Self::Strebe(i, j) => format!("D{}-{}", i + 1, if *j == 0 { "A" } else { "B" }),
            Self::Knoten(i, j) => format!("K{}-{}", i + 1, if *j == 0 { "quer" } else { "Tiefe" }),
            Self::Schlaufe(v) => if *v { "Bügel V" } else { "Bügel H" }.into(),
        }
    }
}
fn zwecke(m: &Modell) -> Vec<Zweck> {
    let mut z = vec![];
    for (i, s) in m.staebe.iter().enumerate() {
        if s.zug {
            z.push(Zweck::Zug(i))
        } else {
            for j in 0..2 {
                if s.ausbreitung > s.breite[j] + 1e-7 {
                    z.push(Zweck::Strebe(i, j))
                }
            }
        }
    }
    for (i, k) in m.knoten.iter().enumerate() {
        if k.pressung.is_some() {
            for j in 0..2 {
                z.push(Zweck::Knoten(i, j))
            }
        }
    }
    if m.konsole {
        z.extend([Zweck::Schlaufe(false), Zweck::Schlaufe(true)])
    }
    z.push(Zweck::Frei);
    z
}
impl Detail {
    fn neu(m: &Modell) -> Self {
        let mut d = Self {
            knoten: vec![[0.; 2]; m.knoten.len()],
            ..Default::default()
        };
        for zweck in zwecke(m) {
            if let Zweck::Zug(i) = zweck {
                let s = &m.staebe[i];
                d.positionen.push(Gruppe {
                    zweck,
                    d: s.d,
                    n: s.anzahl,
                    ende: s.laenge,
                    ..Default::default()
                })
            }
        }
        d
    }
    fn schluessel(&self, quelle: &str) -> String {
        let mut d = self.clone();
        d.stand.clear();
        hash(&("rebar-stm-detail-1", quelle, d))
    }
}
impl Eingabe {
    /// Für den Wandanschluss werden nur bestätigte, neu berechnete
    /// FEM-Modelle desselben PLAN-Schnappschusses berücksichtigt.
    pub(crate) fn wandmodelle(
        &self,
        p: &Plan,
        w: &crate::wandanschluss::Bezug<'_>,
    ) -> R<Vec<String>> {
        let b = self.daten(p)?;
        let t = &self.quelle["strutTieDesign"];
        let pr = &t["planReference"];
        check(
            !p.eigen()
                && !w.probe
                && !b.probe
                && b.land == w.land
                && b.region == w.region
                && pr["snapshotHash"] == w.snapshot
                && pr["country"] == w.land
                && pr["region"] == w.region
                && pr["generation"] == 1
                && pr["run"] == w.lauf
                && self.quelle["run"] == w.lauf
                && self.quelle["syntheticAssumptions"] == false,
            "D-Bereich benötigt denselben realen Lauf, das gleiche Land und denselben PLAN-Stand.",
        )?;
        let mut liste = vec![];
        for (i, m) in b
            .modelle
            .iter()
            .enumerate()
            .filter(|(_, m)| m.bauteil == w.id)
        {
            let d = &self.details[i];
            let v = &t["models"][i];
            check(
                m.fem
                    && !m.konsole
                    && d.stand == d.schluessel(&self.pruefwert)
                    && m.fachlich
                    && nah(m.fck, w.fck)
                    && nah(m.fyk, w.fyk)
                    && nah(m.dicke, w.dicke)
                    && nah(sk(m.x, w.achsen[0]), 1.)
                    && nah(sk(m.y, w.achsen[1]), 1.)
                    && nah(sk(diff(m.null, w.ursprung), w.achsen[2]), 0.),
                "Wandbezug, örtliche Achsen, Werkstoff oder Bestätigung des Zugbandmodells fehlen.",
            )?;
            let faelle = import::arr(&v["cases"])?;
            check(
                faelle.iter().all(|x| x["check"]["criteriaMet"] == true)
                    && faelle
                        .iter()
                        .filter_map(|x| x["case"].as_str().map(str::to_owned))
                        .collect::<BTreeSet<_>>()
                        == w.faelle,
                "Nicht alle STR-Fälle im Stabwerk erfüllt.",
            )?;
            check(
                m.oeffnungen.len() + 1 == w.kontur.len(),
                "Zahl der Öffnungen zwischen Wand und Stabwerk verschieden.",
            )?;
            let u = diff(m.null, w.ursprung);
            let delta = [sk(u, m.x), sk(u, m.y)];
            let mut benutzt = BTreeSet::new();
            for ring in w.kontur.iter().skip(1) {
                let mut h = [
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                    f64::INFINITY,
                    f64::NEG_INFINITY,
                ];
                for p in ring {
                    for j in 0..2 {
                        let x = p[j] * 1e-3 - delta[j];
                        h[2 * j] = h[2 * j].min(x);
                        h[2 * j + 1] = h[2 * j + 1].max(x);
                    }
                }
                check(
                    ring.len() == 4
                        && ring.iter().all(|p| {
                            (0..2).all(|j| {
                                [h[j * 2], h[j * 2 + 1]]
                                    .into_iter()
                                    .any(|v| nah(v, p[j] * 1e-3 - delta[j]))
                            })
                        })
                        && m.oeffnungen.iter().enumerate().any(|(i, f)| {
                            f.iter().zip(h).all(|(a, b)| nah(*a, b)) && benutzt.insert(i)
                        }),
                    "Öffnungspositionen des Stabwerks stimmen nicht mit der Wand überein.",
                )?;
            }
            let e = rechnen::rechnen(self, &b, i)?;
            check(
                e.fehler.is_empty() && !e.staebe.is_empty(),
                "Das zugehörige Zugbanddetail hat Fehler oder keine realen Stäbe.",
            )?;
            liste.push(format!(
                "{} · {} STR-Fälle · {} Stäbe · verbleibende Punkte {}",
                m.name,
                faelle.len(),
                e.staebe.len(),
                e.offen.iter().cloned().collect::<Vec<_>>().join(" / ")
            ));
        }
        check(!liste.is_empty(), "Kein D-Bereich für das PLAN-Wandobjekt.")?;
        Ok(liste)
    }
    fn daten(&self, p: &Plan) -> R<Basis> {
        check(
            self.plan.as_ref() == Some(&p.bezug)
                && self.pruefwert == hash(&(&p.bezug, &self.quelle)),
            "Projekt, Revision oder STRUCT-Daten geändert",
        )?;
        let b = import::lesen(&self.quelle, p)?;
        check(
            b.modelle.len() == self.details.len()
                && b.modelle
                    .iter()
                    .zip(&self.details)
                    .all(|(m, d)| m.knoten.len() == d.knoten.len() && d.positionen.len() <= 256),
            "Details und Knoten prüfen",
        )?;
        Ok(b)
    }
    pub(crate) fn passt(&self, p: &Plan) -> bool {
        self.daten(p).is_ok()
    }
}

impl Eingabe {
    pub(crate) fn laeufe(&self) -> impl Iterator<Item = &str> {
        self.quelle["run"].as_str().into_iter()
    }
}

impl Eingabe {
    pub(crate) fn bild(&self, p: &Plan, b: &mut crate::bild::Bild) {
        use crate::{bild::Lage, Bereich};
        let basis = match self.daten(p) {
            Ok(v) => v,
            Err(e) => {
                b.problem("Zugband", e);
                return;
            }
        };
        for (i, m) in basis.modelle.iter().enumerate() {
            if !m.fem {
                b.problem(
                    &m.bauteil,
                    "Manuelles Stabwerk ohne verifizierte Modelllage.",
                );
                continue;
            }
            let n: Punkt = std::array::from_fn(|j| {
                m.x[(j + 1) % 3] * m.y[(j + 2) % 3] - m.x[(j + 2) % 3] * m.y[(j + 1) % 3]
            });
            let ort = |[x, y, z]: Punkt| {
                std::array::from_fn(|j| {
                    m.null[j] + (x * m.x[j] + y * m.y[j] + (z - m.dicke * 0.5) * n[j]) * 0.001
                })
            };
            match rechnen::rechnen(self, &basis, i) {
                Ok(q) => {
                    for r in q.staebe {
                        let j = b.eisen.len();
                        b.stab(
                            &m.bauteil,
                            Bereich::Zugband,
                            format!("{} · {}", r.pos, r.zuordnung),
                            Lage::Rand,
                            r.d,
                            r.achse.into_iter().map(ort).collect(),
                        );
                        if let Some(x) = b.eisen.get_mut(j) {
                            x.liste = Some(i)
                        }
                    }
                    for m0 in q.fehler.iter().take(2) {
                        b.problem(&m.bauteil, m0)
                    }
                }
                Err(e) => b.problem(&m.bauteil, e),
            }
        }
    }
}
