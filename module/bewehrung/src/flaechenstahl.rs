//! EC2 für senkrecht zueinander liegende Stäbe beider Schalenoberflächen.
//! Die Koordinaten und Kombinationen sind vor der Übergabe im Fachmodell
//! zu prüfen. Aus einem Bemessungssatz entstehen keine Freigaben.
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

mod bedienung;
mod kern;
mod nachweise;
mod vorgaben;
mod zwang;

pub use bedienung::{anzeigen, bericht, zeigen};
pub use vorgaben::lagen;
type R<T> = Result<T, String>;

const LAGEN: [&str; 4] = ["Unten x", "Unten y", "Oben x", "Oben y"];
const GZT: &str = "ULS_STR";
const SELTEN: &str = "SLS_CHAR";
const HAEUFIG: &str = "SLS_FREQ";
const DAUER: &str = "SLS_QP";

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Last {
    pub fall: String,
    pub art: String,
    pub element: usize,
    /// Nx, Ny, Nxy, Mx, My, Mxy, Qx, Qy. kN/m und kNm/m.
    /// Zug positiv. Positive Momente ziehen an der lokalen Minus-Seite.
    pub werte: [f64; 8],
    /// Für Eckpunkte 0 und 1 je ΔM an der gegenüberliegenden
    /// Kantenmitte und ΔQ am Eckpunkt, alle Differenzen zur Mitte.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub feld: Option<Box<gleichungen::feld::Randwerte>>,
}

impl Last {
    pub(crate) fn bei(&self, uv: [f64; 2]) -> [f64; 8] {
        self.feld
            .as_deref()
            .map_or(self.werte, |f| gleichungen::feld::bei(self.werte, f, uv))
    }
    pub(crate) fn stationen(&self) -> R<Vec<(Option<[f64; 3]>, [f64; 8])>> {
        use gleichungen::feld::{stellen, DREIECK};
        if self.feld.is_none() {
            return Ok(vec![(None, self.werte)]);
        }
        let mut ergebnis = vec![(Some([1. / 3.; 3]), self.werte)];
        for ([x, y], satz) in stellen(&DREIECK, |p| self.bei(p))? {
            if !satz.iter().all(|w| w.abs() <= 1e7) {
                return Err("Schalenfeld außerhalb der zulässigen Einheiten.".into());
            }
            if ergebnis.iter().any(|(_, v)| *v == satz) {
                continue;
            }
            ergebnis.push((Some([1. - x - y, x, y]), satz));
        }
        Ok(ergebnis)
    }
}

/// Projektwerte hinterlegen. Eine Null aus Default füllt niemals still einen
/// nationalen Kennwert mit einem ausländischen oder generischen Wert auf.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    pub wand: bool,
    pub rand_mm: f64,
    pub stab_mm: [f64; 4],
    pub teilung_mm: [f64; 4],
    pub deckung_mm: [f64; 2],
    pub aussen_y: [bool; 2],
    // Land und Region werden im äußeren Fachentwurf vorgegeben. Ein
    // Ortswechsel erfordert ausdrücklich neu zugeordnete Eingabewerte.
    land: String,
    region: String,
    norm: String,
    quelle: String,
    nachweis: String,
    synthetisch: bool,
    regeln: Regeln,
    fck: f64,
    fctm: f64,
    fct_eff: f64,
    ecm: f64,
    fyk: f64,
    eps_ud: f64,
    korndurchmesser: f64,
    c_soll: f64,
    exposition: String,
    w_max: f64,
    phi_eff: f64,
    selten_riss: bool,
    haeufig_riss: bool,
    schlank: bool,
    durchlaufend: bool,
    mindestdicke: f64,
    // Die Mindeststahlmenge aus Zwang und gesonderten Nachweisen ist
    // als Untergrenze je Lage bindend. Auch eine Null braucht einen Beleg.
    zusatzprofil: [f64; 4],
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rissfaelle: Vec<zwang::Fall>,
    zwang: String,
    verankerung: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    verbundgrenze_de: Option<String>,
    stand: String,
}

