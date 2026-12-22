//! Optionale Gegenrechnung im selben Gesamtmodell. Nur die beiden Parameter
//! der Diskretisierung ändern sich. Der zweite Lauf ersetzt weder das
//! bestätigte Netz noch die Bemessungsschnittgrößen des ersten Laufs.
use super::{qualitaet, Kennwerte};
use crate::{
    bauwerkslauf,
    fem::{self, norm, Lauf, Netz, Punkt},
    plan::Plan,
    system::{minus, System, R},
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};

#[cfg(test)]
mod anschlussprobe;
mod befund;
mod flaechen;
pub(crate) mod folge;
mod lager;
mod wegfeld;
pub(crate) use lager::variante::Lagerbild;
mod ziel;
use crate::bauwerkslauf::schnitte;
mod sicht;
mod staebe;
mod vergleich;
pub(crate) use sicht::eingabe;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Vorgabe {
    pub teilung: usize,
    pub zielweite: Option<f64>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub auszug: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) lagerbild: Option<Box<Lagerbild>>,
}

impl Vorgabe {
    /// Gleiche Kanten und Linien im Ausgangsraster beibehalten, jedes
    /// Teilintervall halbieren. Die Abdeckung wird aus den erzeugten
    /// Elementen ermittelt, unabhängig von der Wahl der Parameter.
    fn halbieren(&mut self, teilung: usize, zielweite: Option<f64>) -> R<()> {
        if !(1..=12).contains(&teilung) {
            return Err("Für die Halbierung eine Grundteilung von 1 bis 12 wählen.".into());
        }
        self.teilung = 2 * teilung;
        self.zielweite = zielweite;
        Ok(())
    }

    fn pruefen(&self, s: &System) -> R<()> {
        if self.teilung > 24 || self.teilung < s.teilung || self.teilung == 0 {
            return Err(
                "Kontrollnetz · Teilung mindestens wie im Ausgangsnetz und höchstens 24 wählen."
                    .into(),
            );
        }
        if self.zielweite.is_some_and(|x| !(0.001..=500.).contains(&x))
            || s.zielweite
                .is_some_and(|h| self.zielweite.is_none_or(|x| x > h))
        {
            return Err("Kontrollnetz · Bisherige Zielweite beibehalten oder verkleinern, mindestens 0,001 m.".into());
        }
        if self.teilung == s.teilung
            && self.zielweite == s.zielweite
            && !s.verdichtung.iter().any(|b| b.zusaetzlich > 0)
        {
            return Err("Kontrollnetz · Teilung erhöhen, Zielweite verkleinern oder lokal weiter verdichten.".into());
        }
        if !self.auszug.is_empty()
            && !s
                .teile
                .iter()
                .any(|t| t.id == self.auszug && t.rolle == crate::bilanz::Rolle::Tragend)
        {
            return Err("Kontrollnetz · Gewünschtes Bauteil trägt nicht oder fehlt in dieser Revision. Auswahl prüfen.".into());
        }
        Ok(())
    }
}

