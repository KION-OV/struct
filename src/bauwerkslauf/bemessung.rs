//! Auswertung in festgelegten Feldern desselben Gebäudemodells. Ergebnisse
//! entstehen ausschließlich aus gleichzeitig vorhandenen Fallvektoren.
use super::{
    minus, norm, plus, schnitte, stabschnitt, Linie, Ort, Punkt, Spitze, Sprung, System, R,
};
use crate::{
    arbeit::Ergebnis,
    polygon::dot,
    system::{hash, Körper},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

mod beton;
mod sicht;
mod stab;
pub(crate) use sicht::Sicht;
const GZG: [&str; 3] = ["SLS_CHAR", "SLS_FREQ", "SLS_QP"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum Art {
    #[default]
    Stab,
    Stahl,
    Holz,
    Schale,
    Beton,
}
impl Art {
    fn flaeche(self) -> bool {
        matches!(self, Self::Schale | Self::Beton)
    }
    fn titel(self) -> &'static str {
        match self {
            Self::Stab => "Stab · Wegmessung",
            Self::Stahl => "Stahl · elastische Randspannung",
            Self::Holz => "Holz · Randspannung und Kriechen",
            Self::Schale => "Schale · Wegmessung",
            Self::Beton => "Stahlbeton · Streifen ohne Querkraftbewehrung",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub(crate) enum Richtung {
    X,
    Y,
    #[default]
    Z,
    LokalY,
    LokalZ,
}
impl Richtung {
    fn achse(self, achsen: [Punkt; 3]) -> Punkt {
        match self {
            Self::X => [1., 0., 0.],
            Self::Y => [0., 1., 0.],
            Self::Z => [0., 0., 1.],
            Self::LokalY => achsen[1],
            Self::LokalZ => achsen[2],
        }
    }
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Feld {
    name: String,
    art: Art,
    id: String,
    linie: String,
    von_m: f64,
    bis_m: f64,
    richtung: Richtung,
    vorform_mm: f64,
    relativ_n: [f64; 3],
    absolut_mm: [f64; 3],
    kdef: Option<f64>,
    endwert_n: f64,
    gleiches_kriechen: bool,
    spannung_mpa: [f64; 2],
    beton: beton::Beton,
    grundlage: String,
    grenzbeleg: String,
    ansatz: String,
    bestaetigt: String,
}
impl Feld {
    pub(crate) fn bauteil(&self) -> &str {
        &self.id
    }
}
pub(crate) fn fortschreiben(felder: &[Feld]) -> Vec<Feld> {
    let mut neu = felder.to_vec();
    for feld in &mut neu {
        feld.bestaetigt.clear();
    }
    neu
}
#[derive(Serialize, Clone)]
#[serde(rename_all = "camelCase")]
struct Wert {
    kind: &'static str,
    case: String,
    case_index: usize,
    companion: Option<String>,
    label: &'static str,
    unit: &'static str,
    element: usize,
    x_m: f64,
    xyz_m: Punkt,
    displacement_mm: Punkt,
    side: &'static str,
    simultaneous: [f64; 6],
    value: f64,
    limit: Option<f64>,
    utilization: Option<f64>,
    details: Value,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Zeilen {
    name: String,
    member_id: String,
    review_current: bool,
    axes: [Punkt; 3],
    material: String,
    open: Vec<String>,
    method: Vec<String>,
    governing_row: Option<usize>,
    rows: Vec<Wert>,
    refined_rows: Vec<Wert>,
    exceeded: usize,
    complete_cases: usize,
}
impl Zeilen {
    fn fuege(&mut self, v: Wert, fein: bool) -> R<()> {
        if !v.value.is_finite()
            || v.xyz_m
                .iter()
                .chain(&v.displacement_mm)
                .chain(&v.simultaneous)
                .any(|x| !x.is_finite())
            || v.limit.is_some_and(|x| !x.is_finite() || x <= 0.)
            || v.utilization.is_some_and(|x| !x.is_finite() || x < 0.)
        {
            return Err(format!(
                "{} · Ungültige Zwischenergebnisse in {}.",
                v.case, v.label
            ));
        }
        if v.utilization.is_some_and(|x| x > 1.) {
            self.exceeded += 1;
        }
        if fein {
            self.refined_rows.push(v)
        } else {
            if v.utilization.unwrap_or(0.)
                > self
                    .governing_row
                    .map_or(-1., |i| self.rows[i].utilization.unwrap_or(0.))
            {
                self.governing_row = Some(self.rows.len());
            }
            self.rows.push(v);
        }
        Ok(())
    }
    fn offen(&mut self, text: impl Into<String>) {
        let t = text.into();
        if !self.open.contains(&t) {
            self.open.push(t);
        }
    }
}
pub(crate) fn messziel(e: &Ergebnis, id: &str) -> Vec<String> {
    let mut offen = vec![];
    if let Some(v) = &e.vergleich {
        if let Some(x) = v.adaptive.as_ref().filter(|x| !x.whole_verified) {
            offen.push(format!(
                "Automatische Netzfolge für das Gebäude offen · {}",
                x.termination
            ));
        }
        if let Some(x) = v.ziel.offen.get(id) {
            offen.push(x.clone());
        }
        if v.ziel.limits.is_none() {
            offen.push("Projektbezogene numerische Toleranzen fehlen.".into());
        }
        if v.ziel.offen_fuer(id) {
            if let Some(z) = v.ziel.members.get(id) {
                for (typ, a) in z.iter().filter(|(_, a)| a.exceeded) {
                    offen.push(format!(
                        "{typ} · {} · {} · Δ {:+.4} {} über der Toleranz.",
                        a.case, a.component, a.delta, a.unit
                    ))
                }
            } else {
                offen.push("Bauteil im Netzvergleich nicht erfasst.".into())
            }
        }
    } else {
        offen.push("Vergleich mit einem feineren Netz fehlt.".into());
    }
    offen
}
pub(crate) fn hinweis(ui: &mut eframe::egui::Ui, e: &Ergebnis, id: Option<&str>) {
    let offen=id.map_or_else(||{
        if let Some(v)=&e.vergleich{
            if v.ziel.limits.is_none(){vec!["Projektgrenzen für den Netzvergleich fehlen.".into()]}
            else if v.ziel.exceeded>0||!v.ziel.offen.is_empty(){vec![format!("Gesamtmodell · {} Toleranzüberschreitungen und {} offene Zuordnungen. Betroffene Teile in Ergebnisse prüfen.",v.ziel.exceeded,v.ziel.offen.len())]}
            else{vec![]}
        }else{vec!["Numerische Empfindlichkeit des Gebäudes noch offen.".into()]}
    },|id|messziel(e,id));
    if !offen.is_empty() {
        ui.colored_label(
            crate::design::WARNUNG,
            format!("{} · {}", id.unwrap_or("Gesamtmodell"), offen[0]),
        );
        if offen.len() > 1 {
            ui.collapsing("Weitere numerische Befunde", |ui| {
                for t in &offen[1..] {
                    ui.label(t);
                }
            });
        }
    }
}
impl Feld {
    fn key(&self, run: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("kionov.field-check/1", run, v))
    }
    fn weg(&self, j: usize, l: f64) -> Option<f64> {
        (self.relativ_n[j] > 0.).then(|| l * 1000. / self.relativ_n[j])
    }
    fn pruefen(&self, s: &System, run: &str, e: &Ergebnis) -> R<Zeilen> {
        let n = s
            .norm
            .as_ref()
            .ok_or("Klassifizierte STR- und GZG-Kombinationen einrichten.")?;
        if !matches!(n.country.as_str(), "DE" | "AT")
            || n.generation != 1
            || n.region.trim().is_empty()
            || n.basis.trim().is_empty()
            || s.bestaetigt != run
            || run.is_empty()
            || e.m.regelstand != hash(&(n, &e.m.design, &s.kombinationen))
            || e.m.faelle.len() != e.l.faelle.len()
            || e.m.iteration.is_some()
            || e.l.faelle.iter().any(|f| !f.schritte.is_empty())
        {
            return Err("Bestätigten, linearen Gesamtmodelllauf mit Land, Region und Normbasis der ersten Generation öffnen.".into());
        }
        for kind in GZG.into_iter().chain(["ULS_STR"]) {
            if !e.m.design.iter().any(|d| d.kind == kind) {
                return Err(format!("Keine bestätigte Kombination für {kind}."));
            }
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == self.id)
            .ok_or("Tragendes Bauteil auswählen.")?;
        if t.rolle != crate::bilanz::Rolle::Tragend || t.gesperrt || t.flaeche != self.art.flaeche()
        {
            return Err("Bauteil ist gesperrt oder mit der Messart unvereinbar.".into());
        }
        if self.name.trim().is_empty()
            || [&self.grundlage, &self.grenzbeleg, &self.ansatz]
                .iter()
                .any(|x| x.trim().chars().count() < 6)
        {
            return Err("Bezeichnung, Regel mit Ausgabe und Abschnitt, Grenzwertbeleg und Annahmen zum Tragmodell angeben.".into());
        }
        if self
            .relativ_n
            .iter()
            .any(|&v| v != 0. && !(1. ..=1e6).contains(&v))
            || self.absolut_mm.iter().any(|&v| !(0. ..=1e5).contains(&v))
            || !(0..3).any(|i| self.relativ_n[i] > 0. || self.absolut_mm[i] > 0.)
        {
            return Err("Mindestens eine GZG-Grenze angeben. Positive L/n oder mm verwenden, 0 lässt die jeweilige Bewertung offen.".into());
        }
        let mut z = Zeilen {
            name: self.name.clone(),
            member_id: self.id.clone(),
            material: t.material.clone(),
            review_current: self.key(run) == self.bestaetigt,
            open: messziel(e, &self.id),
            ..Default::default()
        };
        if !z.review_current {
            z.offen("Angaben für diesen Rechenstand noch nicht bestätigt.")
        }
        if n.probe {
            z.offen("Synthetische Prüfannahmen.")
        }
        if let Some(b) = &e.beben {
            z.offen("Erdbeben getrennt nachweisen. ULS_SEIS ist keine STR-Kombination.");
            for w in b.weisen() {
                z.offen(w.clone());
            }
        }
        for (i, k) in GZG.into_iter().enumerate() {
            if self.relativ_n[i] == 0. && self.absolut_mm[i] == 0. {
                z.offen(format!("{k} ohne Bewertungsgrenze."));
            }
        }
        if self.art.flaeche() {
            self.flaeche(t, e, &n.country, &mut z)?
        } else {
            self.stab(s, t, e, &mut z)?
        }
        if z.exceeded > 0 {
            z.offen(format!(
                "{} Grenzwertüberschreitungen auf den untersuchten Netzen.",
                z.exceeded
            ));
        }
        Ok(z)
    }
}
pub(crate) fn ausgabe(felder: &[Feld], s: &System, run: &str, e: &Ergebnis) -> Value {
    let teile:Vec<_>=s.teile.iter().filter(|t|t.rolle==crate::bilanz::Rolle::Tragend).map(|t|{
        let offen=messziel(e,&t.id);
        let deckung=e.vergleich.as_ref().and_then(|v|v.ziel.coverage.get(&t.id));
        json!({"memberId":t.id,"material":t.material,"meshCoverage":deckung,"meshOpen":offen,"meshCriteriaMet":offen.is_empty(),"designApproved":false})
    }).collect();
    let mut rows = vec![];
    for f in felder {
        let mut r = match f.pruefen(s, run, e) {
            Ok(z) => json!(z),
            Err(x) => json!({"blocked":x,"memberId":f.id,"name":f.name,"reviewCurrent":false}),
        };
        r["input"] = json!(f);
        r["designApproved"] = json!(false);
        rows.push(r);
    }
    json!({"schema":"kionov.field-check/1","run":run,"revision":s.revision,"scope":"Differenzen zweier Netze prüfen nur die angegebenen Größen. Alle Fachnachweise zusammen mit meshOpen und dem Gebäudemodell beurteilen. Keine Freigabe.","members":teile,"fields":rows,"designApproved":false})
}

#[cfg(test)]
fn probe() -> Feld {
    Feld {
        name: "Synthetische Messstrecke".into(),
        relativ_n: [300., 250., 200.],
        absolut_mm: [12., 10., 8.],
        grundlage: "Softwareprüfung · kein normativer Nachweis.".into(),
        grenzbeleg: "Rein synthetische Projektgrenzen ohne normative Geltung.".into(),
        ansatz: "Elastisches Bruttomodell ohne Umverteilung, Vergleich am globalen Lauf.".into(),
        ..Default::default()
    }
}
#[cfg(test)]
pub(super) fn rahmenfelder(s: &System) -> Vec<Feld> {
    s.teile
        .iter()
        .filter(|v| v.id.starts_with("R-"))
        .map(|v| {
            let [a, b] = v.punkte.unwrap();
            let mut f = Feld {
                name: format!("Relative Senkung {}", v.id),
                id: v.id.clone(),
                bis_m: norm(minus(b, a)),
                ..probe()
            };
            f.bestaetigt = f.key(&s.bestaetigt);
            f
        })
        .collect()
}
#[cfg(test)]
pub(super) fn balkenprobe(s: &System, e: &Ergebnis, w: f64) {
    let mut f = Feld {
        id: "B".into(),
        art: Art::Holz,
        bis_m: 6.,
        spannung_mpa: [13., 11.],
        gleiches_kriechen: true,
        kdef: Some(0.6),
        endwert_n: 300.,
        ..probe()
    };
    let run = &s.bestaetigt;
    f.bestaetigt = f.key(run);
    let z = f.pruefen(s, run, e).unwrap();
    assert!(z.review_current);
    assert_eq!(z.refined_rows.len(), z.rows.len());
    for (x, y) in z.rows.iter().zip(&z.refined_rows) {
        assert_eq!((x.label, &x.companion), (y.label, &y.companion));
        assert!(
            (x.value - y.value).abs() < 1e-7,
            "{} · {} / {}",
            x.label,
            x.value,
            y.value
        );
    }
    let min = |text: &str| {
        z.rows
            .iter()
            .filter(|v| v.label == text)
            .min_by(|a, b| a.value.total_cmp(&b.value))
            .unwrap()
    };
    let x = min("σ min");
    assert!((x.value + 63.45 * 6. / (0.2 * 0.4 * 0.4) * 0.001).abs() < 1e-8 && x.kind == "ULS_STR");
    let a = min("Sehne mit Vorform");
    assert!((a.value + w).abs() < 1e-7 && (a.x_m - 3.).abs() < 1e-7 && a.kind == "SLS_CHAR");
    let b = min("Ende ohne Vorform");
    assert!(
        (b.value + w * (1. + 0.6 * (6. + 0.3 * 4.) / 10.)).abs() < 1e-7 && b.companion.is_some()
    );
    f.von_m = 1.;
    f.bis_m = 5.;
    let z = f.pruefen(s, run, e).unwrap();
    assert!(!z.review_current);
    // w(x) = q x (L³ − 2 L x² + x³) / (24 EI). Messlänge nur 4 m.
    let a = z
        .rows
        .iter()
        .filter(|v| v.label == "Sehne mit Vorform")
        .min_by(|a, b| a.value.total_cmp(&b.value))
        .unwrap();
    assert!(
        (a.value + w * (1. - 205. / 405.)).abs() < 1e-8,
        "{}",
        a.value
    );
    let mut c = beton::Beton {
        land: "DE".into(),
        de_622: true,
        gamma_c: 1.5,
        alpha_cc: 0.85,
        fck: 30.,
        bewehrung: [[beton::Lage {
            a_mm: 40.,
            as_mm2_m: 900.,
            lbd_mm: 400.,
            vorhanden_mm: 600.,
        }; 2]; 2],
        achsen: true,
        beleg: "Softwaretest für die Berechnung".into(),
        ..Default::default()
    };
    assert!(c.pruefen("AT", 220.).is_err());
    c.pruefen("DE", 220.).unwrap();
    // Bei 900 mm²/m überwiegt vmin = 0,035 · √(8 · 30).
    let soll = 180. * (0.035 * 240_f64.sqrt() - 0.12 * 0.5);
    assert!((c.widerstand(220., 0, 110.).unwrap().0 - soll).abs() < 1e-9);
    for r in &mut c.bewehrung[0] {
        r.as_mm2_m = 1800.;
    }
    assert!((c.widerstand(220., 0, 0.).unwrap().0 - 36. * 30_f64.cbrt()).abs() < 1e-9);
    c.bewehrung[0][1].vorhanden_mm = 579.;
    assert!(c.pruefen("DE", 220.).is_err());
}
#[cfg(test)]
pub(crate) fn hausprobe(s: &System) -> Vec<Feld> {
    let mut v = vec![];
    for (i, p) in s.schnitte.as_ref().unwrap().linien.iter().enumerate() {
        let mut f = Feld {
            name: p.name.clone(),
            id: p.id.clone(),
            art: Art::Schale,
            linie: p.name.clone(),
            richtung: Richtung::LokalZ,
            ..probe()
        };
        if i == 3 {
            f.art = Art::Beton;
            f.grundlage =
                "DIN EN 1992-1-1:2011-01, 6.2.2, NA:2013 und A1 · synthetische Rechnung".into();
            f.beton=beton::Beton{land:"DE".into(),de_622:true,gamma_c:1.5,alpha_cc:0.85,fck:30.,
                bewehrung:[[40.,40.],[54.,54.]].map(|r|r.map(|a|beton::Lage{a_mm:a,as_mm2_m:900.,lbd_mm:400.,vorhanden_mm:700.})),
                achsen:true,ungestoert:false,beleg:"Reine Softwareannahme. Verankerung und Bewehrungsführung nicht fachlich geprüft.".into(),..Default::default()};
        }
        // Keine Bestätigung eines synthetischen Materialansatzes.
        v.push(f);
    }
    v
}
