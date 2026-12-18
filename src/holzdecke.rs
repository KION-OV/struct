//! Holzdecken aus bestätigten Stäben im linearen Gesamtmodell.
//! Vertikale Kondensation der FEM und optionales Balkenmodell mit Quertragwirkung.
use crate::{
    fem::{self, Lauf, Netz, Punkt},
    holzbau::{
        self,
        decke::{self, Stand},
    },
    norm::Art,
    system::{hash, minus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::sync::atomic::AtomicBool;

mod ansicht;
mod bild;
mod grenzen;
mod raster;
mod system;
pub use ansicht::Sicht;
#[cfg(test)]
mod pruefung;
const G: f64 = 9.81;
const EPS: f64 = 1e-7;
const UMFANG:&str="Wohnungsdecken mit horizontalen Holzstäben. Vertikale Schwingungen durch Gehen. Rhythmische Anregung, Maschinen, Komfort in Nachbarräumen, Sondernutzungen und Messungen gesondert beurteilen. Keine Freigabe.";
const AT:&str="Österreich · Fachvergleich mit IHBV 2017, IV.2.2, IHBV-Beispielsammlung 2022, III.2, und proHolz Austria 2013, 6.3. Die Übertragbarkeit auf den geltenden österreichischen Projektstand gesondert prüfen.";
const DE:&str="Deutschland · DIN EN 1995-1-1 Abschnitt 7.3.3, Bild 7.2 sowie DIN-NA:2013-08 zu 7.3.1 und 7.3.3.";
fn beleg(s: &str) -> bool {
    (4..=1600).contains(&s.trim().len())
}
fn pos(x: f64) -> bool {
    x.is_finite() && x > 0.
}
fn gleich(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS * (1. + a.abs().max(b.abs()))
}
fn skalar(a: Punkt, b: Punkt) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    felder: BTreeMap<String, Decke>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Modell {
    #[default]
    Offen,
    /// Reale Systemkopplung, keine ergänzte Steifigkeit.
    System,
    /// Parallele Einfeldträger mit expliziter Quertragwirkung.
    Balkenfeld,
    /// Einzelbalken ohne Lastverteilung.
    Getrennt,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Decke {
    land: String,
    region: String,
    staebe: BTreeSet<String>,
    modell: Modell,
    nutzung: String,
    grundlage: String,
    massenbeleg: String,
    lagerbeleg: String,
    daempfung: f64,
    daempfungsbeleg: String,
    /// Nur im zusätzlichen Balkenfeld. Das Stab-EI im FEM-Netz bleibt unverändert.
    schichten: Vec<Schicht>,
    rand_gelenkig: bool,
    breite_m: f64,
    lastbreite_m: f64,
    ortsbeleg: String,
    /// Ergänzung zur Knotenrechnung, u. a. für lokale Nachgiebigkeit der Oberfläche.
    lokal_mm_kn: Option<f64>,
    dynamikbeleg: String,
    de: Option<Deutsch>,
    at: Option<Oesterreich>,
    bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Schicht {
    name: String,
    d_mm: f64,
    e_quer_mpa: f64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    e_laengs_mpa: Option<f64>,
    wirksam: f64,
    masse_kg_m2: f64,
    beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Deutsch {
    a_mm_kn: f64,
    vereinbarung: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Klasse {
    #[default]
    Offen,
    I,
    II,
    III,
    Projekt,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Estrich {
    #[default]
    Offen,
    Nass,
    Trocken,
    Andere,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Oesterreich {
    klasse: Klasse,
    vereinbarung: String,
    ausgabe: String,
    estrich: Estrich,
    schwimmend: bool,
    schuettung_kg_m2: f64,
    aufbau: String,
    person_n: f64,
    projekt: Option<AtGrenzen>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AtGrenzen {
    min_hz: f64,
    grenze_hz: f64,
    w_mm_kn: f64,
    a_rms_m_s2: f64,
    alpha_exponent: f64,
}
type Matrix = Vec<Vec<f64>>;

#[derive(Clone, Debug, Serialize)]
struct Balken {
    holz: Stand,
    knoten: Vec<usize>,
    anfang: Punkt,
    ende: Punkt,
    qg_n_m: f64,
    eigengewicht_n_m: Option<f64>,
    staendig: BTreeMap<String, f64>,
    gewicht: String,
}
#[derive(Clone, Debug, Serialize)]
struct Punktwert {
    wert: f64,
    ort: Punkt,
    bezug: String,
}
#[derive(Clone, Debug, Serialize)]
struct Modus {
    hz: f64,
    residuum: f64,
    maximale_ordinate: f64,
    effektive_masse_kg: f64,
    knoten: Vec<f64>,
}
#[derive(Debug, Serialize)]
struct Dynamik {
    verfahren: String,
    frequenz_hz: f64,
    anzahl_bis_40: usize,
    punktlast_mm_kn: Punktwert,
    impuls_m_ns2: Punktwert,
    moden: Vec<Modus>,
    ortsliste: Vec<Punkt>,
    /// Eindeutige Indizes der FEM-Knoten, auch bei deckungsgleichen Koordinaten.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    knoten_ids: Vec<usize>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    nachgiebigkeiten_mm_kn: BTreeMap<usize, f64>,
    punkte_je_balken: usize,
    gleichgewicht: f64,
    orthogonalitaet: f64,
}
#[derive(Debug, Serialize)]
struct Feldmodell {
    laenge_m: f64,
    breite_m: f64,
    abstand_m: f64,
    masse_kg_m2: f64,
    ei_n_m2: f64,
    balken_ei_nm2: f64,
    laengsanteile_nm: Vec<f64>,
    kga_n: f64,
    ei_laengs_nm: f64,
    ei_quer_nm: f64,
    deckschichten_kg_m2: f64,
    balken_kg_m2: Option<f64>,
    queranteile_nm: Vec<f64>,
    frequenz_ohne_schub_hz: f64,
    toleranz_punkt_mm_kn: f64,
    lokal_max_mm_kn: f64,
    eigenschwingungen: Vec<[f64; 3]>,
    antwort: Dynamik,
}
#[derive(Debug, Serialize)]
struct Nachweis {
    titel: String,
    regel: String,
    ist: f64,
    grenze: f64,
    einheit: &'static str,
    eta: f64,
}
#[derive(Debug, Serialize)]
struct Ergebnis {
    stand: String,
    regel: &'static str,
    balken: Vec<Balken>,
    massen: system::Massen,
    fem: Dynamik,
    feld: Option<Feldmodell>,
    bemessung: Value,
    vergleich: Vec<Nachweis>,
    offen: BTreeSet<String>,
    ueberschritten: BTreeSet<String>,
}
impl Ergebnis {
    fn wert(
        &mut self,
        titel: &str,
        regel: &str,
        ist: f64,
        grenze: f64,
        einheit: &'static str,
        mindestens: bool,
    ) -> R<()> {
        if !ist.is_finite() || ist < 0. || !pos(grenze) || mindestens && ist <= 0. {
            return Err(format!("{titel} · Ergebnis oder Grenze ungültig."));
        }
        let eta = if mindestens {
            grenze / ist
        } else {
            ist / grenze
        };
        if !eta.is_finite() {
            return Err(format!("{titel} · Keine endliche Ausnutzung."));
        }
        if eta > 1. {
            self.ueberschritten
                .insert(format!("{titel} · η = {eta:.4}"));
        }
        self.vergleich.push(Nachweis {
            titel: titel.into(),
            regel: regel.into(),
            ist,
            grenze,
            einheit,
            eta,
        });
        Ok(())
    }
    fn offen(&mut self, text: &str) {
        self.offen.insert(text.into());
    }
}

impl Decke {
    fn neu(s: &System) -> Self {
        let mut v = Self::default();
        if let Some(n) = &s.norm {
            v.land = n.country.clone();
            v.region = n.region.clone();
            if v.land == "DE" {
                v.de = Some(Deutsch::default())
            }
            if v.land == "AT" {
                v.at = Some(Oesterreich::default())
            }
        }
        v
    }
    fn schluessel(&self, id: &str, holz: &holzbau::Liste, run: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        let h = self
            .staebe
            .iter()
            .map(|name| holz.get(name))
            .collect::<Vec<_>>();
        hash(&("ec5-holzdecke-1", id, run, v, h))
    }
    fn pruefen(&self, holz: &holzbau::Liste, s: &System, run: &str) -> R<()> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Zuerst die Einwirkungen klassifizieren.")?;
        if self.land != n.country || self.region != n.region || n.generation != 1 {
            return Err(
                "Land, Region und erste EC5-Generation mit den Einwirkungen abgleichen.".into(),
            );
        }
        if self.staebe.is_empty() {
            return Err("Beteiligte Holzstäbe auswählen.".into());
        }
        for id in &self.staebe {
            let t = s
                .teile
                .iter()
                .find(|t| t.id == *id)
                .ok_or_else(|| format!("{id} · Stab fehlt."))?;
            let h = holz
                .get(id)
                .ok_or_else(|| format!("{id} · Holzbau fehlt."))?;
            decke::bezug(h, t, s, run).map_err(|e| format!("{id} · {e}"))?;
        }
        if self.modell == Modell::Offen
            || !beleg(&self.nutzung)
            || !beleg(&self.grundlage)
            || !beleg(&self.massenbeleg)
            || !beleg(&self.lagerbeleg)
            || !beleg(&self.dynamikbeleg)
        {
            return Err("Nutzung, Nachweisgrundlage, ständige Massen, Lagerung und dynamischen Modellumfang belegen.".into());
        }
        if !(0.0..1.).contains(&self.daempfung)
            || self.daempfung == 0.
            || !beleg(&self.daempfungsbeleg)
        {
            return Err("Modale Dämpfung als positiven Anteil kleiner 1 und Quelle für diesen Deckenaufbau angeben.".into());
        }
        if self
            .lokal_mm_kn
            .is_some_and(|x| !(0.0..=1000.).contains(&x))
            || self.lokal_mm_kn.is_some() && !beleg(&self.ortsbeleg)
        {
            return Err("Lokalen Verformungszuschlag einschließlich eines gegebenenfalls angesetzten Nullwerts belegen.".into());
        }
        if self.modell == Modell::Balkenfeld {
            if !self.rand_gelenkig
                || self.staebe.len() < 2
                || self.schichten.is_empty()
                || !pos(self.lastbreite_m)
                || !beleg(&self.ortsbeleg)
            {
                return Err("Für das Balkenfeld mindestens zwei Stäbe, gelenkig gelagerte Ränder, wirksame Querschichten und belegte örtliche Lastbreite angeben.".into());
            }
            for a in &self.schichten {
                if a.name.trim().is_empty()
                    || !beleg(&a.beleg)
                    || !(0.1..=2000.).contains(&a.d_mm)
                    || !(1.0..=250000.).contains(&a.e_quer_mpa)
                    || a.e_laengs_mpa
                        .is_some_and(|x| !(1.0..=250000.).contains(&x))
                    || !(0.0..=1.).contains(&a.wirksam)
                    || !pos(a.wirksam)
                    || !pos(a.masse_kg_m2)
                {
                    return Err("Jede Querschicht benötigt Dicke, E-Modul in Querrichtung, tatsächliche Mitwirkung, Masse und Nachweis der Stöße.".into());
                }
            }
        } else if !self.schichten.is_empty() || self.rand_gelenkig || self.lastbreite_m != 0. {
            return Err("Ergänzende Querschichten nur im Balkenfeld ansetzen. Doppelte Steifigkeiten sind ausgeschlossen.".into());
        }
        if self.modell != Modell::System && !(0.05..=500.).contains(&self.breite_m) {
            return Err("Reale Deckenbreite zwischen den Längsrändern in m ergänzen.".into());
        }
        grenzen::pruefen(self)
    }
}

fn rechnen(
    id: &str,
    v: &Decke,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Ergebnis> {
    v.pruefen(holz, s, run)?;
    let stand = v.schluessel(id, holz, run);
    if id.trim().is_empty() || v.bestaetigt != stand {
        return Err(
            "Decke, Holzangaben oder Tragwerk geändert. Eingaben für diesen Stand bestätigen."
                .into(),
        );
    }
    let balken = system::staebe(v, holz, s, run, m, l)?;
    let massen = system::gewichte(s, m, l, &balken)?;
    let fem = system::dynamik(m, l, &balken, &massen)?;
    let feld = if v.modell == Modell::System {
        None
    } else {
        Some(raster::rechnen(v, &balken, m, &fem, &massen)?)
    };
    let mut z = Ergebnis {
        stand,
        regel: if v.land == "DE" { DE } else { AT },
        balken,
        massen,
        fem,
        feld,
        bemessung: Value::Null,
        vergleich: vec![],
        offen: BTreeSet::new(),
        ueberschritten: BTreeSet::new(),
    };
    if s.norm.as_ref().is_some_and(|a| a.probe) {
        z.offen("Synthetische Eingaben zum Rechenvergleich. Keine Projektgeltung.")
    }
    if !s.kombinationen.is_empty() {
        z.offen("Freie Kombinationen außerhalb der klassifizierten Gebrauchsfälle gesondert beurteilen.")
    }
    let mut max = [None, None, None];
    for a in &z.balken {
        let h = &a.holz;
        for info in &h.offen {
            z.offen.insert(format!("{} · {info}", h.bezug.id));
        }
        for warnung in &h.ueberschritten {
            z.ueberschritten
                .insert(format!("{} · {warnung}", h.bezug.id));
        }
        for w in &h.gzg {
            let i = match w.art {
                "Anfang" => 0,
                "Ende" => 1,
                _ => 2,
            };
            if max[i].as_ref().is_none_or(|(eta, _, _, _, _)| w.eta > *eta) {
                max[i] = Some((
                    w.eta,
                    w.w_mm.abs(),
                    w.grenze_mm,
                    w.art,
                    format!("{} · {} · x = {:.3} m", h.bezug.id, w.fall, w.x_m),
                ));
            }
        }
    }
    for (_, wert, grenze, art, ort) in max.into_iter().flatten() {
        z.wert(
            &format!("Verformung {art}"),
            &ort,
            wert,
            grenze,
            "mm",
            false,
        )?;
    }
    grenzen::bemessen(v, &mut z)?;
    Ok(z)
}

pub fn ausgabe(
    v: &Eingabe,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> Value {
    let floors = v
        .felder
        .iter()
        .map(|(id, e)| match rechnen(id, e, holz, s, run, m, l) {
            Ok(z) => json!({"floorId":id,"input":e,"result":z}),
            Err(fehler) => json!({"floorId":id,"input":e,"blocked":fehler}),
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-floor-design/1","designApproved":false,"run":run,"floors":floors,
        "scope":UMFANG,"units":{"length":"m","mass":"kg","gravity":G,"frequency":"Hz","impulse":"m/(Ns²)","point":"mm/kN","acceleration":"m/s²"}})
}