pub(crate) struct Zweitnetz {
    pub m: Arc<Netz>,
    run: String,
    pub qualitaet: Kennwerte,
    quelle: Option<Box<Plan>>,
}
pub(crate) fn vorbereiten(s: &System, p: &Plan, m: &Netz) -> R<Option<Arc<Zweitnetz>>> {
    if s.kontrollnetz.is_none() {
        return Ok(None);
    }
    let mut zweite = s.clone();
    uebernehmen(&mut zweite, false)?;
    let neu = zweite.netz(p).map_err(|e| format!("Kontrollnetz · {e}"))?;
    gleiches_system(m, &neu)?;
    if let Some(v) = s.kontrollnetz.as_ref().and_then(|v| v.lagerbild.as_ref()) {
        v.vorbereiten(s, m, &neu)
            .map_err(|e| format!("Lagerungsvariante · {e}"))?;
    }
    if let Some(a) = &s.netzfolge {
        a.groesse(&neu)?;
    }
    Ok(Some(Arc::new(Zweitnetz {
        qualitaet: qualitaet(&neu),
        m: Arc::new(neu),
        run: zweite.stand(p),
        quelle: s.netzfolge.as_ref().map(|_| Box::new(p.clone())),
    })))
}
fn gleiches_system(m: &Netz, neu: &Netz) -> R<()> {
    if neu.punkte.len() <= m.punkte.len()
        || neu.schalen.len() + neu.staebe.len() <= m.schalen.len() + m.staebe.len()
    {
        return Err(
            "Kontrollnetz · Die Änderung erzeugt kein feineres Gesamtmodell. Netzparameter ändern."
                .into(),
        );
    }
    if neu.faelle != m.faelle
        || neu.basisanzahl != m.basisanzahl
        || neu.regelstand != m.regelstand
        || neu.iteration != m.iteration
        || neu.design.len() != m.design.len()
        || m.design.iter().zip(&neu.design).any(|(a, b)| {
            a.case != b.case
                || a.kind != b.kind
                || a.leading != b.leading
                || a.formel != b.formel
                || a.factors != b.factors
        })
    {
        return Err("Kontrollnetz · Fälle, Einwirkungen oder Rechenansatz weichen ab.".into());
    }
    Ok(())
}
/// Übernimmt exakt die Parameter, die den geprüften zweiten Lauf erzeugen.
/// Rein lokale oder gleichmäßige Verfeinerungen lassen sich um genau
/// eine weitere Halbierung fortsetzen. Keine Bestätigung erben.
fn uebernehmen(s: &mut System, weiter: bool) -> R<()> {
    let v = s.kontrollnetz.as_ref().ok_or("Kontrollnetz fehlt.")?;
    v.pruefen(s)?;
    let lokal = v.teilung == s.teilung && v.zielweite == s.zielweite;
    let einheitlich = v.teilung == 2 * s.teilung
        && v.zielweite == s.zielweite
        && v.teilung <= 12
        && !s.verdichtung.iter().any(|b| b.zusaetzlich > 0);
    if s.verdichtung
        .iter()
        .any(|b| b.stufen as usize + b.zusaetzlich as usize > 4)
    {
        return Err("Mehr als vier lokale Halbierungen sind nicht vorgesehen.".into());
    }
    if weiter
        && !einheitlich
        && (!lokal
            || !s.verdichtung.iter().any(|b| b.zusaetzlich > 0)
            || s.verdichtung
                .iter()
                .any(|b| b.zusaetzlich > 0 && b.stufen + b.zusaetzlich >= 4))
    {
        return Err("Nur unveränderte Grundraster mit lokalen Stufen bis vier oder gleichmäßige Halbierungen bis Teilung 24 fortsetzen.".into());
    }
    s.teilung = v.teilung;
    s.zielweite = v.zielweite;
    for b in &mut s.verdichtung {
        let aktiv = b.zusaetzlich > 0;
        b.kontrollieren();
        if weiter && aktiv {
            b.zusaetzlich = 1
        }
    }
    if weiter && einheitlich {
        if let Some(k) = s.kontrollnetz.as_mut() {
            k.halbieren(s.teilung, s.zielweite)?;
        }
    } else if !weiter {
        s.kontrollnetz = None;
        s.netzfolge = None;
    }
    s.bestaetigt.clear();
    Ok(())
}
fn abbrechen(stop: &AtomicBool) -> R<()> {
    if stop.load(Ordering::Relaxed) {
        Err("Gegenrechnung abgebrochen.".into())
    } else {
        Ok(())
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bericht {
    schema: &'static str,
    pub(crate) run: String,
    comparison_run: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) adaptive: Option<folge::Folge>,
    /// Für die Zuordnung aller Stations-, Rand- und Eckangaben, auch bei
    /// nicht geschachtelter oder nur örtlicher Verfeinerung.
    #[serde(skip_serializing_if = "Option::is_none")]
    refined_topology: Option<Topologie>,
    reference: Modell,
    refined: Modell,
    common_nodes: usize,
    patches: usize,
    /// Geometrie aller aus dem zweiten Netz zitierten Dreiecke.
    refined_faces: BTreeMap<usize, Quellfeld>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    refined_bars: Vec<Quellstab>,
    // Nachträglich gesetzte Messstrecken brauchen die zum bestätigten
    // Gesamtlauf gehörenden Feldwege. Kein weiterer Lauf am Einzelstab.
    #[serde(skip)]
    stabdaten: Option<(Arc<Netz>, Lauf)>,
    unsupported_members: BTreeMap<String, String>,
    pub(crate) ziel: ziel::Pruefung,
    support_balance: lager::Bilanz,
    #[serde(skip_serializing_if = "Option::is_none")]
    support_sensitivity: Option<lager::variante::Studie>,
    pub(crate) member_envelopes: bauwerkslauf::bauteile::Katalog,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(crate) section_balance: Option<schnitte::Bericht>,
    cases: Vec<Fall>,
    #[serde(skip_serializing_if = "Option::is_none")]
    member: Option<Auszug>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Topologie {
    schema: &'static str,
    run: String,
    members: Vec<String>,
    points_m: Vec<Punkt>,
    /// Elementindex entspricht der Zeilennummer. Die erste Zahl ist
    /// jeweils der Index in members, danach folgen die FE-Knoten.
    shells: Vec<(usize, Vec<usize>)>,
    bars: Vec<(usize, [usize; 2])>,
    support_nodes: Vec<usize>,
}
impl Topologie {
    fn neu(m: &Netz, run: &str) -> Self {
        let members = m
            .schalen
            .iter()
            .map(|f| &f.2)
            .chain(m.staebe.iter().map(|f| &f.4))
            .cloned()
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect::<Vec<_>>();
        let ids = members
            .iter()
            .enumerate()
            .map(|(i, k)| (k, i))
            .collect::<BTreeMap<_, _>>();
        Self {
            schema: "kionov.mesh-topology/1",
            run: run.to_owned(),
            points_m: m.punkte.clone(),
            shells: m
                .schalen
                .iter()
                .map(|(k, _, id)| (ids[id], k.clone()))
                .collect(),
            bars: m
                .staebe
                .iter()
                .map(|(a, b, _, _, id)| (ids[id], [*a, *b]))
                .collect(),
            support_nodes: m.lager.iter().copied().collect(),
            members,
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quellfeld {
    id: String,
    coordinates_m: [Punkt; 3],
    thickness_m: f64,
    axes: [Punkt; 3],
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Quellstab {
    id: String,
    coordinates_m: [Punkt; 2],
    releases: [bool; 2],
}
impl Bericht {
    pub(crate) fn stabdaten(&self) -> Option<(&Netz, &Lauf)> {
        self.stabdaten.as_ref().map(|(m, l)| (m.as_ref(), l))
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Modell {
    subdivisions: usize,
    target_m: Option<f64>,
    nodes: usize,
    shells: usize,
    bars: usize,
    supports: usize,
    quality: Kennwerte,
}
impl Modell {
    fn neu(m: &Netz, teilung: usize, h: Option<f64>) -> Self {
        Self {
            subdivisions: teilung,
            target_m: h,
            nodes: m.punkte.len(),
            shells: m.schalen.len(),
            bars: m.staebe.len(),
            supports: m.lager.len(),
            quality: qualitaet(m),
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Auszug {
    id: String,
    common_nodes: usize,
    patches: usize,
    cases: Vec<Fall>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Fall {
    case: String,
    family: &'static str,
    reference_load: [f64; 6],
    refined_load: [f64; 6],
    reference_error: f64,
    refined_error: f64,
    /// Unveränderte Quellvektoren der Mittelwerte im Kontrollnetz.
    refined_shell_values: BTreeMap<usize, [f64; 8]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    shear_diagnosis: Option<befund::Hilfe>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    shear_fields: BTreeMap<String, flaechen::Schubfeld>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    displacement_fields: BTreeMap<String, wegfeld::Wegfeld>,
    #[serde(skip_serializing_if = "Option::is_none")]
    face_comparison: Option<Arc<Vec<[f64; 4]>>>,
    rows: BTreeMap<&'static str, Zeile>,
}
impl Bericht {
    pub(crate) fn farbwerte(&self, m: &Netz, l: &mut Lauf) -> R<()> {
        if self.cases.len() != l.faelle.len() || m.faelle.len() != l.faelle.len() {
            return Err("Netzvergleich und Gesamtlauf gehören nicht zum selben Stand.".into());
        }
        for ((a, b), name) in self.cases.iter().zip(&mut l.faelle).zip(&m.faelle) {
            if a.case != *name
                || a.face_comparison.as_ref().map_or(0, |x| x.len()) != m.schalen.len()
            {
                return Err("Unvollständige Schalenkarte im Netzvergleich.".into());
            }
            b.netzvergleich = a.face_comparison.clone();
        }
        Ok(())
    }
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Zeile {
    unit: &'static str,
    reference: Option<Probe>,
    refined: Option<Probe>,
    largest_change: Option<Differenz>,
    /// Mittel des feinen Felds am Ort der ursprünglichen Schalenspitze.
    #[serde(skip_serializing_if = "Option::is_none")]
    at_reference_peak: Option<Probe>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Differenz {
    reference: Probe,
    refined: Probe,
    delta: f64,
}
#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Probe {
    value: f64,
    xyz_m: Punkt,
    element: &'static str,
    id: String,
    index: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    x_m: Option<f64>,
    #[serde(skip_serializing_if = "str::is_empty")]
    side: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    axes: Option<[Punkt; 3]>,
    vector: Vec<f64>,
    /// Bei einer Mittelung verweist index auf das Ausgangsdreieck.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    weights: Vec<(usize, f64)>,
    /// Pro Teilfläche Schwerpunkt und dort ausgewerteter affiner Ergebnisvektor.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    samples: Vec<(usize, Punkt, [f64; 8])>,
}
impl Probe {
    fn wert(mut self, v: f64) -> Self {
        self.value = v;
        self
    }
}
impl Fall {
    fn zeile(&mut self, name: &'static str, unit: &'static str) -> &mut Zeile {
        self.rows.entry(name).or_insert_with(|| Zeile {
            unit,
            ..Default::default()
        })
    }
}
impl Zeile {
    fn spitze(&mut self, neu: bool, v: f64, ort: impl FnOnce() -> Probe) {
        let q = if neu {
            &mut self.refined
        } else {
            &mut self.reference
        };
        if q.as_ref().is_none_or(|p| p.value.abs() < v.abs()) {
            *q = Some(ort().wert(v));
        }
    }
    fn paar(&mut self, a: f64, b: f64, ort: impl FnOnce() -> (Probe, Probe)) {
        let delta = b - a;
        if self
            .largest_change
            .as_ref()
            .is_none_or(|p| p.delta.abs() < delta.abs())
        {
            let (x, y) = ort();
            self.largest_change = Some(Differenz {
                reference: x.wert(a),
                refined: y.wert(b),
                delta,
            });
        }
    }
}

/// Nur die zweite Diskretisierung wird neu aufgebaut. Der Grundlauf bleibt
/// derselbe, den Ansicht, Bauteilnachweise und Übergabe verwenden.
pub(crate) fn rechnen(
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    z: &Zweitnetz,
    stop: &AtomicBool,
    schnitte: &schnitte::Bericht,
) -> R<Bericht> {
    let eingabe = s
        .kontrollnetz
        .as_ref()
        .ok_or("Kontrollnetz wurde nicht beauftragt.")?;
    if run.is_empty() || run != s.bestaetigt || s.pruefer.trim().is_empty() {
        return Err("Gegenrechnung setzt ein bestätigtes Tragwerk voraus.".into());
    }
    abbrechen(stop)?;
    let b = z.m.as_ref();
    let mut ziel = ziel::Pruefung::neu(s);
    let feld = flaechen::Flächen::abbilden(m, b, stop, &mut ziel)?;
    let g = fem::mit_abbruch(b, false, stop).map_err(|e| format!("Kontrollnetz · {e}"))?;
    abbrechen(stop)?;
    let mut modell = vergleich::Rechnung {
        m,
        l,
        b,
        g: &g,
        stop,
        feld: &feld,
        offen: BTreeMap::new(),
        ziel,
    };
    let auszug = modell.auswerten(s, "")?;
    let member = if eingabe.auszug.is_empty() {
        None
    } else {
        Some(modell.auswerten(s, &eingabe.auszug)?)
    };
    abbrechen(stop)?;
    let mut refined_faces = BTreeMap::new();
    for f in auszug
        .cases
        .iter()
        .chain(member.iter().flat_map(|x| &x.cases))
    {
        for &i in f.refined_shell_values.keys() {
            if refined_faces.contains_key(&i) {
                continue;
            }
            let (q, t, name) = &b.schalen[i];
            refined_faces.insert(
                i,
                Quellfeld {
                    id: name.clone(),
                    coordinates_m: std::array::from_fn(|j| b.punkte[q[j]]),
                    thickness_m: *t,
                    axes: *b.basis(i, name).ok_or("Schalenbezug fehlt.")?,
                },
            );
        }
    }
    let mut section_balance = (s.schnitte.is_some()
        || !s.auflagerflaechen.is_empty()
        || schnitte.shear_recovery.is_some())
    .then(|| schnitte::Bericht::neu(s, &z.run, b, &g, stop))
    .transpose()?;
    if let Some(q) = &mut section_balance {
        feld.schubfelder(m, b, schnitte, q, &mut modell.ziel, stop)?;
        for (u, v) in schnitte.cuts.iter().zip(&mut q.cuts) {
            abbrechen(stop)?;
            if let (Some(a), Some(z)) = (&u.boundary, &mut v.boundary) {
                z.aufloesung(a, m, b)
                    .map_err(|e| format!("{} · {e}", u.plane.name))?;
                for p in &z.mesh_resolution {
                    if !p.fully_finer {
                        let name = format!("{} · {} · {}", u.plane.name, p.member, p.side);
                        modell.ziel.offen.insert(name,format!("Nur {:.2} % von {:.4} m der Schnittlänge in beiden Richtungen feiner belegt. Verdichtungsbereich prüfen.",p.finer_share*100.,p.length_m));
                    }
                }
            }
        }
        modell.ziel.schnitte(schnitte, q)?;
    }
    for (id, m) in &modell.offen {
        modell.ziel.offen.insert(id.clone(), m.clone());
    }
    let support_balance = lager::Bilanz::neu(s, &mut modell, schnitte, section_balance.as_ref())?;
    let support_sensitivity = eingabe
        .lagerbild
        .as_ref()
        .map(|v| {
            v.rechnen(s, [run, &z.run], &modell, &support_balance)
                .map_err(|e| format!("Lagerungsvariante · {e}"))
        })
        .transpose()?;
    modell.ziel.abschliessen();
    let adaptive = if let Some(a) = &s.netzfolge {
        let p = z
            .quelle
            .as_ref()
            .ok_or("Die PLAN-Quelle für die Netzfolge fehlt.")?;
        Some(a.rechnen(
            s,
            p,
            run,
            &z.run,
            &modell,
            schnitte,
            section_balance.as_ref(),
        )?)
    } else {
        None
    };
    if let Some(c) = section_balance
        .as_mut()
        .and_then(|v| v.shear_recovery.as_mut())
    {
        c.raster_freigeben();
    }
    let member_envelopes = bauwerkslauf::bauteile::Katalog::neu(s, b, &g, &z.run, stop)?;
    if member_envelopes
        .members
        .keys()
        .any(|id| !modell.ziel.coverage.contains_key(id) && !modell.ziel.offen.contains_key(id))
    {
        return Err("Fehlender Bauteilbezug beim Vergleich der Hüllwerte.".into());
    }
    let refined_bars = b
        .staebe
        .iter()
        .enumerate()
        .map(|(i, &(a, v, _, _, ref id))| Quellstab {
            id: id.clone(),
            coordinates_m: [b.punkte[a], b.punkte[v]],
            releases: b.frei.get(&i).copied().unwrap_or_default(),
        })
        .collect();
    let (unsupported_members, ziel) = (modell.offen, modell.ziel);
    let stabdaten = if b.staebe.is_empty() || b.iteration.is_some() {
        None
    } else {
        let mut daten = g;
        // Nur Translationen, Drehungen und Endkräfte werden zur exakten
        // Wiederherstellung der Stabfelder benötigt.
        for f in &mut daten.faelle {
            f.schalen = Vec::new();
            f.mitte = Vec::new();
            f.armkraefte = Vec::new();
            f.lager = Vec::new();
            f.my = Vec::new();
        }
        Some((z.m.clone(), daten))
    };
    Ok(Bericht {
        adaptive,
        refined_bars,
        stabdaten,
        support_balance,
        support_sensitivity,
        member_envelopes,
        schema: "kionov.mesh-study/1",
        run: run.into(),
        comparison_run: z.run.clone(),
        refined_topology: (s.innenrotation || s.schubkontrolle || !s.auflagerflaechen.is_empty())
            .then(|| Topologie::neu(b, &z.run)),
        reference: Modell::neu(m, s.teilung, s.zielweite),
        refined: Modell::neu(b, eingabe.teilung, eingabe.zielweite),
        common_nodes: auszug.common_nodes,
        patches: auszug.patches,
        unsupported_members,
        ziel,
        section_balance,
        cases: auszug.cases,
        member,
        refined_faces,
    })
}
