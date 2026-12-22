//! Zuordnung und Nachrechnung von STRUCT-Wandabschnitten mit der gebauten
//! Geometrie der REBAR-Grundstäbe. Nur EC2 Generation 1, keine Freigabe.
use crate::flaechenstahl::Last;
use eframe::egui;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
type Punkt = [f64; 3];
type P = [f64; 2];
type R<T> = Result<T, String>;
const TOL: f64 = 1e-5;
const LAGEN: [&str; 4] = [
    "−n horizontal",
    "−n vertikal",
    "+n horizontal",
    "+n vertikal",
];
const QUELLEN:&[(&str,&str)]=&[
("EN 1992-1-1 · Abschnitte 4, 5.8, 6, 7, 8, 9.5 und 9.6","https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf"),
("DIN EN 1992-1-1/NA mit Änderungen · 9.5.3 und 9.6.1 bis 9.6.4","https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf"),
("ÖNORM B 1992-1-1:2018-01-01 · nationale Festlegungen projektspezifisch belegen","https://www.austrian-standards.at/de/shop/onorm-b-1992-1-1-2018-01-01~p2354378")];
mod bericht;
mod eingang;
mod modell;
mod netz;
mod quer;
mod sicht;
mod verlegung;
pub(crate) use bericht::bericht;
pub(crate) use eingang::importieren;
pub(crate) use sicht::{anzeigen, zeigen};
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";
const ART: [&str; 4] = ["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"];
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Projekt {
    land: String,
    region: String,
    norm: String,
    geltung: String,
    quelle: String,
    probe: bool,
    regeln: Regeln,
    waende: Vec<Wand>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Regeln {
    gc: f64,
    gs: f64,
    acc: f64,
    strebe: f64,
    crdc: f64,
    vmin: f64,
    k1: f64,
    vert: f64,
    kraft: f64,
    hoch: f64,
    n_lim: f64,
    vmax: f64,
    horizontal: f64,
    hhoch: f64,
    hmin: f64,
    sv: f64,
    sh: f64,
    durchmesser: f64,
    s_c: f64,
    s_qp: f64,
    s_s: f64,
    k3: f64,
    k4: f64,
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
#[serde(deny_unknown_fields)]
struct Wand {
    id: String,
    name: String,
    fenster: Option<[f64; 4]>,
    schnitte: Vec<f64>,
    rand: f64,
    fck: f64,
    fyk: f64,
    ecm: f64,
    fct: f64,
    dg: f64,
    cmin: f64,
    decke: [f64; 2],
    vert_aussen: [bool; 2],
    stahl: [[Stab; 2]; 2],
    dicke_min: f64,
    l0: f64,
    phi: Option<f64>,
    theta: f64,
    lambda_at: f64,
    wk: f64,
    riss_as: [f64; 2],
    material: String,
    lagerung: String,
    risse: String,
    details: String,
    d_beleg: String,
    fachlich: bool,
    symmetrisch: bool,
    stand: String,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stab {
    d: f64,
    s: f64,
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
    fn key(&self, e: &Projekt, run: &str) -> String {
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
    fn lage(&self, i: usize, j: usize) -> f64 {
        self.decke[i]
            + self.stahl[i][j].d * 0.5
            + if self.vert_aussen[i] == (j == 1) {
                0.
            } else {
                self.stahl[i][1 - j].d
            }
    }
}

/// Bezug nach Prüfung von Projekt, Modell, Basisfällen und Revision im Schalenimport.
pub(crate) struct Bezug<'a> {
    pub id: &'a str,
    pub quell_id: &'a str,
    pub lauf: &'a str,
    pub bericht: &'a str,
    pub land: &'a str,
    pub region: &'a str,
    pub material: &'a str,
    pub probe: bool,
    pub h: f64,
    pub achsen: [Punkt; 3],
    pub nullpunkt_m: Punkt,
    pub ringe_mm: &'a [Vec<P>],
    pub netz: Vec<(usize, [P; 3])>,
    pub lasten: &'a [Last],
}
pub(crate) struct Ausfuehrung<'a> {
    pub anschluss: Option<&'a crate::wandanschluss::Ergebnis>,
    pub h: f64,
    pub ersatzbreite: f64,
    pub lagen: [[f64; 3]; 4],
    pub abstand: [Option<f64>; 4],
    pub material: [f64; 5],
    pub gzg: [f64; 4],
    pub dg: f64,
    pub wk: f64,
    pub deckung: [f64; 2],
    pub aussen_v: [bool; 2],
    pub rand_mm: f64,
    pub licht: [f64; 4],
    pub staebe: Vec<Grundstab>,
    pub kanten: Vec<Kante>,
    pub zusatz: Vec<Zusatz>,
    pub rand_fehler: &'a [String],
    pub rand_offen: &'a [String],
    pub deckung_geprueft: bool,
    pub bedarf: &'a BTreeMap<usize, [f64; 4]>,
}
#[derive(Clone, Debug)]
pub(crate) struct Grundstab {
    pub lage: usize,
    pub pos: usize,
    pub d: f64,
    pub a: P,
    pub b: P,
    pub start_m: Punkt,
    pub ende_m: Punkt,
}
#[derive(Clone, Debug)]
pub(crate) struct Zusatz {
    pub ring: usize,
    pub kante: usize,
    pub pos: usize,
    pub d: f64,
    pub form: String,
    pub lokal: Vec<Punkt>,
    pub lbd: f64,
}
#[derive(Clone, Debug)]
pub(crate) struct Kante {
    pub ring: usize,
    pub kante: usize,
    pub art: String,
    pub beleg: String,
    pub teilung: f64,
    pub as_seite: f64,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Eingabe {
    quelle: Quelle,
    #[serde(default)]
    ausbau: Detail,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Quelle {
    kennung: String,
    plan_objekt: String,
    lauf: String,
    bericht: String,
    basis: [Punkt; 3],
    projekt: Projekt,
    status: Vec<Status>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Status {
    name: String,
    gesperrt: Option<String>,
    aktuell: bool,
    offen: Vec<String>,
    versagen: Vec<[usize; 2]>,
    max_eta: f64,
    faelle: Vec<Laststand>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Laststand {
    fall: String,
    art: String,
    index: usize,
    eta: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Detail {
    beleg: String,
    ausfuehrung: String,
    verankerung: String,
    umlenkung: String,
    aussen_haupt: bool,
    querbeleg: String,
    haken: Option<Haken>,
    at: Option<At>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct At {
    quelle: String,
    querdichte: f64,
    grenze_buegel: f64,
    grenze_rand: f64,
    entfall: bool,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Haken {
    d: f64,
    beleg: String,
    orte: Vec<P>,
}

#[derive(Debug, Serialize)]
pub(crate) struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    grundlage: String,
    quelle: String,
    land: String,
    region: String,
    lauf: String,
    bericht: String,
    normale: Punkt,
    ursprung_m: Punkt,
    achsen: Vec<verlegung::Achse>,
    ringe_mm: Vec<Vec<P>>,
    lagen: [[f64; 3]; 4],
    hoehe_mm: f64,
    abschnitte: Vec<Abschnitt>,
    raender: Vec<verlegung::Rand>,
    unterbrechungen: Vec<verlegung::Ersatz>,
    quer: quer::Abstuetzung,
    fehlende_flaeche_m2: f64,
    detail: Detail,
}
#[derive(Debug, Serialize)]
struct Abschnitt {
    name: String,
    bereich_mm: [f64; 4],
    flaeche_m2: f64,
    elemente: usize,
    aktuell: bool,
    geplant: [[f64; 3]; 4],
    vergleich: Vec<verlegung::Lage>,
    belegung: quer::Belegung,
    erhoehte_mindestbewehrung: bool,
    streifen: Vec<verlegung::Streifen>,
    schnitte: Vec<verlegung::Querschnitt>,
    faelle: Vec<Fall>,
    eta_quelle: f64,
    offen: Vec<String>,
    fehler: Vec<String>,
}
#[derive(Debug, Serialize)]
struct Fall {
    name: String,
    art: String,
    eta_quelle: f64,
    eta: f64,
    element: Option<usize>,
    kritisch: Option<Value>,
    fehlend: Vec<usize>,
    ueber: Vec<usize>,
    schnitte: Vec<Value>,
}
fn hash(x: &impl Serialize) -> String {
    use sha2::{Digest, Sha256};
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(x).unwrap_or_default())
    )
}
fn dot(a: Punkt, b: Punkt) -> f64 {
    (0..3).map(|i| a[i] * b[i]).sum()
}
fn kreuz([a, b, c]: Punkt, [x, y, z]: Punkt) -> Punkt {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
fn pruefe(q: bool, m: impl Into<String>) -> R<()> {
    if q {
        Ok(())
    } else {
        Err(m.into())
    }
}
fn belegt(t: &str) -> bool {
    (5..=4096).contains(&t.trim().len()) && !t.chars().any(|c| c.is_control() && !c.is_whitespace())
}
fn nah(a: f64, b: f64) -> bool {
    a.is_finite() && b.is_finite() && (a - b).abs() <= 1e-7 * (1. + a.abs().max(b.abs()))
}
fn zwischen(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn hinweis(l: &mut Vec<String>, s: impl Into<String>) {
    let s = s.into();
    if !l.contains(&s) {
        l.push(s);
    }
}
fn z(x: f64) -> String {
    format!("{x:.4}")
        .trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}
fn as_mm2(d: f64) -> f64 {
    PI * d * d / 4.
}
fn typ(i: usize) -> &'static str {
    LAGEN[i]
}
impl Eingabe {
    pub(crate) fn haken(&self) -> (f64, Vec<[f64; 2]>) {
        self.ausbau
            .haken
            .as_ref()
            .map(|q| (q.d, q.orte.clone()))
            .unwrap_or_default()
    }
    pub(crate) fn horizontal(&self, e: &Ergebnis, w: &mut crate::wandanschluss::Ergebnis) {
        let r = &self.quelle.projekt.regeln;
        for a in &e.abschnitte {
            if a.vergleich.len() != 4 {
                continue;
            }
            for i in [0, 2] {
                if a.belegung.zusatz[i + 1] == 0 {
                    continue;
                }
                let rho = a.belegung.anteile[i + 1];
                let bedarf = (rho
                    * e.hoehe_mm
                    * 1000.
                    * if a.erhoehte_mindestbewehrung {
                        r.hhoch
                    } else {
                        r.horizontal
                    })
                .max(r.hmin * e.hoehe_mm * 500.);
                let h = &a.vergleich[i];
                w.horizontal(
                    &a.name,
                    i / 2,
                    rho,
                    bedarf,
                    h.vorhanden_mm2_m.unwrap_or(0.),
                    a.belegung.durchmesser[i + 1] * r.durchmesser,
                    h.d_mm,
                    a.aktuell && h.vorhanden_mm2_m.is_some() && !a.faelle.is_empty(),
                );
            }
        }
    }
    pub(crate) fn kennung(&self) -> String {
        hash(&self.quelle)
    }
    pub(crate) fn abgleichen(&mut self, alt: &Self) {
        if self.quelle == alt.quelle {
            self.ausbau = alt.ausbau.clone();
        }
    }
}
impl Bezug<'_> {
    fn versatz(&self) -> P {
        let [x, _, y, _] = netz::grenze(&self.ringe_mm[0]);
        [x, y]
    }
    fn system(&self) -> BTreeMap<(&str, usize), &Last> {
        self.lasten
            .iter()
            .map(|l| ((l.fall.as_str(), l.element), l))
            .collect()
    }
}
fn wandwerte(l: &Last) -> [f64; 8] {
    wandseite(l.werte)
}
fn wandseite(mut v: [f64; 8]) -> [f64; 8] {
    for m in &mut v[3..6] {
        *m = -*m;
    }
    v
}

/// Vereinigungsfläche der belegten Ausschnitte. Zusammenhängende Rechtecke
/// werden je Betonstreifen vereinigt. Überschneidungen zählen nur einmal.
fn nicht_abgedeckt(ringe: &[Vec<P>], bereiche: &[[f64; 4]]) -> R<f64> {
    let mut x = ringe.iter().flatten().map(|p| p[0]).collect::<Vec<_>>();
    pruefe(
        x.len().saturating_mul(bereiche.len().max(1)) <= 200000,
        "Zu viele Ausschnittsgrenzen für den Flächenvergleich.",
    )?;
    for f in bereiche {
        x.extend([f[0], f[1]]);
        for (a, b) in ringe.iter().flat_map(|r| verlegung::kanten(r)) {
            for y in [f[2], f[3]] {
                if (a[1] > y) != (b[1] > y) {
                    x.push(a[0] + (b[0] - a[0]) * (y - a[1]) / (b[1] - a[1]));
                }
            }
        }
    }
    x.sort_by(f64::total_cmp);
    x.dedup_by(|a, b| (*a - *b).abs() < TOL);
    let mut rest = 0.;
    for q in x.windows(2) {
        let t = (q[0] + q[1]) / 2.;
        let mut y: Vec<_> = bereiche
            .iter()
            .filter(|v| t > v[0] && t < v[1])
            .map(|v| [v[2], v[3]])
            .collect();
        y.sort_by(|a, b| a[0].total_cmp(&b[0]));
        for [u, o] in verlegung::bereiche(ringe, 0, t, true) {
            let mut frei = u;
            for r in &y {
                if r[0] >= o || r[1] <= frei {
                    continue;
                }
                rest += (r[0] - frei).max(0.) * (q[1] - q[0]);
                frei = frei.max(r[1]).min(o);
            }
            rest += (o - frei).max(0.) * (q[1] - q[0]);
        }
    }
    Ok(rest / 1e6)
}
fn konform(k: &Ausfuehrung<'_>, p: &Projekt, w: &Wand) -> bool {
    let r = &p.regeln;
    k.material
        .into_iter()
        .zip([w.fck, w.fyk, r.gc, r.gs, r.acc])
        .all(|(a, b)| nah(a, b))
        && nah(k.gzg[0], w.ecm)
        && nah(k.gzg[2], w.fct)
        && w.phi.is_some_and(|x| nah(k.gzg[3], x))
        && nah(k.dg, w.dg)
        && nah(k.wk, w.wk)
}
impl Abschnitt {
    fn neu(w: &Wand, status: &Status, grenzen: [f64; 4]) -> Self {
        let mut offen = status
            .offen
            .iter()
            .map(|t| format!("STRUCT · {t}"))
            .collect::<Vec<_>>();
        if let Some(q) = &status.gesperrt {
            offen.push(format!("STRUCT sperrt den Abschnitt · {q}"));
        }
        if !status.aktuell {
            offen
                .push("Die STRUCT-Bestätigung für diesen Abschnitt fehlt oder ist veraltet.".into())
        }
        if !status.versagen.is_empty() {
            offen.push(format!("STRUCT meldet {} fehlgeschlagene oder gesperrte Elementprüfungen. Auch bei geänderter Verlegung in STRUCT nachführen.",status.versagen.len()));
        }
        let mut fehler = vec![];
        if status.max_eta > 1. + 1e-8 {
            fehler.push(format!(
                "Der übergebene STRUCT-Ansatz überschreitet einen Grenzwert (η = {}).",
                z(status.max_eta)
            ));
        }
        Self {
            name: w.name.clone(),
            bereich_mm: w.fenster.unwrap_or(grenzen).map(|x| x * 1000.),
            flaeche_m2: 0.,
            elemente: 0,
            aktuell: status.aktuell,
            geplant: std::array::from_fn(|i| {
                let s = w.stahl[i / 2][i % 2];
                [s.d, s.s, w.lage(i / 2, i % 2)]
            }),
            vergleich: vec![],
            belegung: Default::default(),
            erhoehte_mindestbewehrung: false,
            streifen: vec![],
            schnitte: vec![],
            faelle: vec![],
            eta_quelle: status.max_eta,
            offen,
            fehler,
        }
    }
    fn bewerten(
        &mut self,
        q: &Quelle,
        w: &Wand,
        status: &Status,
        k: &Ausfuehrung<'_>,
        g: &netz::Geometrie,
        system: &BTreeMap<(&str, usize), &Last>,
    ) -> R<()> {
        let p = &q.projekt;
        let r = &p.regeln;
        let de = p.land == "DE";
        let mut ist = w.clone();
        ist.decke = k.deckung;
        ist.vert_aussen = k.aussen_v;
        let mut rechnen = konform(k, p, w);
        if !rechnen {
            self.offen.push("Material, Teilsicherheiten, Ecm, fct,eff, Kriechen, Korn oder Rissgrenze weichen ab. Keine Wiederholung mit vermischten Materialdaten.".into());
        }
        let fyd = w.fyk / r.gs;
        let fcd = w.fck * r.acc / r.gc;
        for i in 0..4 {
            let l = &self.vergleich[i];
            let d = l.d_mm;
            let Some(s) = l.wirksam_mm else {
                rechnen = false;
                continue;
            };
            ist.stahl[i / 2][i % 2] = Stab { d, s };
            if !zwischen(d, 6., 40.) || !zwischen(s, 30., 1000.) {
                rechnen = false;
                self.offen
                    .push(format!("{} · Außerhalb des STRUCT-Wandmodells.", typ(i)));
            }
            let grenze = if i % 2 == 0 {
                r.sh
            } else {
                r.sv.min(k.h * if de { 2. } else { 3. })
            };
            if l.max_luecke_mm.is_some_and(|s| s > grenze + TOL) {
                self.fehler.push(format!(
                    "{} · Tatsächlicher Stababstand über {} mm.",
                    typ(i),
                    z(grenze)
                ));
            }
            if l.max_luecke_mm.is_some_and(|s| s > 5. * l.achse_mm + TOL) {
                self.offen.push(format!(
                    "{} · Verteilung der Risse bei großen Stababständen prüfen.",
                    typ(i)
                ));
            }
            if s > w.stahl[i / 2][i % 2].s + TOL {
                hinweis(
                    &mut self.offen,
                    format!(
                        "{} · Größere rechnerische Teilung als im STRUCT-Ansatz.",
                        typ(i)
                    ),
                );
            }
        }
        let mut av_min = 0.;
        let mut hoch = false;
        for fall in &status.faelle {
            if fall.art != "ULS_STR" {
                continue;
            }
            for feld in &g.felder {
                let p = system
                    .get(&(fall.fall.as_str(), feld.index))
                    .ok_or("Falsche Zuordnung einer ULS-Kombination.")?
                    .werte;
                let n = (-p[1]).max(0.);
                let rel = n / (k.h * fcd);
                let lambda = w.l0 * 1000. * 12f64.sqrt() / k.h;
                let limit = if !de {
                    w.lambda_at
                } else if rel >= 0.41 {
                    25.
                } else {
                    16. / rel.max(1e-12).sqrt()
                };
                let gross = (rel > 0. && lambda >= limit) || p[1].abs() >= r.n_lim * k.h * fcd;
                hoch |= gross;
                let bedarf = if gross {
                    r.hoch * k.h * 1000.
                } else {
                    (r.vert * k.h * 1000.).max(r.kraft * p[1].abs() * 1000. / fyd)
                };
                av_min = f64::max(av_min, bedarf * 0.5);
            }
        }
        self.erhoehte_mindestbewehrung = hoch;
        for seite in 0..2 {
            let j = seite * 2;
            let v = self.vergleich[j + 1]
                .hoechste_dichte
                .max(self.vergleich[j + 1].vorhanden_mm2_m.unwrap_or(0.));
            self.vergleich[j + 1].konstruktiv = av_min;
            self.vergleich[j].konstruktiv =
                (v * if hoch { r.hhoch } else { r.horizontal }).max(r.hmin * k.h * 500.);
            if self.vergleich[j].d_mm + TOL < r.durchmesser * self.vergleich[j + 1].d_mm {
                self.fehler.push(format!(
                    "{} · Horizontaler Stabdurchmesser zu klein.",
                    typ(j)
                ));
            }
        }
        for l in &mut self.vergleich {
            l.erforderlich = l.konstruktiv.max(l.risse).max(l.gzt_mm2_m.unwrap_or(0.));
            if let Some(ist) = l.vorhanden_mm2_m {
                if ist + TOL < l.erforderlich {
                    self.fehler.push(format!(
                        "{} · {} mm²/m verlegt, {} mm²/m benötigt.",
                        l.lage,
                        z(ist),
                        z(l.erforderlich)
                    ));
                }
            }
        }
        if !rechnen {
            return Ok(());
        }
        if (0..2).any(|j| {
            !nah(ist.stahl[0][j].a(), ist.stahl[1][j].a()) || !nah(ist.lage(0, j), ist.lage(1, j))
        }) {
            self.offen.push(
                "Unsymmetrische Wandbewehrung · Lastpfad und Nennkrümmung separat prüfen.".into(),
            );
        }
        let modell = modell::Modell::neu(&ist, p, k.h);
        for fall in &status.faelle {
            let mut f = Fall {
                name: fall.fall.clone(),
                art: fall.art.clone(),
                eta_quelle: fall.eta,
                eta: 0.,
                element: None,
                kritisch: None,
                fehlend: vec![],
                ueber: vec![],
                schnitte: vec![],
            };
            let mut werte = vec![];
            let mut verlauf = vec![];
            for feld in &g.felder {
                let last = system
                    .get(&(fall.fall.as_str(), feld.index))
                    .ok_or("Fehlender Satz für den ausgeführten Zustand.")?;
                pruefe(
                    last.art == fall.art,
                    "Unpassender Grenzzustand im Wandabschnitt.",
                )?;
                werte.push(wandwerte(last));
                verlauf.push(*last);
                let sp = feld.pruefen(last, &modell, &fall.art, g.bereich)?;
                let (neu, eta, schnitt) = (sp.detail, sp.eta, sp.satz);
                if !sp.alle && eta <= 1. + 1e-8 {
                    f.fehlend.push(feld.index);
                    hinweis(&mut self.offen,format!("{} · Eine örtliche Bedingung oder die Obergrenze für Querkraft ist nicht gesichert.",fall.fall));
                }
                if sp.variabel {
                    hinweis(&mut self.offen,"Veränderliche Biegung · Zwischenwerte der nichtlinearen Ausnutzung und Netzabhängigkeit gesondert absichern.");
                }
                if eta > 1. + 1e-8 {
                    f.ueber.push(feld.index);
                }
                if let Some(hinweise) = neu["unresolved"].as_array().filter(|a| !a.is_empty()) {
                    if f.fehlend.last() != Some(&feld.index) {
                        f.fehlend.push(feld.index);
                    }
                    for q in hinweise.iter().filter_map(Value::as_str) {
                        hinweis(&mut self.offen, format!("{} · {q}", fall.fall));
                    }
                }
                if f.element.is_none() || eta > f.eta {
                    f.element = Some(feld.index);
                    f.eta = eta;
                    f.kritisch = Some(
                        json!({"wall":schnitt,"check":neu,"hzM":sp.ort,"stations":sp.stellen,
                        "shearUpperBound":sp.schub.and_then(|s|s.schranke)}),
                    );
                }
            }
            f.schnitte = g.schnitte(w, &werte, Some(&verlauf))?;
            if !f.ueber.is_empty() {
                self.fehler.push(format!("{} · {} Elemente mit Grenzüberschreitung im Abgleich der ausgeführten Bewehrung (η bis {}).",f.name,f.ueber.len(),z(f.eta)));
            }
            self.faelle.push(f);
        }
        Ok(())
    }
}
pub(crate) fn rechnen(v: &Eingabe, b: &Bezug<'_>, k: &Ausfuehrung<'_>) -> R<Ergebnis> {
    let q = &v.quelle;
    let p = &q.projekt;
    pruefe(
        q.kennung == b.id
            && q.plan_objekt == b.quell_id
            && q.lauf == b.lauf
            && q.bericht == b.bericht
            && p.land == b.land
            && p.region == b.region
            && p.waende.len() == q.status.len()
            && !q.status.is_empty()
            && (!b.probe || p.probe),
        "Der gespeicherte Wandabgleich gehört zu einem anderen STRUCT-Bericht.",
    )?;
    pruefe(
        !b.ringe_mm.is_empty() && nah(k.h, b.h) && !b.netz.is_empty(),
        "Kontur, Dicke oder Wandnetz fehlen.",
    )?;
    p.regeln.pruefen(p.land == "DE")?;
    let versatz = b.versatz();
    let ringe_mm = b
        .ringe_mm
        .iter()
        .map(|r| {
            r.iter()
                .map(|p| [p[0] - versatz[0], p[1] - versatz[1]])
                .collect()
        })
        .collect::<Vec<Vec<P>>>();
    let ursprung_m = std::array::from_fn(|j| {
        b.nullpunkt_m[j] + (versatz[0] * b.achsen[0][j] + versatz[1] * b.achsen[1][j]) / 1000.
    });
    let achsen = verlegung::achsen(b, k, &ringe_mm)?;
    let mut e = Ergebnis {
        offen: vec![],
        fehler: vec![],
        grundlage: p.norm.clone(),
        quelle: p.quelle.clone(),
        land: p.land.clone(),
        region: p.region.clone(),
        lauf: b.lauf.into(),
        bericht: b.bericht.into(),
        normale: b.achsen[2],
        ursprung_m,
        achsen,
        ringe_mm,
        lagen: k.lagen,
        hoehe_mm: k.h,
        abschnitte: vec![],
        raender: vec![],
        unterbrechungen: vec![],
        quer: Default::default(),
        fehlende_flaeche_m2: 0.,
        detail: v.ausbau.clone(),
    };
    if p.probe {
        e.offen
            .push("Synthetische Wanddaten aus STRUCT. Kein Projektlastnachweis.".into());
    }
    if !k.deckung_geprueft {
        e.offen.push("Betondeckung, Verbund und Dauerhaftigkeit der Wand und aller Öffnungen vollständig prüfen.".into());
    }
    if !k.rand_fehler.is_empty() || !k.rand_offen.is_empty() {
        e.offen.push(format!(
            "Die zugehörige Randstahlprüfung weist {} Überschreitungen und {} offene Punkte aus.",
            k.rand_fehler.len(),
            k.rand_offen.len()
        ));
    }
    let d = &v.ausbau;
    for (inhalt, name) in [
        (&d.beleg, "Lagerung und tatsächliche Aussteifung"),
        (&d.ausfuehrung, "Ausführungs- und Montagegrundlage"),
        (&d.verankerung, "Verankerung, Anschlüsse und Stöße"),
    ] {
        if !belegt(inhalt) {
            e.offen.push(format!("{name} belegen."));
        }
    }
    if b.ringe_mm.len() > 1 && !belegt(&d.umlenkung) {
        e.offen.push(
            "An Öffnungen Sturz, Brüstung, Umlenkung der Kräfte und Verankerung belegen.".into(),
        );
    }
    let system = b.system();
    let mut bereiche = vec![];
    let mut rest = 15_000_000;
    let grenzen = netz::grenze(&e.ringe_mm[0]).map(|x| x / 1000.);
    for (w, status) in p.waende.iter().zip(&q.status) {
        pruefe(
            w.id == b.id && w.name == status.name,
            "Gespeicherte Wandschnitte falsch zugeordnet.",
        )?;
        let mut a = Abschnitt::neu(w, status, grenzen);
        if status.gesperrt.is_none() {
            w.eingaben(p, k.h)?;
            let g = netz::Geometrie::neu(w, b, q.basis)?;
            a.elemente = g.felder.len();
            a.flaeche_m2 = g.flaeche;
            bereiche.push(a.bereich_mm);
            verlegung::abschnitt(k, &g, w, &e.ringe_mm, &e.achsen, &mut a, &mut rest)?;
            a.bewerten(q, w, status, k, &g, &system)?;
        }
        for m in &a.offen {
            e.offen.push(format!("{} · {m}", a.name));
        }
        for m in &a.fehler {
            e.fehler.push(format!("{} · {m}", a.name));
        }
        e.abschnitte.push(a);
    }
    e.fehlende_flaeche_m2 = nicht_abgedeckt(&e.ringe_mm, &bereiche)?;
    if e.fehlende_flaeche_m2 > 1e-7 {
        e.offen.push(format!(
            "{} m² Wandfläche liegen außerhalb der belegten STRUCT-Ausschnitte.",
            z(e.fehlende_flaeche_m2)
        ));
    }
    let belegung = quer::dichten(k, b, &mut e)?;
    for a in &mut e.abschnitte {
        if a.belegung.vert_beide > p.regeln.vmax + 1e-10 {
            let m=format!("Vertikale Grund- und Zusatzstäbe am selben Schnitt erreichen {} % und überschreiten {} % außerhalb von Stößen.",z(a.belegung.vert_beide*100.),z(p.regeln.vmax*100.));
            a.fehler.push(m.clone());
            e.fehler.push(format!("{} · {m}", a.name));
        }
        for j in [0, 2] {
            if a.belegung.zusatz[j + 1] == 0 || a.vergleich.len() != 4 {
                continue;
            }
            let hoch = a.erhoehte_mindestbewehrung;
            let rho = a.belegung.anteile[j + 1];
            let bedarf = rho
                * k.h
                * 1000.
                * if hoch {
                    p.regeln.hhoch
                } else {
                    p.regeln.horizontal
                };
            if a.vergleich[j]
                .vorhanden_mm2_m
                .is_none_or(|v| v + TOL < bedarf)
                || a.vergleich[j].d_mm + TOL < a.belegung.durchmesser[j + 1] * p.regeln.durchmesser
            {
                let m=format!("{} · Querbedarf am Ort der zusätzlichen vertikalen Längsstäbe separat belegen. Rechnerischer Vergleich {} mm²/m, größter senkrechter Stab Ø {} mm.",typ(j),z(bedarf),z(a.belegung.durchmesser[j+1]));
                a.offen.push(m.clone());
                e.offen.push(format!("{} · {m}", a.name));
            }
        }
    }
    e.quer = quer::pruefen(k, b, &mut e, belegung)?;
    verlegung::raender(k, b, &mut e);
    Ok(e)
}
#[cfg(test)]
pub(crate) mod tests;
