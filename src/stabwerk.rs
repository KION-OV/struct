//! D-Bereiche · ebenes, gelenkiges Gleichgewichtsmodell.
use crate::{
    fem::{norm, Lauf, Netz, Punkt},
    polygon::dot,
    stabschnitt,
    system::{einheit, hash, kreuz, minus, plus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;
mod quelle;
mod sicht;
mod solver;
#[cfg(test)]
mod test;
mod tragkraft;
pub use sicht::Sicht;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
type P = [f64; 2];
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
fn ok(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn diff(a: P, b: P) -> P {
    [a[0] - b[0], a[1] - b[1]]
}
fn len(x: P) -> f64 {
    x[0].hypot(x[1])
}
fn leer(s: &str) -> bool {
    s.trim().is_empty()
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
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
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct Knoten {
    pub name: String,
    pub p: P,
    pub fest: [bool; 2],
    pub anker: bool,
    pub pressung: Option<Platte>,
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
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
#[serde(default, deny_unknown_fields)]
pub struct Lastfall {
    pub name: String,
    pub beleg: String,
    pub lasten: Vec<Last>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Last {
    pub ziel: usize,
    pub f: P,
}
struct Fall {
    name: String,
    werte: Vec<P>,
    quelle: Value,
}
impl Regeln {
    fn de() -> Self {
        Self {
            gc: 1.5,
            gs: 1.15,
            acc: 0.85,
            act: 1.,
            nu: [1.25, 1., 0.875],
            knoten: [1.1, 0.75, 0.75],
            verbund: 0.7,
            quer: 1.5,
            ohne_spalt: 0.6,
        }
    }
    fn pruefen(&self, de: bool) -> R<()> {
        if de && self != &Self::de() {
            return Err(
                "DE-Werte für Normalbeton und ständige/vorübergehende Situationen neu übernehmen"
                    .into(),
            );
        }
        if ![
            (self.gc, 1., 2.5),
            (self.gs, 1., 2.),
            (self.acc, 0.5, 1.),
            (self.act, 0.5, 1.),
            (self.verbund, 0.1, 1.),
            (self.quer, 1., 2.),
            (self.ohne_spalt, 0., 1.),
        ]
        .iter()
        .all(|&(v, a, b)| (a..=b).contains(&v))
            || !self
                .nu
                .iter()
                .chain(&self.knoten)
                .all(|x| (0.1..=1.5).contains(x))
        {
            return Err(
                "Teilsicherheiten, Festigkeits-, Knoten- und Verbundbeiwerte prüfen".into(),
            );
        }
        Ok(())
    }
}
impl Stab {
    fn as_mm(&self) -> f64 {
        self.anzahl as f64 * PI * self.d * self.d / 4.
    }
}
impl Modell {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut m = self.clone();
        m.stand.clear();
        hash(&(
            "EC2-stm-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.beleg,
            e.probe,
            &e.regeln,
            m,
        ))
    }
    fn basis(&self, e: &Eingabe, s: &System, run: &str) -> R<()> {
        let de = e.land == "DE";
        if !matches!(e.land.as_str(), "AT" | "DE")
            || e.norm != if de { DE } else { AT }
            || leer(&e.region)
            || leer(&e.geltung)
            || leer(&e.beleg)
            || !de
                && (!e.beleg.contains("ÖNORM B 1992-1-1:2018-01-01") || e.beleg.contains("DIN EN"))
        {
            return Err(
                "Land, Bundesland, Geltung, Normausgabe und nationale Abschnitte belegen".into(),
            );
        }
        e.regeln.pruefen(de)?;
        if let Some(n) = &s.norm {
            if n.country != e.land
                || n.region != e.region
                || n.generation != 1
                || n.probe && !e.probe
            {
                return Err(
                    "EN 1990 · Land, Region, Generation oder Probenstatus widersprechen dem Modell"
                        .into(),
                );
            }
        }
        if self.fem && (s.norm.is_none() || run != s.bestaetigt || leer(run)) {
            return Err("Aktuellen FEM-Stand mit EN 1990 bestätigen".into());
        }
        if de && e.beleg.contains("ÖNORM") {
            return Err("Nationale Regeln nicht vermischen".into());
        }
        if !self.fachlich
            || [
                &self.name,
                &self.bauteil,
                &self.geometrie,
                &self.bewehrung,
                &self.details,
            ]
            .iter()
            .any(|a| leer(a))
            || e.modelle
                .iter()
                .filter(|v| v.name.trim() == self.name.trim())
                .count()
                != 1
        {
            return Err(
                "Eindeutigen Namen, Objektbezug, Modellannahmen und Detailbelege ergänzen".into(),
            );
        }
        if ![16., 20., 25., 30., 35., 40., 45., 50.].contains(&self.fck)
            || !(0.5..=4.).contains(&self.fctk)
            || !(400.0..=600.).contains(&self.fyk)
            || !(15000.0..=50000.).contains(&self.ecm)
            || !(80.0..=4000.).contains(&self.dicke)
            || !(10.0..=150.).contains(&self.deckung)
            || !(4.0..=64.).contains(&self.korn)
        {
            return Err(
                "Normalbeton C16/20 bis C50/60, fctk,0.05, Stahl, Dicke, Korn und Deckung prüfen"
                    .into(),
            );
        }
        if self.knoten.len() < 2
            || self.knoten.len() > 100
            || self.staebe.is_empty()
            || self.staebe.len() > 300
            || self.oeffnungen.len() > 32
        {
            return Err("2–100 Knoten, 1–300 Stäbe und höchstens 32 Öffnungen erforderlich".into());
        }
        if self.fem && !self.faelle.is_empty() || !self.fem && !self.quellen.is_empty() {
            return Err(
                "Manuelle Fälle und FEM-Quellen nicht mischen. Getrennte Modelle anlegen.".into(),
            );
        }
        Ok(())
    }
    fn rechnen(&self, e: &Eingabe, s: &System, run: &str, f: Fem) -> R<Value> {
        self.basis(e, s, run)?;
        let mat = solver::System2::neu(self)?;
        let faelle = self.lesen(s, f)?;
        let mut out = vec![];
        let mut eta = 0.;
        let mut index = 0;
        let aktuell = self.stand == self.key(e, run) && !leer(run);
        let mut bestanden = aktuell;
        for fall in faelle {
            let row = match mat
                .loesen(self, &fall.werte)
                .and_then(|q| self.pruefen(e, &q, &fall.werte))
            {
                Ok(v) => v,
                Err(x) => json!({"blocked":x,"criteriaMet":false}),
            };
            if row["criteriaMet"] != true {
                bestanden = false
            }
            if let Some(x) = row["eta"].as_f64() {
                if x > eta {
                    eta = x;
                    index = out.len()
                }
            }
            out.push(json!({"case":fall.name,"source":fall.quelle,"loads":fall.werte,"check":row}));
        }
        Ok(
            json!({"reviewCurrent":aktuell,"criteriaMet":bestanden,"governingIndex":index,"eta":eta,"cases":out,"redundancy":mat.grad,"designApproved":false}),
        )
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows: Vec<_> = e
        .modelle
        .iter()
        .map(|a| {
            let mut v = a
                .rechnen(e, s, run, Some((m, l)))
                .unwrap_or_else(|x| json!({"blocked":x,"criteriaMet":false}));
            v["name"] = json!(a.name);
            v["memberId"] = json!(a.bauteil);
            v
        })
        .collect();
    json!({"schema":"kionov.strut-tie/1","revision":s.revision,"run":run,"input":e,"models":rows,"units":"Knoten und Aussparungen m, Querschnitt und Verankerung mm, Bewehrung mm², Kräfte kN, Momente kNm, Spannungen MPa","method":"Gelenkiges 2D-Stabwerk, Zug positiv. Elastische Verteilung über EA/L. Ungerissene Betonsteifigkeit der Druckstäbe. Nur lokale Tragfähigkeit, keine Freigabe.","designApproved":false})
}

// Nur die Topologie wird vorbelegt. Nachweiswerte und Lasten bleiben offen.
impl Modell {
    fn vorlage(&mut self, a: f64, h: f64, konsole: bool) {
        self.konsole = konsole;
        let punkte = if konsole {
            [[0., 0.], [0., h], [a, h]]
        } else {
            [[0., 0.], [a, 0.], [a / 2., h]]
        };
        for (i, p) in punkte.into_iter().enumerate() {
            self.knoten.push(Knoten {
                name: if konsole {
                    ["Druckanschluss", "Zuganschluss", "Lasteinleitung"][i]
                } else {
                    ["Auflager links", "Auflager rechts", "Sturzlast"][i]
                }
                .into(),
                p,
                fest: [i == 0 || konsole && i == 1, i < 2],
                anker: konsole && i == 1,
                ..Default::default()
            });
        }
        self.staebe.push(Stab {
            a: 0,
            b: 2,
            ..Default::default()
        });
        if !konsole {
            self.staebe.push(Stab {
                a: 1,
                b: 2,
                ..Default::default()
            })
        }
        self.staebe.push(Stab {
            a: if konsole { 1 } else { 0 },
            b: if konsole { 2 } else { 1 },
            zug: true,
            ..Default::default()
        });
    }
}