impl Eingabe {
    pub(crate) fn vorlage(&self) -> Self {
        let mut v = self.clone();
        v.stand.clear();
        v
    }
    pub(crate) fn querschnitt_pruefen(
        &mut self,
        h: f64,
        land: &str,
        region: &str,
    ) -> Result<(), String> {
        self.daten(h, land, region)?;
        self.stand = self.signatur(h);
        Ok(())
    }
    pub(crate) fn bezuege(&self) -> String {
        format!(
            "{} · {} · {} · {} Zwangsfälle · {} · {} · Stahluntergrenzen {:.1?} mm²/m",
            self.norm,
            self.exposition,
            self.quelle,
            self.rissfaelle.len(),
            self.zwang,
            self.verankerung,
            self.zusatzprofil
        )
    }
    #[cfg(test)]
    pub(crate) fn wand_teststand(&mut self, h: f64) {
        self.stand = self.signatur(h);
    }
    pub(crate) fn wand_rissgrenze(&self) -> f64 {
        self.w_max
    }
    pub(crate) fn wand_uebernehmen(&mut self, land: &str, region: &str, werte: [f64; 7]) {
        let [fck, fyk, ecm, fct_eff, dg, phi, wk] = werte;
        self.wand = true;
        self.korndurchmesser = dg;
        if self.land != land || self.region != region || land == "DE" {
            self.zuordnen(land, region);
        }
        if self.fck != fck {
            self.fctm = 0.;
        }
        self.fck = fck;
        self.fyk = fyk;
        self.ecm = ecm;
        self.fct_eff = fct_eff;
        self.phi_eff = phi;
        self.w_max = wk;
        self.stand.clear();
    }
    pub(crate) fn gzg_material(&self) -> [f64; 4] {
        [self.ecm, self.fctm, self.fct_eff, self.phi_eff]
    }
    pub(crate) fn schubwerte(&self) -> [f64; 5] {
        let r = &self.regeln;
        [r.crdc, r.schub_k1, r.v_600, r.v_800, self.fctm]
    }
    pub(crate) fn schubdeckung(&self) -> f64 {
        self.c_soll
    }
    pub(crate) fn groesstkorn(&self) -> f64 {
        self.korndurchmesser
    }
    pub(crate) fn material(&self) -> [f64; 5] {
        [
            self.fck,
            self.fyk,
            self.regeln.gamma_c,
            self.regeln.gamma_s,
            self.regeln.alpha_cc,
        ]
    }
}

/// Nationale Beiwerte. v_min als Koeffizient einschließlich γC.
/// alle Grenzanteile als Verhältnis (z.B. 0,04 für vier Prozent).
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Regeln {
    gamma_c: f64,
    gamma_s: f64,
    alpha_cc: f64,
    nu_strut: f64,
    crdc: f64,
    schub_k1: f64,
    v_600: f64,
    v_800: f64,
    c_char: f64,
    c_qp: f64,
    s_char: f64,
    kt: f64,
    riss_k3: f64,
    riss_k14: f64,
    licht_k1: f64,
    licht_k2: f64,
    max_bewehrung: f64,
    platte_min: f64,
    platte_fct: f64,
    platte_quer: f64,
    platte_s: f64,
    platte_sh: f64,
    wand_v: f64,
    wand_v_n: f64,
    wand_h: f64,
    wand_h_v: f64,
    wand_h_phi: f64,
    wand_s_v: f64,
    wand_ks_v: f64,
    wand_s_h: f64,
    wand_ks_h: f64,
}

