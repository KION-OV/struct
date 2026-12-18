//! EC3-1-3. Einfach symmetrische, offene U- und C-Profile mit gleich
//! langen Flanschen, je einer oder keiner Lippe und vier rechten Winkeln.
//! Reale Schnittkräfte und ergänzende Wölbkrafttorsion am selben Querschnitt.
use crate::{
    bilanz::Rolle,
    fem::{self, Lauf, Netz},
    stabschnitt::{self, Probe},
    system::{hash, Körper, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
mod gebrauch;
mod modell;
mod profil;
mod schnitt;
mod sicht;
mod stabil;
#[cfg(test)]
mod tests;
mod torsion;
mod wirksam;
pub use profil::Profil;
use profil::{Geometrie, Teil};
pub use sicht::{profil_ui, Sicht};
use stabil::Stabilitaet;
use wirksam::Breiten;

const SCHEMA: &str = "kionov.cold-formed-steel/1";
const DE: &str = "DIN EN 1993-1-3:2010-12 + DIN EN 1993-1-3/NA:2017-05";
const AT: &str = "ÖNORM EN 1993-1-3:2010-09-01 + ÖNORM B 1993-1-3:2007-10-01";
const TITEL: &str = "EN 1993-1-3 · Kaltgeformte U- und C-Profile · Generation 1";
const ACHSEN:&str="Lokale x-Achse ab A, y entlang der Breite, z entlang der Höhe. N bei Zug positiv. [N, Vy, Vz, Mt, My, Mz] in kN und kNm. Profilmaße und Verformungen in mm, Spannungen in MPa.";
const UMFANG:&str="Gerade Stäbe ohne Löcher, Zwischensteifen oder angeschlossene Dachhaut. Bruttoquerschnitt im linearen Gesamtmodell, wirksame Breiten für Druck und Biegung, zusätzlicher GZG-Lauf mit reduzierten Steifigkeiten. Öffnung nach ±y.";
const E: f64 = 210_000.;
const NU: f64 = 0.3;
const G: f64 = E / (2. * (1. + NU));
const EPS: f64 = 1e-8;
fn gueltig(x: f64, min: f64, max: f64) -> bool {
    x.is_finite() && (min..=max).contains(&x)
}
fn beleg(s: &str) -> bool {
    s.trim().chars().count() >= 8
}
type Ort = [f64; 2];

#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    national: National,
    pub(crate) staebe: BTreeMap<String, Stab>,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct National {
    land: String,
    ausgabe: String,
    geltung: String,
    fundstelle: String,
    gamma_m0: f64,
    gamma_m1: f64,
    gamma_m2: f64,
    gamma_ser: f64,
    t_min_mm: f64,
    t_max_mm: f64,
    regelabgleich: bool,
}
impl National {
    fn land(land: &str) -> Self {
        if land == "DE" {
            Self {
                land: land.into(),
                ausgabe: DE.into(),
                gamma_m0: 1.1,
                gamma_m1: 1.1,
                gamma_m2: 1.25,
                gamma_ser: 1.,
                t_min_mm: 0.45,
                t_max_mm: 3.,
                ..Default::default()
            }
        } else {
            Self {
                land: land.into(),
                ausgabe: if land == "AT" { AT } else { "" }.into(),
                ..Default::default()
            }
        }
    }
    fn pruefen(&self, land: &str, probe: bool) -> R<()> {
        if self.land != land
            || !matches!(land, "DE" | "AT")
            || self.ausgabe != if land == "DE" { DE } else { AT }
            || !beleg(&self.geltung)
            || !beleg(&self.fundstelle)
            || !probe && !self.regelabgleich
        {
            return Err("Anwendbare Erstausgabe, Land und Fundstellen samt nationalen Festlegungen und Anwendungsnorm belegen.".into());
        }
        if ![self.gamma_m0, self.gamma_m1, self.gamma_m2, self.gamma_ser]
            .into_iter()
            .all(|x| gueltig(x, 1., 2.5))
            || !gueltig(self.t_min_mm, 0.45, self.t_max_mm)
            || !gueltig(self.t_max_mm, self.t_min_mm, 15.)
        {
            return Err(
                "Teilsicherheitsbeiwerte und Kerndickenbereich für das Projekt belegen.".into(),
            );
        }
        if land == "DE"
            && (self.gamma_m0 < 1.1
                || self.gamma_m1 < 1.1
                || self.gamma_m2 < 1.25
                || self.t_max_mm > 3.)
        {
            return Err("Deutscher Normenstand. γM0 und γM1 mindestens 1,10, γM2 mindestens 1,25 und tcor höchstens 3 mm im hinterlegten Bereich.".into());
        }
        Ok(())
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Kippen {
    #[default]
    Offen,
    Gehalten,
    Gabel,
    Extern,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Angriff {
    #[default]
    Offen,
    Schubmittelpunkt,
    Schwerpunkt,
    Exzentrisch,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Drill {
    #[default]
    Offen,
    Beide,
    EndeA,
    EndeB,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Halter {
    #[default]
    Offen,
    Direkt,
    Steife,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Einleitung {
    x_m: f64,
    art: Halter,
    ss_mm: f64,
    c_mm: f64,
    beleg: String,
    kraft_kn: f64,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Halt {
    ly_m: f64,
    lz_m: f64,
    lt_m: f64,
    n_tf_kn: f64,
    beleg_tf: String,
    kippen: Kippen,
    ll_m: f64,
    c1: f64,
    mcr_knm: f64,
    beleg: String,
    hauptachsen: bool,
    schwache_achse: bool,
    interaktion: String,
    gegenverformung: bool,
    knicken: String,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
struct Wölbung {
    angriff: Angriff,
    y_mm: f64,
    z_mm: f64,
    drill: Drill,
    woelbfix: [bool; 2],
    beleg: String,
    entkoppelt: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Grenzwerte {
    aktiv: bool,
    relativ: bool,
    y: f64,
    z: f64,
    drill_mrad: f64,
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Stab {
    stahl: String,
    fy_mpa: f64,
    fu_mpa: f64,
    werkstoff: String,
    unverstaerkt: bool,
    ausfuehrung: String,
    ohne_loch: bool,
    lastweg: String,
    schnittstelle: String,
    halt: Halt,
    torsion: Wölbung,
    lager: Vec<Einleitung>,
    steifer_steg: bool,
    gzg: [Grenzwerte; 3],
    nutzung: String,
    bestaetigt: String,
}
impl Stab {
    fn stand(&self, n: &National, b: &modell::Bezug) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&(SCHEMA, n, v, b))
    }
}
#[derive(Debug, Serialize, Clone)]
struct Grenze {
    kriterium: &'static str,
    regel: &'static str,
    wert: f64,
    grenze: f64,
    einheit: &'static str,
    eta: f64,
}
impl Grenze {
    fn neu(
        kriterium: &'static str,
        regel: &'static str,
        wert: f64,
        grenze: f64,
        einheit: &'static str,
    ) -> Self {
        Self {
            kriterium,
            regel,
            wert,
            grenze,
            einheit,
            eta: wert / grenze,
        }
    }
    fn anteil(kriterium: &'static str, regel: &'static str, eta: f64) -> Self {
        Self::neu(kriterium, regel, eta, 1., "–")
    }
}
fn maximum(grenzen: &[Grenze]) -> R<usize> {
    if grenzen.iter().any(|g| {
        !g.wert.is_finite() || !g.grenze.is_finite() || g.grenze <= 0. || !g.eta.is_finite()
    }) {
        return Err(
            "Ungültige Grenzwerte oder Ausnutzung. Profil, Einheiten und Geltung prüfen.".into(),
        );
    }
    (0..grenzen.len())
        .max_by(|&i, &j| grenzen[i].eta.total_cmp(&grenzen[j].eta))
        .ok_or_else(|| "Keine auswertbaren Grenzwerte.".into())
}
fn quellen() -> Value {
    json!({
        "EC3-1-3":"https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf",
        "EC3-1-5":"https://www.niedersachsen.de/download/80810/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37i.pdf",
        "DE":"https://www.dinmedia.de/de/norm/din-en-1993-1-3-na/270108867",
        "AT":"https://www.austrian-standards.at/de/shop/onorm-b-1993-1-3-2007-10-01~p1617941",
        "Mcr":"https://www.newsteelconstruction.com/wp/wp-content/uploads/TechPaper/AD390.pdf",
        "torsion":"https://steelconstruction.info/upload/Wiki-Files/6/6f/Sci_p385.pdf"
    })
}

pub fn ausgabe(e: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    modell::ausgabe(e, s, run, m, l)
}
