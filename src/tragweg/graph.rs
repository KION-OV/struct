use super::*;
use std::cmp::Reverse;
use std::collections::{BinaryHeap, VecDeque};
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Graph {
    pub(super) components: Vec<Teilnetz>,
    pub(super) joints: Vec<Anschluss>,
    pub(super) routes: BTreeMap<String, [Option<Pfad>; 3]>,
    pub(super) toward: Vec<[Option<usize>; 3]>,
    pub(super) point_shell_joints: usize,
    pub(super) single_ends: usize,
}
fn einheit(k: usize) -> Punkt {
    std::array::from_fn(|j| if j == k { 1. } else { 0. })
}
/// Rang der kinematischen Lagergleichungen für eine gedachte starre
/// Bewegung (Translation und Rotation um den Schwerpunkt des Teilnetzes).
/// Kein Nachweis der inneren Steifigkeit, Kontakt nur als Möglichkeit.
fn rang(m: &Netz, gruppe: &[usize], halt: &[[bool; 6]]) -> usize {
    let c = std::array::from_fn(|j| {
        gruppe.iter().map(|&i| m.punkte[i][j]).sum::<f64>() / gruppe.len() as f64
    });
    let r = gruppe
        .iter()
        .map(|&i| norm(minus(m.punkte[i], c)))
        .fold(1e-8, f64::max);
    let mut basis: Vec<Kraft> = vec![];
    for &i in gruppe {
        let d = minus(m.punkte[i], c).map(|x| x / r);
        for (j, &ja) in halt[i].iter().enumerate() {
            if !ja {
                continue;
            }
            let e = einheit(j % 3);
            let mut row = [0.; 6];
            if j < 3 {
                row[..3].copy_from_slice(&e);
                row[3..].copy_from_slice(&kreuz(d, e));
            } else {
                row[3..].copy_from_slice(&e)
            }
            for _ in 0..2 {
                for b in &basis {
                    let alpha = row.iter().zip(b).map(|(x, y)| x * y).sum::<f64>();
                    for k in 0..6 {
                        row[k] -= alpha * b[k]
                    }
                }
            }
            let len = row.iter().map(|x| x * x).sum::<f64>().sqrt();
            if len > 1e-9 {
                basis.push(row.map(|x| x / len))
            }
            if basis.len() == 6 {
                return 6;
            }
        }
    }
    basis.len()
}
#[derive(Default, PartialEq)]
struct Ort<'a> {
    ids: BTreeSet<&'a str>,
    arme: Vec<usize>,
    halt: [bool; 6],
    last: bool,
    ende: bool,
    schale: bool,
    linie: bool,
}
impl Ort<'_> {
    fn knoten(&self) -> bool {
        self.ids.len() > 1
            || !self.arme.is_empty()
            || self.halt.iter().any(|b| *b)
            || self.last
            || self.ende
    }
    fn fortsetzung(&self, b: &Self) -> bool {
        !self.last
            && !b.last
            && !self.ende
            && !b.ende
            && self.arme.is_empty()
            && b.arme.is_empty()
            && self.halt == b.halt
            && self.ids == b.ids
    }
}
fn punktlasten(m: &Netz, s: &System) -> BTreeSet<usize> {
    let mut punkte = s.lasten.iter().filter_map(|v| v.punkt).collect::<Vec<_>>();
    punkte.sort_by(|x, y| x[0].total_cmp(&y[0]));
    m.punkte
        .iter()
        .enumerate()
        .filter_map(|(i, &a)| {
            let k = punkte.partition_point(|p| p[0] < a[0] - 1e-7);
            punkte[k..]
                .iter()
                .take_while(|p| p[0] <= a[0] + 1e-7)
                .any(|&b| norm(minus(a, b)) < 1e-7)
                .then_some(i)
        })
        .collect()
}
impl Graph {
    pub(crate) fn neu(m: &Netz, s: &System) -> Self {
        let n = m.punkte.len();
        let mut ort = (0..n).map(|_| Ort::default()).collect::<Vec<_>>();
        let mut stabend = vec![0usize; n];
        let mut kanten = BTreeMap::<(usize, usize), BTreeSet<&str>>::new();
        let mut flaechen = BTreeSet::new();
        let mut knoten = BTreeMap::<&str, BTreeSet<usize>>::new();
        for (a, b, _, _, id) in &m.staebe {
            for j in [*a, *b] {
                ort[j].ids.insert(id);
                knoten.entry(id).or_default().insert(j);
                stabend[j] += 1;
            }
            kanten
                .entry(((*a).min(*b), (*a).max(*b)))
                .or_default()
                .insert(id);
        }
        for (f, _, id) in &m.schalen {
            flaechen.insert(id.as_str());
            for (&i, &j) in f.iter().zip(f.iter().cycle().skip(1)) {
                ort[i].ids.insert(id);
                knoten.entry(id).or_default().insert(i);
                kanten.entry((i.min(j), i.max(j))).or_default().insert(id);
            }
        }
        for (i, a) in m.arme.iter().enumerate() {
            for j in [a.ende, a.bezug] {
                ort[j].arme.push(i);
            }
            kanten
                .entry((a.ende.min(a.bezug), a.ende.max(a.bezug)))
                .or_default();
        }
        for i in punktlasten(m, s) {
            ort[i].last = true;
        }
        let mut nachbar = vec![Vec::<usize>::new(); n];
        let mut naht = vec![Vec::<usize>::new(); n];
        let mut halt = vec![[false; 6]; n];
        let mut bedingt = BTreeSet::new();
        for (&(i, _), _) in &m.kontakt {
            bedingt.insert(i);
        }
        for &i in &m.lager {
            let fix = m.fix.get(&i).copied().unwrap_or([true; 6]);
            halt[i] =
                std::array::from_fn(|j| fix[j] || m.federn.get(&i).is_some_and(|k| k[j] > 0.));
        }
        for f in &m.polster {
            for &i in &f.knoten {
                halt[i][2] = true;
                if f.einseitig {
                    bedingt.insert(i);
                }
            }
        }
        for (i, q) in ort.iter_mut().enumerate() {
            q.halt = halt[i];
            q.ende =
                stabend[i] == 1 && q.ids.len() == 1 && q.arme.is_empty() && !m.lager.contains(&i);
            q.schale = q.ids.iter().filter(|id| flaechen.contains(**id)).count() >= 2;
        }
        for (&(i, j), ids) in &kanten {
            nachbar[i].push(j);
            nachbar[j].push(i);
            if ids.iter().filter(|id| flaechen.contains(**id)).count() >= 2 {
                ort[i].linie = true;
                ort[j].linie = true;
            }
            if ort[i].knoten()
                && ort[i].fortsetzung(&ort[j])
                && !ids.is_empty()
                && ids == &ort[i].ids
            {
                naht[i].push(j);
                naht[j].push(i);
            }
        }
        let mut besucht = vec![false; n];
        let mut components = vec![];
        for i in 0..n {
            if besucht[i] {
                continue;
            }
            let q = gruppe(i, &nachbar, &mut besucht);
            components.push(Teilnetz {
                nodes: q.len(),
                members: q
                    .iter()
                    .flat_map(|&j| ort[j].ids.iter().map(|u| u.to_string()))
                    .collect(),
                supports: q.iter().filter(|j| m.lager.contains(j)).count(),
                restraint_rank: rang(m, &q, &halt),
                conditional_supports: q.iter().any(|j| bedingt.contains(j)),
                missing_translation: std::array::from_fn(|k| !q.iter().any(|&j| halt[j][k])),
            });
        }
        besucht.fill(false);
        let mut joints = vec![];
        for i in 0..n {
            if besucht[i] || !ort[i].knoten() {
                continue;
            }
            let nodes = gruppe(i, &naht, &mut besucht);
            let edges = nodes
                .iter()
                .flat_map(|&j| {
                    naht[j]
                        .iter()
                        .filter_map(move |&k| (j < k).then_some([j, k]))
                })
                .collect();
            let point_m = std::array::from_fn(|k| {
                nodes.iter().map(|&j| m.punkte[j][k]).sum::<f64>() / nodes.len() as f64
            });
            joints.push(Anschluss {
                nodes,
                edges,
                point_m,
                members: ort[i].ids.iter().map(|v| v.to_string()).collect(),
                arms: ort[i].arme.clone(),
                support_dofs: halt[i],
                point_load: ort[i].last,
                free_end: ort[i].ende,
                point_only_shell_joint: ort[i].schale && !ort[i].linie,
                cases: vec![],
            });
        }
        let mut toward = vec![[None; 3]; n];
        let mut routes = BTreeMap::<String, [Option<Pfad>; 3]>::new();
        for j in 0..3 {
            let mut h = BinaryHeap::new();
            let mut dist = vec![f64::INFINITY; n];
            let mut ende = vec![0; n];
            let mut schritte = vec![0; n];
            for i in 0..n {
                if halt[i][j] {
                    h.push(Reverse((0u64, i)));
                    dist[i] = 0.;
                    ende[i] = i;
                }
            }
            // Die Bitordnung ist bei nichtnegativen endlichen Längen monoton.
            while let Some(Reverse((d, i))) = h.pop() {
                if d != dist[i].to_bits() {
                    continue;
                }
                for &k in &nachbar[i] {
                    let neu = dist[i] + norm(minus(m.punkte[i], m.punkte[k]));
                    if neu < dist[k] {
                        dist[k] = neu;
                        ende[k] = ende[i];
                        schritte[k] = schritte[i] + 1;
                        toward[k][j] = Some(i);
                        h.push(Reverse((neu.to_bits(), k)));
                    }
                }
            }
            for (&id, auswahl) in &knoten {
                let q = routes.entry(id.into()).or_default();
                if let Some(&start) = auswahl
                    .iter()
                    .max_by(|&&i, &&k| dist[i].total_cmp(&dist[k]))
                    .filter(|&&i| dist[i].is_finite())
                {
                    q[j] = Some(Pfad {
                        start,
                        end: ende[start],
                        length_m: dist[start],
                        steps: schritte[start],
                    });
                }
            }
        }
        let point_shell_joints = joints.iter().filter(|v| v.point_only_shell_joint).count();
        let single_ends = joints.iter().filter(|v| v.free_end).count();
        Self {
            components,
            joints,
            routes,
            toward,
            point_shell_joints,
            single_ends,
        }
    }
    pub(super) fn weg(&self, start: usize, d: usize) -> Vec<usize> {
        let mut q = vec![start];
        let mut j = start;
        while let Some(i) = self.toward[j][d] {
            if q.len() > self.toward.len() {
                return vec![];
            }
            q.push(i);
            j = i;
        }
        q
    }
}
fn gruppe(i: usize, kanten: &[Vec<usize>], besucht: &mut [bool]) -> Vec<usize> {
    let mut offen = VecDeque::from([i]);
    let mut aus = vec![];
    besucht[i] = true;
    while let Some(j) = offen.pop_front() {
        aus.push(j);
        for &k in &kanten[j] {
            if !besucht[k] {
                besucht[k] = true;
                offen.push_back(k);
            }
        }
    }
    aus.sort_unstable();
    aus
}