#[derive(Clone, Debug)]
struct Querschnitt {
    h: f64,
    fyd: f64,
    fcd: f64,
    fcd_feld: f64,
    a: [f64; 4],
    d: [f64; 4],
    r: [f64; 4],
    achse: [f64; 4],
    s_max: [f64; 4],
    a_max: f64,
    licht: f64,
    as_biegung: [f64; 4],
    untergrenze: [f64; 4],
    rissfaelle: Vec<zwang::Wert>,
}

#[derive(Clone, Debug, Serialize)]
pub struct Ergebnis {
    #[serde(skip)]
    pub(crate) schub_ueber: bool,
    #[serde(skip)]
    pub(crate) rechnung_offen: bool,
    #[serde(skip)]
    pub(crate) anschluss: [crate::wandanschluss::Spitze; 4],
    #[serde(skip)]
    pub(crate) ungesichert: bool,
    #[serde(skip)]
    pub(crate) schub_lasten: BTreeMap<(usize, String), Vec<Option<[f64; 4]>>>,
    pub je_element: BTreeMap<usize, [f64; 4]>,
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    /// Für diese Elemente liegt aus mindestens einem STR-Satz kein
    /// verifizierbarer Bedarf vor. Sie gelten im Plan immer als offen.
    pub ohne_bedarf: BTreeSet<usize>,
    eingabe: Eingabe,
    dicke_mm: f64,
    pub vorhanden: [Option<f64>; 4],
    pub raster_mm: [Option<f64>; 4],
    achse_mm: [f64; 4],
    achsabstand_max_mm: [f64; 4],
    licht_mm: f64,
    fcd_mpa: f64,
    fcd_feld_mpa: f64,
    fyd_mpa: f64,
    pub(crate) maxima: [f64; 4],
    erstriss: Vec<zwang::Wert>,
    spitzen: BTreeMap<String, Spitze>,
    anzahl: usize,
    pub stationen: usize,
    anzahl_elemente: usize,
    nach_art: BTreeMap<String, usize>,
}

#[derive(Clone, Debug, Serialize)]
struct Spitze {
    ausnutzung: f64,
    baryzentrisch: Option<[f64; 3]>,
    eingang: Last,
    rechenwerte: [f64; 8],
    hinweis: String,
}

#[derive(Clone, Debug, Default)]
struct Auswertung {
    schub_ueber: bool,
    rechnung_offen: bool,
    anschluss: [[f64; 2]; 4],
    ungesichert: bool,
    // Pro Fall, Abschnitt und Lage wird der maßgebende Befund behalten.
    offen: BTreeSet<String>,
    fehler: BTreeSet<String>,
    betrag: [f64; 4],
    fehlt: bool,
    werte: Vec<(String, f64, [f64; 8], String)>,
}

impl Auswertung {
    fn wert(&mut self, nahme: impl Into<String>, eta: f64, k: [f64; 8], text: String) {
        let key = nahme.into();
        if eta.is_finite() {
            if let Some(alt) = self.werte.iter_mut().find(|x| x.0 == key) {
                if eta > alt.1 {
                    *alt = (key, eta, k, text);
                }
            } else {
                self.werte.push((key, eta, k, text));
            }
        } else {
            self.offen
                .insert(format!("{key} · Ergebnis außerhalb des Rechenbereichs."));
            self.fehlt = true;
        }
    }
}

#[derive(Default)]
struct Befunde(BTreeMap<String, (usize, String)>);
impl Befunde {
    fn dazu(&mut self, fall: &Last, text: &str) {
        let w = self
            .0
            .entry(text.into())
            .or_insert_with(|| (0, format!("{} · Element {}", fall.fall, fall.element)));
        w.0 += 1;
    }
    fn anfuegen(self, out: &mut Vec<String>) {
        for (t, (n, ort)) in self.0 {
            out.push(if n > 1 {
                format!("{t} · {n} Sätze, zuerst {ort}")
            } else {
                format!("{t} · {ort}")
            });
        }
    }
}

fn dez(x: f64) -> String {
    let s = format!("{x:.4}");
    s.trim_end_matches('0')
        .trim_end_matches('.')
        .replace('.', ",")
}

