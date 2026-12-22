//! Lastpfade aus der Konnektivität des tatsächlich gelösten Netzes und
//! getrennt davon die gleichzeitigen Knotenbilanzen des Gesamtgebäudes.
use crate::{
    fem::{norm, Lauf, Netz, Punkt},
    system::{kreuz, minus, System, R},
};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::atomic::{AtomicBool, Ordering},
};
mod graph;
mod kraefte;
mod sicht;
#[cfg(test)]
mod tests;
pub(crate) use graph::Graph;
pub(crate) use sicht::{Markierung, Sicht};
type Kraft = [f64; 6];

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Teilnetz {
    nodes: usize,
    members: BTreeSet<String>,
    supports: usize,
    restraint_rank: usize,
    conditional_supports: bool,
    missing_translation: [bool; 3],
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Anschluss {
    nodes: Vec<usize>,
    /// Nur gemeinsame FE-Kanten, keine künstliche Verbindung getrennter Ränder.
    edges: Vec<[usize; 2]>,
    point_m: Punkt,
    members: Vec<String>,
    support_dofs: [bool; 6],
    arms: Vec<usize>,
    point_load: bool,
    free_end: bool,
    point_only_shell_joint: bool,
    cases: Vec<Bilanz>,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
struct Bilanz {
    case: String,
    /// Reihenfolge von members. Wirkrichtung auf den gemeinsamen Knoten.
    from_members: Vec<Kraft>,
    /// Reihenfolge von arms.
    from_arms: Vec<Kraft>,
    applied: Kraft,
    support: Kraft,
    residual: Kraft,
    max_nodal_residual: Kraft,
    balanced: bool,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Pfad {
    start: usize,
    end: usize,
    length_m: f64,
    /// Über toward ab start entlang der jeweiligen Spalte bis end verfolgen.
    steps: usize,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bericht {
    schema: &'static str,
    run: String,
    convention: &'static str,
    topology: Graph,
    case_names: Vec<String>,
    balance_available: bool,
    unbalanced: usize,
    max_nodal_residual: Kraft,
    limitations: Vec<String>,
}
impl Bericht {
    pub(crate) fn luecken(&self) -> Vec<String> {
        let mut a = self.limitations.clone();
        if !self.balance_available && a.is_empty() {
            a.push("Anschlussbilanzen fehlen.".into());
        }
        a
    }
    pub(crate) fn neu(s: &System, run: &str, m: &Netz, l: &Lauf, stop: &AtomicBool) -> R<Self> {
        let graph = Graph::neu(m, s);
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        let mut b=Self{
            schema:"kionov.load-paths/1",run:run.into(),
            convention:"Global XYZ. kN, kNm um pointM. Wirkungen auf den gemeinsamen Knoten, positive Momente nach der rechten Hand. Schalenlasten stehen einschließlich konsistenter Ersatzknotenlasten unter applied. Stabstreckenlasten sind in fromMembers enthalten. Einträge in fromMembers und fromArms folgen members und arms. Wege in X/Y/Z sind geometrische Alternativen im gemeinsamen Netz.",
            topology:graph,case_names:m.faelle.clone(),balance_available:false,unbalanced:0,max_nodal_residual:[0.;6],limitations:vec![]
        };
        if !m.kontakt.is_empty() || m.polster.iter().any(|q| q.einseitig) {
            b.limitations.push("Lagerwege zeigen mögliche Auflager im Ausgangszustand. Einseitiger Kontakt kann sich je Fall öffnen. Reaktionen des jeweiligen Falls prüfen.".into());
        }
        if !m.verhalten.is_empty() {
            b.limitations.push("Der geometrische Weg enthält auch Stäbe, die je Lastfall ausfallen können. Kräfte am unverformten Bezug der jeweiligen Lösung.".into());
        }
        if b.topology.components.iter().any(|g| g.restraint_rank < 6) {
            b.limitations.push("Lagerbindungen begrenzen nicht alle räumlichen Starrkörperbewegungen. Modell und wirksame Freiheitsgrade prüfen.".into());
        }
        if let Err(x) = b.kraefte(m, l, stop) {
            if stop.load(Ordering::Relaxed) {
                return Err(x);
            }
            for q in &mut b.topology.joints {
                q.cases.clear()
            }
            b.unbalanced = 0;
            b.max_nodal_residual = [0.; 6];
            b.limitations.push(format!("Kraftübergabe offen · {x}"));
        } else {
            b.balance_available = true;
            if b.unbalanced > 0 {
                b.limitations.push(format!("{} Anschlussbilanzen mit offenem Gleichgewicht. Für diese Fälle keine belastbare Übergabe.",b.unbalanced));
            }
        }
        Ok(b)
    }
}
