//! Ermüdung ausgewählter Stahlbaudetails nach EN 1993-1-9, Generation 1.
//! Der zeitliche Verlauf entsteht aus gleichzeitigen, unskalierten Basisfällen
//! des Gebäude-FEM. Kombinationshüllen sind keine Betriebsgeschichte.
mod detail;
mod last;
mod rainflow;
mod sicht;
#[cfg(test)]
mod tests;
mod woehler;

use crate::{
    fem::{Lauf, Netz},
    norm::{Ansatz, Art, Muster},
    stabschnitt,
    stahlbau::Brandprofil,
    system::{hash, Körper, System, R},
};
use detail::{Kerbe, Schnitt};
use last::{Station, Verlauf};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
pub use sicht::Sicht;
use std::collections::{BTreeMap, BTreeSet};

const SCHEMA: &str = "kionov.steel-fatigue/1";
const NORM:&str="EN 1993-1-9 · Generation 1 · Nennspannungen nach Abschnitt 5 bis 8 und lineare Schadensakkumulation nach Anhang A";
const GRENZEN:&str="Gerade Stäbe, linearelastische Antwort auf dem Niveau der Gebrauchslasten. Betriebsprogramm in realer Reihenfolge, Dauer und dynamische Beiwerte belegen. Kerbfall, Ausführung und Überwachung bleiben fachlich zu prüfen.";
const KONVENTION:&str="x von A nach B, y entlang der Profilbreite und z entlang der Höhe. N bei Zug positiv. [N,Vy,Vz,Mt,My,Mz] in kN und kNm, Detailkoordinaten in mm, Spannungen in MPa. Links ist das Ufer unmittelbar vor x, rechts unmittelbar nach x.";
const MASS:&str="Ein Programm durchläuft alle Phasen in ihrer Reihenfolge. Jede Phase wiederholt ihre Momentaufnahmen als zusammenhängenden Block. Die Anzahl der Programme bezieht sich auf den gesamten betrachteten Zeitraum. Übergänge bleiben im Rainflow-Speicher erhalten.";
const TOL: f64 = 1e-8;
type Kraefte = [f64; 6];
type Spannung = [f64; 2];
fn bereich(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn belegt(text: &str) -> bool {
    text.trim().chars().count() >= 8
}
fn add(a: Kraefte, b: Kraefte, f: f64) -> Kraefte {
    std::array::from_fn(|i| a[i] + f * b[i])
}
fn skalar(a: Kraefte, b: Kraefte) -> f64 {
    (0..6).map(|i| a[i] * b[i]).sum()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    programm: Programm,
    details: Vec<Detail>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Programm {
    land: String,
    geltung: String,
    national: String,
    regelabgleich: bool,
    grundlage: String,
    gamma_ff: f64,
    einwirkung: String,
    jahre: f64,
    anzahl: u64,
    folge: Vec<Phase>,
    betrieb: String,
    dynamik: String,
    ausfuehrung: String,
    vollstaendig: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Phase {
    name: String,
    anzahl: u64,
    schritte: Vec<Bild>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Bild {
    name: String,
    anteile: BTreeMap<String, f64>,
    dynamik: f64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Ufer {
    #[default]
    Beide,
    Links,
    Rechts,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Konzept {
    #[default]
    Schadenstoleranz,
    OhneVorankuendigung,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Folge {
    Niedrig,
    #[default]
    Hoch,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Detail {
    id: String,
    stab: String,
    x_m: f64,
    ufer: Ufer,
    y_mm: f64,
    z_mm: f64,
    werkstoff: String,
    fy_mpa: f64,
    bis_mm: f64,
    kerbe: Kerbe,
    konzept: Konzept,
    folge: Folge,
    gamma_mf: f64,
    zuverlaessigkeit: String,
    inspektion: String,
    lastumlagerung: bool,
    sonderfall: String,
    vorbelastung: Spannung,
    vorschaden: String,
    bestaetigt: String,
}
impl Detail {
    fn empfehlung(&self) -> f64 {
        match (self.konzept, self.folge) {
            (Konzept::Schadenstoleranz, Folge::Niedrig) => 1.,
            (Konzept::OhneVorankuendigung, Folge::Hoch) => 1.35,
            _ => 1.15,
        }
    }
    fn stand(&self, p: &Programm, b: &Bezug) -> String {
        let mut d = self.clone();
        d.bestaetigt.clear();
        hash(&(SCHEMA, d, p, b))
    }
}
#[derive(Debug, Serialize)]
struct Bezug {
    run: String,
    land: String,
    region: String,
    probe: bool,
    material: String,
    schnitt: Schnitt,
    stationen: Vec<Station>,
}
#[derive(Debug, Serialize)]
struct Grenze {
    bezeichnung: &'static str,
    regel: &'static str,
    einheit: &'static str,
    wert: f64,
    grenze: f64,
    eta: f64,
}
#[derive(Debug, Serialize)]
struct Ortsergebnis {
    ufer: &'static str,
    element: usize,
    verlauf: Verlauf,
    normal: Option<woehler::Schaden>,
    schub: Option<woehler::Schaden>,
    grenzen: Vec<Grenze>,
    massgebend: &'static str,
    ausnutzung: f64,
    schaden: f64,
    restjahre_rechnerisch: Option<f64>,
    offen: BTreeSet<String>,
}
#[derive(Debug, Serialize)]
struct Ergebnis {
    bezug: Bezug,
    orte: Vec<Ortsergebnis>,
    massgebend: usize,
    ausnutzung: f64,
    offen: BTreeSet<String>,
}
fn grundlagen(e: &Eingabe, d: &Detail, s: &System, run: &str, m: &Netz, l: &Lauf) -> R<Bezug> {
    let p = &e.programm;
    let n = last::pruefen(p, s, run, m, l)?;
    if d.id.trim().is_empty()
        || e.details
            .iter()
            .filter(|x| x.id.trim() == d.id.trim())
            .count()
            != 1
    {
        return Err("Je Prüfort eine eigene, eindeutige Detailkennung vergeben.".into());
    }
    if !bereich(d.gamma_mf, d.empfehlung(), 2.5)
        || !belegt(&d.zuverlaessigkeit)
        || !belegt(&d.inspektion)
    {
        return Err(format!("Konzept, Schadensfolgen, Inspektionen und γMf mit Quelle belegen. Hier mindestens {:.2} nach Tabelle 3.1.",d.empfehlung()));
    }
    if d.konzept == Konzept::Schadenstoleranz && !d.lastumlagerung {
        return Err("Schadenstoleranz setzt eine nachgewiesene Lastumlagerung und planmäßige Inspektionen voraus.".into());
    }
    if p.land == "DE" && d.konzept == Konzept::OhneVorankuendigung && !belegt(&d.sonderfall) {
        return Err("Nach DIN EN 1993-1-9/NA zu 3(7) den Sonderfall unzumutbarer oder unmöglicher Inspektionen begründen.".into());
    }
    if d.vorbelastung.iter().any(|&x| !bereich(x, 0., 1e6)) || !belegt(&d.vorschaden) {
        return Err(
            "Bisherige Schadensanteile beider Spannungsarten oder unbelasteten Neubau belegen."
                .into(),
        );
    }
    let t = s
        .teile
        .iter()
        .find(|t| t.id == d.stab)
        .ok_or("Das zugeordnete Stahlbauteil fehlt im Modell.")?;
    let schnitt = detail::pruefen(d, t)?;
    let stationen = last::stationen(t, d, n, m, l)?;
    Ok(Bezug {
        run: run.into(),
        land: n.country.clone(),
        region: n.region.clone(),
        probe: n.probe,
        material: t.material.clone(),
        schnitt,
        stationen,
    })
}
fn auswerten(p: &Programm, d: &Detail, b: Bezug) -> R<Ergebnis> {
    if d.bestaetigt.is_empty() || d.bestaetigt != d.stand(p, &b) {
        return Err(
            "Lastprogramm, Schnittkräfte oder Detail nicht für diesen Gebäudestand bestätigt."
                .into(),
        );
    }
    let mut offen = BTreeSet::new();
    if b.probe {
        offen.insert(
            "Synthetische Rechenkontrolle. Keine Projektgeltung oder nationale Freigabe.".into(),
        );
    }
    if b.land == "AT" {
        offen.insert("Nationale Anforderungen aus ÖNORM B 1993-1-9 und der einschlägigen Anwendungsnorm anhand der angegebenen Fundstellen fachlich prüfen.".into());
    }
    offen.insert("Betriebsdaten, Lastmodell, künftige Nutzung, Ausführungsqualität, Detailklassifikation sowie Inspektions- und Instandhaltungsplan prüfen.".into());
    offen.insert("Nur die bezeichneten Rissorte werden ausgewertet. Weitere Nahtflanken, Wurzeln, Anschlusskomponenten und lokale Biegeeffekte sowie die statische Tragfähigkeit gesondert beurteilen.".into());
    let mut orte = vec![];
    for st in &b.stationen {
        let v = last::verlauf(p, &b.schnitt, st)?;
        let ort = woehler::rechnen(p, d, &b.schnitt, st, v)?;
        offen.extend(ort.offen.iter().cloned());
        orte.push(ort)
    }
    let massgebend = (0..orte.len())
        .max_by(|&i, &j| orte[i].ausnutzung.total_cmp(&orte[j].ausnutzung))
        .ok_or("Kein auswertbares Schnittufer.")?;
    Ok(Ergebnis {
        bezug: b,
        ausnutzung: orte[massgebend].ausnutzung,
        orte,
        massgebend,
        offen,
    })
}

pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let details = e
        .details
        .iter()
        .map(|d| {
            let mut v = json!({"memberId":d.stab,"detailId":d.id,"input":d,"designApproved":false});
            match grundlagen(e, d, s, run, m, l).and_then(|b| auswerten(&e.programm, d, b)) {
                Ok(r) => {
                    v["utilization"] = json!(r.ausnutzung);
                    v["governingSide"] = json!(r.orte[r.massgebend].ufer);
                    v["result"] = json!(r);
                }
                Err(msg) => v["blocked"] = json!(msg),
            }
            v
        })
        .collect::<Vec<_>>();
    let blocked = details
        .iter()
        .filter(|v| v.get("blocked").is_some())
        .count();
    let exceeded = details
        .iter()
        .filter(|v| v["utilization"].as_f64().is_some_and(|eta| eta > 1.))
        .count();
    json!({"schema":SCHEMA,"run":run,"method":NORM,"scope":GRENZEN,"axes":KONVENTION,"counting":MASS,
        "program":e.programm,"coverage":{"assigned":details.len(),"blockedCount":blocked,"calculated":details.len()-blocked,"exceededCount":exceeded},
        "members":details,"sources":last::quellen(s),"review":"Offen","designApproved":false})
}
