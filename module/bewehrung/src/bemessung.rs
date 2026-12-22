//! Querschnittsnachweise der ersten EC2-Generation. Kräfte intern N, Längen mm.
use crate::{
    fach::{Feld, Layout, Vorgabe},
    norm::Bericht,
    planblatt::Blatt,
    rechenlauf::Lauf,
    schnittkraft::dez,
};
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};
mod dauerhaft;
mod lager;
pub(crate) use dauerhaft::deckungsbericht;
mod langzeit;
mod zwang;
pub(crate) use langzeit::diagramm;
mod schnitt;
pub(crate) use schnitt::wechselspannung;
type R<T> = Result<T, String>;
const ART: [&str; 9] = [
    "ULS_STR", "ULS_EQU", "ULS_GEO", "ULS_FAT", "ULS_ACC", "ULS_SEIS", "SLS_CHAR", "SLS_FREQ",
    "SLS_QP",
];

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Basis {
    schema: String,
    pub country: String,
    pub region: String,
    pub generation: u8,
    pub basis: String,
    run: String,
    combinations: Vec<Kombi>,
}
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(deny_unknown_fields)]
struct Kombi {
    case: String,
    kind: String,
    leading: Option<String>,
    factors: BTreeMap<String, f64>,
}
impl Basis {
    pub fn pruefen(&self, l: &Lauf) -> R<()> {
        if self.schema != "kionov.design-basis/1"
            || !matches!(self.country.as_str(), "AT" | "DE")
            || self.region.trim().is_empty()
            || self.basis.trim().is_empty()
            || !matches!(self.generation, 1 | 2)
            || self.run != l.run
        {
            return Err("STRUCT · Land, Region, Ausgabe, Generation oder Rechenlauf der Kombinationen prüfen.".into());
        }
        let namen: BTreeSet<_> = self.combinations.iter().map(|k| &k.case).collect();
        if namen.len() != self.combinations.len() {
            return Err("Doppelte STRUCT-Kombination.".into());
        }
        for k in &self.combinations {
            if !ART.contains(&k.kind.as_str())
                || !l.faelle.contains_key(&k.case)
                || k.factors.is_empty()
                || k.leading
                    .as_ref()
                    .is_some_and(|s| !k.factors.contains_key(s))
                || k.factors
                    .iter()
                    .any(|(s, v)| !l.faelle.contains_key(s) || namen.contains(s) || !v.is_finite())
            {
                return Err(format!(
                    "STRUCT · {} · Kombination, Basisfälle oder Faktoren unvollständig.",
                    k.case
                ));
            }
            if l.analyse == "linear" {
                for (i, e) in &l.faelle[&k.case] {
                    for (j, &ist) in e.iter().enumerate() {
                        let mut soll = 0.;
                        for (name, faktor) in &k.factors {
                            soll += faktor
                                * l.faelle[name].get(i).ok_or("Element fehlt im Basisfall.")?[j];
                        }
                        if !soll.is_finite() || (soll - ist).abs() > 1e-6 + 1e-8 * soll.abs() {
                            return Err(format!("STRUCT · {} · Element {i} · Endkräfte widersprechen den Kombinationsfaktoren.",k.case));
                        }
                    }
                }
            }
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub aktiv: bool,
    generation: String,
    bezug: String,
    beleg: String,
    abschnitt: String,
    stoff: BTreeMap<String, String>,
    wahl: BTreeMap<String, String>,
    manuell: Vec<Last>,
    alt: String,
    verformung: Vec<Biegung>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zeit: Option<langzeit::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    haftung: Option<langzeit::Haftung>,
    #[serde(skip_serializing_if = "Option::is_none")]
    zwang: Option<zwang::Plan>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ermuedung: Option<crate::ermuedung::Plan>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    deckung: Option<crate::deckung::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stossbereich: Option<crate::stossbereich::Eingabe>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    schubfuge: Option<crate::schubfuge::Eingabe>,
    anschluss: String,
    lager: [lager::Ende; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Last {
    name: String,
    art: String,
    stelle: String,
    seite: String,
    kraft: [String; 6],
    quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Biegung {
    fall: String,
    feld: String,
    beleg: String,
    werte: [String; 6],
}
pub(crate) struct Satz {
    pub(crate) name: String,
    pub(crate) art: String,
    pub(crate) x: f64,
    pub(crate) seite: String,
    pub(crate) k: [f64; 6],
}
impl Satz {
    pub(crate) fn text(&self) -> String {
        format!(
            "{} · {} · {} mm {} · {} [kN, kNm]",
            self.art,
            self.name,
            dez(self.x),
            self.seite,
            crate::schnittkraft::vektor(&self.k)
        )
    }
}
const GRUPPEN: &[(&str, &[(&str, &str)])] = &[
    (
        "3.1 / 3.2 · Normalbeton und Stahl · MPa",
        &[
            ("fck", "fck"),
            ("fctm", "fctm"),
            ("ec", "Ecm"),
            ("acc", "αcc"),
            ("gc", "γc"),
            ("fyk", "fyk"),
            ("es", "Es"),
            ("gs", "γs"),
            ("eps", "Stahldehnung Rechengrenze ‰"),
        ],
    ),
    (
        "6.1 / 9.2.1 · Biegung",
        &[
            ("amin", "As,min Zug je Biegeseite mm²"),
            ("amax", "As,max gesamt mm²"),
        ],
    ),
    (
        "6.2 / 9.2.2 · Senkrechte Bügel",
        &[
            ("z", "Hebelarm z mm"),
            ("cot", "cot θ"),
            ("cotmin", "cot θ min"),
            ("cotmax", "cot θ max"),
            ("nu", "ν1"),
            ("acw", "αcw"),
            ("rho", "ρw,min dimensionslos"),
            ("sl", "Längsabstand max mm"),
            ("st", "Querabstand max mm"),
        ],
    ),
    (
        "6.1 / 6.2 · Zweiachsige oder unsymmetrische Lage",
        &[
            ("zy", "Hebelarm für Vy mm"),
            ("aminy", "As,min für Mz mm²"),
            ("sly", "Teilung für Vy max mm"),
            ("sty", "Querabstand für Vy max mm"),
        ],
    ),
    (
        "6.3 / 9.2.3 · Nur bei Torsion",
        &[
            ("te", "tef mm"),
            ("nut", "ν Torsion"),
            ("ts", "Bügelteilung max mm"),
            ("tl", "Längsstababstand max mm"),
        ],
    ),
    (
        "7.2 · Spannungsgrenzen MPa",
        &[
            ("sc", "Beton charakteristisch"),
            ("ss", "Stahl charakteristisch"),
            ("sq", "Beton quasi-ständig"),
        ],
    ),
    (
        "7.3 · Abgeschlossenes Rissbild",
        &[
            ("fct", "fct,eff MPa"),
            ("kt", "kt"),
            ("k3", "k3"),
            ("k124", "k1 · k2 · k4"),
            ("wk", "wmax mm"),
            ("rissmin", "As,min aus Zwang mm²"),
            ("sr", "Zulässiger Stababstand für (7.11) mm"),
        ],
    ),
];
pub(crate) fn zahl(s: &str) -> R<f64> {
    s.trim()
        .replace(',', ".")
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && v.abs() < 1e10)
        .ok_or_else(|| format!("Zahl fehlt oder ungültig ›{s}‹"))
}
pub(crate) fn zeile(ui: &mut egui::Ui, t: &str, s: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t);
        ui.add(
            egui::TextEdit::singleline(s)
                .desired_width(200.)
                .char_limit(512)
                .hint_text("offen"),
        );
    });
}
pub(crate) fn auswahl(
    ui: &mut egui::Ui,
    id: impl std::hash::Hash,
    s: &mut String,
    optionen: &[&str],
) {
    egui::ComboBox::from_id_salt(id)
        .selected_text(if s.is_empty() {
            "Auswählen"
        } else {
            s.as_str()
        })
        .show_ui(ui, |ui| {
            for &o in optionen {
                ui.selectable_value(s, o.into(), o);
            }
        });
}
impl Eingabe {
    fn kontext(bl: &Blatt, f: &Feld) -> String {
        serde_json::to_string(&(
            &bl.land,
            &bl.bundesland,
            &bl.grundlage,
            &bl.beton,
            &bl.exposition,
            &f.quelle.plan.axis_mm,
            &f.quelle.plan.section_mm,
            &f.quelle.plan.member_id,
            &f.quelle.request.revision_id,
            f.lauf.as_ref().map(|l| &l.dateihash),
        ))
        .unwrap()
    }
    pub(crate) fn auflagerlinie(&self, i: usize) -> Option<f64> {
        let a = &self.lager[i];
        a.aktiv
            .then(|| a.daten.get("laenge").and_then(|v| zahl(v).ok()))
            .flatten()
    }
    pub fn ui(&mut self, ui: &mut egui::Ui, bl: &Blatt, f: &Feld) {
        ui.checkbox(
            &mut self.aktiv,
            format!("Querschnitt berechnen · {} · {}", bl.land, bl.bundesland),
        );
        if !self.aktiv {
            return;
        }
        ui.label("Gerader Vollrechteckträger ohne Vorspannung. Eingaben aus der Projektstatik. Land und Ausgaben im Planblatt festlegen.");
        ui.horizontal_wrapped(|ui| {
            ui.label("EC2-Generation");
            auswahl(ui, "generation", &mut self.generation, &["1", "2"]);
        });
        zeile(ui, "EC2 + NA · Ausgaben", &mut self.beleg);
        zeile(
            ui,
            "Parameterquelle · Abschnitte und Stand",
            &mut self.abschnitt,
        );
        zeile(
            ui,
            "Nachweis Druckgurt, Verankerung und Bügelschluss",
            &mut self.anschluss,
        );
        for &(gruppe, werte) in GRUPPEN {
            ui.collapsing(gruppe, |ui| {
                for &(key, label) in werte {
                    if key == "rissmin" && self.zwang.is_some() {
                        continue;
                    }
                    zeile(ui, label, self.stoff.entry(key.into()).or_default())
                }
            });
        }
        if ui.button("STRUCT-Fallwahl zurücksetzen").clicked() {
            self.wahl.clear()
        }
        if let Some(l) = &f.lauf {
            ui.label(l.text());
            if let Some(b) = &l.design {
                ui.label(format!(
                    "{} · {} · Generation {} · {}",
                    b.country, b.region, b.generation, b.basis
                ));
                for k in &b.combinations {
                    ui.label(k.text());
                    if matches!(
                        k.kind.as_str(),
                        "ULS_STR" | "SLS_CHAR" | "SLS_QP" | "SLS_FREQ" | "ULS_FAT"
                    ) {
                        auswahl(
                            ui,
                            ("k", &k.case),
                            self.wahl.entry(k.case.clone()).or_default(),
                            &["Alle Stationen", "Auslassen"],
                        );
                    }
                }
            } else {
                zeile(ui, "Altbericht · Beleg der Einstufung", &mut self.alt);
                for k in l.faelle.keys() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(k);
                        auswahl(
                            ui,
                            ("alt", k),
                            self.wahl.entry(k.clone()).or_default(),
                            &[
                                "Auslassen",
                                "ULS_STR",
                                "SLS_CHAR",
                                "SLS_FREQ",
                                "SLS_QP",
                                "ULS_FAT",
                            ],
                        );
                    });
                }
            }
        }
        ui.label("Manuelle Kombinationen bereits gewichtet. Station ab A in mm, N Zug positiv, My positiv zieht oben. Alle sechs Komponenten lokal am linken Stabteil.");
        let mut weg = None;
        for (i, m) in self.manuell.iter_mut().enumerate() {
            ui.push_id(("manuell", i), |ui| {
                zeile(ui, "Fall", &mut m.name);
                auswahl(
                    ui,
                    "art",
                    &mut m.art,
                    &["ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP", "ULS_FAT"],
                );
                zeile(ui, "Station mm", &mut m.stelle);
                auswahl(ui, "seite", &mut m.seite, &["innen", "links", "rechts"]);
                for (label, k) in ["N kN", "Vy kN", "Vz kN", "Mt kNm", "My kNm", "Mz kNm"]
                    .into_iter()
                    .zip(&mut m.kraft)
                {
                    zeile(ui, label, k)
                }
                zeile(ui, "Quelle und Kombination", &mut m.quelle);
                if ui.button("Einwirkung entfernen").clicked() {
                    weg = Some(i)
                }
            });
        }
        if let Some(i) = weg {
            self.manuell.remove(i);
        }
        if ui.button("+ Manuelle Einwirkung").clicked() {
            self.manuell.push(Last::default())
        }
        dauerhaft::eingabe(ui, self, bl, f);
        ui.collapsing("6.2.5 · Schubfuge zwischen Betonierabschnitten", |ui| {
            crate::schubfuge::zeigen(ui, &mut self.schubfuge, bl, f)
        });
        ui.collapsing("8.7 · Übergreifungsstöße und Querbewehrung", |ui| {
            crate::stossbereich::zeigen(ui, &mut self.stossbereich, bl, f)
        });
        langzeit::dialog(self, ui, f, bl);
        zwang::dialog(self, ui, f, bl);
        ui.collapsing("6.8 · Ermüdung und Lastkollektive", |ui| {
            let daten = self.saetze(bl, f, &mut Bericht::default());
            let mut plan = self.ermuedung.take();
            crate::ermuedung::dialog(ui, &mut plan, daten.as_deref(), self, f, bl);
            self.ermuedung = plan;
        });
        ui.collapsing("7.4.3 · Externe Verformungswerte zum Vergleich", |ui| {
            let mut weg = None;
            for (i, m) in self.verformung.iter_mut().enumerate() {
                ui.push_id(("w", i), |ui| {
                    zeile(ui, "SLS_QP-Fall", &mut m.fall);
                    zeile(ui, "Feld und Stelle", &mut m.feld);
                    zeile(ui, "Quelle inkl. Kriechen und Schwinden", &mut m.beleg);
                    for (label, k) in ["w I mm", "w II mm", "Mcr kNm", "|M| kNm", "β", "Grenze mm"]
                        .into_iter()
                        .zip(&mut m.werte)
                    {
                        zeile(ui, label, k)
                    }
                    if ui.button("Feld entfernen").clicked() {
                        weg = Some(i)
                    }
                });
            }
            if let Some(i) = weg {
                self.verformung.remove(i);
            }
            if ui.button("+ Verformung").clicked() {
                self.verformung.push(Biegung::default())
            }
        });
        lager::ui(ui, &mut self.lager);
        if self.bezug != Self::kontext(bl, f) {
            ui.label("Projektbezug prüfen. Alte Einstufungen und Kombinationen vor der Zuordnung kontrollieren.");
            if ui.button("Eingaben diesem Stand zuordnen").clicked() {
                self.bezug = Self::kontext(bl, f)
            }
        }
    }
}
impl Kombi {
    fn text(&self) -> String {
        format!(
            "{} · {} · führend {} · {}",
            self.case,
            self.kind,
            self.leading.as_deref().unwrap_or("keine"),
            self.factors
                .iter()
                .map(|(k, x)| format!("{} × {k}", dez(*x)))
                .collect::<Vec<_>>()
                .join(" + ")
        )
    }
}

