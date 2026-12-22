//! Fremdwerte sind Beobachtungen. Sie ändern weder die Systemsteifigkeit
//! noch die angreifenden Kräfte, Massen oder die Lager. Jede Zeile benennt
//! einen gleichzeitigen Fall und einen physischen Ort, keine FE-Indizes.
use crate::{
    arbeit::Ergebnis,
    plan::Plan,
    system::{hash, System},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod datei;
mod messstelle;
mod sicht;
#[cfg(test)]
pub(crate) mod tests;
pub(crate) use sicht::Sicht;

type R<T> = Result<T, String>;
type Punkt = [f64; 3];
const FORMAT: &str = "kionov.struct-reference/1";
const MAX: usize = 16000;
const FMAX: usize = 16 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Bindung {
    projekt: String,
    modell: Option<String>,
    revision: String,
    digest: String,
    system_revision: String,
    lauf: String,
}
impl Bindung {
    pub(crate) fn neu(s: &System, p: &Plan, auftrag: Option<&Value>, run: &str) -> R<Self> {
        Ok(Self {
            projekt: p.bezug.projekt_id.clone(),
            modell: s.modell(p, auftrag)?.map(str::to_owned),
            revision: p.bezug.revision.clone(),
            digest: p.bezug.digest.clone(),
            system_revision: s.revision.clone(),
            lauf: run.to_owned(),
        })
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
enum Art {
    #[default]
    Offen,
    Fremdrechnung,
    Messung,
    Handrechnung,
    Rechenprobe,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
enum Ort {
    #[default]
    Weg,
    Drehung,
    Auflager,
    Lagersumme,
    Gesamtlast,
    Gesamtreaktion,
    Stab,
    Faser,
    Schalenmitte,
    Linie,
    Schnitt,
    Freischnitt,
    Geschosspaar,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Default)]
enum Seite {
    #[default]
    Innen,
    Links,
    Rechts,
}
impl Seite {
    fn wert(self) -> &'static str {
        match self {
            Self::Innen => "inside",
            Self::Links => "left",
            Self::Rechts => "right",
        }
    }
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ziel {
    absolut: f64,
    prozent: f64,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Punktwert {
    zeichen: String,
    fall: String,
    ort: Ort,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    punkt_m: Option<Punkt>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lager_m: Vec<Punkt>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    station_m: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    faser_yz_m: Option<[f64; 2]>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    seite: Option<Seite>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    achsen: Option<[Punkt; 3]>,
    komponente: String,
    einheit: String,
    wert: Option<f64>,
    ziel: Option<Ziel>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    fundstelle: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Wechsel {
    vorher: Bindung,
    eingang: String,
    grund: String,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Serie {
    schema: String,
    stand: Bindung,
    name: String,
    art: Art,
    urheber: String,
    dokument: String,
    verfahren: String,
    abgrenzung: String,
    grundlage: String,
    punkte: Vec<Punktwert>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    wechsel: Vec<Wechsel>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    zuordnung: String,
}
impl Serie {
    fn neu(b: &Bindung) -> Self {
        Self {
            schema: FORMAT.into(),
            stand: b.clone(),
            name: String::new(),
            art: Art::Offen,
            urheber: String::new(),
            dokument: String::new(),
            verfahren: String::new(),
            abgrenzung: String::new(),
            grundlage: String::new(),
            punkte: vec![],
            wechsel: vec![],
            zuordnung: String::new(),
        }
    }
    fn schluessel(&self) -> String {
        let mut v = self.clone();
        v.zuordnung.clear();
        hash(&v)
    }
    fn auf(&mut self, jetzt: &Bindung, grund: &str) -> R<()> {
        if self.stand.projekt != jetzt.projekt || self.stand.modell != jetzt.modell {
            return Err(
                "Projekt- oder Modellwechsel. Vergleich für dieses Modell neu anlegen.".into(),
            );
        }
        if self.stand == *jetzt {
            return Err("Die Zuordnung entspricht bereits dem aktuellen Lauf.".into());
        }
        if grund.trim().chars().count() < 12 || self.wechsel.len() >= 64 {
            return Err("Neuabgleich begründen. Höchstens 64 Umbindungen je Serie.".into());
        }
        self.wechsel.push(Wechsel {
            vorher: self.stand.clone(),
            eingang: self.schluessel(),
            grund: grund.trim().into(),
        });
        self.stand = jetzt.clone();
        self.zuordnung.clear();
        Ok(())
    }
}
pub(crate) fn umfang(v: &[Serie]) -> R<()> {
    if v.len() > 64
        || v.iter().map(|q| q.punkte.len()).sum::<usize>() > MAX
        || v.iter().any(|q| {
            q.schema != FORMAT
                || q.wechsel.len() > 64
                || q.punkte.iter().any(|x| x.lager_m.len() > 2048)
        })
        || (!v.is_empty() && serde_json::to_vec(v).map_err(|e| e.to_string())?.len() > FMAX)
    {
        return Err("Referenzen · Format, Größe oder Anzahl unzulässig. Höchstens 64 Serien, 16 000 Werte und 16 MiB.".into());
    }
    Ok(())
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
struct Antwort {
    value: f64,
    point_m: Punkt,
    member: Option<String>,
    location: String,
    components: Vec<f64>,
    axes: Option<[Punkt; 3]>,
    #[serde(skip)]
    index: usize,
    #[serde(skip)]
    fall: usize,
    #[serde(skip)]
    j: usize,
}
#[derive(Clone, Debug, Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Zeile {
    index: usize,
    sample: Option<Antwort>,
    difference: Option<f64>,
    deviation_percent: Option<f64>,
    tolerance: Option<f64>,
    within: Option<bool>,
    open: Vec<String>,
}
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Tabelle {
    key: String,
    reviewed_mapping: bool,
    rows: Vec<Zeile>,
    compared: usize,
    exceeded: usize,
    without_limit: usize,
    open: Vec<String>,
    cases: BTreeMap<String, usize>,
}
fn text(x: &str) -> bool {
    x.trim().chars().count() >= 3
}
fn id(x: &str) -> bool {
    !x.is_empty() && x == x.trim() && x.len() <= 256 && !x.chars().any(char::is_control)
}
fn eindeutig(v: &[Serie]) -> bool {
    let mut namen = BTreeSet::new();
    v.iter().all(|q| id(&q.name) && namen.insert(&q.name))
}

impl Serie {
    fn auswerten(&self, b: &Bindung, werte: &mut messstelle::Werte<'_>) -> Tabelle {
        let mut a = Tabelle {
            key: self.schluessel(),
            ..Default::default()
        };
        if self.schema != FORMAT || self.stand != *b {
            a.open.push(
                "Falsches Format oder veralteter Bezug. Vor einem Vergleich neu zuordnen.".into(),
            );
            return a;
        }
        if self.art == Art::Offen
            || !id(&self.name)
            || ![
                &self.urheber,
                &self.dokument,
                &self.verfahren,
                &self.abgrenzung,
            ]
            .into_iter()
            .all(|v| text(v))
        {
            a.open.push("Bezeichnung, Quellenart, Urheber, Dokument mit Stand, Verfahren und Vergleichbarkeit belegen.".into());
        }
        if self.punkte.is_empty() {
            a.open.push("Keine Messstellen.".into())
        }
        if self.punkte.iter().any(|q| q.ziel.is_some()) && !text(&self.grundlage) {
            a.open.push("Vergleichsgrenzen begründen.".into())
        }
        let mut ids = BTreeSet::new();
        for (i, p) in self.punkte.iter().enumerate() {
            let mut r = Zeile {
                index: i,
                ..Default::default()
            };
            if !id(&p.zeichen) || !ids.insert(&p.zeichen) {
                r.open.push("Leere oder doppelte Zeilenkennung.".into())
            }
            if let Some(v) = p.wert {
                if !v.is_finite() || v.abs() > 1e16 {
                    r.open
                        .push("Referenzwert außerhalb des Rechenbereichs.".into())
                }
            } else {
                r.open.push("Referenzwert fehlt.".into())
            }
            if let Some(z) = p.ziel {
                if !(0.0..=1e16).contains(&z.absolut) || !(0.0..=100.).contains(&z.prozent) {
                    r.open.push("Vergleichsgrenze muss endlich, nichtnegativ und höchstens 100 % relativ sein.".into())
                }
            }
            match werte.wert(p) {
                Err(x) => r.open.push(x),
                Ok(t) => {
                    if let Some(v) = p.wert.filter(|_| r.open.is_empty()) {
                        let d = t.value - v;
                        if d.is_finite() {
                            r.difference = Some(d);
                            if v != 0. {
                                r.deviation_percent =
                                    Some(100. * d.abs() / v.abs()).filter(|x| x.is_finite())
                            }
                            a.compared += 1;
                            *a.cases.entry(p.fall.clone()).or_default() += 1;
                            if let Some(z) = p.ziel {
                                let lim = z.absolut + z.prozent * 0.01 * v.abs();
                                r.tolerance = Some(lim);
                                r.within = Some(d.abs() <= lim);
                                a.exceeded += usize::from(d.abs() > lim);
                            } else {
                                a.without_limit += 1
                            }
                        } else {
                            r.open
                                .push("Differenz außerhalb des Rechenbereichs.".into())
                        }
                    }
                    r.sample = Some(t)
                }
            }
            a.rows.push(r);
        }
        if a.compared != self.punkte.len() {
            a.open
                .push("Werte oder Zuordnungen unvollständig. Einzelzeilen beachten.".into())
        }
        a.reviewed_mapping = self.zuordnung == a.key && a.open.is_empty();
        a
    }
}
pub(crate) fn bericht(v: &[Serie], b: &Bindung, s: &System, e: &Ergebnis) -> R<Value> {
    umfang(v)?;
    let mut werte = messstelle::Werte::neu(s, e);
    let mut a = Vec::new();
    let mut erfasst = BTreeSet::new();
    let mut bauteile = BTreeSet::new();
    let mut markiert = BTreeSet::new();
    let mut offen = Vec::new();
    if v.is_empty() {
        offen.push("Keine Referenz am aktuellen Tragwerk hinterlegt.".to_owned())
    }
    if !eindeutig(v) {
        offen.push("Bezeichnungen der Referenzserien prüfen.".into())
    }
    for serie in v {
        let t = serie.auswerten(b, &mut werte);
        if !t.reviewed_mapping || t.exceeded > 0 || t.without_limit > 0 {
            offen.push(format!(
                "{} · {} Überschreitungen, {} ohne Grenze, Zuordnung {}.",
                serie.name,
                t.exceeded,
                t.without_limit,
                if t.reviewed_mapping {
                    "bestätigt"
                } else {
                    "offen"
                }
            ))
        }
        for r in &t.rows {
            if r.difference.is_some() {
                let p = &serie.punkte[r.index];
                erfasst.insert(p.fall.clone());
                if t.reviewed_mapping && serie.art == Art::Fremdrechnung && r.within.is_some() {
                    markiert.insert(p.fall.clone());
                }
                if let Some(id) = r.sample.as_ref().and_then(|x| x.member.as_ref()) {
                    bauteile.insert(id.clone());
                }
            }
        }
        a.push(json!({"input":serie,"comparison":t}));
    }
    let teile =
        e.m.schalen
            .iter()
            .map(|q| &q.2)
            .chain(e.m.staebe.iter().map(|q| &q.4))
            .collect::<BTreeSet<_>>();
    Ok(
        json!({"schema":"kionov.struct-comparison/1","run":b.lauf,"source":b,"series":a,"open":offen,
        "comparedCases":erfasst,"casesWithMappedExternalCalculationAndLimit":markiert,
        "uncomparedCases":e.m.faelle.iter().filter(|x|!erfasst.contains(*x)).collect::<Vec<_>>(),
        "membersWithoutLocalSample":teile.into_iter().filter(|id|!bauteile.contains(*id)).collect::<Vec<_>>(),
        "difference":"STRUCT − Bezug. |Differenz| ≤ absolut + prozent · |Bezug| / 100. Bei Bezug 0 keine relative Abweichung.",
        "scope":"Einzelne Vergleichsstellen. Eine bestätigte Zuordnung beurteilt keine Abweichung. Unabhängigkeit und Geltung sind fachlich zu belegen.",
        "designApproved":false}),
    )
}
