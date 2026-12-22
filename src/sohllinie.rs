//! Messung auf der gebetteten Platte des freigegebenen Rechenstands.
//! Verformungen an der Plattenmittelfläche, Druck als Knotenreaktion durch
//! Einzugsfläche. Keinerlei Umdeutung einer STR-Hülle zu GEO.
use crate::{
    bettung::{koeffizienten, Bettung},
    fem::{Lauf, Netz},
    system::{hash, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod geometrie;
mod sicht;
#[cfg(test)]
mod tests;
use geometrie::{Profil, Station};
pub(crate) use sicht::Sicht;

const ZIELE: [&str; 4] = [
    "Differenz B − A [mm]",
    "Neigung A–B [mrad]",
    "Abstand zur Sehne [mm]",
    "Lokale Neigung zur Sehne [mrad]",
];
const GZG: [&str; 3] = ["SLS_CHAR", "SLS_FREQ", "SLS_QP"];

#[derive(Default, Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Linie {
    name: String,
    platte: String,
    a: [f64; 2],
    b: [f64; 2],
    familie: String,
    grenzen: [f64; 4],
    beleg: String,
    druck: Vec<Druck>,
    bearbeiter: String,
    bestaetigt: String,
}
#[derive(Default, Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(default, deny_unknown_fields)]
struct Druck {
    kombination: String,
    situation: String,
    widerstand_kpa: f64,
    beleg: String,
}
impl Linie {
    fn schluessel(&self, run: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("sohllinie-1", run, v))
    }
    pub(crate) fn neu_bewerten(&mut self) {
        self.bestaetigt.clear();
    }
    pub(crate) fn id(&self) -> &str {
        &self.platte
    }
    pub(crate) fn name(&self) -> &str {
        self.name.trim()
    }
    pub(crate) fn spur(
        &self,
        m: &Netz,
        punkt: impl Fn(usize) -> [f64; 3],
    ) -> R<(&str, Vec<[f64; 3]>)> {
        let p = geometrie::schneiden(self, m)?
            .into_iter()
            .map(|t| {
                let a = t.nodes.map(&punkt);
                std::array::from_fn(|j| (0..3).map(|i| a[i][j] * t.weights[i]).sum())
            })
            .collect();
        Ok((&self.name, p))
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fall {
    case: String,
    index: usize,
    family: String,
    factors: BTreeMap<String, f64>,
    leading: Option<String>,
    profile: Profil,
    /// Reihenfolge entsprechend ZIELE
    ratios: Option<[f64; 4]>,
    #[serde(rename = "maxPressureKPa")]
    max_pressure: f64,
    #[serde(rename = "minPressureKPa")]
    min_pressure: f64,
    node: usize,
    xyz_m: [f64; 3],
    #[serde(rename = "reactionKN")]
    reaction: f64,
    tension_area_m2: f64,
    open_spring_area_m2: f64,
    pressure_check: Option<Druck>,
    pressure_ratio: Option<f64>,
    exceeded: bool,
}
impl Fall {
    fn maximum(&self) -> f64 {
        self.ratios
            .unwrap_or_default()
            .into_iter()
            .chain(self.pressure_ratio)
            .fold(0., f64::max)
    }
    fn vergleich(&self, l: &Linie) -> Option<Vergleich> {
        let p = &self.profile;
        if let (Some(q), Some(r)) = (&self.pressure_check, self.pressure_ratio) {
            return Some(Vergleich {
                detail: format!(
                    "Sohldruck an K{} · {:.3} / {:.3} kPa · {:.1} %",
                    self.node,
                    self.max_pressure,
                    q.widerstand_kpa,
                    100. * r
                ),
                ort: Ort::Knoten(self.node),
                anteil: r,
            });
        }
        let grenzen = self.ratios?;
        let i = (0..4).max_by(|&a, &b| grenzen[a].total_cmp(&grenzen[b]))?;
        let wert = [p.delta_mm, p.tilt_mrad, p.sag_mm, p.critical_slope_mrad][i];
        Some(Vergleich {
            detail: format!(
                "{} · {wert:+.4} / {:.4} · {:.1} %",
                ZIELE[i],
                l.grenzen[i],
                100. * grenzen[i]
            ),
            ort: match i {
                2 => Ort::Station(p.sag_at),
                3 => Ort::Segment(p.critical_segment),
                _ => Ort::Enden,
            },
            anteil: grenzen[i],
        })
    }
}
pub(crate) enum Ort {
    Knoten(usize),
    Station(usize),
    Segment(usize),
    Enden,
}
pub(crate) struct Vergleich {
    pub detail: String,
    pub ort: Ort,
    pub anteil: f64,
}

impl Linie {
    /// Für die Szene nur den angezeigten Fall verwenden. Niemals den höchsten
    /// Quotienten eines anderen Falls in das aktuelle Verformungsbild legen.
    pub(crate) fn vergleich(
        &self,
        s: &System,
        m: &Netz,
        lauf: &Lauf,
        fall: usize,
    ) -> R<Option<Vergleich>> {
        let name = m.faelle.get(fall).ok_or("Lastfall fehlt.")?;
        if m.familie(fall) != self.familie && !self.druck.iter().any(|q| q.kombination == *name) {
            return Ok(None);
        }
        if self.bestaetigt != self.schluessel(&s.bestaetigt) {
            return Err("Linie und Projektwerte für diesen Stand neu bestätigen.".into());
        }
        let q = berechnen(self, s, &s.bestaetigt, m, lauf, Some(fall))?;
        Ok(q.cases.first().and_then(|f| f.vergleich(self)))
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Profilreihe {
    member_id: String,
    input_key: String,
    confirmed: bool,
    area_m2: f64,
    bedding: Bettung,
    stations: Vec<Station>,
    cases: Vec<Fall>,
    controlling_case: String,
    max_ratio: f64,
    exceeded: bool,
    warnings: BTreeSet<String>,
}

fn aktiv<'a>(f: &'a BTreeMap<String, f64>) -> BTreeSet<&'a str> {
    f.iter()
        .filter(|(_, y)| **y != 0.)
        .map(|(x, _)| x.as_str())
        .collect()
}
fn druckfaelle<'a>(
    l: &'a Linie,
    s: &System,
    m: &Netz,
) -> R<BTreeMap<usize, (&'a Druck, BTreeMap<String, f64>)>> {
    let mut faelle = BTreeMap::new();
    for q in &l.druck {
        if q.situation.trim().chars().count() < 4
            || q.beleg.trim().chars().count() < 12
            || !(0.001..=1e8).contains(&q.widerstand_kpa)
        {
            return Err("Für jeden GEO-Vergleich Situation, Bemessungswert des lokalen Sohldrucks und vollständigen Projektbeleg eingeben.".into());
        }
        let k = s
            .kombinationen
            .iter()
            .find(|f| f.name == q.kombination)
            .ok_or(
                "Die freie GEO-Kombination fehlt. Unter Lasten mit eigenen GEO-Faktoren anlegen.",
            )?;
        let i=m.faelle.iter().position(|f|f==&q.kombination).filter(|&i|m.familie(i)=="Freie Kombinationen").ok_or("Nur eigens angelegte Kombinationen für den Projektvergleich. Eine STR-Bemessung ist kein GEO-Lastfall.")?;
        let a = s.norm.as_ref().ok_or("Zuordnung zu G und Q fehlt.")?;
        let nf = aktiv(&k.faktoren);
        // Prüfen der Stellung (für G und Q), keine Übernahme der STR-Faktoren.
        if nf.is_empty()
            || k.faktoren.values().any(|v| !v.is_finite() || *v < 0.)
            || nf.iter().any(|id| {
                !a.aktionen
                    .get(*id)
                    .is_some_and(|x| matches!(x.art, crate::norm::Art::G | crate::norm::Art::Q))
            })
            || !m
                .design
                .iter()
                .any(|f| f.kind == "ULS_STR" && aktiv(&f.factors) == nf)
        {
            return Err(format!("{} · Ungültige Faktoren oder keine kompatible G/Q-Stellung im geprüften Kombinationsraum.",q.kombination));
        }
        let faktoren = a
            .aktionen
            .keys()
            .map(|id| (id.clone(), k.faktoren.get(id).copied().unwrap_or(0.)))
            .collect();
        if faelle.insert(i, (q, faktoren)).is_some() {
            return Err("Doppelte GEO-Zuordnung an derselben Linie.".into());
        }
    }
    Ok(faelle)
}

fn rechnen(l: &Linie, s: &System, run: &str, m: &Netz, lauf: &Lauf) -> R<Profilreihe> {
    berechnen(l, s, run, m, lauf, None)
}
fn berechnen(
    l: &Linie,
    s: &System,
    run: &str,
    m: &Netz,
    lauf: &Lauf,
    nur: Option<usize>,
) -> R<Profilreihe> {
    if run.is_empty() || s.bestaetigt != run || m.faelle.len() != lauf.faelle.len() {
        return Err("Aktuellen Entwurf bestätigen und das Gesamtmodell rechnen.".into());
    }
    let b = s
        .teile
        .iter()
        .find(|t| t.id == l.platte)
        .and_then(|t| t.bettung.as_ref())
        .ok_or("Eine horizontal gebettete Bodenplatte auswählen.")?;
    if l.name.trim().is_empty()
        || l.bearbeiter.trim().chars().count() < 2
        || l.beleg.trim().chars().count() < 12
    {
        return Err(
            "Name, Bearbeitung und Beleg für die Messstrecke und ihre Grenzwerte angeben.".into(),
        );
    }
    if !GZG.contains(&l.familie.as_str()) || l.grenzen.iter().any(|x| !(1e-8..=1e5).contains(x)) {
        return Err("GZG-Familie und vier positive, belegte Vergleichswerte festlegen.".into());
    }
    if !m.design.iter().any(|x| x.kind == l.familie) {
        return Err("Die gewählte GZG-Familie fehlt im Gesamtmodell.".into());
    }
    let stations = geometrie::schneiden(l, m)?;
    let fl = koeffizienten(m, &l.platte);
    if fl.is_empty()
        || stations
            .iter()
            .flat_map(|x| x.nodes)
            .any(|i| !fl.contains_key(&i))
    {
        return Err("Linie liegt auf einer unbelegten Federfläche.".into());
    }
    let lager: Vec<_> = m
        .lager
        .iter()
        .enumerate()
        .filter_map(|(j, &i)| fl.get(&i).map(|&a| (j, i, a)))
        .collect();
    if lager.len() != fl.len() {
        return Err("Einzugsflächen und Federn widersprechen sich.".into());
    }
    let geo = druckfaelle(l, s, m)?;
    let anzahl = geo.len() + m.design.iter().filter(|k| GZG.contains(&k.kind)).count();
    if stations.len().saturating_mul(anzahl) > 400_000 {
        return Err("Über 400 000 Messstellen im Linienbericht. Linie an einer sinnvollen Messgrenze aufteilen.".into());
    }
    let mut cases = Vec::new();
    let mut warnings = BTreeSet::new();
    let mut werte = vec![(0., 0.); m.punkte.len()];
    for (index, f) in lauf.faelle.iter().enumerate() {
        if nur.is_some_and(|i| i != index) {
            continue;
        }
        let (family, factors, leading, pressure_check) = if let Some((q, v)) = geo.get(&index) {
            ("PROJECT_GEO", v.clone(), None, Some((*q).clone()))
        } else if let Some(k) = m
            .design
            .iter()
            .find(|k| k.case == m.faelle[index] && GZG.contains(&k.kind))
        {
            (k.kind, k.factors.clone(), k.leading.clone(), None)
        } else {
            continue;
        };
        let (mut min, mut max, mut node) = (f64::INFINITY, f64::NEG_INFINITY, 0);
        let (mut reaction, mut zug, mut offen) = (0., 0., 0.);
        for &(j, i, a) in &lager {
            let r = f.lager[j][2];
            let (q, w) = b.knotenwerte(a, r, f.u[i][2]).ok_or_else(|| {
                format!(
                    "{} · K{i} · Bettung und Reaktion widersprechen sich.",
                    m.faelle[index]
                )
            })?;
            werte[i] = (w, q);
            if max < q {
                max = q;
                node = i;
            }
            min = min.min(q);
            reaction += r;
            if r < -1e-7 {
                zug += a
            }
            if b.nur_druck && w < -1e-7 {
                offen += a
            }
        }
        let profile = Profil::bilden(&stations, |i| werte[i])?;
        let x = [
            profile.delta_mm,
            profile.tilt_mrad,
            profile.sag_mm,
            profile.critical_slope_mrad,
        ];
        let ratios = (family == l.familie)
            .then(|| std::array::from_fn::<_, 4, _>(|i| x[i].abs() / l.grenzen[i]));
        let pressure_ratio = pressure_check
            .as_ref()
            .map(|q| max.max(0.) / q.widerstand_kpa);
        let exceeded = ratios.is_some_and(|r| r.iter().any(|&v| v > 1.))
            || pressure_ratio.is_some_and(|r| r > 1.);
        if zug > 0. {
            warnings.insert(format!(
                "{} · Zugfedern aktiv. Einseitigen Kontakt prüfen und erneut rechnen.",
                m.faelle[index]
            ));
        }
        if offen > 0. {
            warnings.insert(format!(
                "{} · Abhebende Federn. Teilkontakt und Netzempfindlichkeit prüfen.",
                m.faelle[index]
            ));
        }
        cases.push(Fall {
            case: m.faelle[index].clone(),
            index,
            family: family.to_owned(),
            factors,
            leading,
            profile,
            ratios,
            max_pressure: max,
            min_pressure: min,
            node,
            xyz_m: m.punkte[node],
            reaction,
            tension_area_m2: zug,
            open_spring_area_m2: offen,
            pressure_check,
            pressure_ratio,
            exceeded,
        });
    }
    if nur.is_none() && !cases.iter().any(|x| x.ratios.is_some()) {
        return Err("Der bestätigte Lauf enthält kein passendes GZG-Ergebnis.".into());
    }
    if geo.is_empty() {
        warnings.insert("Kein gesonderter GEO-Druckvergleich zugeordnet.".into());
    }
    if stations.len() == 2 {
        warnings.insert("Nur Endpunkte im Netz. Lokale Krümmung und Neigungsänderung nicht auflösbar. Netz verfeinern.".into());
    }
    let kritisch = cases
        .iter()
        .filter(|f| f.ratios.is_some() || f.pressure_ratio.is_some())
        .max_by(|a, b| a.maximum().total_cmp(&b.maximum()))
        .ok_or("Keine verwendbare Messung in der angeforderten Kombination.")?;
    let controlling_case = kritisch.case.clone();
    let max_ratio = kritisch.maximum();
    let input_key = l.schluessel(run);
    Ok(Profilreihe {
        confirmed: l.bestaetigt == input_key,
        input_key,
        member_id: l.platte.clone(),
        bedding: b.clone(),
        stations,
        area_m2: fl.values().sum(),
        cases,
        controlling_case,
        max_ratio,
        exceeded: max_ratio > 1.,
        warnings,
    })
}

pub(crate) fn bericht(v: &[Linie], s: &System, run: &str, m: &Netz, lauf: &Lauf) -> Value {
    let lines: Vec<_> = v
        .iter()
        .map(|q| {
            let fehler =
                |e: String| json!({"input":q,"memberId":q.platte,"open":[e],"confirmed":false});
            if v.iter().filter(|n| n.name.trim() == q.name.trim()).count() > 1 {
                return fehler("Linienbezeichnung mehrfach verwendet.".into());
            }
            match rechnen(q, s, run, m, lauf) {
                Err(e) => fehler(e),
                Ok(r) => {
                    let mut b = json!(r);
                    b["input"] = json!(q);
                    if !r.confirmed {
                        b["open"] =
                            json!(["Linie und Projektwerte für diesen Lauf noch nicht bestätigt."])
                    }
                    b
                }
            }
        })
        .collect();
    json!({"schema":"kionov.plate-settlement/1","run":run,"designApproved":false,"basis":s.norm.as_ref().map(|n|json!({"country":n.country,"region":n.region,"generation":n.generation,"basis":n.basis,"applicability":n.geltung,"synthetic":n.probe})),"criteria":ZIELE,"lines":lines,
    "method":"s = −uz. Δs = sB − sA. θ = Δs/L. f = s − (sA + θx). β je FE-Abschnitt = Δsᵢ/Δxᵢ − θ. Beträge gegen die dokumentierten Projektwerte. pᵢ = Rzᵢ/Aᵢ. Der GEO-Vergleich bezieht sich auf den höchsten Druckknoten der gesamten Platte.",
    "scope":"Knotenfedern und stückweise lineares Plattennetz. Lokale Projektkriterien. Für Setzungen im Baugrund, Interaktion, Bauzustände, Grundbruch, Gleiten, Kippen und Wasser eigene Nachweise führen."})
}
