//! Holzträgerdetails am linearen Gebäudemodell. Lasten und Schubbeiwerte
//! werden aus demselben bestätigten Stab wie in der Holzrechnung übernommen.
use crate::{
    fem::{Lauf, Netz},
    holzbau::{
        self,
        detail::{self, Auflager, Basis, Last},
        feld::Segment,
    },
    stabschnitt,
    system::{hash, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

mod ansicht;
mod geometrie;
mod nachweise;
mod schnitt;
mod verstaerkung;
mod zeichnung;
pub use ansicht::Sicht;
#[cfg(test)]
mod pruefung;

const TOL: f64 = 1e-5; // mm
const UMFANG:&str="Lokale Tragfähigkeit gerader Rechteckträger in der x-z-Ebene. Die globale FEM rechnet mit dem Bruttoquerschnitt. Stabilität und Verformung mit Schwächung, örtliche Lasteinleitung, Fertigung, Produktzulassung, Dauerhaftigkeit und Brand separat beurteilen.";
const AT:&str="Österreich · EC5 6.5 mit Projektbeleg. Bei Durchbrüchen und Querzug gelten nur die belegten Projektmodelle. Die nationalen Ergänzungen sind gesondert zu prüfen.";
const DE:&str="DIN EN 1995-1-1, 6.4.2, 6.5 und deutscher NA, NCI zu 6.5, NA.6.7 und NA.6.8.1 bis NA.6.8.4 mit Tabelle NA.12.";

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Eingabe {
    staebe: BTreeMap<String, Stab>,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Stab {
    // Freie, unbelastete Holzenden jenseits der FEM-Achsen.
    ueberstand_mm: [f64; 2],
    ft90_k: f64,
    zugbeleg: String,
    enden: [Option<Kerbe>; 2],
    oeffnungen: Vec<Loch>,
    quer: Vec<Quer>,
    detailbeleg: String,
    kraftpfad: bool,
    bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Kerbe {
    kontakt: String,
    x_mm: f64,
    hef_mm: f64,
    i: f64,
    gegenseite: bool,
    na62: bool,
    kerbfaktor: f64,
    kerbbeleg: String,
    verstaerkung: Verstaerkung,
    projekt: Option<Projekt>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Form {
    #[default]
    Rund,
    Rechteck,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Loch {
    mitte_m: f64,
    form: Form,
    a_mm: f64,
    hd_mm: f64,
    unten_mm: f64,
    radius_mm: f64,
    rund_reduktion: bool,
    ohne_planquerzug: bool,
    verstaerkung: Verstaerkung,
    projekt: Option<Projekt>,
    // Nachweis der Spannungsspitzen über belegte Faktoren auf die Netto-Nennspannungen.
    k_sigma: f64,
    k_tau: f64,
    randbeleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Quer {
    station_m: f64,
    breite_mm: f64,
    he_mm: f64,
    nach_oben: bool,
    kraftbeleg: String,
    verstaerkung: Verstaerkung,
    projekt: Option<Projekt>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
enum Art {
    #[default]
    Keine,
    Klebestab,
    Schraube,
    Platte,
    Extern,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Verstaerkung {
    art: Art,
    produkt: String,
    beleg: String,
    // Innere Reihe über die Trägerbreite, zentrisch. Länge über volle Trägerhöhe.
    n: u32,
    dr_mm: f64,
    /// Bei geripptem Betonstabstahl unterscheidet sich der Nenndurchmesser
    /// vom Außendurchmesser. Ohne Zusatzwert gilt ein metrischer Gewindebolzen.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    betonstahl_dn_mm: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    gleichverteilung_beleg: String,
    loch_mm: f64,
    a1c_mm: f64,
    a2_mm: f64,
    as_mm2: f64,
    stahl_fd: f64,
    wirksam: f64,
    auszug_nd_mm: f64,
    gewindeabzug_mm: f64,
    // Beidseitige geklebte Platten, je Seite gleich groß.
    lr_mm: f64,
    tr_mm: f64,
    h1_mm: f64,
    platte_ft_d: f64,
    // Belegter, ungünstigster Faktor auf den charakteristischen Klebfugenwert.
    kleber_faktor: f64,
    kleber_beleg: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Projekt {
    /// Belegter linearer Grenzansatz Ft = cV |V| + cM |M|, beim Anschluss cV |F|.
    quelle: String,
    cv: f64,
    cm_pro_m: f64,
    rd_kn: f64,
    widerstandsbeleg: String,
    /// Explizite Projektgrenzen für jede Öffnung, keine eingebauten AT-Werte.
    lv_min_mm: f64,
    lz_min_mm: f64,
    la_min_mm: f64,
    gurt_min_mm: f64,
    a_max_mm: f64,
    hd_max_mm: f64,
    r_min_mm: f64,
}

fn beleg(x: &str) -> bool {
    (4..=1600).contains(&x.trim().len())
}
fn gueltig(x: f64) -> bool {
    (0.001..=500000.).contains(&x)
}
fn normwert(x: f64) -> bool {
    (0.001..=5000.).contains(&x)
}
fn zuschlag(x: f64) -> bool {
    (1.0..=10000.).contains(&x)
}
fn um(v: bool, a: &'static str, b: &'static str) -> &'static str {
    if v {
        a
    } else {
        b
    }
}

#[derive(Clone, Debug, Serialize)]
struct Ort {
    x_mm: f64,
    element: usize,
    ufer: &'static str,
    werte: [f64; 6],
}
#[derive(Clone, Debug, Serialize)]
struct Vergleich {
    regel: String,
    einheit: &'static str,
    ed: f64,
    rd: f64,
    eta: f64,
    ort: Ort,
    ansatz: Value,
}
#[derive(Debug, Serialize)]
struct Detail {
    name: String,
    bereich_mm: [f64; 2],
    geometrie: Value,
    vergleich: BTreeMap<String, Vergleich>,
    offen: BTreeSet<String>,
}
impl Detail {
    fn neu(name: String, bereich_mm: [f64; 2], geometrie: Value) -> Self {
        Self {
            name,
            bereich_mm,
            geometrie,
            vergleich: BTreeMap::new(),
            offen: BTreeSet::new(),
        }
    }
    fn offen(&mut self, grund: &str) {
        self.offen.insert(grund.into());
    }
    fn pruefe(
        &mut self,
        name: &str,
        regel: &str,
        einheit: &'static str,
        ed: f64,
        rd: f64,
        ort: &Ort,
        ansatz: Value,
    ) -> R<()> {
        let eta = ed / rd;
        if !(ed.is_finite() && ed >= 0. && rd.is_finite() && rd > 0. && eta.is_finite()) {
            return Err(format!(
                "{} · {name} · Ungültige Beanspruchung oder Tragfähigkeit.",
                self.name
            ));
        }
        if self.vergleich.get(name).is_none_or(|x| eta > x.eta) {
            self.vergleich.insert(
                name.to_string(),
                Vergleich {
                    regel: regel.into(),
                    einheit,
                    ed,
                    rd,
                    eta,
                    ort: ort.clone(),
                    ansatz,
                },
            );
        }
        Ok(())
    }
}
#[derive(Debug, Serialize)]
struct Kombination {
    last: Last,
    ft90_d: Option<f64>,
    details: Vec<Detail>,
}
#[derive(Debug, Serialize)]
struct Ergebnis {
    stand: String,
    basis: Basis,
    kombinationen: Vec<Kombination>,
    maximal: f64,
    massgebend: String,
    offen: BTreeSet<String>,
    ueberschritten: Vec<String>,
}

impl Stab {
    fn schluessel(&self, run: &str, id: &str, b: &Basis) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("ec5-holzdetails-1", run, id, &b.holzstand, v))
    }
}
fn basis(id: &str, holz: &holzbau::Liste, s: &System, run: &str) -> R<Basis> {
    let t = s
        .teile
        .iter()
        .find(|t| t.id == id)
        .ok_or("Träger fehlt im System.")?;
    let v = holz
        .get(id)
        .ok_or("Zuerst den Stab unter Holzbau einrichten.")?;
    detail::grundlage(v, t, s, run)
}

fn rechnen(
    id: &str,
    v: &Stab,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Ergebnis> {
    let b = basis(id, holz, s, run)?;
    let stand = v.schluessel(run, id, &b);
    v.pruefen(&b)?;
    if v.bestaetigt != stand {
        return Err(
            "Holzstand, System oder Details geändert. Detailangaben prüfen und bestätigen.".into(),
        );
    }
    if m.design.is_empty()
        || m.faelle.len() != l.faelle.len()
        || m.iteration.is_some()
        || l.faelle.iter().any(|a| !a.schritte.is_empty())
    {
        return Err(
            "Für die Detailprüfung ist ein vollständiger linearer FEM-Lauf erforderlich.".into(),
        );
    }
    let t = s.teile.iter().find(|t| t.id == id).ok_or("Träger fehlt.")?;
    let ia = m
        .staebe
        .iter()
        .enumerate()
        .filter_map(|(i, a)| (a.4 == id).then_some(i))
        .collect::<Vec<_>>();
    let verteilung = stabschnitt::auswerten(t, m, l, &ia)?;
    let mut felder = BTreeMap::new();
    for k in &verteilung.cases {
        if felder.insert(k.case.as_str(), k).is_some() {
            return Err("Mehrdeutige FEM-Fallbezeichnung.".into());
        }
    }
    let mut ergebnis = Ergebnis {
        stand,
        basis: b,
        kombinationen: vec![],
        maximal: 0.,
        massgebend: String::new(),
        offen: BTreeSet::new(),
        ueberschritten: vec![],
    };
    let b = &ergebnis.basis;
    if s.norm.as_ref().is_some_and(|x| x.probe) {
        ergebnis
            .offen
            .insert("Synthetische Eingaben für Rechenvergleiche. Keine Projektgeltung.".into());
    }
    if !b.de() {
        ergebnis.offen.insert(AT.into());
    }
    if !s.kombinationen.is_empty() {
        ergebnis.offen.insert(
            "Freie Kombinationen außerhalb der klassifizierten Fälle separat beurteilen.".into(),
        );
    }
    let mut faelle = BTreeSet::new();
    for f in &m.design {
        if f.kind != "ULS_STR" {
            if !matches!(f.kind, "SLS_CHAR" | "SLS_FREQ" | "SLS_QP") {
                ergebnis.offen.insert(format!(
                    "{} außerhalb des regulären Holz-STR-Nachweises.",
                    f.kind
                ));
            }
            continue;
        }
        if !faelle.insert(f.case.as_str()) {
            return Err("Mehrdeutige STR-Kombination.".into());
        }
        let ix = m
            .faelle
            .iter()
            .position(|k| k == &f.case)
            .ok_or("Kombination fehlt im FEM-Lauf.")?;
        let feld = felder
            .get(f.case.as_str())
            .ok_or("Schnittgrößen der Kombination fehlen.")?;
        let seg = Segment::aus_fem(feld)?;
        if seg[0].a.abs() * 1000. > TOL
            || (seg[seg.len() - 1].b * 1000. - b.l).abs() > TOL
            || seg
                .windows(2)
                .any(|s| ((s[1].a - s[0].b) * 1000.).abs() > TOL)
        {
            return Err("Unvollständige Schnittfolge entlang der Stabachse.".into());
        }
        let last = detail::kombination(&holz[id], t, f, &seg, m, &l.faelle[ix].lager)?;
        ergebnis.offen.extend(last.brutto_offen.iter().cloned());
        if last.brutto_eta > 1. {
            ergebnis.ueberschritten.push(format!(
                "{} · Bruttostab · {} · η = {:.4}",
                f.case, last.brutto_massgebend, last.brutto_eta
            ));
        }
        let k = nachweise::bemessen(v, b, last, &seg).map_err(|e| format!("{} · {e}", f.case))?;
        for d in &k.details {
            if d.vergleich.is_empty() {
                return Err(format!("{} · Keine auswertbaren Detailprüfungen.", d.name));
            }
            for offen in &d.offen {
                ergebnis.offen.insert(format!("{} · {offen}", d.name));
            }
            for (name, z) in &d.vergleich {
                let titel = format!(
                    "{} · {} · {name} · x = {:.3} m",
                    f.case,
                    d.name,
                    z.ort.x_mm * 0.001
                );
                if z.eta > ergebnis.maximal || ergebnis.massgebend.is_empty() {
                    ergebnis.massgebend = titel.clone();
                    ergebnis.maximal = z.eta;
                }
                if z.eta > 1. {
                    ergebnis
                        .ueberschritten
                        .push(format!("{titel} · η = {:.4}", z.eta));
                }
            }
        }
        ergebnis.kombinationen.push(k);
    }
    if ergebnis.kombinationen.is_empty() {
        return Err("Keine regulären ULS-STR-Kombinationen im Gesamtmodell.".into());
    }
    let start = v.enden.iter().flatten().count() + v.oeffnungen.len();
    for i in 0..v.quer.len() {
        if !ergebnis.kombinationen.iter().any(|k| {
            k.details[start + i].geometrie["Fz_Sprung_kN"]
                .as_f64()
                .is_some_and(|x| x.abs() > 1e-6)
        }) {
            return Err(format!("Queranschluss {} · In keiner Kombination liegt eine Anschlusskraft an dieser Stelle vor.",i+1));
        }
    }
    Ok(ergebnis)
}

pub fn ausgabe(
    v: &Eingabe,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> Value {
    let members = v
        .staebe
        .iter()
        .map(|(id, e)| match rechnen(id, e, holz, s, run, m, l) {
            Ok(z) => json!({"memberId":id,"input":e,"result":z}),
            Err(fehler) => json!({"memberId":id,"input":e,"blocked":fehler}),
        })
        .collect::<Vec<_>>();
    json!({"schema":"kionov.timber-details/1","designApproved":false,"run":run,"members":members,
        "scope":UMFANG,"rules":if s.norm.as_ref().is_some_and(|n|n.country=="DE"){DE}else{AT},
        "units":{"dimensions":"mm","stress":"N/mm²","actions":"N,Vy,Vz [kN], Mt,My,Mz [kNm]","orientation":"A nach B, +z oben, Schnittufer +x, N positiv bei Zug"}})
}

// Eingabekonturen der EC5-Bemessung. Nur das Werkmodell enthält tatsächlich
// abgezogene Bearbeitungsvolumen und erzeugt Fertigungsdaten.
impl Eingabe {
    pub(crate) fn kennungen(&self) -> impl Iterator<Item = &str> {
        self.staebe.keys().map(String::as_str)
    }
    pub(crate) fn detail3d(
        &self,
        t: &crate::system::Körper,
    ) -> Option<R<crate::raum::metall::Bauteile>> {
        let s = self.staebe.get(&t.id)?;
        Some((|| {
            use crate::raum::metall::{Bauteile, Rahmen};
            let r = Rahmen::stab(t, false)?;
            let mut bild = Bauteile::default();
            for (i, h) in s.oeffnungen.iter().enumerate() {
                let [a, b] = h.rand();
                let z = h.unten_mm - t.h * 500.;
                let oben = z + h.hd_mm;
                if a < 0. || b <= a || h.hd_mm <= 0. {
                    bild.hinweise.push(format!("Öffnung {} prüfen", i + 1));
                    continue;
                }
                let p: Vec<_> = if h.form == Form::Rund {
                    (0..32)
                        .map(|j| {
                            let (s, c) = (std::f64::consts::TAU * j as f64 / 32.).sin_cos();
                            [(a + b + (b - a) * c) / 2., (z + oben + h.hd_mm * s) / 2.]
                        })
                        .collect()
                } else {
                    vec![[a, z], [b, z], [b, oben], [a, oben]]
                };
                for (u, v) in p.iter().zip(p.iter().cycle().skip(1)) {
                    for y in [-t.b * 500., t.b * 500.] {
                        let punkt = |p: &[f64; 2]| r.ort([p[0], y, p[1]]);
                        bild.naehte.push((
                            format!(
                                "Öffnung {} · EC5-Bemessungskontur · {:.0} × {:.0} mm",
                                i + 1,
                                b - a,
                                h.hd_mm
                            ),
                            punkt(u),
                            punkt(v),
                            0.,
                        ))
                    }
                }
            }
            Ok(bild)
        })())
    }
}
