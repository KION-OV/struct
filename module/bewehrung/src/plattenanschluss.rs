//! Gemeinsamer EC2-Anschluss einer lotrechten Wand an eine Plattenkante.
//! Alle Längen intern in mm, kN, MPa. Weltkoordinaten der Exporte in m.
use super::{dot, ec2, geometrie, hash, kreuz, minus, Feld, Last, Ort, Plan, Punkt, R};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::path::Path;
#[path = "plattenanschluss/ausgabe.rs"]
mod ausgabe;
#[path = "plattenanschluss/auslegen.rs"]
mod auslegen;
#[path = "plattenanschluss/form.rs"]
mod form;
#[path = "plattenanschluss/raum.rs"]
mod raum;
#[path = "plattenanschluss/schnitt.rs"]
mod schnitt;
#[path = "plattenanschluss/sicht.rs"]
mod sicht;
#[cfg(test)]
#[path = "plattenanschluss/tests.rs"]
mod tests;
pub(crate) use ausgabe::export;
use form::*;
use raum::*;
use schnitt::*;
pub(crate) use sicht::Sicht;
const EPS: f64 = 1e-6;
const DE: &str = "DIN EN 1992-1-1/NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM B 1992-1-1:2018-01-01";
fn gilt(z: bool, m: impl Into<String>) -> R<()> {
    z.then_some(()).ok_or_else(|| m.into())
}
fn belegt(s: &str) -> bool {
    (5..=4096).contains(&s.trim().len()) && !s.chars().any(|c| c.is_control() && !c.is_whitespace())
}
fn wert(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn as_mm2(d: f64) -> f64 {
    d * d * PI / 4.
}
fn z(x: f64) -> String {
    let s = format!("{x:.4}");
    let s = s.trim_end_matches('0').trim_end_matches('.');
    if s == "-0" {
        "0".into()
    } else {
        s.replace('.', ",")
    }
}
#[derive(Default, Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    name: String,
    platte: String,
    wand: String,
    land: String,
    region: String,
    norm: String,
    beleg: String,
    geometrie: String,
    betonage: String,
    montage: String,
    kraftquelle: String,
    von_mm: f64,
    bis_mm: f64,
    seite: i32,
    deckung_mm: f64,
    lieferung_mm: f64,
    spannweite_mm: f64,
    auflager_mm: f64,
    stirn_mm: f64,
    arbeitsfuge: String,
    querzug: bool,
    winkel: Winkel,
    steck: Steck,
    rand: Rand,
    national: Option<National>,
    schnitte: Vec<Vorgabe>,
    bestaetigt: String,
}
macro_rules! daten { ($t:ident {$($k:ident:$v:ty),*$(,)?})=>{
#[derive(Default,Clone,Debug,Serialize,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
struct $t{$($k:$v,)*}
}}
daten!(Winkel {
    d: f64,
    rolle: f64,
    einstand: [f64; 2],
    tiefe: [f64; 2],
    wand_mm: f64,
    platte_mm: f64,
    raster_mm: f64,
    verschieben_mm: f64
});
daten!(Steck {
    d: f64,
    rolle: f64,
    achse_mm: f64,
    schenkel_mm: f64,
    raster_mm: f64,
    verschieben_mm: f64
});
daten!(Rand {
    d: f64,
    abstand_mm: f64,
    tiefe_mm: f64,
    zug_kn: f64,
    ueberstand_mm: f64,
    as_mm2: f64
});
daten!(National {
    beleg: String,
    mu: f64,
    nu: f64,
    fbd_h: f64,
    fbd_v: f64,
    alpha5: f64,
    alpha6: f64,
    d_winkel: f64,
    d_u: f64,
    anteil_feld: f64,
    teilspannung: f64,
    reichweite: f64,
    teilung_mm: f64
});
daten!(Vorgabe {
    fall: String,
    beleg: String,
    n_kn_m: f64,
    m_knm_m: f64,
    t_kn_m: f64,
    q_kn_m: f64,
    platte_n: f64,
    platte_m: f64,
    platte_q: f64
});
#[derive(Debug, Serialize, Default)]
struct Ergebnis {
    name: String,
    stand: String,
    land: String,
    region: String,
    platte: String,
    wand: String,
    lauf: String,
    snapshot: String,
    quelle: String,
    probe: bool,
    basis: Achsen,
    regeln: Regeln,
    faelle: Vec<Lastfall>,
    orte: Vec<Ortssatz>,
    eisen: Vec<Eisen>,
    liste: Vec<Position>,
    as_erforderlich: [f64; 4],
    tragfaehig_verankert: [bool; 4],
    nennteilung_grenze_mm: [Option<f64>; 4],
    rand_lbd_mm: f64,
    as_verlegt: [f64; 4],
    max_teilung: Punkt,
    min_breite_mm: f64,
    laenge_mm: f64,
    kg: f64,
    abstand: Abstand,
    offen: BTreeSet<String>,
    fehler: BTreeSet<String>,
}
#[derive(Debug, Serialize)]
struct Position {
    nr: usize,
    form: String,
    d: f64,
    rolle: Option<f64>,
    winkel: Vec<f64>,
    gerade_mm: Vec<f64>,
    bogen_mm: f64,
    laenge_mm: f64,
    anzahl: usize,
    kg: f64,
}
#[derive(Debug, Serialize)]
struct Ortssatz {
    form: String,
    x: f64,
    lage: usize,
    stab: usize,
    gegenstab: usize,
    pos: usize,
    breite_mm: f64,
    zug_kn: f64,
    sigma_mpa: f64,
    rolle_erf_mm: f64,
    ab_mm: f64,
    licht_mm: f64,
    nachbar_mm: Option<f64>,
    alpha6: f64,
    faktor: f64,
    delta_mm: f64,
    quer: usize,
    l0_soll_mm: f64,
    l0_ist_mm: f64,
    lbd_soll_mm: f64,
    lbd_ist_mm: f64,
    erfuellt: bool,
}
#[derive(Serialize, Default)]
struct Projekt {
    erste_generation: bool,
    design_approved: bool,
    ergebnisse: Vec<Ergebnis>,
    bestand: Vec<Stab>,
    unbearbeitet: Vec<String>,
    fehlstellen: Vec<String>,
    bestand_kg: f64,
    zulage_kg: f64,
    aufwand: usize,
}
impl Ergebnis {
    fn fehlt(&mut self, ok: bool, grund: impl Into<String>) {
        if !ok && self.fehler.len() < 250 {
            self.fehler.insert(grund.into());
        }
    }
    fn offen(&mut self, grund: impl Into<String>) {
        self.offen.insert(grund.into());
    }
}
fn feld<'a>(felder: &'a [Feld], id: &str) -> R<&'a Feld> {
    let mut q = felder.iter().filter(|f| f.id == id);
    let s = q
        .next()
        .ok_or_else(|| format!("{id} · Fläche nicht mehr vorhanden."))?;
    gilt(q.next().is_none(), "Doppelte Flächenkennung.")?;
    Ok(s)
}
impl Eingabe {
    fn stand(&self, felder: &[Feld]) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        let mut daten = felder
            .iter()
            .map(|f| (&f.id, f.stand(), &f.bestaetigt))
            .collect::<Vec<_>>();
        daten.sort();
        hash(&("Plattenanschluss-1", v, daten))
    }
    fn paar<'a>(&self, f: &'a [Feld]) -> R<(&'a Feld, &'a Feld)> {
        let p = feld(f, &self.platte)?;
        let w = feld(f, &self.wand)?;
        let a = p
            .herkunft
            .as_ref()
            .ok_or("Die Platte hat keinen STRUCT-Bezug.")?;
        let b = w
            .herkunft
            .as_ref()
            .ok_or("Die Wand hat keinen STRUCT-Bezug.")?;
        gilt(
            !p.eingabe.wand
                && w.eingabe.wand
                && a.id != b.id
                && a.lauf == b.lauf
                && a.snapshot == b.snapshot
                && a.bericht == b.bericht
                && a.kombinationen == b.kombinationen
                && a.modell == b.modell
                && a.probe == b.probe
                && p.land == w.land
                && p.region == w.region
                && p.land == self.land
                && p.region == self.region
                && matches!(self.land.as_str(), "AT" | "DE"),
            "Platte und Wand müssen demselben nationalen STRUCT-Lauf und PLAN-Stand angehören.",
        )?;
        Ok((p, w))
    }
    fn basis(&self, f: &[Feld]) -> R<Achsen> {
        let (p, w) = self.paar(f)?;
        Achsen::neu(p, w, self)
    }
}
pub(crate) fn zuordnung(f: &[Feld], v: &[Eingabe]) -> R<()> {
    gilt(v.len() <= 256, "Maximal 256 Plattenanschlüsse.")?;
    for q in v {
        if !q.bestaetigt.is_empty() && q.bestaetigt == q.stand(f) {
            q.paar(f)?;
        }
    }
    Ok(())
}
struct Teil<'a> {
    f: &'a Feld,
    e: super::Ergebnis,
    lagen: [[f64; 3]; 4],
    werte: Vec<Last>,
}
impl<'a> Teil<'a> {
    fn neu(f: &'a Feld) -> R<Self> {
        let e = f.rechnen().map_err(|m| format!("{} · {m}", f.id))?;
        let lagen = ec2::lagen(&f.eingabe, f.dicke_mm)?;
        let werte = f.vorbereiten()?.1;
        Ok(Self { f, e, lagen, werte })
    }
}
fn rechnen(p: &Plan, felder: &[Feld], eingaben: &[Eingabe]) -> R<Projekt> {
    super::pruefe_zuordnung(felder, p)?;
    zuordnung(felder, eingaben)?;
    gilt(!eingaben.is_empty(), "Plattenanschluss anlegen.")?;
    let mut namen = BTreeSet::new();
    let mut pflicht = BTreeSet::new();
    let mut quelle = None;
    for v in eingaben {
        gilt(
            belegt(&v.name) && namen.insert(v.name.trim().to_owned()),
            "Bitte jeden Anschluss eindeutig benennen.",
        )?;
        gilt(
            v.bestaetigt == v.stand(felder),
            format!("{} · Eingaben und Verlegestand erneut bestätigen.", v.name),
        )?;
        let (s, w) = v.paar(felder)?;
        let h = s.herkunft.as_ref().unwrap();
        gilt(
            quelle.is_none_or(|t| t == (&h.lauf, &h.bericht)),
            "Nur einen gemeinsamen STRUCT-Lauf je Anschlussplan verwenden.",
        )?;
        quelle = Some((&h.lauf, &h.bericht));
        pflicht.extend([s.id.clone(), w.id.clone()]);
    }
    let mut projekt = Projekt {
        erste_generation: true,
        ..Default::default()
    };
    let mut teile = BTreeMap::new();
    let mut raum = Raum::default();
    for f in felder {
        let aktiv = pflicht.contains(&f.id);
        if !aktiv
            && (f.bestaetigt.is_empty()
                || f.bestaetigt != f.stand()
                || f.herkunft.as_ref().map(|h| (&h.lauf, &h.bericht)) != quelle)
        {
            projekt.unbearbeitet.push(f.id.clone());
            continue;
        }
        let t = Teil::neu(f)?;
        raum.bestand(&mut projekt, &t)?;
        if aktiv {
            teile.insert(f.id.clone(), t);
        }
    }
    raum.pruefe_bestand(&mut projekt)?;
    for v in eingaben {
        let s = &teile[&v.platte];
        let w = &teile[&v.wand];
        let h = s.f.herkunft.as_ref().unwrap();
        let basis = v.basis(felder)?;
        let regeln = Regeln::neu(s, w, v)?;
        let mut e = Ergebnis {
            name: v.name.clone(),
            stand: v.bestaetigt.clone(),
            land: v.land.clone(),
            region: v.region.clone(),
            platte: v.platte.clone(),
            wand: v.wand.clone(),
            lauf: h.lauf.clone(),
            snapshot: h.snapshot.clone(),
            quelle: h.bericht.clone(),
            probe: h.probe,
            laenge_mm: v.bis_mm - v.von_mm,
            min_breite_mm: basis.breite(),
            basis,
            regeln,
            ..Default::default()
        };
        if h.probe {
            e.offen("Synthetische Einwirkungen aus STRUCT. Kein Projektlastnachweis.");
        }
        if !h.geprueft {
            e.offen("Der STRUCT-Lauf ist ungeprüft.");
        }
        if !projekt.unbearbeitet.is_empty() {
            e.offen(format!("{} weitere Flächen sind im Entwurf unbestätigt oder gehören zu einem anderen Lauf. Deren Bewehrung ist nicht in der Kollisionsprüfung enthalten.",projekt.unbearbeitet.len()));
        }
        for (titel, t) in [("Platte", s), ("Wand", w)] {
            e.fehlt(
                t.e.fehlerzahl() == 0,
                format!(
                    "{titel} · Ausgangsverlegung mit {} Überschreitungen.",
                    t.e.fehlerzahl()
                ),
            );
            for m in &t.e.offen {
                e.offen(format!("{titel} · {m}"));
            }
            if t.e.nachweis.ungesichert || !t.e.nachweis.ohne_bedarf.is_empty() {
                e.offen(format!(
                    "{titel} · GZT-Gleichgewicht oder Bewehrungsbedarf unvollständig."
                ));
            }
        }
        if e.basis.breite() + EPS < w.f.dicke_mm {
            e.offen("Teilauflager · Die Wand steht nur teilweise auf der Platte. Exzentrizität ist im Fugengleichgewicht enthalten. Umlenkung der Druckstreben und Querzug am Überstand als D-Bereich belegen.");
        }
        e.offen("Auflagerpressung, örtliche Krafteinleitung, Knotentragfähigkeit, Risszustand, Bauzustände und Montagetoleranzen am Gesamtmodell prüfen.");
        e.offen("Kollisionsprüfung der einbezogenen Flächen und Anschlüsse. Fremdgewerke, Einbauteile, weitere Einzelfachpläne und Verbund außerhalb dieser Verbindung gesondert prüfen.");
        e.offen("Ausreichende Lage der Kontrollschnitte und Netzkonvergenz belegen. Dreiecksschwerpunkte sind keine Lagerreaktionen.");
        if s.f.ringe_mm[0].len() > 4 || s.f.ringe_mm.len() > 1 {
            e.offen("Ausklinkungen und Öffnungen sind in der Verlegung berücksichtigt. Umlenkung, Drillmomente und Eckrissbewehrung außerhalb des Anschlussstreifens gesondert beurteilen.");
        }
        auslegen::vorgaben(&e, v)?;
        schnitt::bemessen(s, w, v, &mut e)?;
        auslegen::verlegen(s, w, v, &mut e, &mut raum)?;
        projekt.zulage_kg += e.kg;
        projekt.ergebnisse.push(e);
    }
    projekt.aufwand = raum.aufwand;
    Ok(projekt)
}
pub(crate) fn bild(p: &Plan, felder: &[Feld], v: &[Eingabe], b: &mut crate::bild::Bild) -> R<()> {
    if v.is_empty() {
        return Ok(());
    }
    let q = rechnen(p, felder, v)?;
    for (nr, ergebnis) in q.ergebnisse.into_iter().enumerate() {
        for (i, a) in ergebnis.eisen.into_iter().enumerate() {
            let alt = b.eisen.len();
            b.stab(
                &ergebnis.platte,
                crate::Bereich::Flaechen,
                format!(
                    "{} · {} · Pos. {} / {} · {}",
                    ergebnis.name,
                    ergebnis.wand,
                    a.pos,
                    i + 1,
                    a.form
                ),
                crate::bild::Lage::Rand,
                a.d,
                a.welt_m,
            );
            if let Some(l) = b.eisen.get_mut(alt) {
                l.liste = Some(nr);
                l.partner = Some(ergebnis.wand.clone())
            }
        }
        for e in ergebnis.fehler.iter().chain(&ergebnis.offen).take(4) {
            b.problem(&ergebnis.name, e)
        }
    }
    Ok(())
}
