//! Alle tragenden Teile des bestätigten Gebäudelaufs. Jede Fachzeile
//! verweist auf ihr Originalergebnis. Aus mehreren Nachweisen wird kein
//! künstlicher Schnittgrößensatz zusammengesetzt.
use crate::{
    arbeit::Ergebnis,
    bilanz::Rolle,
    entwurf::Stand,
    fem::Netz,
    plan::Plan,
    raum::fachwerte::{
        self,
        ergebnis::{Befund, Zeile},
    },
    system::{hash, Körper, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::collections::{BTreeMap, BTreeSet};

mod abgleich;
mod sicht;
#[cfg(test)]
mod tests;

#[cfg(test)]
pub(crate) fn pruefaufgabe(s: &mut Stand, id: &str, fach: usize, aufgabe: &str) {
    let mut v = Vorgabe {
        fach,
        aufgabe: aufgabe.to_owned(),
        quelle: "Synthetischer Vergleich am Gebäudemodell · keine Freigabe".into(),
        bearbeiter: "Softwaretest".into(),
        ..Default::default()
    };
    assert!(s.system.teile.iter().any(|t| t.id == id && v.voll(t)));
    v.bestaetigt = v.key(id, &basis(s, &s.system.bestaetigt));
    assert!(s.pruefplan.insert(id.to_owned(), v).is_none());
}
mod vorlage;
pub(crate) use sicht::{Sicht, Ziel};

pub(crate) type Vorgaben = BTreeMap<String, Vorgabe>;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(crate) struct Vorgabe {
    fach: usize,
    pflicht: BTreeSet<usize>,
    aufgabe: String,
    quelle: String,
    bearbeiter: String,
    vorlage: Option<Ursprung>,
    bestaetigt: String,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Ursprung {
    von: String,
    stand: String,
    lauf: String,
    feld: usize,
}
impl Vorgabe {
    fn key(&self, id: &str, basis: &str) -> String {
        let mut v = self.clone();
        v.bestaetigt.clear();
        hash(&("pruefplan-1", basis, id, v))
    }
    fn voll(&self, t: &Körper) -> bool {
        wahl(t).contains(&self.fach)
            && [&self.aufgabe, &self.quelle, &self.bearbeiter]
                .into_iter()
                .zip([4, 8, 2])
                .all(|(s, m)| s.trim().chars().count() >= m)
    }
}
pub(crate) fn vorrevision(v: &Vorgaben) -> Vorgaben {
    let mut neu = v.clone();
    for q in neu.values_mut() {
        q.bestaetigt.clear();
    }
    neu
}
fn wahl(t: &Körper) -> &'static [usize] {
    if t.flaeche {
        &[19, 34, 13, 27, 31, 32]
    } else if t.kaltprofil.is_some() {
        &[30]
    } else if t.stahlprofil.is_some() {
        &[6, 14, 17, 22]
    } else {
        &[33, 5, 7, 25]
    }
}
pub(crate) fn basis(s: &Stand, run: &str) -> String {
    let b = s
        .bewehrung
        .as_ref()
        .map(|b| (&b.quelle, &b.abgleich, b.daten.flaechenstand()));
    hash(&(
        run,
        fachwerte::eingaben(s),
        &s.felder,
        &s.auftrag,
        &s.sohllinien,
        b,
    ))
}
pub(crate) fn beleg(s: &Stand, p: &Plan, run: &str) -> Option<Value> {
    let b = s.bewehrung.as_ref()?;
    let art = bewehrung::Bereich::Flaechen;
    b.daten
        .bauteile()
        .iter()
        .any(|(_, a)| *a == art)
        .then(|| b.daten.flaechenbericht(run, b.passt_zu(s, p, art)))
}

const BERICHTE: &[(usize, &str)] = &[
    (5, "columnDesign"),
    (6, "steelDesign"),
    (7, "timberDesign"),
    (9, "foundationDesign"),
    (10, "concreteFireDesign"),
    (11, "timberConnections"),
    (12, "steelFireDesign"),
    (13, "masonryDesign"),
    (14, "compositeDesign"),
    (15, "timberFireDesign"),
    (16, "steelConnections"),
    (17, "aluminiumDesign"),
    (19, "concreteWallDesign"),
    (20, "timberDetails"),
    (21, "strutTieDesign"),
    (22, "plateGirderDesign"),
    (23, "timberFloorDesign"),
    (24, "groundDesign"),
    (25, "prestressDesign"),
    (26, "steelColumnBases"),
    (27, "timberWallDesign"),
    (28, "pileFoundationDesign"),
    (29, "steelFatigueDesign"),
    (30, "coldFormedSteelDesign"),
    (31, "timberCltDesign"),
    (32, "retainingWallDesign"),
    (33, "concreteBeamDesign"),
    (34, "reinforcedSurfaceDesign"),
    (38, "responseChecks"),
    (40, "plateSettlement"),
];
/// Für die GUI nur die Fachmodule aufrufen, keine neue FEM und kein
/// Serialisieren des gesamten globalen Ergebnisfelds.
fn teilberichte(s: &Stand, p: &Plan, e: &Ergebnis, run: &str) -> R<Value> {
    p.aktuell()?;
    if run != s.system.stand(p) || s.system.bestaetigt != run {
        return Err("Die Eingabe hat sich nach der Rechnung geändert.".into());
    }
    let mut r = json!({});
    let bereiche = crate::nachweise::liste(s);
    for &(id, k) in BERICHTE {
        let aktiv = bereiche.iter().any(|a| a.id == id && a.aktiv);
        let v = match id {
            34 => beleg(s, p, run),
            38 => Some(crate::bauwerkslauf::bemessung::ausgabe(
                &s.felder, &s.system, run, e,
            )),
            _ if aktiv || id == 6 && s.system.teile.iter().any(|t| t.stahlprofil.is_some()) => {
                Some(
                    fachwerte::auszug(id, s, run, &e.m, &e.l)
                        .unwrap_or_else(|x| json!({"run":run,"block":x})),
                )
            }
            _ => None,
        };
        if let Some(v) = v {
            r[k] = v;
        }
    }
    p.aktuell()?;
    Ok(r)
}

#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Fachwert {
    page: usize,
    title: &'static str,
    source: &'static str,
    index: usize,
    state: &'static str,
    label: String,
    notes: String,
    ratio: Option<f64>,
    case: Option<String>,
    case_index: Option<usize>,
    kind: Option<&'static str>,
    leading: Option<String>,
    factors: Option<BTreeMap<String, f64>>,
    blocked: bool,
    open: bool,
    exceeded: bool,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    missing_cases: Vec<String>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    recorded_cases: Vec<String>,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Teil {
    state: &'static str,
    member_id: String,
    source_id: Option<String>,
    storey: String,
    material: String,
    geometry: &'static str,
    elements: usize,
    selected: Option<usize>,
    required: BTreeSet<usize>,
    assignment_current: bool,
    response_families: BTreeMap<&'static str, usize>,
    checks: Vec<Fachwert>,
    mesh_open: Vec<String>,
    open: Vec<String>,
    conflicts: Vec<String>,
    exceeded: bool,
}
impl Teil {
    fn status(&self) -> &'static str {
        if self.exceeded {
            "Überschreitung"
        } else if !self.conflicts.is_empty() || self.checks.iter().any(|t| t.blocked) {
            "Gesperrt"
        } else if !self.open.is_empty() || !self.mesh_open.is_empty() {
            "Offen"
        } else {
            "Rechenwerte"
        }
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Liste {
    schema: &'static str,
    run: String,
    basis: String,
    revision: String,
    assignments: Vorgaben,
    members: Vec<Teil>,
    foundations: BTreeMap<String, Vec<Fachwert>>,
    detached: Vec<String>,
    global_open: Vec<String>,
    counts: BTreeMap<&'static str, usize>,
    design_approved: bool,
    scope: &'static str,
}

fn fachwert(
    id: usize,
    k: &'static str,
    titel: &'static str,
    z: &Zeile,
    m: &Netz,
    a: &Value,
) -> Fachwert {
    let mut r = Fachwert {
        page: id,
        title: titel,
        source: k,
        index: z.index,
        state: z.status().text(),
        label: z.kurz(),
        notes: z.info.clone(),
        ratio: z.eta,
        blocked: z.gesperrt,
        open: z.offen || z.eta.is_none(),
        exceeded: z.grenze || z.eta.is_some_and(|x| x > 1.),
        ..Default::default()
    };
    if let Some((i, fall)) = &z.fall {
        if m.faelle.get(*i) == Some(fall) {
            r.case = Some(fall.clone());
            r.case_index = Some(*i);
            r.kind = Some(m.familie(*i));
            if let Some(c) = m.design.iter().find(|f| f.case == *fall) {
                r.factors = Some(c.factors.clone());
                r.leading = c.leading.clone();
            } else if id == 40 {
                if let Some(c) = a["lines"][z.index]["cases"].as_array().and_then(|v| {
                    v.iter()
                        .find(|v| v["case"] == *fall && v["family"] == "PROJECT_GEO")
                }) {
                    r.factors = serde_json::from_value(c["factors"].clone()).ok();
                    r.kind = Some("PROJECT_GEO");
                }
            }
        }
    }
    abgleich::faelle(&mut r, a, m);
    if !r.missing_cases.is_empty() {
        r.open = true;
    }
    if r.open != z.offen || r.blocked != z.gesperrt {
        let mut stand = z.clone();
        stand.offen = r.open;
        stand.gesperrt = r.blocked;
        r.state = stand.status().text();
        r.label = stand.kurz();
    }
    r
}

fn aufstellen(s: &Stand, run: &str, e: &Ergebnis, a: &Value) -> Liste {
    let m = &e.m;
    let mut teile = BTreeMap::new();
    let mut detached = vec![];
    let mut foundations = BTreeMap::new();
    let mut global_open = e.wege.luecken();
    let basis = basis(s, run);
    if !e.eingang.deckt(run, m) {
        global_open.push("Lastbilanz passt nicht zu allen Ergebnisfällen.".into());
    }
    if s.system.bestaetigt != run || m.faelle.len() != e.l.faelle.len() {
        global_open.push("Gesamtmodell oder Bestätigung geändert.".into());
    }
    if let Err(x) = crate::arbeit::materialpruefung(s) {
        global_open.push(x);
    }
    if m.design.is_empty() {
        global_open.push("Klassifizierte Kombinationen fehlen.".into());
    }
    if s.system.norm.as_ref().is_some_and(|n| n.probe) {
        global_open.push("Synthetische Projektannahmen. Keine Nachweisfreigabe.".into());
    }
    let fach = crate::nachweise::liste(s);
    let tragend = s
        .system
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend)
        .map(|t| (t.id.as_str(), t))
        .collect::<BTreeMap<_, _>>();
    for (&id, t) in &tragend {
        let mut z = Teil {
            member_id: id.into(),
            storey: t.geschoss.clone(),
            material: t.material.clone(),
            geometry: if t.flaeche { "Fläche" } else { "Stab" },
            mesh_open: crate::bauwerkslauf::bemessung::messziel(e, id),
            ..Default::default()
        };
        if let Some(b) = e.teile.members.get(id) {
            z.elements = b.elements;
            z.source_id = b.parent.clone();
            for (&typ, g) in &b.response.familien {
                z.response_families.insert(typ, g.faelle.len());
                if !g.nur_endkraefte.is_empty() {
                    z.open.push(format!("{typ} · Nur Endschnitte erfasst."));
                }
                if !g.ohne_feldweg.is_empty() {
                    z.open.push(format!("{typ} · Feldweg unvollständig."));
                }
            }
            z.open.extend(b.response.offen.iter().cloned());
        } else {
            z.conflicts
                .push("Kein eindeutig zugeordneter FEM-Anteil.".into());
        }
        if let Some(b) = s.pruefplan.get(id) {
            z.selected = (b.fach != 0).then_some(b.fach);
            if let Some(i) = z.selected {
                z.required.insert(i);
            }
            z.required.extend(&b.pflicht);
            z.assignment_current = b.voll(t) && b.bestaetigt == b.key(id, &basis);
            if z.selected.is_some_and(|i| !wahl(t).contains(&i)) {
                z.conflicts
                    .push("Zugewiesener Hauptnachweis passt nicht zur Geometrie.".into());
            }
        }
        if t.bettung.is_some() {
            z.required.insert(40);
        }
        teile.insert(id, z);
    }
    for id in s
        .pruefplan
        .keys()
        .filter(|t| !teile.contains_key(t.as_str()))
    {
        detached.push(format!(
            "{id} · Zuordnung ohne tragendes Bauteil. Revision prüfen."
        ));
    }
    for &(id, k) in BERICHTE {
        let Some(v) = a.get(k) else { continue };
        if id == 38 && v["fields"].as_array().is_some_and(|v| v.is_empty()) {
            continue;
        }
        let titel = fach.iter().find(|f| f.id == id).map_or(k, |f| f.name);
        if v["run"] != run {
            detached.push(format!("{titel} · Abweichender oder fehlender Lauf."));
            continue;
        }
        if let Some(x) = v["block"].as_str() {
            detached.push(format!("{titel} · {x}"));
            continue;
        }
        match Befund::lesen(id, v, s, m) {
            Err(x) => detached.push(format!("{titel} · {x}")),
            Ok(b) => {
                detached.extend(b.ohne.into_iter().map(|x| format!("{titel} · {x}")));
                for (teil, rows) in b.teile {
                    let ziel = if matches!(id, 9 | 24 | 28) {
                        foundations.entry(teil).or_insert_with(Vec::new)
                    } else if let Some(t) = teile.get_mut(teil.as_str()) {
                        &mut t.checks
                    } else {
                        detached.push(format!("{titel} · {teil} ohne aktive Zuordnung."));
                        continue;
                    };
                    for row in rows {
                        ziel.push(fachwert(id, k, titel, &row, m, v));
                    }
                }
            }
        }
    }
    let mut counts = BTreeMap::new();
    for (id, z) in &mut teile {
        abgleich::beurteilen(z, tragend[id], s, &fach);
        z.state = z.status();
        *counts.entry(z.state).or_insert(0) += 1;
    }
    Liste{schema:"kionov.material-schedule/1",run:run.into(),basis,revision:s.system.revision.clone(),assignments:s.pruefplan.clone(),
        members:teile.into_values().collect(),foundations,detached,global_open,counts,design_approved:false,
        scope:"Arbeitsstand aller tragenden Teile. Quotienten je Verfahren, Grenzwerte und Herkunft im jeweiligen Fachbericht. Kombinationen beziehen sich auf reale Gebäudefälle. Numerische Konvergenz, Teilschnitte und ausstehende Sondernachweise separat beurteilen."}
}
pub(crate) fn bericht(s: &Stand, run: &str, e: &Ergebnis, a: &Value) -> Value {
    json!(aufstellen(s, run, e, a))
}

pub(crate) fn karte(s: &Stand, p: &Plan, run: &str, e: &Ergebnis) -> R<Befund> {
    let liste = aufstellen(s, run, e, &teilberichte(s, p, e, run)?);
    let mut b = Befund::default();
    b.ohne.extend(liste.global_open);
    b.ohne.extend(liste.detached);
    for (i, t) in liste.members.into_iter().enumerate() {
        let zeile = Zeile {
            index: i,
            abschnitt: t.material,
            uebersicht: true,
            titel: format!("{} Fachzeilen · {} Elemente", t.checks.len(), t.elements),
            gesperrt: !t.conflicts.is_empty() || t.checks.iter().any(|w| w.blocked),
            grenze: t.exceeded,
            offen: !t.open.is_empty() || !t.mesh_open.is_empty(),
            info: t
                .conflicts
                .into_iter()
                .chain(t.open)
                .chain(t.mesh_open)
                .chain(
                    t.checks
                        .into_iter()
                        .map(|w| format!("{} · {}", w.title, w.label)),
                )
                .collect::<Vec<_>>()
                .join("\n"),
            ..Default::default()
        };
        b.teile.insert(t.member_id, vec![zeile]);
    }
    Ok(b)
}
