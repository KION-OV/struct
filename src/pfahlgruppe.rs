//! EC7, senkrechte Bohrpfähle mit gelenkigen Köpfen unter starrer Kopfplatte.
use crate::{
    fem::{Lauf, Netz, Punkt},
    norm::{Art, Muster},
    system::{hash, kreuz, minus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
mod fall;
mod matrix;
mod sicht;
#[cfg(test)]
mod test;
pub use sicht::Sicht;
const DE: &str = "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04";
const AT: &str = "ÖNORM B 1997-1-1:2021-06-01 + ÖNORM B 1997-1-3:2015-08-01";
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub gruppen: Vec<Gruppe>,
}
impl Eingabe {
    /// Dialogziele im aktuellen Entwurf. Die ersten n Einträge sind die
    /// Kopfplatten. Darauf folgen die Pfähle in Reihenfolge der Gruppen.
    pub(crate) fn ziele(&self) -> impl Iterator<Item = (usize, &Gruppe)> {
        self.gruppen.iter().scan(self.gruppen.len(), |start, g| {
            let von = *start;
            *start += g.pfaehle.len();
            Some((von, g))
        })
    }
    pub(crate) fn ziel(&self, i: usize) -> Option<(usize, Option<usize>)> {
        if i < self.gruppen.len() {
            return Some((i, None));
        }
        self.ziele().enumerate().find_map(|(j, (von, g))| {
            i.checked_sub(von)
                .filter(|k| *k < g.pfaehle.len())
                .map(|k| (j, Some(k)))
        })
    }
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
    pub faelle: Vec<Fall>,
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
pub struct Fall {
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
fn leer(s: &str) -> bool {
    s.trim().is_empty()
}
fn ok(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn familie(art: &str) -> bool {
    matches!(art, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP")
}
impl Typ {
    fn pruefen(&self) -> R<()> {
        if leer(&self.name)
            || leer(&self.quelle)
            || leer(&self.beton)
            || leer(&self.schaft)
            || !ok(self.d, 0.1, 5.)
            || !ok(self.l, self.d * 3., 200.)
            || !ok(self.kz, 1., 1e10)
            || !ok(self.kh, 1., 1e10)
            || !ok(self.hebel, 0.001, self.l)
            || !self.innen.into_iter().all(pos)
        {
            return Err(format!("{} · Geometrie, Bettung, Mantel- und Querschnittsbelege, Momentenhebel und N/V/M-Grenzen prüfen",self.name));
        }
        if self.versuche.is_empty() {
            if !pos(self.rb + self.rs) || self.rb < 0. || self.rs < 0. {
                return Err(
                    "Charakteristische Druckwiderstände aus dem Gutachten erforderlich".into(),
                );
            }
        } else if self.versuche.len() > 1000
            || !self.versuche.iter().copied().all(pos)
            || !self.xi.into_iter().all(|v| ok(v, 1., 5.))
            || self.rb != 0.
            || self.rs != 0.
        {
            return Err(
                "Statische Druckversuche, ξ1 und ξ2 prüfen. Keine parallelen Rb/Rs-Eingaben".into(),
            );
        }
        if !pos(self.rh) || !pos(self.rt) {
            return Err("Belegte charakteristische Zug- und Querwiderstände erforderlich".into());
        }
        let mut z = 0.;
        for a in &self.negativ {
            if !ok(a.oben, z, self.l)
                || !ok(a.unten, a.oben, self.l)
                || a.unten <= a.oben
                || !pos(a.tau)
            {
                return Err("Negative Mantelreibung · Tiefenbereiche ab Kopf aufsteigend, ohne Überdeckung und mit positiver Reibung eingeben".into());
            }
            z = a.unten;
        }
        Ok(())
    }
    fn drag(&self) -> f64 {
        self.negativ
            .iter()
            .map(|z| PI * self.d * (z.unten - z.oben) * z.tau)
            .sum()
    }
}
impl Gruppe {
    fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut g = self.clone();
        g.stand.clear();
        let belegung: Vec<_> = e.gruppen.iter().map(|a| (&a.id, &a.knoten)).collect();
        hash(&(
            "EC7-piles-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            belegung,
            g,
        ))
    }
    fn basis<'a>(
        &'a self,
        e: &Eingabe,
        s: &System,
        run: &str,
        m: &Netz,
        l: &Lauf,
    ) -> R<Vec<&'a Typ>> {
        let n = s.norm.as_ref().ok_or("Klassifizierten Normlauf laden")?;
        if n.generation != 1
            || n.country != e.land
            || n.region != e.region
            || leer(&e.region)
            || leer(&e.geltung)
            || !matches!(e.land.as_str(), "AT" | "DE")
            || e.norm != if e.land == "DE" { DE } else { AT }
        {
            return Err("Land, erste Normgeneration, Region und Geltung abgleichen".into());
        }
        if leer(run)
            || run != s.bestaetigt
            || self.bindung != run
            || leer(&s.pruefer)
            || m.regelstand != hash(&(n, &m.design, &s.kombinationen))
            || l.faelle.len() != m.faelle.len()
            || self.knoten.is_empty()
        {
            return Err(
                "Bestätigten Gesamtlauf und erneute Zuordnung der FEM-Lager erforderlich".into(),
            );
        }
        crate::polster::zusammen(m, &self.knoten)?;
        for (k, p) in &self.knoten {
            if !m.lager.contains(k)
                || m.punkte.get(*k) != Some(p)
                || e.gruppen
                    .iter()
                    .filter(|g| g.knoten.contains_key(k))
                    .count()
                    != 1
            {
                return Err(format!("K{k} · Lager verschoben oder mehrfach zugeordnet"));
            }
        }
        if self.faelle.iter().any(|f| {
            f.beleg
                .contains(if e.land == "AT" { "DIN " } else { "ÖNORM" })
        }) {
            return Err("Länderbezug der Faktoren prüfen".into());
        }
        if !self.modell
            || [
                &self.id,
                &self.gutachten,
                &self.lastbeleg,
                &self.steifigkeit,
                &self.block,
                &self.toleranz,
            ]
            .into_iter()
            .any(|a| leer(a))
            || e.gruppen
                .iter()
                .filter(|g| g.id.trim() == self.id.trim())
                .count()
                != 1
        {
            return Err(
                "Eindeutige Gruppe, vollständige Belege und Lastabgrenzung erforderlich".into(),
            );
        }
        if !self.ort.iter().all(|v| ok(*v, -1e6, 1e6))
            || !self.platte.into_iter().all(|a| ok(a, 0.05, 500.))
            || !ok(self.wichte, 1., 50.)
            || !self.grenzen.into_iter().all(pos)
            || self.grenzen[3] >= 1.
            || !pos(self.rand)
            || !pos(self.abstand)
        {
            return Err("Kopfplatte, Abstände und positive Verformungsgrenzen prüfen".into());
        }
        if !(3..=128).contains(&self.pfaehle.len())
            || self.typen.is_empty()
            || self.faelle.is_empty()
            || self.faelle.len().saturating_mul(self.pfaehle.len()) > 60000
            || self.faelle.len().saturating_mul(self.pfaehle.len().pow(2)) > 1000000
        {
            return Err("3–128 Pfähle, Typen und Situationen bis 60000 Einzelwerten und 1 Mio. Paarpositionen anlegen".into());
        }
        let mut ids = BTreeSet::new();
        for t in &self.typen {
            t.pruefen()?;
            if !ids.insert(t.name.trim()) {
                return Err("Doppelte Typkennung".into());
            }
        }
        ids.clear();
        let mut typen: Vec<&Typ> = vec![];
        for (i, p) in self.pfaehle.iter().enumerate() {
            let t = self
                .typen
                .iter()
                .find(|t| t.name == p.typ)
                .ok_or_else(|| format!("{} · Typ auswählen", p.id))?;
            if leer(&p.id)
                || !ids.insert(p.id.trim())
                || !p.frei.is_some_and(|x| ok(x, -10000., 10000.))
                || p.xy.iter().enumerate().any(|(j, x)| {
                    !x.is_finite() || x.abs() + t.d / 2. + self.rand > self.platte[j] / 2. + 1e-8
                })
            {
                return Err(format!(
                    "{} · Kennung, Plattenrand oder freie Setzung prüfen",
                    p.id
                ));
            }
            for (j, q) in self.pfaehle[..i].iter().enumerate() {
                if (p.xy[0] - q.xy[0]).hypot(p.xy[1] - q.xy[1]) + 1e-8
                    < self.abstand + 0.5 * (t.d + typen[j].d)
                {
                    return Err(format!(
                        "{} und {} · lichter Abstand unterschritten",
                        p.id, q.id
                    ));
                }
            }
            typen.push(t);
        }
        Ok(typen)
    }
}
pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let rows: Vec<_> = e
        .gruppen
        .iter()
        .map(|g| {
            let mut v = if g.stand != g.key(e, run) {
                json!({"block":"Pfahlgruppe oder Lauf geändert · erneut bestätigen"})
            } else {
                g.rechnen(e, s, run, m, l)
                    .unwrap_or_else(|b| json!({"block":b}))
            };
            v["id"] = json!(g.id);
            v["reviewCurrent"] = json!(v["blockedCases"] == false);
            v["designApproved"] = json!(false);
            v
        })
        .collect();
    json!({"schema":"kionov.pile-foundations/1","run":run,"revision":s.revision,"input":e,"synthetic":s.norm.as_ref().map(|n|n.probe),"foundations":rows,"designApproved":false,"units":"m, kN, kNm, kPa, kN/m. Setzungen mm positiv abwärts, Rotation rad, Kopfkräfte global XYZ als Last auf Pfahl, N positiv Druck."})
}