#[derive(Default)]
struct Werte {
    max: BTreeMap<&'static str, (f64, String)>,
    offen: BTreeSet<String>,
    fehler: BTreeSet<String>,
}
impl Werte {
    fn test(&mut self, art: &'static str, s: &Satz, eta: f64, weg: String) {
        if !eta.is_finite() || eta < 0. {
            self.fehler
                .insert(format!("{art} · nicht auswertbar · {}", s.text()));
            return;
        }
        if self.max.get(art).is_none_or(|(e, _)| eta > *e) {
            self.max.insert(art, (eta, format!("{} · {weg}", s.text())));
        }
    }
    fn ende(self, b: &mut Bericht) {
        for (a, (e, t)) in self.max {
            let line = format!("EC2 · {a} · maßgebend η {} · {t}", dez(e));
            if e > 1. + 1e-9 {
                b.fehler(format!("Grenze überschritten · {line}"))
            } else {
                b.notiz(line)
            }
        }
        b.offen.extend(self.offen);
        b.fehler.extend(self.fehler);
    }
}
impl Eingabe {
    pub(crate) fn n(&self, key: &str) -> R<f64> {
        let x = self
            .stoff
            .get(key)
            .and_then(|s| zahl(s).ok())
            .filter(|x| *x > 0. || key == "k3" && *x == 0.);
        x.ok_or_else(|| format!("EC2 · Projektparameter {key} fehlt oder ist unzulässig"))
    }
    fn saetze(&self, bl: &Blatt, f: &Feld, b: &mut Bericht) -> R<Vec<Satz>> {
        let mut out = vec![];
        if let Some(l) = &f.lauf {
            l.validieren()?;
            if let Some(d) = &l.design {
                if d.country != bl.land
                    || d.region.trim() != bl.bundesland.trim()
                    || d.generation.to_string() != self.generation
                {
                    return Err("EC2 · Land, Region oder Generation widersprechen STRUCT.".into());
                }
                b.notiz(format!(
                    "EC2 · STRUCT · {} · {} · {} · {}",
                    d.country, d.region, d.basis, d.run
                ));
                for k in &d.combinations {
                    b.notiz(format!(
                        "EC2 · {} · {}",
                        k.text(),
                        self.wahl
                            .get(&k.case)
                            .map_or("nicht gewählt", String::as_str)
                    ));
                }
            }
            for (name, wahl) in &self.wahl {
                if wahl == "Auslassen" || wahl.is_empty() {
                    continue;
                }
                let art = if let Some(d) = &l.design {
                    let k = d
                        .combinations
                        .iter()
                        .find(|k| &k.case == name)
                        .ok_or("EC2 · Veraltete Fallwahl. Eingaben zurücksetzen.")?;
                    if wahl != "Alle Stationen" {
                        return Err("EC2 · Kombination erneut wählen.".into());
                    }
                    k.kind.clone()
                } else {
                    if self.alt.trim().is_empty() {
                        return Err("Altbericht · Beleg der manuellen Einstufung fehlt.".into());
                    }
                    b.notiz(format!(
                        "EC2 · Manuelle Einstufung {name} als {wahl} · {}",
                        self.alt
                    ));
                    wahl.clone()
                };
                let fall=l.schnitte.as_ref().and_then(|d|d.cases.iter().find(|k|&k.case==name)).ok_or("Keine STRUCT-Stationen zum Fall. Manuelle Sätze eingeben oder Auswahl lösen.")?;
                for r in &fall.samples {
                    out.push(Satz {
                        name: name.clone(),
                        art: art.clone(),
                        x: r.x_m * 1000.,
                        seite: format!("{} E{}", r.seite(), r.element_index),
                        k: r.values,
                    });
                }
            }
        }
        for m in &self.manuell {
            if m.name.trim().is_empty()
                || m.quelle.trim().is_empty()
                || !matches!(m.seite.as_str(), "innen" | "links" | "rechts")
            {
                return Err("Manuelle Kombination · Name, Seite und Beleg angeben.".into());
            }
            let mut k = [0.; 6];
            for (v, t) in k.iter_mut().zip(&m.kraft) {
                *v = zahl(t)?;
            }
            let x = zahl(&m.stelle)?;
            let len = f.quelle.laenge() as f64;
            if x < 0. || x > len || x == 0. && m.seite != "rechts" || x == len && m.seite != "links"
            {
                return Err("Station oder Schnittseite außerhalb des Trägers.".into());
            }
            if out.iter().any(|s| {
                s.name == m.name && (s.art != m.art || s.seite == m.seite && (s.x - x).abs() < 1e-6)
            }) || f
                .lauf
                .as_ref()
                .is_some_and(|l| l.faelle.contains_key(&m.name))
            {
                return Err("Fallkennung oder manuelle Station nicht eindeutig.".into());
            }
            let s = Satz {
                name: m.name.clone(),
                x,
                k,
                art: m.art.clone(),
                seite: m.seite.clone(),
            };
            b.notiz(format!("EC2 · Manuell · {} · {}", s.text(), m.quelle));
            out.push(s)
        }
        if out.iter().any(|s| {
            !matches!(
                s.art.as_str(),
                "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP" | "ULS_FAT"
            )
        }) {
            return Err("Unzulässige Kombination für den Querschnitt.".into());
        }
        Ok(out)
    }
    pub fn pruefen(&self, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout, b: &mut Bericht) {
        // Beim Zeichnen wiederholt egui unveränderte Frames. Nur identische
        // vollständige Fachstände dürfen denselben Bericht verwenden.
        thread_local! {static CACHE:std::cell::RefCell<Option<(Vec<u8>,Bericht)>>=const{std::cell::RefCell::new(None)};}
        let Ok(key) = serde_json::to_vec(&(bl, f, v, self)) else {
            b.fehler("EC2 · nicht speicherbare Eingabe".into());
            return;
        };
        CACHE.with_borrow_mut(|cache| {
            if cache.as_ref().is_none_or(|(old, _)| old != &key) {
                let mut teil = Bericht::default();
                self.rechnen(bl, f, v, z, &mut teil);
                if self.aktiv{
                    if let Some(vorgabe)=&self.schubfuge{
                        crate::schubfuge::pruefen(vorgabe,bl,f,v,z,&mut teil);
                    }
                    if let Some(q)=&self.stossbereich{
                        crate::stossbereich::pruefen(q,bl,f,v,z,&mut teil);
                    }else if f.laengs.as_ref().is_some_and(|x|!x.stoesse.is_empty()){
                        teil.fehlt("EC2 · Stoßanteil und Querbewehrung nach 8.7 gesondert untersuchen.");
                    }
                }
                if self.aktiv { dauerhaft::pruefen(self,bl,f,v,z,&mut teil); }
                for (i,p) in self.lager.iter().enumerate(){
 if self.aktiv&&p.aktiv{
 let id=["A","B"][i];
 if !teil.vergleich.iter().any(|t|t.starts_with(&format!("EC2 · {id} · 8.4 Endanker"))){
 teil.fehler(format!("Endlager {id} · Verankerung und Lastpfad nicht vollständig nachgewiesen. Eingaben und Rechenstand prüfen."));
 }
 }
 }
                if self.aktiv{
 if self.ermuedung.is_some()&&!teil.vergleich.iter().any(|t|t.starts_with("EC2 · 6.8 · Stand ")){teil.fehler("EC2 · Ermüdungsprüfung unvollständig. Kollektive und Grundlagen prüfen.".into())}
 if self.zwang.is_some()&&!teil.vergleich.iter().any(|t|t.starts_with("EC2 · 7.3.2 · Stand ")){teil.fehler("EC2 · Erstrissnachweis unvollständig. Eingaben und Stand prüfen.".into())}
 if self.zeit.is_some()&&!teil.vergleich.iter().any(|t|t.starts_with("EC2 · 7.4.3 · Verlauf")){teil.fehler("EC2 · Langzeitrechnung unvollständig. Eingaben und Stand prüfen.".into())}
 if self.haftung.is_some()&&!teil.vergleich.iter().any(|t|t.starts_with("EC2 · 8.4.2 ·")){teil.fehler("EC2 · Verbundprüfung unvollständig.".into())}
 }
                *cache = Some((key, teil));
            }
            if let Some((_, teil)) = cache {
                b.vergleich.extend(teil.vergleich.iter().cloned());
                b.offen.extend(teil.offen.iter().cloned());
                b.fehler.extend(teil.fehler.iter().cloned());
            }
        })
    }
    fn rechnen(&self, bl: &Blatt, f: &Feld, v: &Vorgabe, z: &Layout, b: &mut Bericht) {
        if !self.aktiv {
            return;
        }
        b.notiz(format!(
            "EC2 · {} · {} · Gen. {} · {} · {} · {} · {}",
            bl.land,
            bl.bundesland,
            self.generation,
            self.beleg,
            self.abschnitt,
            self.anschluss,
            bl.grundlage
        ));
        if let Some(basis) = f.lauf.as_ref().and_then(|l| l.design.as_ref()) {
            if basis.country != bl.land
                || basis.region.trim() != bl.bundesland.trim()
                || basis.generation.to_string() != self.generation
            {
                b.fehler("EC2 · STRUCT-Land, Region oder Generation weicht vom Planblatt ab. Zuordnung korrigieren.".into());
                return;
            }
        }
        if self.lager.iter().any(|a| a.aktiv)
            && (self.bezug != Self::kontext(bl, f) || self.generation != "1")
        {
            b.fehler("Endlager · EC2-Grundlage oder aktuelle Zuordnung fehlt.".into());
            return;
        }
        if self.bezug != Self::kontext(bl, f)
            || self.generation != "1"
            || !matches!(bl.land.as_str(), "DE" | "AT")
            || [
                &bl.bundesland,
                &bl.grundlage,
                &bl.beton,
                &self.beleg,
                &self.abschnitt,
            ]
            .iter()
            .any(|x| x.trim().is_empty())
        {
            b.fehlt("EC2 · Zuordnung, Bundesland, Beton, Ausgabe und Quellenabschnitte prüfen. Berechnung nur für Generation 1.");
            return;
        }
        if !f.quelle.plan.sections_mm.is_empty() {
            b.fehlt("EC2 · Wechselquerschnitt separat bemessen");
            return;
        }
        for &(g, keys) in GRUPPEN {
            let werte = keys
                .iter()
                .filter_map(|(k, l)| {
                    if *k == "rissmin" && self.zwang.is_some() {
                        return None;
                    }
                    self.stoff
                        .get(*k)
                        .filter(|s| !s.trim().is_empty())
                        .map(|s| format!("{l} {s}"))
                })
                .collect::<Vec<_>>();
            if !werte.is_empty() {
                b.notiz(format!("EC2 · {g} · {}", werte.join(" · ")))
            }
        }
        if let Some(d) = f.lauf.as_ref().and_then(|l| l.design.as_ref()) {
            for k in &d.combinations {
                if matches!(
                    k.kind.as_str(),
                    "ULS_STR" | "SLS_CHAR" | "SLS_QP" | "SLS_FREQ"
                ) && !self
                    .wahl
                    .get(&k.case)
                    .is_some_and(|s| s == "Alle Stationen")
                {
                    b.fehlt(&format!("EC2 · {} nicht berücksichtigt", k.case))
                }
            }
        }
        for &(g, keys) in GRUPPEN {
            if g.starts_with("6.3") || g.contains("Zweiachsige") {
                continue;
            }
            for &(key, label) in keys {
                if key == "rissmin" && self.zwang.is_some() {
                    continue;
                }
                if self.n(key).is_err() {
                    b.fehlt(&format!("EC2 · {g} · {label} eingeben"))
                }
            }
        }
        if let Some(fc) = bl
            .beton
            .trim()
            .strip_prefix('C')
            .and_then(|t| t.split('/').next())
            .and_then(|t| zahl(t).ok())
        {
            if self.n("fck").is_ok_and(|v| v != fc) {
                b.fehler("EC2 · fck widerspricht der Betonklasse im Planblatt".into());
                return;
            }
        }
        let mut saetze = match self.saetze(bl, f, b) {
            Ok(x) => x,
            Err(e) => {
                b.fehler(e);
                return;
            }
        };
        let fat = saetze.iter().any(|s| s.art == "ULS_FAT");
        if self.ermuedung.is_none() && fat {
            b.fehlt("EC2 · ULS_FAT ausgewählt, Lastwechsel und Ermüdungsprüfung fehlen");
        }
        let zyklisch: Vec<_> = saetze
            .iter()
            .filter(|s| matches!(s.art.as_str(), "ULS_FAT" | "SLS_FREQ"))
            .collect();
        let ermuedung = if let Some(p) = &self.ermuedung {
            let mut ohne = self.clone();
            ohne.ermuedung = None;
            Some(p.rechnen(&ohne, bl, f, v, z, &zyklisch, b))
        } else {
            None
        };
        if let Some(Err(m)) = ermuedung {
            b.fehler(format!("EC2 · 6.8 · {m}"));
        }
        saetze.retain(|s| s.art != "ULS_FAT");
        for (i, key) in [(2, "Vz"), (3, "Mt"), (4, "My")] {
            if let Some(s) = saetze
                .iter()
                .filter(|s| s.art == "ULS_STR")
                .max_by(|a, b| a.k[i].abs().total_cmp(&b.k[i].abs()))
                .filter(|s| s.k[i].abs() > 1e-9)
            {
                b.notiz(format!("EC2 · max |{key}| der gewählten STR-Stationen einschließlich Randbereichen · {}",s.text()));
            }
        }
        for art in ["ULS_STR", "SLS_CHAR", "SLS_QP"] {
            let n = saetze.iter().filter(|s| s.art == art).count();
            if n == 0 {
                b.fehlt(&format!("EC2 · {art} fehlt"))
            } else {
                b.notiz(format!(
                    "EC2 · {art} · {n} gelieferte oder manuelle Schnitte"
                ))
            }
        }
        if self.anschluss.trim().is_empty() {
            b.fehlt("EC2 · Druckgurt, Verankerung und Bügelschluss belegen")
        }
        b.fehlt(&format!("EC2 · Vollständigkeit von Lastfällen, Zwischenstationen, Auflager- und Diskontinuitätsbereichen fachlich prüfen{}",if self.zwang.is_none(){zwang::ALT}else{""}));
        let mut w = Werte::default();
        if self.verformung.is_empty() && self.zeit.is_none() {
            b.fehlt("EC2 · Verformung und Langzeitwirkung")
        }
        for m in &self.verformung {
            match m.berechnen(&saetze) {
                Ok((e, t)) => {
                    if e > 1. {
                        b.fehler(t)
                    } else {
                        b.notiz(t)
                    }
                }
                Err(e) => b.fehlt(&e),
            }
        }
        if bl.land == "DE"
            && (self.n("kt").is_ok_and(|v| (v - 0.4).abs() > 1e-7)
                || matches!((self.n("fct"),self.n("fctm")),(Ok(a),Ok(b)) if a>b+1e-6))
        {
            b.fehler("DE · 7.3.4 · Regelansatz kt = 0,4 und Zugfestigkeit ohne 3-MPa-Mindestwert prüfen. Sonderansatz separat belegen.".into());
            return;
        }
        if bl.land == "DE"
            && saetze
                .iter()
                .any(|s| matches!(s.art.as_str(), "SLS_FREQ" | "SLS_QP"))
            && (self.n("k3").is_ok_and(|v| v != 0.)
                || self.n("k124").is_ok_and(|v| (v - 1. / 3.6).abs() > 1e-6))
        {
            b.fehler("DE · Parameter für (7.11) nach NA 7.3.4 (3) prüfen".into());
            return;
        }
        let Some(detail) = &f.laengs else {
            b.fehlt("EC2 · Längsstäbe mit wirksamen Abschnitten erforderlich");
            return;
        };
        let l = detail.bilanz(&f.quelle);
        if !l.fehler.is_empty() {
            b.fehlt("EC2 · Längsstäbe zuerst prüfen");
            return;
        }
        if let Ok(fc) = self.n("fck") {
            if let (Ok(gc), Ok(gs), Ok(acc), Ok(fy)) =
                (self.n("gc"), self.n("gs"), self.n("acc"), self.n("fyk"))
            {
                b.notiz(format!("EC2 · Normalbeton · fcd = αcc × fck / γc = {} MPa · fyd = fyk / γs = {} MPa · Parabel-Rechteck 2 / 3,5 ‰ · Stahl horizontal · Zustand II ohne Betonzug",dez(acc*fc/gc),dez(fy/gs)));
            }
        }
        if let Some(p) = &self.zwang {
            if let Err(m) = p.pruefen(self, bl, f, &l, b) {
                b.fehler(format!("EC2 · 7.3.2 · {m}"))
            }
        }
        if let Some(h) = &self.haftung {
            if let Err(msg) = h.pruefen(self, bl, f, &l, b) {
                b.fehler(format!("EC2 · Verbund · {msg}"))
            }
        }
        if let Some(t) = &self.zeit {
            if let Err(msg) = t.rechnen(self, bl, f, &l, &saetze, b) {
                b.fehler(format!("EC2 · Langzeit · {msg}"))
            }
        }
        let saetze = lager::kritisch(self, f, v, z, &l, saetze, b, &mut w, bl);
        for s in &saetze {
            if let Err(e) = schnitt::station(self, bl, f, v, z, &l, s, &mut w) {
                if e.contains("Gleichgewicht") || e.contains("aufgebraucht") {
                    w.fehler.insert(format!("EC2 · {} · {e}", s.text()));
                } else {
                    w.offen.insert(format!("EC2 · {} · {e}", s.text()));
                }
            }
        }
        w.ende(b)
    }
}
impl Biegung {
    fn berechnen(&self, saetze: &[Satz]) -> R<(f64, String)> {
        if !saetze
            .iter()
            .any(|s| s.name == self.fall && s.art == "SLS_QP")
            || self.feld.trim().is_empty()
            || self.beleg.trim().is_empty()
        {
            return Err(
                "7.4.3 · Zugehörige quasi-ständige Kombination, Feld und Beleg angeben".into(),
            );
        }
        let mut v = [0.; 6];
        for (x, t) in v.iter_mut().zip(&self.werte) {
            *x = zahl(t)?
        }
        let [a, b, r, m, beta, limit] = v;
        if r <= 0.
            || m < 0.
            || beta <= 0.
            || beta > 1.
            || limit <= 0.
            || a * b < 0.
            || b.abs() < a.abs()
        {
            return Err("7.4.3 · Verformungen I/II, Rissmoment, β und Grenze prüfen".into());
        }
        let z = if m <= r {
            0.
        } else {
            1. - beta * (r / m).powi(2)
        };
        let ist = a + z * (b - a);
        Ok((ist.abs()/limit,format!("EC2 · 7.4.3 · {} · {} · {} · wI {} mm · wII {} mm · Mcr {} / M {} kNm · β {} · ζ {} · w {} mm · Grenze {} mm",self.fall,self.feld,self.beleg,dez(a),dez(b),dez(r),dez(m),dez(beta),dez(z),dez(ist),dez(limit))))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ausgabe, entwurf, plan::Plan, projekt::Formular};
    fn profil(bl: &Blatt, f: &Feld) -> Eingabe {
        let mut e=Eingabe{aktiv:true,generation:"1".into(),bezug:Eingabe::kontext(bl,f),
 beleg:if bl.land=="DE"{"DIN EN 1992-1-1:2011-01 + NA:2013-04 · Test"}else{"ÖNORM EN 1992-1-1 · Gen. 1 + B 1992-1-1:2018-01-01 · Test"}.into(),
 abschnitt:"Synthetische Prüfannahmen V1 · §§ 3, 6.1–6.3, 7.2–7.4, 9.2 · keine national bestätigten Werte".into(),
 ..Default::default()};
        for (k, v) in [
            ("fck", "30"),
            ("fctm", "2.9"),
            ("ec", "33000"),
            ("acc", "0.85"),
            ("gc", "1.5"),
            ("fyk", "500"),
            ("es", "200000"),
            ("gs", "1.15"),
            ("eps", "25"),
            ("amin", "220"),
            ("amax", "6000"),
            ("z", "380"),
            ("cot", "1"),
            ("cotmin", "1"),
            ("cotmax", "1.2"),
            ("nu", "0.6"),
            ("acw", "1"),
            ("rho", "0.001"),
            ("sl", "225"),
            ("st", "240"),
            ("te", "120"),
            ("nut", "0.5"),
            ("ts", "210"),
            ("tl", "450"),
            ("sc", "18"),
            ("ss", "400"),
            ("sq", "13.5"),
            ("fct", "2.9"),
            ("kt", "0.4"),
            ("k3", "0"),
            ("k124", "0.2777777777777778"),
            ("wk", "0.3"),
            ("rissmin", "230"),
            ("sr", "250"),
        ] {
            e.stoff.insert(k.into(), v.into());
        }
        if bl.land == "AT" {
            e.stoff.insert("k3".into(), "3.4".into());
            e.stoff.insert("k124".into(), "0.17".into());
        }
        e
    }
    #[test]
    #[ignore = "Koordinierte synthetische Länderberichte in REBAR_ABGLEICH/Bemessung"]
    fn bemessung_austausch() {
        let root = std::path::PathBuf::from(std::env::var_os("REBAR_ABGLEICH").unwrap());
        for (land, region) in [("DE", "Bayern"), ("AT", "Tirol")] {
            let dir = root.join("Bemessung").join(land);
            let p = Plan::oeffnen(
                &dir.join("Traeger.kplan"),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(p.bezug.projekt_id, "STRUCT-REBAR-TEST");
            let alt = entwurf::lesen(&root.join("Bewehrung.json"), &p).unwrap();
            let alt = alt.fach.feld.unwrap();
            let mut form = Formular::von(&alt);
            let lauf = Lauf::lesen(
                &std::fs::read(dir.join("Bericht.json")).unwrap(),
                &p,
                "UZ-04",
                "schule",
            )
            .unwrap();
            let basis = lauf.design.clone().unwrap();
            assert_eq!((&basis.country[..], &basis.region[..]), (land, region));
            form.lauf = Some(lauf);
            form.stand = format!("Test {land} · Bemessung 1");
            form.staebe = "L1 60 60 20\nL2 240 60 20\nL3 60 490 28\nL4 240 490 28".into();
            let mut f = form.bauen(&p).unwrap();
            let mut detail = alt.laengs.unwrap();
            detail.verbund.land = land.into();
            detail.verbund.sigma = "100".into();
            detail.verbund.beleg =
                "Lokaler Testansatz zur Endverankerung · kein Nachweis der Zugkraftdeckung".into();
            detail.felder[0].soll = "5".into();
            detail.felder[1].soll = "10".into();
            detail.bestaetigung = detail.hash(&f.quelle);
            f.laengs = Some(detail);
            let mut s = entwurf::Stand::default();
            let bl = &mut s.blatt;
            bl.land = land.into();
            bl.bundesland = region.into();
            bl.beton = "C30/37".into();
            bl.nummer = format!("TEST-{land}-04");
            bl.index = "1".into();
            bl.massstab = "10".into();
            bl.grundlage = format!("Synthetischer Prüfstand Gen. 1 · {}", basis.basis);
            let mut e = profil(bl, &f);
            for k in &basis.combinations {
                if matches!(
                    k.kind.as_str(),
                    "ULS_STR" | "SLS_CHAR" | "SLS_QP" | "SLS_FREQ"
                ) {
                    e.wahl.insert(k.case.clone(), "Alle Stationen".into());
                }
            }
            let mut profil = bl.profil(&f);
            profil.ec2.insert(land.into(), e.clone());
            bl.profile.insert(crate::norm::schluessel(&f), profil);
            let z = f.layout(&f.entwurf).unwrap();
            let b = bl.bericht(&f, &f.entwurf, &z);
            println!("{land} {:?}", b.fehler);
            for t in b.vergleich.iter().filter(|t| t.contains("maßgebend")) {
                println!("{t}")
            }
            assert!(b.fehler.is_empty(), "{:?}", b.fehler);
            assert!(b.vergleich.iter().any(|t| t.contains("6.1 · N/My")
                && t.contains("ULS_STR-008")
                && t.contains("−170,667")));
            assert!(b
                .vergleich
                .iter()
                .any(|t| t.contains("7.3.4 · Riss quasi-ständig")));
            let mut falsch = bl.clone();
            falsch.bundesland = "falsch".into();
            e.bezug = Eingabe::kontext(&falsch, &f);
            assert!(e.saetze(&falsch, &f, &mut Bericht::default()).is_err());
            falsch.land = if land == "DE" { "AT" } else { "DE" }.into();
            falsch.bundesland = region.into();
            assert!(e.saetze(&falsch, &f, &mut Bericht::default()).is_err());
            e.bezug = Eingabe::kontext(bl, &f);
            e.generation = "2".into();
            assert!(e.saetze(bl, &f, &mut Bericht::default()).is_err());
            e.generation = "1".into();
            e.wahl.clear();
            e.manuell.push(Last {
                name: "Manuell".into(),
                art: "ULS_STR".into(),
                stelle: "3000".into(),
                seite: "innen".into(),
                kraft: ["-100", "0", "30", "5", "-100", "0"].map(String::from),
                quelle: "Test".into(),
            });
            let mut r = Bericht::default();
            e.pruefen(bl, &f, &f.entwurf, &z, &mut r);
            assert!(
                r.vergleich.iter().any(|t| t.contains("TRd,max")) && r.fehler.is_empty(),
                "{:?}",
                r.fehler
            );
            s.fach.feld = Some(f);
            s.markierung = Some("UZ-04".into());
            s.notiz="Synthetischer Vergleich EC2 Generation 1. Keine national bestätigten Eingaben. Keine Bau- oder Fertigungsfreigabe.".into();
            let html = ausgabe::dokument(&p, &s, false, false).unwrap();
            let path = dir.join("Bewehrung.json");
            if !path.exists() {
                entwurf::speichern(&path, &p, &s).unwrap();
            }
            let neu = entwurf::lesen(&path, &p).unwrap();
            assert_eq!(html, ausgabe::dokument(&p, &neu, false, false).unwrap());
            let plan = dir.join("Pruefplan.html");
            if !plan.exists() {
                ausgabe::speichern(&plan, &p, &neu, false, false).unwrap()
            }
            crate::bemessung::zwang::altvergleich(&std::fs::read_to_string(plan).unwrap(), &html);
        }
    }
}

#[cfg(test)]
mod ermuedung_abgleich {
    use super::*;
    use crate::{ausgabe, entwurf, plan::Plan};
    #[test]
    #[ignore = "Synthetischer DE/AT-Stand unter REBAR_ABGLEICH"]
    fn ermuedung_austausch() {
        let root = std::path::PathBuf::from(std::env::var_os("REBAR_ABGLEICH").unwrap());
        for land in ["DE", "AT"] {
            let dir = root.join("Bemessung").join(land);
            let p = Plan::oeffnen(
                &dir.join("Traeger.kplan"),
                &std::sync::atomic::AtomicBool::new(false),
            )
            .unwrap();
            assert_eq!(p.bezug.projekt_id, "STRUCT-REBAR-TEST");
            let mut s = entwurf::lesen(&dir.join("Bewehrung.json"), &p).unwrap();
            let f = s.fach.feld.as_ref().unwrap();
            let z = f.layout(&f.entwurf).unwrap();
            let bl = &mut s.blatt;
            let mut profil = bl.profil(f);
            let e = profil.ec2.get_mut(land).unwrap();
            assert!(!serde_json::to_string(e).unwrap().contains("\"ermuedung\""));
            for (name, v, m) in [
                ("F1", "5", "-15"),
                ("F2", "25", "-45"),
                ("F3", "12", "-30"),
                ("H1", "4", "-10"),
                ("H2", "28", "-50"),
            ] {
                e.manuell.push(Last {
                    name: name.into(),
                    art: if name.starts_with('F') {
                        "ULS_FAT"
                    } else {
                        "SLS_FREQ"
                    }
                    .into(),
                    stelle: "3020".into(),
                    seite: "innen".into(),
                    kraft: ["0", "0", v, "0", m, "0"].map(String::from),
                    quelle: "Synthetischer Wechsel für Abschnitt 6.8".into(),
                });
            }
            let mut plan = crate::ermuedung::probe(land == "DE");
            plan.bestaetigen(e, f, bl);
            e.ermuedung = Some(plan);
            let mut alt = e.clone();
            alt.manuell.last_mut().unwrap().kraft[4] = "-60".into();
            let mut b = Bericht::default();
            alt.pruefen(bl, f, &f.entwurf, &z, &mut b);
            assert!(
                b.fehler.iter().any(|m| m.contains("Erneut bestätigen")),
                "{:?}",
                b.fehler
            );
            bl.profile.insert(crate::norm::schluessel(f), profil);
            let b = bl.bericht(f, &f.entwurf, &z);
            assert!(b.fehler.is_empty(), "{:?}", b.fehler);
            assert!(b.vergleich.iter().any(|m| m.contains("6.8 · Stand")));
            assert_eq!(
                b.vergleich
                    .iter()
                    .filter(|m| m.contains("Miner D") && !m.contains("maßgebender Stahl"))
                    .count(),
                5
            );
            let html = ausgabe::dokument(&p, &s, false, false).unwrap();
            assert!(html.contains("Δσequ") && html.contains("Druckstrebe +Vz"));
            let serialisiert = serde_json::to_vec(&s).unwrap();
            let neu: entwurf::Stand = serde_json::from_slice(&serialisiert).unwrap();
            assert_eq!(html, ausgabe::dokument(&p, &neu, false, false).unwrap());
            println!(
                "{land} · {}",
                b.vergleich
                    .iter()
                    .find(|m| m.contains("maßgebender Stahl"))
                    .unwrap()
            );
        }
    }
}
