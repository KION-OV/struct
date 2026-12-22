//! EC6, unbewehrte Wände – je Laststellung getrennte Schnittgleichgewichte.
use crate::{
    bilanz::Rolle,
    fem::{Lauf, Netz, Punkt},
    system::{hash, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
mod pfeiler;
mod rechnen;
mod schale;
mod sicht;
#[cfg(test)]
mod tests;
pub use sicht::Sicht;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
const DE: &str = "DIN EN 1996-1-1:2013-02 + DIN EN 1996-1-1/NA:2019-12";
const AT: &str = "ÖNORM EN 1996-1-1:2013-01-01 + ÖNORM B 1996-1-1:2016-07-01";
const ORTE: [&str; 4] = ["Fuß", "Mitte unten", "Mitte oben", "Kopf"];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub parameter: String,
    pub probe: bool,
    pub waende: Vec<Wand>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wand {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pfeiler: Option<Pfeiler>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wege: Option<Wegziel>,
    pub id: String,
    pub objekt: String,
    pub fem: bool,
    pub l: f64,
    pub h: f64,
    pub t: f64,
    pub tmin: f64,
    pub rho: f64,
    pub halterung: String,
    pub massiv: bool,
    pub stein: String,
    pub moertel: String,
    pub beleg: String,
    pub material_ok: bool,
    pub ausgesteift: bool,
    pub modell: String,
    pub schnitte_ok: bool,
    pub national: bool,
    pub fk: f64,
    pub emod: f64,
    pub kriechen: Option<f64>,
    pub gamma: f64,
    pub dauer: f64,
    pub steinhoehe: f64,
    pub steinlaenge: f64,
    pub verband: f64,
    pub vermortelt: bool,
    pub fbt: f64,
    pub fvk0: Option<f64>,
    pub schubgrenze: f64,
    pub reibung: f64,
    pub quergrenze: f64,
    pub plattenbeleg: String,
    pub wind: bool,
    pub faelle: Vec<Lastfall>,
    pub lager: Vec<Auflager>,
    pub lagerfrei: bool,
    pub stand: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Pfeiler {
    pub bereich_m: [f64; 4],
    pub beleg: String,
    pub zusatzhoehen_m: Vec<f64>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wegziel {
    pub familie: String,
    pub grenze_mm: [f64; 3],
    pub beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Auflager {
    pub name: String,
    pub fall: String,
    pub beleg: String,
    pub x: f64,
    pub breite: f64,
    pub tiefe: f64,
    pub ex: f64,
    pub kraft: f64,
    pub hintergrund: Option<f64>,
    pub vollstein: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lastfall {
    pub name: String,
    pub art: String,
    pub beleg: String,
    pub werte: [Schnitt; 3],
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schnitt {
    pub n: f64,
    pub m: f64,
    pub mw: f64,
    pub v: f64,
    pub q: f64,
}
struct Fall {
    name: String,
    art: String,
    bezug: Value,
    werte: [Schnitt; 4],
    zusatz: Vec<(f64, bool, Schnitt)>,
}
fn leer(s: &str) -> bool {
    s.trim().is_empty()
}
fn positiv(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn regionen(land: &str) -> &'static [&'static str] {
    match land {
        "DE" => &[
            "Baden-Württemberg",
            "Bayern",
            "Berlin",
            "Brandenburg",
            "Bremen",
            "Hamburg",
            "Hessen",
            "Mecklenburg-Vorpommern",
            "Niedersachsen",
            "Nordrhein-Westfalen",
            "Rheinland-Pfalz",
            "Saarland",
            "Sachsen",
            "Sachsen-Anhalt",
            "Schleswig-Holstein",
            "Thüringen",
        ],
        "AT" => &[
            "Burgenland",
            "Kärnten",
            "Niederösterreich",
            "Oberösterreich",
            "Salzburg",
            "Steiermark",
            "Tirol",
            "Vorarlberg",
            "Wien",
        ],
        _ => &[],
    }
}
impl Wand {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut w = self.clone();
        w.stand.clear();
        hash(&(
            "EC6-v1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.parameter,
            e.probe,
            w,
        ))
    }
    fn basis(&self, e: &Eingabe, s: &System, run: &str) -> R<()> {
        let de = e.land == "DE";
        if leer(run)
            || !regionen(&e.land).contains(&e.region.as_str())
            || e.norm != if de { DE } else { AT }
            || leer(&e.geltung)
            || leer(&e.parameter)
        {
            return Err("Stand, Land, Region, Ausgabe der ersten Generation und nationale Fundstellen belegen".into());
        }
        if let Some(n) = &s.norm {
            if n.generation != 1
                || n.country != e.land
                || n.region != e.region
                || n.probe && !e.probe
            {
                return Err(
                    "Widerspruch zu EN 1990 bei Land, Generation, Region oder Prüfstatus".into(),
                );
            }
        }
        if leer(&self.id)
            || e.waende
                .iter()
                .filter(|w| w.id.trim() == self.id.trim())
                .count()
                != 1
        {
            return Err("Eindeutige Nachweiskennung erforderlich".into());
        }
        if [
            &self.stein,
            &self.moertel,
            &self.beleg,
            &self.halterung,
            &self.modell,
        ]
        .iter()
        .any(|a| leer(a))
        {
            return Err(
                "Stein, Mörtel, Kennwertquellen, Halterung und Modellannahmen belegen".into(),
            );
        }
        if ![
            self.l,
            self.h,
            self.t,
            self.rho,
            self.fk,
            self.emod,
            self.gamma,
            self.dauer,
            self.steinhoehe,
            self.steinlaenge,
            self.verband,
        ]
        .into_iter()
        .all(positiv)
            || self.l < 4. * self.t
            || self.h <= self.t
            || self.t < 0.05
            || self.t > 1.5
            || self.rho > 1.
            || self.rho < 0.5
            || self.gamma < 1.
            || self.dauer > 1.
            || self.emod <= self.fk
            || !self.kriechen.is_some_and(|x| x >= 0. && x.is_finite())
        {
            return Err(
                "Geometrie in m (L ≥ 4 t), ρ von 0,5 bis 1, Materialwerte und Kriechen prüfen"
                    .into(),
            );
        }
        if !positiv(self.tmin) || self.tmin < 0.05 || de && self.tmin < 0.115 || self.t < self.tmin
        {
            return Err("Mindestwanddicke nach nationaler Festlegung und Projekt prüfen, DE mindestens 0,115 m".into());
        }
        if self.verband < 0.4 * self.steinhoehe - 1e-8
            || self.verband < 45.
            || self.verband > self.steinlaenge
            || !self.vermortelt && self.steinhoehe > self.steinlaenge
        {
            return Err("Nur Regelverband ≥ 0,4 hu und ≥ 45 mm. Hohe Elemente mit offenen Stoßfugen separat prüfen".into());
        }
        if de {
            if self.gamma != 1.5
                || self.dauer != 0.85
                || !positiv(self.fbt)
                || self.fbt > self.fk
                || !self
                    .fvk0
                    .is_some_and(|x| [0., 0.08, 0.18, 0.22, 0.26].contains(&x))
                || self.massiv && self.rho != 1.
            {
                return Err("DE · Kategorie I, γM 1,5, ζ 0,85, Steinzugfestigkeit und Haftscherwert nach NA.12 oder null. Bei Automatik ρ als Basis 1".into());
            }
        } else if self.massiv
            || self.wind
            || !self.fvk0.is_some_and(|x| x >= 0. && x <= self.schubgrenze)
            || !(0.0..=0.4).contains(&self.reibung)
            || !positiv(self.schubgrenze)
            || self.schubgrenze > self.fk
            || !positiv(self.quergrenze)
            || self.quergrenze > self.fk
            || leer(&self.plattenbeleg)
        {
            return Err("AT · Anhang G, Knicklänge und Schubparameter mit Beleg. Kein deutscher Wind- oder Deckenansatz".into());
        }
        if self.lagerfrei && !self.lager.is_empty() {
            return Err("Einzellasten und Ausschluss von Einzellasten widersprechen sich".into());
        }
        if self.pfeiler.is_some() || self.wege.is_some() {
            if !self.fem || self.objekt.is_empty() {
                return Err("Pfeiler und Geschosswege benötigen eine zugeordnete FEM-Wand.".into());
            }
            if let Some(q) = &self.pfeiler {
                if leer(&q.beleg)
                    || q.zusatzhoehen_m.len() > 32
                    || q.zusatzhoehen_m
                        .iter()
                        .any(|z| !(*z > 1e-6 && *z < self.h - 1e-6))
                {
                    return Err("Pfeiler mit Auflagerung und Lasteinleitung belegen. Bis zu 32 zusätzliche Schnitthöhen über dem gewählten Fuß innerhalb der Höhe wählen.".into());
                }
            }
            if self.wege.as_ref().is_some_and(|v| {
                leer(&v.beleg)
                    || !matches!(v.familie.as_str(), "SLS_CHAR" | "SLS_FREQ" | "SLS_QP")
                    || v.grenze_mm.iter().any(|x| !(0.0001..=1e5).contains(x))
            }) {
                return Err("Wegkontrolle erfordert eine GZG-Familie und drei positive, belegte Vergleichswerte.".into());
            }
        }
        if !self.objekt.is_empty() {
            let a = s
                .teile
                .iter()
                .find(|t| t.id == self.objekt)
                .ok_or("Modellwand fehlt")?;
            let [l, h, t] = schale::masse(a, s, self.pfeiler.as_ref())?;
            if [(l - self.l), (h - self.h), (t - self.t)]
                .iter()
                .any(|v| v.abs() > 1e-6)
            {
                return Err("Wandmaße mit aktuellem Modell abgleichen".into());
            }
        }
        Ok(())
    }
    fn faelle(&self, s: &System, run: &str, f: Fem) -> R<(Vec<Fall>, Value)> {
        if self.fem {
            if s.iteration.is_some() {
                return Err(
                    "Nur lineare Schnittgrößenermittlung ohne doppelte Theorie II. Ordnung".into(),
                );
            }
            if s.bestaetigt != run || !self.faelle.is_empty() {
                return Err(
                    "Bestätigten aktuellen Lauf verwenden. Handfälle separat führen".into(),
                );
            }
            return schale::lesen(self, s, f.ok_or("Gesamtmodell rechnen")?);
        }
        let mut out = vec![];
        for a in &self.faelle {
            if leer(&a.name)
                || leer(&a.beleg)
                || !matches!(a.art.as_str(), "ULS_STR" | "SLS_CHAR" | "SLS_FREQ")
                || self
                    .faelle
                    .iter()
                    .filter(|b| b.name.trim() == a.name.trim())
                    .count()
                    != 1
            {
                return Err("Handfälle eindeutig mit Klasse und Quelle dokumentieren".into());
            }
            let [u, m, o] = a.werte;
            out.push(Fall {
                zusatz: vec![],
                name: a.name.clone(),
                art: a.art.clone(),
                bezug: json!({"manual":&a.beleg}),
                werte: [u, m, m, o],
            })
        }
        Ok((out, Value::Null))
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows: Vec<_> = e
        .waende
        .iter()
        .map(|w| {
            let mut r = w
                .rechnen(e, s, run, Some((m, l)))
                .unwrap_or_else(|x| json!({"blocked":x,"criteriaMet":false}));
            r["id"] = json!(w.id);
            r["object"] = json!(w.objekt);
            if w.fem && !w.objekt.trim().is_empty() {
                r["memberId"] = json!(w.objekt);
            }
            r
        })
        .collect();
    json!({"schema":"kionov.masonry/1","generation":1,"run":run,"input":e,"walls":rows,"units":"m, kN, kNm, MPa. Steinmaße und Verband in mm. Druck in den EC6-Schnitten positiv. M quer, Mw in Scheibe, V in Scheibe, Q quer. Die separate sectionControl führt Nv auf Zug positiv.","designApproved":false,"scope":"Unbewehrte vertikale Rechteckwände und vollflächige Ausschnitte mit voller Auflagertiefe. Knotenbilanz mit geometrischer Lastgrenze und gesondertem Feldvergleich. Teilstrecken ohne Bilanz bleiben offen. Lokale Lasteinleitung, Brand und Erdbeben gesondert."})
}
