//! Auflager beider Netze nach physischer Lagerdefinition vergleichen.
//! Punktreaktionen nur in den tatsächlich am Punkt gehaltenen Richtungen.
//! Für Linien und Sohlen interessieren die Resultierenden mit Hebelarm,
//! nicht die von der Einflusslänge abhängige größte Einzelreaktion.
use super::*;
use crate::{
    bauwerkslauf::schnitte::{addiere, Kraft},
    system::plus,
};
use std::collections::BTreeSet;

mod sicht;
#[cfg(test)]
mod tests;
pub(super) mod variante;

type Paar = [Kraft; 2];
const RICHTUNG: [&str; 6] = ["Rx", "Ry", "Rz", "Mx", "My", "Mz"];

#[derive(Eq, PartialEq, Ord, PartialOrd)]
enum Herkunft {
    Punkt(usize),
    Linie(Vec<usize>),
    Polster(usize),
    Platte(String),
}
type Zuordnung = BTreeMap<Herkunft, BTreeMap<usize, Kraft>>;
fn raster(p: Punkt) -> [i64; 3] {
    p.map(|x| (x * 1e9).round() as i64)
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Anteil {
    node: usize,
    reaction_index: usize,
    xyz_m: Punkt,
    weight: Kraft,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gruppe {
    kind: &'static str,
    name: String,
    point_index: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pad_index: Option<usize>,
    line_indices: Vec<usize>,
    member_ids: BTreeSet<String>,
    origin_m: Punkt,
    reference: Vec<Anteil>,
    refined: Vec<Anteil>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Eintrag {
    case: String,
    family: &'static str,
    /// Reihenfolge von groups, Paar [Ausgang, Kontrolle] je Gruppe.
    reactions: Vec<Paar>,
    /// Für beide Netze die Differenz zur Gesamtsumme des Lösers am Ursprung.
    residual: Paar,
    cuts: Vec<Gegenseite>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Gegenseite {
    name: String,
    origin_m: Punkt,
    geometric: bool,
    external: Paar,
    supports: Paar,
    internal: Paar,
    residual: Paar,
    /// Index in groups und bereits zur Schnittebene verschobene Beiträge.
    parts: Vec<(usize, Paar)>,
    detail_open: Option<&'static str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Bilanz {
    schema: &'static str,
    groups: Vec<Gruppe>,
    cases: Vec<Eintrag>,
    design_approved: bool,
    /// Überschreitung mit Fall und Lage je Lagergruppe. Keine Wertung
    /// der Gruppe, wenn projektbezogene Prüfziele fehlen.
    exceeded: usize,
    input_limits: Option<schnitte::Grenzen>,
    open: Vec<String>,
}

fn zuordnen(s: &System, m: &Netz) -> R<Zuordnung> {
    let mut aus = Zuordnung::new();
    let nach_ort = m
        .lager
        .iter()
        .map(|&n| (raster(m.punkte[n]), n))
        .collect::<BTreeMap<_, _>>();
    if nach_ort.len() != m.lager.len() {
        return Err("Mehrere Reaktionsknoten am selben Ort.".into());
    }
    for (i, p) in s.lager.iter().enumerate() {
        let n = *nach_ort
            .get(&raster(p.ort))
            .ok_or_else(|| format!("Punktlager {} fehlt im Netz.", i + 1))?;
        let w = std::array::from_fn(|j| if p.fix[j] || p.feder[j] > 0. { 1. } else { 0. });
        aus.entry(Herkunft::Punkt(i)).or_default().insert(n, w);
    }
    linien(s, m, &mut aus)?;
    let mut polster = BTreeSet::new();
    for feld in &m.polster {
        let w = aus.entry(Herkunft::Polster(feld.index)).or_default();
        for &n in &feld.knoten {
            w.entry(n).or_default()[2] = 1.;
            polster.insert(n);
        }
    }
    let bettung = s
        .teile
        .iter()
        .filter(|t| t.bettung.is_some())
        .map(|t| t.id.as_str())
        .collect::<BTreeSet<_>>();
    for (q, _, id) in &m.schalen {
        if bettung.contains(id.as_str()) {
            let w = aus.entry(Herkunft::Platte(id.clone())).or_default();
            for &n in q {
                w.entry(n).or_default()[2] = 1.;
            }
        }
    }
    let mut summen = BTreeMap::<usize, Kraft>::new();
    for feld in aus.values() {
        for (&n, f) in feld {
            if !m.lager.contains(&n) {
                return Err(format!("K{n} ohne zugehöriges Auflager."));
            }
            let s = summen.entry(n).or_default();
            for j in 0..6 {
                if !f[j].is_finite() || !(0. ..=1.).contains(&f[j]) {
                    return Err(format!("K{n} · Anteil der Lagerreaktion unzulässig."));
                }
                s[j] += f[j];
            }
        }
    }
    for n in &m.lager {
        let w = summen
            .get(n)
            .ok_or_else(|| format!("K{n} · Reaktionsquelle fehlt."))?;
        for j in 0..6 {
            let aktiv = m.fix.get(n).is_some_and(|x| x[j])
                || m.federn.get(n).is_some_and(|x| x[j] > 0.)
                || (j == 2 && polster.contains(n));
            let ziel = if aktiv { 1. } else { 0. };
            if (w[j] - ziel).abs() > 1e-10 {
                return Err(format!(
                    "K{n} · {} fehlt oder ist mehreren Lagern zugerechnet.",
                    RICHTUNG[j]
                ));
            }
        }
    }
    Ok(aus)
}

// Ein fest gehaltener gemeinsamer Eckknoten hat je Richtung nur eine
// Reaktion. Einzelne Linien ohne Zwischenknoten würden beim Verfeinern
// scheinbar neu hinzukommen. Darum feste, verbundene Linien je Richtung
// gemeinsam bilanzieren. Parallele Federn bleiben getrennt.
fn linien(s: &System, m: &Netz, aus: &mut Zuordnung) -> R<()> {
    fn wurzel(v: &mut [usize], mut i: usize) -> usize {
        while v[i] != i {
            v[i] = v[v[i]];
            i = v[i];
        }
        i
    }
    let anteile = crate::linienlager::reaktionsanteile(s, m)?;
    for j in 0..6 {
        let mut v = (0..s.linienlager.len()).collect::<Vec<_>>();
        let teile = anteile.iter().filter(|q| q.1 == j);
        for (_, _, e, _) in teile.clone() {
            for &i in e.iter().skip(1) {
                let a = wurzel(&mut v, e[0]);
                let b = wurzel(&mut v, i);
                v[a.max(b)] = a.min(b);
            }
        }
        let mut ketten = BTreeMap::<usize, Vec<usize>>::new();
        for i in 0..v.len() {
            let a = wurzel(&mut v, i);
            ketten.entry(a).or_default().push(i);
        }
        let mut gruppen = BTreeMap::<usize, BTreeMap<usize, f64>>::new();
        for (n, _, e, f) in teile {
            let k = *e.first().ok_or("Linienlager ohne Herkunft.")?;
            *gruppen.entry(v[k]).or_default().entry(*n).or_default() += f;
        }
        for (k, gewichte) in gruppen {
            let g = aus
                .entry(Herkunft::Linie(ketten.remove(&k).unwrap()))
                .or_default();
            for (n, w) in gewichte {
                g.entry(n).or_default()[j] = w;
            }
        }
    }
    Ok(())
}
fn mitte(v: &[Anteil]) -> Punkt {
    let mut a = v[0].xyz_m;
    let mut b = a;
    for n in v {
        for j in 0..3 {
            a[j] = a[j].min(n.xyz_m[j]);
            b[j] = b[j].max(n.xyz_m[j]);
        }
    }
    plus(a, minus(b, a).map(|w| w * 0.5))
}
fn gruppen(s: &System, m: &Netz, b: &Netz) -> R<Vec<Gruppe>> {
    let a = zuordnen(s, m)?;
    let mut z = zuordnen(s, b)?;
    if a.keys().ne(z.keys()) {
        return Err(
            "Lagerarten oder gemeinsame Fixierungen der beiden Netze weichen voneinander ab."
                .into(),
        );
    }
    let mut bauteile = vec![BTreeSet::<&str>::new(); m.punkte.len()];
    for (q, _, id) in &m.schalen {
        for &n in q {
            bauteile[n].insert(id);
        }
    }
    for (i, j, _, _, id) in &m.staebe {
        bauteile[*i].insert(id);
        bauteile[*j].insert(id);
    }
    for arm in &m.arme {
        bauteile[arm.bezug].insert(&arm.id);
        bauteile[arm.ende].insert(&arm.id);
    }
    let indices = |m: &Netz| {
        m.lager
            .iter()
            .enumerate()
            .map(|(i, &n)| (n, i))
            .collect::<BTreeMap<_, _>>()
    };
    let (ia, ib) = (indices(m), indices(b));
    let anteile = |m: &Netz, ix: &BTreeMap<usize, usize>, v: BTreeMap<usize, Kraft>| {
        v.into_iter()
            .map(|(n, weight)| Anteil {
                node: n,
                reaction_index: ix[&n],
                xyz_m: m.punkte[n],
                weight,
            })
            .collect::<Vec<_>>()
    };
    let mut aus = vec![];
    for (k, v) in a {
        let reference = anteile(m, &ia, v);
        let refined = anteile(b, &ib, z.remove(&k).unwrap());
        let Some(p) = reference.first() else {
            return Err("Leere Lagergruppe.".into());
        };
        let mut member_ids = BTreeSet::new();
        let mut line_indices = Vec::new();
        let mut point_index = None;
        let mut pad_index = None;
        let (kind, name, origin_m) = match k {
            Herkunft::Punkt(i) => {
                point_index = Some(i);
                member_ids.extend(bauteile[p.node].iter().map(|x| x.to_string()));
                ("point", format!("Punktlager {}", i + 1), p.xyz_m)
            }
            Herkunft::Linie(v) => {
                let mut namen = Vec::new();
                for &j in &v {
                    let l = &s.linienlager[j];
                    member_ids.insert(l.id.clone());
                    namen.push(l.name.as_str());
                }
                line_indices = v;
                let l = &s.linienlager[line_indices[0]];
                if line_indices.len() > 1 {
                    (
                        "connected",
                        format!("Verbundene Linien · {}", namen.join(" + ")),
                        mitte(&reference),
                    )
                } else {
                    (
                        "line",
                        format!("Linie · {}", l.name),
                        plus(l.a, minus(l.b, l.a).map(|x| x * 0.5)),
                    )
                }
            }
            Herkunft::Polster(i) => {
                pad_index = Some(i);
                let f = &s.auflagerflaechen[i];
                member_ids.insert(f.id.clone());
                ("pad", format!("Auflagerfläche · {}", f.name), f.mitte)
            }
            Herkunft::Platte(id) => {
                // Fester Bezug beider Läufe in der Mitte der Ausdehnung des
                // Ausgangsnetzes. Die erste Polygonkante allein reicht nicht.
                member_ids.insert(id.clone());
                ("bedding", format!("Bettung · {id}"), mitte(&reference))
            }
        };
        aus.push(Gruppe {
            kind,
            name,
            member_ids,
            line_indices,
            point_index,
            pad_index,
            origin_m,
            reference,
            refined,
        });
    }
    Ok(aus)
}

fn umsetzen(w: Kraft, von: Punkt, nach: Punkt) -> Kraft {
    let mut q = [0.; 6];
    addiere(&mut q, w, minus(von, nach), 1.);
    q
}
fn sum(a: Kraft, b: Kraft) -> Kraft {
    std::array::from_fn(|j| a[j] + b[j])
}
fn ab(a: Kraft, b: Kraft) -> Kraft {
    std::array::from_fn(|j| a[j] - b[j])
}
fn rest_ok(a: Kraft, skala: Kraft) -> bool {
    a.iter()
        .zip(skala)
        .all(|(&x, s)| x.is_finite() && x.abs() <= 1e-5 + 1e-9 * s.abs())
}
fn normierung(v: &[Kraft]) -> Kraft {
    std::array::from_fn(|j| v.iter().map(|x| x[j].abs()).sum())
}
impl Gruppe {
    fn reaktion(
        &self,
        netz: usize,
        f: &fem::Fall,
        ziel: Punkt,
        negativ: Option<&[bool]>,
    ) -> Option<Kraft> {
        let mut aus = [0.; 6];
        let mut vorhanden = false;
        for q in if netz == 0 {
            &self.reference
        } else {
            &self.refined
        } {
            if negativ.is_some_and(|p| p[q.node]) {
                continue;
            }
            vorhanden = true;
            let kraft = std::array::from_fn(|j| q.weight[j] * f.lager[q.reaction_index][j]);
            addiere(&mut aus, kraft, minus(q.xyz_m, ziel), 1.);
        }
        vorhanden.then_some(aus)
    }
    fn relevant(&self, j: usize) -> bool {
        // Bei ausgedehnten Gruppen auch Kräfte mit einem Hebelarm berücksichtigen.
        let aktiv = |n: usize| {
            self.reference
                .iter()
                .chain(&self.refined)
                .any(|p| p.weight[n] > 0.)
        };
        aktiv(j)
            || (j >= 3
                && matches!(self.kind, "line" | "connected" | "bedding" | "pad")
                && (aktiv((j + 1) % 3) || aktiv((j + 2) % 3)))
    }
}
struct Halbraum<'a> {
    a: &'a schnitte::Bericht,
    b: &'a schnitte::Bericht,
    seiten: Vec<[Vec<bool>; 2]>,
    details: bool,
}
impl Halbraum<'_> {
    fn berechnen(
        &self,
        i: usize,
        k: usize,
        quellen: &[Gruppe],
        fall: [&fem::Fall; 2],
    ) -> R<Gegenseite> {
        let schnitt = &self.a.cuts[i];
        let name = schnitt.plane.name.clone();
        let p = schnitt.plane.punkt;
        let ueber = [&schnitt.cases[k], &self.b.cuts[i].cases[k]];
        let geometric = ueber[0].geometric.is_some();
        let mut external = Paar::default();
        let mut supports = Paar::default();
        let mut internal = Paar::default();
        let mut residual = Paar::default();
        let mut parts = Vec::new();
        for (r, gruppe) in quellen.iter().enumerate() {
            let q: [Option<Kraft>; 2] =
                std::array::from_fn(|n| gruppe.reaktion(n, fall[n], p, Some(&self.seiten[i][n])));
            if q == [None, None] {
                continue;
            }
            let mut x = q.map(Option::unwrap_or_default);
            // Für die Gegenseite zählt genau der negative Korrekturwert
            // der geschnittenen Teilfläche. Der gesamte Lageranteil bleibt gleich.
            if let Some(idx) = gruppe.pad_index {
                for n in 0..2 {
                    if let Some(&v) = ueber[n]
                        .geometric
                        .as_ref()
                        .and_then(|g| g.pad_corrections.get(&idx))
                    {
                        x[n] = ab(x[n], v);
                    }
                }
            }
            for n in 0..2 {
                supports[n] = sum(supports[n], x[n]);
            }
            if self.details {
                parts.push((r, x));
            }
        }
        for n in 0..2 {
            let g = ueber[n];
            let f = fall[n];
            if g.geometric.is_some() != geometric {
                return Err(format!(
                    "{name} · Lastanteil nur auf einer Seite geometrisch bestimmt."
                ));
            }
            // Der Schnittneigung und der Zuordnung von Randknoten folgt
            // dieselbe Konvention wie im negativen Kontrollvolumen.
            let (last, innen) = g
                .geometric
                .as_ref()
                .map_or((g.external, g.internal), |x| (x.external, x.internal));
            external[n] = ab(umsetzen(f.last, [0.; 3], p), last);
            internal[n] = innen;
            residual[n] = ab(sum(external[n], supports[n]), innen);
            if residual[n].iter().any(|a| !a.is_finite()) {
                return Err(format!("{name} · Nicht endlicher Rest in der Lagerbilanz."));
            }
        }
        Ok(Gegenseite{name,origin_m:p,geometric,external,supports,internal,residual,parts,
           detail_open:(!self.details).then_some("Umfang der Einzelbeiträge je Schnittebene zu groß. Weniger Ebenen wählen. Die Summen sind vollständig.")})
    }
}
impl Bilanz {
    pub(super) fn neu(
        s: &System,
        modell: &mut vergleich::Rechnung<'_>,
        a: &schnitte::Bericht,
        b: Option<&schnitte::Bericht>,
    ) -> R<Self> {
        let (m, l, z, t, stop) = (modell.m, modell.l, modell.b, modell.g, modell.stop);
        let groups = gruppen(s, m, z)?;
        let b = b.unwrap_or(a);
        if a.cuts.len() != b.cuts.len()
            || a.cuts.iter().zip(&b.cuts).any(|(x, y)| {
                x.plane != y.plane
                    || x.cases.len() != m.faelle.len()
                    || x.cases.len() != y.cases.len()
            })
        {
            return Err("Freischnitt in einem Lagernetz unvollständig.".into());
        }
        let seiten = a
            .cuts
            .iter()
            .map(|x| Ok([x.plane.seiten(m)?, x.plane.seiten(z)?]))
            .collect::<R<Vec<_>>>()?;
        let details = groups
            .len()
            .saturating_mul(a.cuts.len())
            .saturating_mul(m.faelle.len())
            <= 500_000;
        let teil = Halbraum {
            a,
            b,
            seiten,
            details,
        };
        let grenzen = modell.ziel.limits.clone();
        let mut cases = Vec::new();
        let mut exceeded = 0;
        let mut open = Vec::new();
        let mut betroffen = BTreeMap::<String, String>::new();
        for (k, name) in m.faelle.iter().enumerate() {
            abbrechen(stop)?;
            let fall = [&l.faelle[k], &t.faelle[k]];
            if fall[0].lager.len() != m.lager.len() || fall[1].lager.len() != z.lager.len() {
                return Err(format!("{name} · Reaktionsvektor fehlt."));
            }
            let mut reactions = Vec::new();
            let family = bauwerkslauf::familie(m, s, k);
            let mut gesamt = Paar::default();
            let mut skala = Paar::default();
            for quelle in &groups {
                let [x, y]: Paar = std::array::from_fn(|n| {
                    quelle
                        .reaktion(n, fall[n], quelle.origin_m, None)
                        .unwrap_or_default()
                });
                for (n, q) in [x, y].into_iter().enumerate() {
                    let v = umsetzen(q, quelle.origin_m, [0.; 3]);
                    gesamt[n] = sum(gesamt[n], v);
                    skala[n] = sum(skala[n], v.map(f64::abs));
                }
                for j in 0..6 {
                    if !quelle.relevant(j) {
                        continue;
                    }
                    let (typ, unit) = if j < 3 {
                        ("Lagerkraft", "kN")
                    } else {
                        ("Lagermoment", "kNm")
                    };
                    let limit = grenzen.as_ref().map(|g| g.limit(x[j], y[j], unit));
                    let delta = y[j] - x[j];
                    if !delta.is_finite() {
                        return Err(format!("{} · Ungültige Lagerreaktion.", quelle.name));
                    }
                    modell.ziel.zaehlen(
                        true,
                        family,
                        typ,
                        unit,
                        &quelle.name,
                        name,
                        RICHTUNG[j],
                        delta,
                        limit,
                    );
                    if limit.is_some_and(|v| delta.abs() > v) {
                        exceeded += 1;
                        for id in &quelle.member_ids {
                            if !betroffen.contains_key(id) {
                                betroffen.insert(
                                    id.clone(),
                                    format!(
                                        "{} · {} im Fall {name} außerhalb der Lagertoleranz.",
                                        quelle.name, RICHTUNG[j]
                                    ),
                                );
                            }
                        }
                    }
                }
                reactions.push([x, y]);
            }
            let residual = std::array::from_fn(|n| ab(gesamt[n], fall[n].reaktion));
            if (0..2).any(|n| !rest_ok(residual[n], skala[n])) {
                open.push(format!("{name} · In den Gruppen verbleibt ein Reaktionsrest am globalen Ursprung. Freie Richtungen und Hebelarme prüfen."));
            }
            let mut cuts = Vec::new();
            for i in 0..a.cuts.len() {
                let e = teil.berechnen(i, k, &groups, fall)?;
                if (0..2).any(|n| {
                    !rest_ok(
                        e.residual[n],
                        normierung(&[e.external[n], e.supports[n], e.internal[n]]),
                    )
                }) {
                    open.push(format!("{name} · {} · Bilanz der positiven Seite außerhalb der numerischen Resttoleranz.",e.name));
                }
                cuts.push(e);
            }
            cases.push(Eintrag {
                case: name.clone(),
                family,
                reactions,
                residual,
                cuts,
            });
        }
        if !open.is_empty() {
            for g in &groups {
                for id in &g.member_ids {
                    betroffen.entry(id.clone()).or_insert_with(||"Reaktionsbilanz offen. Rest am Kontrollschnitt und den Lagergruppen prüfen.".into());
                }
            }
        }
        for (id, meldung) in betroffen {
            if let Some(text) = modell.ziel.offen.get_mut(&id) {
                text.push(' ');
                text.push_str(&meldung)
            } else {
                modell.ziel.offen.insert(id, meldung);
            }
        }
        Ok(Self {
            schema: "kionov.support-balance/1",
            groups,
            cases,
            design_approved: false,
            exceeded,
            input_limits: grenzen,
            open,
        })
    }
}
