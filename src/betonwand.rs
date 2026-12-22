//! EC2 · Wände im bestätigten linearen Gesamtmodell.
use crate::{
    bilanz::Rolle,
    fem::{Lauf, Netz, Punkt},
    polygon::{dot, ringe},
    system::{einheit, hash, kreuz, minus, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::f64::consts::PI;
mod nachweis;
pub(crate) mod netz;
mod sicht;
#[cfg(test)]
mod test;
pub use sicht::Sicht;
type Fem<'a> = Option<(&'a Netz, &'a Lauf)>;
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
const ART: [&str; 4] = ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub land: String,
    pub region: String,
    pub norm: String,
    pub geltung: String,
    pub quelle: String,
    pub probe: bool,
    pub regeln: Regeln,
    pub waende: Vec<Wand>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Regeln {
    pub gc: f64,
    pub gs: f64,
    pub acc: f64,
    pub strebe: f64,
    pub crdc: f64,
    pub vmin: f64,
    pub k1: f64,
    pub vert: f64,
    pub kraft: f64,
    pub hoch: f64,
    pub n_lim: f64,
    pub vmax: f64,
    pub horizontal: f64,
    pub hhoch: f64,
    pub hmin: f64,
    pub sv: f64,
    pub sh: f64,
    pub durchmesser: f64,
    pub s_c: f64,
    pub s_qp: f64,
    pub s_s: f64,
    pub k3: f64,
    pub k4: f64,
}
impl Regeln {
    fn de() -> Self {
        Self {
            gc: 1.5,
            gs: 1.15,
            acc: 0.85,
            strebe: 0.525,
            crdc: 0.15 / 1.5,
            vmin: 0.0525 / 1.5,
            k1: 0.12,
            vert: 0.0015,
            kraft: 0.15,
            hoch: 0.003,
            n_lim: 0.3,
            vmax: 0.04,
            horizontal: 0.2,
            hhoch: 0.5,
            hmin: 0.,
            sv: 300.,
            sh: 350.,
            durchmesser: 0.25,
            s_c: 0.6,
            s_qp: 0.45,
            s_s: 0.8,
            k3: 0.,
            k4: 1. / 3.6,
        }
    }
    fn pruefen(&self, de: bool) -> R<()> {
        if de && self != &Self::de() {
            return Err(
                "DE-Regelsatz für Ortbeton und ständige/vorübergehende Situationen neu wählen"
                    .into(),
            );
        }
        if ![
            (self.gc, 1., 2.5),
            (self.gs, 1., 2.),
            (self.acc, 0.5, 1.),
            (self.strebe, 0.1, 0.6),
            (self.crdc, 0.03, 0.2),
            (self.vmin, 0.005, 0.1),
            (self.k1, 0.01, 0.3),
            (self.vert, 0.0001, 0.02),
            (self.kraft, 0., 1.),
            (self.hoch, self.vert, 0.03),
            (self.n_lim, 0.01, 1.),
            (self.vmax, self.hoch, 0.08),
            (self.horizontal, 0.01, 1.),
            (self.hhoch, self.horizontal, 1.),
            (self.hmin, 0., 0.02),
            (self.sv, 50., 500.),
            (self.sh, 50., 500.),
            (self.durchmesser, 0., 1.),
            (self.s_c, 0.1, 0.8),
            (self.s_qp, 0.1, self.s_c),
            (self.s_s, 0.1, 1.),
            (self.k3, 0., 10.),
            (self.k4, 0.01, 2.),
        ]
        .iter()
        .all(|&(x, a, b)| (a..=b).contains(&x))
        {
            return Err("Nationale Werkstoff-, Schub-, GZG- und Konstruktionswerte prüfen".into());
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Wand {
    pub id: String,
    pub name: String,
    pub fenster: Option<[f64; 4]>,
    pub schnitte: Vec<f64>,
    pub rand: f64,
    pub fck: f64,
    pub fyk: f64,
    pub ecm: f64,
    pub fct: f64,
    pub dg: f64,
    pub cmin: f64,
    pub decke: [f64; 2],
    pub vert_aussen: [bool; 2],
    pub stahl: [[Stab; 2]; 2],
    pub dicke_min: f64,
    pub l0: f64,
    pub phi: Option<f64>,
    pub theta: f64,
    pub lambda_at: f64,
    pub wk: f64,
    pub riss_as: [f64; 2],
    pub material: String,
    pub lagerung: String,
    pub risse: String,
    pub details: String,
    pub d_beleg: String,
    pub fachlich: bool,
    pub symmetrisch: bool,
    pub stand: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Stab {
    pub d: f64,
    pub s: f64,
}
impl Stab {
    fn a(self) -> f64 {
        250. * PI * self.d * self.d / self.s
    }
}
fn leer(x: &str) -> bool {
    x.trim().is_empty()
}
impl Wand {
    pub(crate) fn key(&self, e: &Eingabe, run: &str) -> String {
        let mut w = self.clone();
        w.stand.clear();
        hash(&(
            "EC2-wall-1",
            run,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.quelle,
            e.probe,
            &e.regeln,
            w,
        ))
    }
    pub(crate) fn lage(&self, i: usize, j: usize) -> f64 {
        self.decke[i]
            + self.stahl[i][j].d * 0.5
            + if self.vert_aussen[i] == (j == 1) {
                0.
            } else {
                self.stahl[i][1 - j].d
            }
    }
    fn basis<'a>(&self, e: &Eingabe, s: &'a System, run: &str) -> R<&'a Körper> {
        let n = s.norm.as_ref().ok_or("EN-1990-Ansatz fehlt")?;
        let de = e.land == "DE";
        if leer(run)
            || run != s.bestaetigt
            || s.iteration.is_some()
            || n.generation != 1
            || n.country != e.land
            || n.region != e.region
            || n.probe && !e.probe
            || !matches!(e.land.as_str(), "AT" | "DE")
            || e.norm != if de { DE } else { AT }
        {
            return Err("Region, Normgeneration, Probenstatus und bestätigten linearen FEM-Stand abgleichen".into());
        }
        if [
            &e.region,
            &e.geltung,
            &e.quelle,
            &self.name,
            &self.material,
            &self.lagerung,
            &self.risse,
            &self.details,
        ]
        .iter()
        .any(|a| leer(a))
            || !self.fachlich
        {
            return Err("Abschnitt, Geltung, Material, Stabilität, Risse, Details und Anwendungsbereich belegen".into());
        }
        if !de && (!e.quelle.contains("ÖNORM B 1992-1-1:2018-01-01") || e.quelle.contains("DIN EN"))
        {
            return Err(
                "ÖNORM B 1992-1-1:2018-01-01 mit Abschnitten und Projektwerten belegen".into(),
            );
        }
        e.regeln.pruefen(de)?;
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Tragende Schale auswählen")?;
        if !t.flaeche
            || t.gesperrt
            || s.schichtplatten.contains_key(&t.id)
            || t.rolle != Rolle::Tragend
            || t.bogen.is_some()
            || t.stahlprofil.is_some()
            || t.kaltprofil.is_some()
            || t.beton_gurt.is_some()
            || e.waende
                .iter()
                .filter(|w| w.name.trim() == self.name.trim())
                .count()
                != 1
        {
            return Err(
                "Eindeutiger Abschnittsname und ebene, tragende Schale erforderlich".into(),
            );
        }
        if ![16., 20., 25., 30., 35., 40., 45., 50.].contains(&self.fck)
            || !(400.0..=600.).contains(&self.fyk)
            || !(15000.0..=50000.).contains(&self.ecm)
            || !(0.1..=6.).contains(&self.fct)
            || !(4.0..=64.).contains(&self.dg)
            || !(10.0..=100.).contains(&self.cmin)
            || !(0.05..=0.5).contains(&self.wk)
            || self.riss_as.iter().any(|x| !(1.0..=20000.).contains(x))
        {
            return Err(
                "Normalbeton C16/20 bis C50/60, Stahl, Betondeckung, Korn und Rissparameter prüfen"
                    .into(),
            );
        }
        if !(80.0..=600.).contains(&self.dicke_min)
            || !(80.0..=600.).contains(&(1000. * t.b))
            || !(0.1..=40.).contains(&self.l0)
            || !self.phi.is_some_and(|p| (0.0..=10.).contains(&p))
            || !(0.001..=0.1).contains(&self.theta)
            || de && self.theta < 0.005
            || !de && !(1.0..=200.).contains(&self.lambda_at)
            || !(t.b..=100.).contains(&self.rand)
        {
            return Err("Wanddicke 80–600 mm, Randbreite ≥ Dicke, l₀, θ, Kriechen und Grenzschlankheit prüfen".into());
        }
        for i in 0..2 {
            if !(self.cmin..=150.).contains(&self.decke[i])
                || self.stahl[i].iter().any(|v| {
                    !(6.0..=40.).contains(&v.d)
                        || !(30.0..=1000.).contains(&v.s)
                        || v.s - v.d < v.d.max(20.).max(self.dg + 5.)
                })
            {
                return Err("Betondeckung, Stäbe und lichte Abstände prüfen".into());
            }
        }
        let platz: f64 = (0..2)
            .map(|i| self.decke[i] + self.stahl[i][0].d + self.stahl[i][1].d)
            .sum();
        if platz + (self.dg + 5.).max(20.) > t.b * 1000.
            || (0..2).any(|i| (0..2).any(|j| self.lage(i, j) >= t.b * 500.))
        {
            return Err("Beide Bewehrungskörbe passen nicht in die Wand".into());
        }
        if self.schnitte.len() > 32 {
            return Err("Maximal 32 zusätzliche Schnitthöhen pro Abschnitt".into());
        }
        Ok(t)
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
            r["memberId"] = json!(w.id);
            r["section"] = json!(w.name);
            r
        })
        .collect();
    json!({"schema":"kionov.rc-wall/1","run":run,"revision":s.revision,"input":e,"walls":rows,"designApproved":false,"convention":"h = global Z × n, v = global Z. Zug positiv, positive M ziehen auf +n. Reihenfolge −n/+n, je h/v.","units":"Geometrie m, Profil mm, As mm²/m, Kräfte kN/m, Momente kNm/m, Spannungen MPa, Rissbreite mm","scope":"Ortbeton, ebene lotrechte Wände. Lokale Feldnachweise, keine Freigabe. D-Bereiche, Anschlüsse, Verankerungen und Gesamtstabilität gesondert."})
}