pub fn rechnen(
    v: &Eingabe,
    dicke_mm: f64,
    land: &str,
    region: &str,
    faelle: &[Last],
) -> R<Ergebnis> {
    auswerten(
        v,
        dicke_mm,
        land,
        region,
        faelle,
        v.teilung_mm.map(Some),
        false,
    )
}

/// Nach der Einteilung liegt die tatsächliche Teilung häufig etwas unter
/// dem Eingabewert. Sie ist für As, Detailgrenzen und den Rissabstand
/// maßgebend. Der bestätigte Entwurf selbst bleibt unverändert.
pub fn rechnen_mit_raster(
    v: &Eingabe,
    dicke_mm: f64,
    land: &str,
    region: &str,
    faelle: &[Last],
    raster_mm: [Option<f64>; 4],
) -> R<Ergebnis> {
    if raster_mm == v.teilung_mm.map(Some) {
        return rechnen(v, dicke_mm, land, region, faelle);
    }
    auswerten(v, dicke_mm, land, region, faelle, raster_mm, false)
}

/// Rechenhilfe für die Suche. Weder Bestätigung setzen noch hierdurch einen
/// exportierbaren Nachweis erzeugen. Jede Auswahl wird erneut geprüft.
pub(crate) fn vorbemessen(
    v: &Eingabe,
    h: f64,
    land: &str,
    region: &str,
    faelle: &[Last],
    raster: [Option<f64>; 4],
) -> R<Ergebnis> {
    if !v.stand.is_empty() {
        return Err("Varianten brauchen einen eigenen, unbestätigten Eingabestand.".into());
    }
    auswerten(v, h, land, region, faelle, raster, true)
}
impl Ergebnis {
    pub(crate) fn massgebend(&self) -> impl Iterator<Item = (&str, f64, &Last)> {
        self.spitzen
            .iter()
            .map(|(k, z)| (k.as_str(), z.ausnutzung, &z.eingang))
    }
}

