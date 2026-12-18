//! Ergänzung zur bestätigten EC7-Flachgründung, erste Generation.
use crate::{
    fem::{Lauf, Netz},
    gruendung::{self, ArtFall, Bezug, Fundament},
    system::{hash, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
mod setzung;
mod sicht;
#[cfg(test)]
mod test;
mod wasser;
pub use sicht::Sicht;
type Basis = gruendung::Eingabe;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub gutachten: String,
    pub regel: String,
    pub freigabe: String,
    pub modell: String,
    pub schichten: Vec<Schicht>,
    pub zustaende: Vec<Zustand>,
    pub wasser: Vec<Wasser>,
    pub interaktion: bool,
    pub grenzen: [f64; 3],
    pub stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Schicht {
    pub name: String,
    pub dicke: f64,
    pub es: f64,
    pub ew: f64,
    pub satt: f64,
    pub k: f64,
    pub quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Zustand {
    pub name: String,
    pub fall: String,
    pub ab_aushub: bool,
    pub quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wasser {
    pub name: String,
    pub quelle: String,
    pub upl: bool,
    pub hyd: bool,
    pub pegel: Option<f64>,
    pub unten: Option<f64>,
    pub oben: Option<f64>,
    pub g: [f64; 3],
    pub h: [f64; 2],
    pub widerstand: Option<f64>,
    pub beleg: String,
}
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn fehlt(s: &str) -> bool {
    s.trim().is_empty()
}
fn key(v: &Eingabe, g: &Basis, run: &str) -> String {
    let mut e = v.clone();
    e.stand.clear();
    hash(&("EC7-soil-1", run, g, e))
}
fn rechnen(v: &Eingabe, g: &Basis, s: &System, run: &str, m: &Netz, l: &Lauf) -> R<Value> {
    if run.is_empty()
        || run != s.bestaetigt
        || s.pruefer.trim().is_empty()
        || s.norm.is_none()
        || s.iteration.is_some()
        || m.iteration.is_some()
        || !m.kontakt.is_empty()
        || !m.verhalten.is_empty()
    {
        return Err("Bestätigten linearen Normlauf laden".into());
    }
    if [&v.gutachten, &v.regel, &v.freigabe, &v.modell]
        .into_iter()
        .any(|q| fehlt(q))
        || v.regel
            .contains(if g.land == "AT" { "DIN" } else { "ÖNORM" })
    {
        return Err("Gutachten, Regel mit Ausgabe und Abschnitt, Genehmigungsgrundlage und Modellbegründung ergänzen. Länderbezug prüfen.".into());
    }
    if g.fundamente.is_empty()
        || g.fundamente.len() > 64
        || v.schichten.is_empty()
        || v.schichten.len() > 64
        || v.zustaende.len() + v.wasser.len() == 0
        || v.zustaende.len() + v.wasser.len() > 128
    {
        return Err("1–64 Fundamente und Schichten sowie 1–128 Situationen erforderlich".into());
    }
    let mut namen = std::collections::BTreeSet::new();
    for (name, quelle) in v
        .zustaende
        .iter()
        .map(|z| (&z.name, &z.quelle))
        .chain(v.wasser.iter().map(|w| (&w.name, &w.quelle)))
    {
        if fehlt(name) || fehlt(quelle) || !namen.insert(name.trim()) {
            return Err("Situation eindeutig benennen und Quelle angeben".into());
        }
    }
    for a in &v.schichten {
        if fehlt(&a.name) || fehlt(&a.quelle) || !(0.001..=500.).contains(&a.dicke) {
            return Err("Schichtbezeichnung, Beleg und Dicke prüfen".into());
        }
    }
    if g.fundamente.len().pow(2) * v.schichten.len() * v.zustaende.len() > 200000 {
        return Err("Zu viele Schichtbeiträge · weniger Zustände gleichzeitig auswählen".into());
    }
    let basis = gruendung::ausgabe(g, s, run, m, l);
    let f0 = &g.fundamente[0];
    for (i, f) in g.fundamente.iter().enumerate() {
        if let Some(b) = basis["foundations"][i]["block"].as_str() {
            return Err(format!("{} · {b}", f.id));
        }
        if !f.oberbau_allein
            || f.knoten.is_empty()
            || f.bindung != run
            || !f.faelle.iter().any(|a| a.bezug == Bezug::Lauf)
            || (f.ort[2] - f0.ort[2]).abs() > 1e-7
            || (f.wasser - f0.wasser).abs() > 1e-7
            || !pos(f.wasser)
        {
            return Err(format!("{} · Gleiche Sohlhöhe und Wasserwichte, bestätigte FEM-Lagergruppe, Oberbau ohne Fundament, Überdeckung und Wasser erforderlich",f.id));
        }
        for b in &g.fundamente[..i] {
            if !setzung::getrennt(f, b) {
                return Err(format!(
                    "{} und {} berühren oder überschneiden sich",
                    f.id, b.id
                ));
            }
        }
    }
    let mut offen=vec!["Vollständigkeit der Situationen, Bauwerksverträglichkeit, zeitlicher Verlauf, innere Erosion und Piping gesondert beurteilen"];
    if v.zustaende.is_empty() {
        offen.push("Schichtsetzungen fehlen")
    }
    if g.fundamente.len() == 1 {
        offen.push("Ein Fundament · keine Differenzsetzung ermittelt")
    }
    if !v.interaktion && g.fundamente.len() > 1 {
        offen.push("Einfluss benachbarter Fundamente ausgeschlossen · Begründung prüfen")
    }
    if !v.wasser.iter().any(|w| w.upl) {
        offen.push("UPL fehlt")
    }
    if !v.wasser.iter().any(|w| w.hyd) {
        offen.push("HYD fehlt")
    }
    let mut result = vec![];
    let mut fehler = false;
    let mut ueber = false;
    let mut add = |name: &str, r: R<Value>| {
        let mut x = r.unwrap_or_else(|b| {
            fehler = true;
            json!({"block":b})
        });
        ueber |= x["exceeded"] == true;
        x["name"] = json!(name);
        result.push(x)
    };
    let mut cache = std::collections::BTreeMap::new();
    for z in &v.zustaende {
        add(&z.name, setzungsfall(v, g, z, &basis, m, &mut cache))
    }
    for w in &v.wasser {
        if !w.upl && !w.hyd {
            add(&w.name, Err("UPL oder HYD auswählen".into()))
        }
        if w.upl {
            add(&format!("UPL · {}", w.name), wasser::upl(w, g, s, m, l))
        }
        if w.hyd {
            add(&format!("HYD · {}", w.name), wasser::hyd(w, v, f0))
        }
    }
    Ok(json!({"cases":result,"blockedCases":fehler,"exceeded":ueber,"open":offen}))
}
use setzung::fall as setzungsfall;
pub fn ausgabe(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf, g: Option<&Basis>) -> Value {
    let mut a = json!({"schema":"kionov.ground/1","run":run,"input":v,"foundationInput":g,"designApproved":false,"reviewCurrent":false,"units":"m, kN, kPa, mm, kN/m³, k (m/s), beta (m/m). Positive Setzung nach unten. Wasserstände global Z."});
    if let Some(g) = g {
        if key(v, g, run) == v.stand {
            match rechnen(v, g, s, run, m, l) {
                Ok(x) => {
                    a["reviewCurrent"] = json!(x["blockedCases"] == false);
                    a["result"] = x
                }
                Err(e) => a["block"] = json!(e),
            }
        } else {
            a["block"] = json!("Baugrund, Gründung oder Lauf geändert · erneut prüfen")
        }
    } else {
        a["block"] = json!("Gründung fehlt")
    }
    a
}