fn auswerten(
    eingabe: &Eingabe,
    dicke_mm: f64,
    land: &str,
    region: &str,
    faelle: &[Last],
    raster_mm: [Option<f64>; 4],
    vorschau: bool,
) -> R<Ergebnis> {
    let mut q = if vorschau {
        eingabe.daten(dicke_mm, land, region)?
    } else {
        eingabe.querschnitt(dicke_mm, land, region)?
    };
    let mut ausgefuehrt = eingabe.clone();
    let mut vollstaendig = true;
    for (i, schritt) in raster_mm.into_iter().enumerate() {
        let Some(s) = schritt else {
            vollstaendig = false;
            continue;
        };
        let d = eingabe.stab_mm[i];
        if !s.is_finite() || s <= d || s > eingabe.teilung_mm[i] + 1e-6 {
            return Err(format!("{} · Die tatsächliche Teilung muss über dem Durchmesser und höchstens beim eingegebenen Abstand liegen.",LAGEN[i]));
        }
        ausgefuehrt.teilung_mm[i] = s;
        q.a[i] = stahlflaeche(d, s);
        if s - d + 1e-8 < eingabe.min_licht_fuer_mm(d) {
            vollstaendig = false;
        }
    }
    if q.licht + 1e-8 < eingabe.min_licht_mm() {
        vollstaendig = false;
    }
    let v = &ausgefuehrt;
    if faelle.is_empty() || faelle.len() > 300_000 {
        return Err(
            "Für eine Fläche werden 1 bis 300.000 Kombinationen × Elemente verarbeitet.".into(),
        );
    }
    let mut arten = BTreeMap::new();
    let mut bezug = BTreeMap::new();
    let mut elemente = BTreeMap::<usize, BTreeSet<&str>>::new();
    let mut klassen = BTreeMap::<&str, BTreeSet<&str>>::new();
    for f in faelle {
        if f.fall.trim().is_empty()
            || f.fall.trim() != f.fall
            || f.fall.len() > 300
            || f.fall.chars().any(char::is_control)
            || !matches!(
                f.art.as_str(),
                GZT | SELTEN
                    | HAEUFIG
                    | DAUER
                    | "ULS_EQU"
                    | "ULS_GEO"
                    | "ULS_FAT"
                    | "ULS_ACC"
                    | "ULS_SEIS"
            )
        {
            return Err("Name und Bemessungssituation aller Flächenkombinationen prüfen.".into());
        }
        if !f.werte.iter().all(|x| x.is_finite() && x.abs() <= 1e7) {
            return Err(format!(
                "{} · Element {} · Schnittgrößen und Einheiten prüfen.",
                f.fall, f.element
            ));
        }
        if bezug
            .insert(f.fall.as_str(), f.art.as_str())
            .is_some_and(|x| x != f.art)
            || !elemente.entry(f.element).or_default().insert(&f.fall)
        {
            return Err(format!(
                "{} · Element {} · Fall doppelt oder widersprüchlich klassifiziert.",
                f.fall, f.element
            ));
        }
        klassen.entry(&f.art).or_default().insert(&f.fall);
        *arten.entry(f.art.clone()).or_insert(0usize) += 1;
    }
    if !arten.contains_key(GZT) {
        return Err(
            "Mindestens eine STR-Kombination aus dem Grenzzustand der Tragfähigkeit fehlt.".into(),
        );
    }
    let mut out = Ergebnis {
        schub_ueber: false,
        rechnung_offen: !vollstaendig,
        anschluss: Default::default(),
        ungesichert: false,
        schub_lasten: BTreeMap::new(),
        je_element: BTreeMap::new(),
        offen: vec![],
        fehler: vec![],
        ohne_bedarf: BTreeSet::new(),
        eingabe: eingabe.clone(),
        dicke_mm,
        vorhanden: std::array::from_fn(|i| raster_mm[i].map(|_| q.a[i])),
        raster_mm,
        achse_mm: q.achse,
        achsabstand_max_mm: q.s_max,
        licht_mm: q.licht,
        fcd_mpa: q.fcd,
        fcd_feld_mpa: q.fcd_feld,
        fyd_mpa: q.fyd,
        maxima: [0.; 4],
        erstriss: q.rissfaelle.clone(),
        spitzen: BTreeMap::new(),
        anzahl: faelle.len(),
        stationen: 0,
        anzahl_elemente: elemente.len(),
        nach_art: arten,
    };
    v.konstruktion(&q, &mut out);
    for (i, schritt) in raster_mm.iter().enumerate() {
        if schritt.is_none() {
            out.offen.push(format!("{} · Nur eine Achse oder fehlende Teilung. Die Stahlfläche je Meter ist nicht bestimmbar.",LAGEN[i]));
        }
    }
    for art in [GZT, SELTEN, HAEUFIG, DAUER] {
        let Some(faelle) = klassen.get(art) else {
            if art != HAEUFIG || v.haeufig_riss {
                out.rechnung_offen = true;
                out.offen
                    .push(format!("{art} fehlt für die gesamte Fläche."));
            }
            continue;
        };
        let mut n = 0;
        for (&e, vorhanden) in &elemente {
            if !faelle.is_subset(vorhanden) {
                if art == GZT {
                    out.ohne_bedarf.insert(e);
                }
                n += 1;
            }
        }
        if n > 0 {
            out.rechnung_offen = true;
            out.offen.push(format!(
                "{art} · {n} Elemente mit unvollständiger Lastfallabdeckung."
            ));
        }
    }
    if !vollstaendig {
        out.ohne_bedarf.extend(elemente.keys().copied());
        out.offen.push("Flächenrechnung ausgesetzt. Für vier wirksame Lagen die Zahl der Stabachsen und die lichten Abstände prüfen.".into());
        return Ok(out);
    }
    let mut frei = Befunde::default();
    let mut fehler = Befunde::default();
    let mut cache = BTreeMap::new();
    let ortsbezug = faelle.iter().any(|x| x.feld.is_some());
    if ortsbezug {
        out.offen.push("Dreiecksverlauf aus STRUCT · gemeinsame Schnittgrößen in der Mitte, an den Ecken, Kanten und an Extremstellen der Biegekomponenten. Extremstellen nichtlinearer Ausnutzungen und Bereiche mit konzentrierten Kräften gesondert absichern.".into());
    }
    for quelle in faelle {
        let f = quelle;
        if !matches!(f.art.as_str(), GZT | SELTEN | HAEUFIG | DAUER) {
            frei.dazu(f, &format!("{} gesondert untersuchen", f.art));
            continue;
        }
        let mut vor_ort = quelle.clone();
        vor_ort.feld = None;
        let mut bedarf = vec![];
        for (baryzentrisch, werte) in quelle.stationen()? {
            out.stationen += 1;
            if out.stationen > 3_000_000 {
                return Err("Mehr als drei Millionen Prüfstationen auf einer Fläche. Netz und Kombinationen prüfen.".into());
            }
            vor_ort.werte = werte;
            let f = &vor_ort;
            let key = (quelle.art.as_str(), f.werte.map(f64::to_bits));
            // Keine Rundung von Elementkräften. Gleiche Werte und Situationen
            // verwenden dasselbe Ergebnis. Die Herkunft bleibt je Element erhalten.
            if cache.len() >= 1024 {
                cache.clear();
            }
            let a = cache
                .entry(key)
                .or_insert_with(|| nachweise::satz(v, &q, f));
            out.schub_ueber |= a.schub_ueber;
            out.rechnung_offen |= a.rechnung_offen || a.ungesichert || a.fehlt;
            if f.art == GZT {
                if a.fehlt {
                    out.ohne_bedarf.insert(f.element);
                }
                if !v.wand {
                    bedarf.push((!a.fehlt && !a.ungesichert).then_some(a.betrag));
                }
                let h = out.je_element.entry(f.element).or_default();
                out.ungesichert |= a.ungesichert;
                for i in 0..4 {
                    out.anschluss[i].satz(&f.fall, f.element, a.anschluss[i][0], a.anschluss[i][1]);
                    h[i] = h[i].max(a.betrag[i]);
                }
            }
            for t in &a.offen {
                frei.dazu(f, t);
            }
            for t in &a.fehler {
                fehler.dazu(f, t);
            }
            for (key, eta, k, text) in &a.werte {
                if out.spitzen.get(key).is_none_or(|s| s.ausnutzung < *eta) {
                    out.spitzen.insert(
                        key.clone(),
                        Spitze {
                            ausnutzung: *eta,
                            baryzentrisch,
                            eingang: f.clone(),
                            rechenwerte: *k,
                            hinweis: text.clone(),
                        },
                    );
                }
            }
        }
        if !bedarf.is_empty() {
            out.schub_lasten
                .insert((quelle.element, quelle.fall.clone()), bedarf);
        }
    }
    for i in &out.ohne_bedarf {
        out.je_element.remove(i);
    }
    for wert in out.je_element.values() {
        for (m, x) in out.maxima.iter_mut().zip(wert) {
            *m = m.max(*x);
        }
    }
    frei.anfuegen(&mut out.offen);
    fehler.anfuegen(&mut out.fehler);
    Ok(out)
}

fn stahlflaeche(d: f64, s: f64) -> f64 {
    std::f64::consts::PI * d * d * 250. / s
}

#[cfg(test)]
pub fn pruefeingabe(land: &str, wand: bool) -> Eingabe {
    vorgaben::pruefeingabe(land, wand)
}

#[cfg(test)]
mod tests;
