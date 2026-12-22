//! Räumliches Antwortspektrum, EC8 Generation 1. Keine automatische Freigabe.
use crate::{
    fem::{self, Fall, Lauf, Netz, Punkt},
    norm::Art,
    system::{hash, minus, System, R},
};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    sync::atomic::{AtomicBool, Ordering},
};
#[path = "bebenraum.rs"]
pub(crate) mod bebenraum;
pub(crate) mod ersatz;
mod gewichte;
pub(crate) mod modal;
mod sicht;
pub(crate) mod vergleich;
pub use sicht::Sicht;

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Eingabe {
    pub erforderlich: Option<bool>,
    pub vertikal: Option<bool>,
    pub grund: String,
    pub land: String,
    pub region: String,
    pub ausgabe: String,
    pub ort: String,
    pub boden: String,
    pub bedeutung: String,
    pub gefahr: String,
    pub fundstelle: String,
    pub steifigkeit: String,
    pub massen: BTreeMap<String, Quelle>,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub(crate) phi_je_ebene: BTreeMap<String, Vec<gewichte::Anteil>>,
    pub basis: f64,
    pub ebenen: Vec<Ebene>,
    pub spektrum: Spektrum,
    pub daempfung: f64,
    pub qd: f64,
    pub nu: f64,
    pub grenze: f64,
    pub bezugsform: [usize; 2],
    pub exz: f64,
    pub lambda: f64,
    pub ziel: f64,
    pub anzahl: usize,
    pub stand: String,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Quelle {
    pub aktiv: Option<bool>,
    pub phi: Option<f64>,
    pub grund: String,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Ebene {
    pub name: String,
    pub z: f64,
    pub lx: f64,
    pub ly: f64,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Spektrum {
    pub tabelle: Vec<[f64; 2]>,
    pub agr: f64,
    pub gamma: f64,
    pub boden: f64,
    pub q: f64,
    pub tb: f64,
    pub tc: f64,
    pub td: f64,
    pub beta: f64,
}
fn pos(x: f64) -> bool {
    x > 0. && x.is_finite()
}
fn leer(s: &str) -> bool {
    s.trim().is_empty()
}
impl Spektrum {
    fn pruefen(&self) -> R<()> {
        if !self.tabelle.is_empty() {
            if self.tabelle.len() < 2
                || self.tabelle.len() > 500
                || self.tabelle[0][0] != 0.
                || self.tabelle.iter().any(|[t, a]| !t.is_finite() || !pos(*a))
                || self.tabelle.windows(2).any(|p| p[0][0] >= p[1][0])
            {
                return Err("Sd-Tabelle · 2 bis 500 positive Ordinaten ab T = 0, Perioden streng aufsteigend".into());
            }
        } else if ![
            self.agr, self.gamma, self.boden, self.q, self.tb, self.tc, self.td, self.beta,
        ]
        .into_iter()
        .all(pos)
            || self.q < 1.
            || self.tb >= self.tc
            || self.tc >= self.td
            || self.td > 4.
            || self.beta > 1.
        {
            return Err(
                "Spektrum · positive Werte, q ≥ 1, β ≤ 1 und 0 < TB < TC < TD ≤ 4 s erforderlich"
                    .into(),
            );
        }
        Ok(())
    }
    fn sd(&self, t: f64) -> R<f64> {
        if !t.is_finite() || t < 0. {
            return Err("Ungültige Eigenperiode".into());
        }
        if !self.tabelle.is_empty() {
            let w = self
                .tabelle
                .windows(2)
                .find(|p| t <= p[1][0])
                .ok_or_else(|| format!("T = {t:.5} s außerhalb der Sd-Tabelle"))?;
            let [[a, x], [b, y]] = [w[0], w[1]];
            return Ok(x + (y - x) * (t - a) / (b - a));
        }
        if t > 4. {
            return Err("Über 4 s · projektspezifisches Bemessungsspektrum erforderlich".into());
        }
        let ag = self.agr * self.gamma;
        let plateau = 2.5 / self.q;
        let v = if t < self.tb {
            2. / 3. + t / self.tb * (plateau - 2. / 3.)
        } else if t <= self.tc {
            plateau
        } else {
            plateau * self.tc / t * (self.td / t).min(1.)
        };
        let sa = ag * self.boden * v;
        Ok(if t > self.tc {
            sa.max(self.beta * ag)
        } else {
            sa
        })
    }
}
#[derive(Serialize)]
struct Geschoss {
    z: f64,
    masse_t: f64,
    schwerpunkt_m: Punkt,
    knoten: Vec<usize>,
    deckenknoten: Vec<usize>,
}
struct Modell {
    masse: Vec<f64>,
    ebenen: Vec<Geschoss>,
    gesamt: f64,
    ruhend: f64,
    schwerkraft: Vec<f64>,
    quellen: Vec<Value>,
}
const G: f64 = 9.80665;
impl Eingabe {
    fn schluessel(&self, run: &str) -> String {
        let mut v = self.clone();
        v.stand.clear();
        hash(&("struct-ec8-1", run, v))
    }
    fn basispruefung(&self, s: &System) -> R<bool> {
        self.grundlagen(s, true)
    }
    fn grundlagen(&self, s: &System, modal: bool) -> R<bool> {
        let de = self.land == "DE";
        if (!de && self.land != "AT")
            || [
                &self.region,
                &self.ort,
                &self.ausgabe,
                &self.gefahr,
                &self.grund,
                &self.boden,
                &self.bedeutung,
            ]
            .iter()
            .any(|x| leer(x))
        {
            return Err("Notwendigkeit mit Begründung, Land, Region, Ausgabe, Ort, Boden, Bedeutung und Gefährdungsquelle ergänzen".into());
        }
        if !self.ausgabe.contains(if de {
            "DIN EN 1998-1/NA:2023-11"
        } else {
            "ÖNORM B 1998-1:2017-07-01"
        }) || self.ausgabe.contains(if de { "ÖNORM" } else { "DIN" })
            || self.ausgabe.contains("1998-1-1:")
        {
            return Err(
                "Nur erste Generation mit DIN EN 1998-1/NA:2023-11 oder ÖNORM B 1998-1:2017-07-01"
                    .into(),
            );
        }
        if let Some(n) = &s.norm {
            if n.generation != 1 || n.country != self.land || n.region != self.region {
                return Err("Land, Region oder Generation weicht von EN 1990 ab".into());
            }
        }
        let aktiv = self
            .erforderlich
            .ok_or("Notwendigkeit fachlich entscheiden")?;
        if !aktiv {
            return Ok(false);
        }
        if self.vertikal != Some(false) {
            return Err("Vertikalbedarf klären. Bei erforderlicher Vertikalkomponente ist das horizontale Verfahren gesperrt".into());
        }
        if s.iteration.is_some() {
            return Err("Antwortspektrum nur für linear-elastischen Gesamtzustand".into());
        }
        if leer(&self.fundstelle) || leer(&self.steifigkeit) {
            return Err(
                "Fundstellen der Parameter und wirksame Steifigkeiten dokumentieren".into(),
            );
        }
        if modal && (!(1..=64).contains(&self.anzahl) || !(0.9..=1.).contains(&self.ziel))
            || !pos(self.daempfung)
            || self.daempfung > 0.3
            || !pos(self.nu)
            || self.nu > 1.
            || !pos(self.grenze)
            || self.grenze > 0.01
            || !(0.05..=0.25).contains(&self.exz)
            || modal && (!pos(self.lambda) || self.lambda > 1.)
            || self.qd < 1.
            || !pos(self.qd)
        {
            return Err("1–64 Formen, Ziel 0,90–1, Dämpfung bis 0,30, ν und λ bis 1, Driftgrenze bis 0,01, e/L 0,05–0,25 und qd ≥ 1 prüfen".into());
        }
        self.spektrum.pruefen()?;
        if self.spektrum.tabelle.is_empty() && (self.daempfung - 0.05).abs() > 1e-10 {
            return Err("Für abweichende Dämpfung projektspezifische Sd-Tabelle angeben".into());
        }
        if self.ebenen.is_empty() || self.ebenen.len() > 200 || !self.basis.is_finite() {
            return Err("Basis und 1 bis 200 Geschosse erforderlich".into());
        }
        let mut z = self.basis;
        for (i, e) in self.ebenen.iter().enumerate() {
            if leer(&e.name)
                || !pos(e.z - z)
                || !pos(e.lx)
                || !pos(e.ly)
                || self.ebenen[..i].iter().any(|v| v.name == e.name)
            {
                return Err(format!(
                    "Geschoss {} · Kennung, aufsteigende Höhe und Abmessungen prüfen",
                    i + 1
                ));
            }
            z = e.z;
        }
        Ok(true)
    }
    fn modell(&self, s: &System, m: &Netz, l: &Lauf) -> R<Modell> {
        self.gewicht(s, m, Some(l))
    }
    fn gewicht(&self, s: &System, m: &Netz, l: Option<&Lauf>) -> R<Modell> {
        let n = s
            .norm
            .as_ref()
            .ok_or("EN-1990-Einwirkungen zuordnen und ψ2 prüfen")?;
        if m.iteration.is_some()
            || !m.kontakt.is_empty()
            || !m.verhalten.is_empty()
            || l.is_some_and(|l| l.faelle.len() != m.faelle.len())
            || m.punkte.is_empty()
            || m.design.is_empty()
        {
            return Err("Linearer klassifizierter Gesamtlauf erforderlich".into());
        }
        if self.massen.keys().ne(n.aktionen.keys()) || self.massen.keys().ne(s.faelle().iter()) {
            return Err("Massenquellen mit Basisfällen abgleichen".into());
        }
        self.massenwahl(s, n)?;
        if m.lager.iter().any(|&i| {
            (m.punkte[i][2] - self.basis).abs() > 1e-6
                || !m.fix.get(&i).is_some_and(|x| x[..3].iter().all(|w| *w))
        }) {
            return Err(
                "Feste gemeinsame Auflagerebene mit gesperrten Translationen erforderlich".into(),
            );
        }
        let mut gewicht = vec![0.; m.punkte.len()];
        let mut schwerkraft = vec![0.; m.faelle.len()];
        let mut quellen = vec![];
        for (name, a) in &n.aktionen {
            let q = &self.massen[name];
            if leer(&q.grund) {
                return Err(format!("{name} · Masse oder Ausschluss begründen"));
            }
            let aktiv = q
                .aktiv
                .ok_or_else(|| format!("{name} · Mitwirkung offen"))?;
            if aktiv
                && s.lasten
                    .iter()
                    .any(|v| v.fall == *name && v.raum.as_ref().is_some_and(|q| q.einzelpruefung))
            {
                return Err(format!("{name} · lokale Qk-Prüfstellung ist keine zusätzliche Gebäudemasse. Ausschließen und tatsächliche Masse separat belegen."));
            }
            if !aktiv && a.art == Art::G {
                return Err(format!("{name} · ständige Gewichte vollständig aufnehmen, nicht gravitative Anteile getrennt prüfen"));
            }
            if !aktiv {
                quellen.push(json!({"case":name,"excluded":true,"reason":q.grund}));
                continue;
            }
            let j = m
                .faelle
                .iter()
                .position(|k| k == name)
                .ok_or("Massenfall fehlt")?;
            let (psi, phi) = match a.art {
                Art::G => (1., 1.),
                Art::Q => (
                    a.psi.ok_or("ψ2 fehlt")?[2],
                    q.phi
                        .filter(|x| (0.0..=1.).contains(x))
                        .ok_or_else(|| format!("{name} · φ zwischen 0 und 1 eingeben"))?,
                ),
                _ => {
                    return Err(format!(
                        "{name} · nur ständige und veränderliche Massen ansetzen"
                    ))
                }
            };
            if !(0.0..=1.).contains(&psi) {
                return Err(format!("{name} · ψ2 ungültig"));
            }
            for (b, art) in &n.aktionen {
                if b == name || self.massen[b].aktiv != Some(true) {
                    continue;
                }
                if a.ausschluss.contains(b)
                    || !a.gruppe.trim().is_empty()
                        && a.gruppe.trim() == art.gruppe.trim()
                        && a.muster == crate::norm::Muster::Alternativ
                {
                    return Err(format!("{name} und {b} · unverträgliche Massenstellungen"));
                }
            }
            let mut anteil = vec![0.; m.punkte.len()];
            for &(i, d, f, k) in &m.lasten {
                if k != j || f == 0. {
                    continue;
                }
                if d != 2 || f > 0. {
                    return Err(format!(
                        "{name} · Masse nur aus vertikaler abwärts gerichteter Gewichtslast"
                    ));
                }
                anteil[i] -= f;
            }
            for (k, (i, h, _, _, id)) in m.staebe.iter().enumerate() {
                if let Some(v) = m.segmentlast.get(&k).or_else(|| m.linien.get(id)) {
                    let &[fx, fy, fz] = v.get(j).ok_or("Linienlast ohne Basisfall")?;
                    if fx.abs() > 1e-9 || fy.abs() > 1e-9 || fz > 0. {
                        return Err(format!("{name} · {id} braucht reine Gewichtslast"));
                    }
                    let halb = -fz * fem::norm(minus(m.punkte[*i], m.punkte[*h])) / 2.;
                    anteil[*i] += halb;
                    anteil[*h] += halb;
                }
            }
            let sum = anteil.iter().sum::<f64>();
            if !pos(sum) || l.is_some_and(|l| (sum + l.faelle[j].last[2]).abs() > 1e-6 * (1. + sum))
            {
                return Err(format!(
                    "{name} · Gewichtsabgleich mit globaler Rechnung fehlgeschlagen"
                ));
            }
            let anteile = self.beitragen(m, &mut gewicht, &anteil, name, phi, psi)?;
            schwerkraft[j] = psi;
            quellen.push(json!({"case":name,"weightKN":sum,"psi2":psi,"phi":if self.phi_je_ebene.contains_key(name){None}else{Some(phi)},
                "gravityKN":sum*psi,"massT":anteile.iter().map(|x|x.mass_t).sum::<f64>(),"levels":anteile,"reason":q.grund}));
        }
        let mut masse = vec![0.; gewicht.len()];
        let mut ruhend = 0.;
        let mut ebenen: Vec<_> = self
            .ebenen
            .iter()
            .map(|e| Geschoss {
                z: e.z,
                masse_t: 0.,
                schwerpunkt_m: [0.; 3],
                knoten: vec![],
                deckenknoten: vec![],
            })
            .collect();
        for (i, w) in gewicht.into_iter().enumerate() {
            if w == 0. {
                continue;
            }
            let p = m.punkte[i];
            let fix = m.fix.get(&i).copied().unwrap_or([m.lager.contains(&i); 6]);
            if p[2] <= self.basis + 1e-6 {
                if !fix[..3].iter().all(|x| *x) {
                    return Err(format!("K{i} · bewegliche Masse an oder unter der Basis"));
                }
                ruhend += w / G;
                continue;
            }
            if fix[0] || fix[1] {
                return Err(format!("K{i} · horizontal festgehaltene Geschossmasse"));
            }
            let e = ebenen
                .iter_mut()
                .find(|e| p[2] <= e.z + 1e-6)
                .ok_or_else(|| format!("K{i} · Masse über oberstem Geschoss"))?;
            masse[i] = w / G;
            e.masse_t += masse[i];
            e.knoten.push(i);
            if (p[2] - e.z).abs() <= 1e-6 {
                e.deckenknoten.push(i)
            }
            for d in 0..3 {
                e.schwerpunkt_m[d] += p[d] * masse[i];
            }
        }
        for (j, e) in ebenen.iter_mut().enumerate() {
            if !pos(e.masse_t) || e.deckenknoten.is_empty() {
                return Err(format!(
                    "{} · keine Masse auf Deckenniveau {:.4} m",
                    self.ebenen[j].name, e.z
                ));
            }
            for x in &mut e.schwerpunkt_m {
                *x /= e.masse_t;
            }
            for (d, b) in [self.ebenen[j].lx, self.ebenen[j].ly]
                .into_iter()
                .enumerate()
            {
                let werte = || e.deckenknoten.iter().map(|&i| m.punkte[i][d]);
                if werte().fold(f64::NEG_INFINITY, f64::max) - werte().fold(f64::INFINITY, f64::min)
                    > b + 1e-6
                {
                    return Err(format!(
                        "{} · Grundrissbreite kleiner als Massenabstand",
                        self.ebenen[j].name
                    ));
                }
            }
        }
        Ok(Modell {
            gesamt: masse.iter().sum(),
            masse,
            ebenen,
            ruhend,
            schwerkraft,
            quellen,
        })
    }
}

// Je Ergebnisgröße getrennt auswerten. Keines dieser Intervalle beschreibt
// einen gemeinsamen Lastvektor oder zusammengehörige N/My/Mz-Werte.
struct Antwort<'a> {
    v: &'a Eingabe,
    b: &'a Modell,
    moden: &'a modal::Moden,
    rho: Vec<Vec<f64>>,
    formen: &'a [Fall],
    torsion: &'a [Fall],
    statisch: &'a Lauf,
}
#[derive(Serialize, Debug)]
struct Wirkung {
    statisch: f64,
    cqc: [f64; 2],
    torsion: [f64; 2],
    srss: f64,
    intervall: [f64; 2],
}
impl Antwort<'_> {
    fn wert(&self, f: impl Fn(&Fall) -> f64, weg: bool) -> R<Wirkung> {
        let statisch = self
            .statisch
            .faelle
            .iter()
            .zip(&self.b.schwerkraft)
            .filter(|(_, w)| **w != 0.)
            .map(|(r, w)| f(r) * w)
            .sum::<f64>();
        let skala = if weg { self.v.qd } else { 1. };
        let w: Vec<_> = self
            .formen
            .iter()
            .zip(&self.moden.formen)
            .map(|(r, form)| {
                let x = f(r) * form.sd * skala;
                form.gamma.map(|g| x * g)
            })
            .collect();
        let mut cqc = [0.; 2];
        let torsion = std::array::from_fn(|i| f(&self.torsion[i]) * skala);
        for d in 0..2 {
            let mut sum = 0.;
            let mut abs = 0.;
            for (i, u) in w.iter().enumerate() {
                for (j, v) in w[..=i].iter().enumerate() {
                    let a = u[d] * v[d] * self.rho[i][j] * if i == j { 1. } else { 2. };
                    sum += a;
                    abs += a.abs();
                }
            }
            if !sum.is_finite() || sum < -1e-10 * abs {
                return Err("CQC-Kombination numerisch unzulässig".into());
            }
            cqc[d] = sum.max(0.).sqrt();
        }
        let srss = (cqc[0] + torsion[0].abs()).hypot(cqc[1] + torsion[1].abs());
        if !srss.is_finite() || !statisch.is_finite() {
            return Err("Nicht endliche Erdbebenwirkung".into());
        }
        Ok(Wirkung {
            statisch,
            cqc,
            torsion,
            srss,
            intervall: [statisch - srss, statisch + srss],
        })
    }
    fn komponenten(&self, n: usize, weg: bool, f: impl Fn(&Fall, usize) -> f64) -> R<Vec<Wirkung>> {
        (0..n).map(|j| self.wert(|r| f(r, j), weg)).collect()
    }
    fn decke(&self, r: &Fall, j: usize, d: usize) -> f64 {
        let k = &self.b.ebenen[j].deckenknoten;
        k.iter().map(|&i| r.u[i][d] * self.b.masse[i]).sum::<f64>()
            / k.iter().map(|&i| self.b.masse[i]).sum::<f64>()
    }
}
fn momente(v: &Eingabe, m: &Netz, b: &Modell, moden: &modal::Moden) -> R<(Vec<Vec<f64>>, Value)> {
    let mut rhs = vec![vec![0.; 3 * m.punkte.len()]; 2];
    let mut ansatz = vec![];
    let nenner = b
        .ebenen
        .iter()
        .map(|e| e.masse_t * (e.z - v.basis))
        .sum::<f64>();
    for d in 0..2 {
        let k = v.bezugsform[d]
            .checked_sub(1)
            .ok_or("Bezugsformen für Torsion in X und Y angeben")?;
        let form = moden
            .formen
            .get(k)
            .ok_or("Bezugsform außerhalb der berechneten Formen")?;
        if form.anteil[d] < 1e-6 {
            return Err(format!(
                "Form {} trägt in Richtung {} keine relevante Masse",
                k + 1,
                ["X", "Y"][d]
            ));
        }
        let fb = form.sd * b.gesamt * v.lambda;
        let mut details = vec![];
        for (j, e) in b.ebenen.iter().enumerate() {
            let fi = fb * e.masse_t * (e.z - v.basis) / nenner;
            let a = &v.ebenen[j];
            let exz = v.exz * if d == 0 { a.ly } else { a.lx };
            let mz = exz * fi;
            let mass = e.deckenknoten.iter().map(|&i| b.masse[i]).sum::<f64>();
            let mitte: [f64; 2] = std::array::from_fn(|k| {
                e.deckenknoten
                    .iter()
                    .map(|&i| m.punkte[i][k] * b.masse[i])
                    .sum::<f64>()
                    / mass
            });
            let abstand = |i: usize| [m.punkte[i][0] - mitte[0], m.punkte[i][1] - mitte[1]];
            let pol = e
                .deckenknoten
                .iter()
                .map(|&i| {
                    let [x, y] = abstand(i);
                    b.masse[i] * (x * x + y * y)
                })
                .sum::<f64>();
            if !(pol > 1e-10 * mass) {
                return Err(format!(
                    "{} · getrennte Massenpunkte auf Geschossdecke für Torsionspaar erforderlich",
                    a.name
                ));
            }
            let mut kontrolle = [0.; 3];
            for &i in &e.deckenknoten {
                let [x, y] = abstand(i);
                let f = mz * b.masse[i] / pol;
                rhs[d][3 * i] -= y * f;
                rhs[d][3 * i + 1] += x * f;
                kontrolle[0] -= y * f;
                kontrolle[1] += x * f;
                kontrolle[2] += (x * x + y * y) * f;
            }
            if kontrolle[0].hypot(kontrolle[1]) > 1e-7 * fi.max(1.)
                || (kontrolle[2] - mz).abs() > 1e-7 * mz.max(1.)
            {
                return Err("Momentenpaar nicht im Gleichgewicht".into());
            }
            details.push(json!({"level":a.name,"FiKN":fi,"eccentricityM":exz,"plusMinusMzKNm":mz,"centreXY":mitte}));
        }
        ansatz.push(json!({"axis":(["X","Y"][d]),"referenceMode":k+1,"periodS":form.periode_s,"FbKN":fb,"levels":details}));
    }
    Ok((rhs, json!(ansatz)))
}
fn berechnen(
    v: &Eingabe,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
    stop: &AtomicBool,
) -> R<Value> {
    if leer(run) || run != s.bestaetigt || v.schluessel(run) != v.stand {
        return Err("Eingabe für den geprüften Gesamtlauf bestätigen".into());
    }
    if !v.basispruefung(s)? {
        return Ok(json!({"status":"entfall laut Projekteingabe","reason":v.grund}));
    }
    let b = v.modell(s, m, l)?;
    let modale = modal::loesen(v, m, &b, stop)?;
    let mut out = json!({"status":"offen","massSources":b.quellen,"nodeMassT":b.masse,"movingMassT":b.gesamt,"fixedMassT":b.ruhend,"floors":b.ebenen,"iterations":modale.schritte,"orthogonalityError":modale.orth,"modes":modale.formen,"coverage":modale.deckung});
    let torsionsansatz = if modale.deckung.iter().any(|a| *a + 1e-9 < v.ziel) {
        Err(
            "Modale Masse nicht abgedeckt · mehr Formen wählen oder Massenmodell prüfen"
                .to_string(),
        )
    } else {
        momente(v, m, &b, &modale)
    };
    let mut lasten: Vec<_> = modale.formen.iter().map(|f| f.last.clone()).collect();
    if let Ok((tor, _)) = &torsionsansatz {
        lasten.extend(tor.iter().cloned());
    }
    let reaktion = modal::statik(m, &lasten, stop)?;
    let (formen, torsion) = reaktion.split_at(modale.formen.len());
    for (i, (f, r)) in modale.formen.iter().zip(formen).enumerate() {
        let omega2 = (std::f64::consts::TAU / f.periode_s).powi(2);
        let eigen: Vec<_> = r.u.iter().map(|p| p.map(|x| x * omega2 / 1000.)).collect();
        let norm = eigen
            .iter()
            .zip(&b.masse)
            .map(|(p, w)| w * fem::norm(*p).powi(2))
            .sum::<f64>();
        if !norm.is_finite() || (norm - 1.).abs() > 5e-6 {
            return Err(format!("Eigenform {} · Massenkontrolle verletzt", i + 1));
        }
        out["modes"][i]["translationXYZ"] = json!(eigen);
        out["modes"][i]["rotationXYZ"] = json!(r
            .drehung
            .iter()
            .map(|p| p.map(|x| x * omega2))
            .collect::<Vec<_>>());
        out["modes"][i]["baseShearKN"] = json!(f.gamma.map(|g| f.sd * g * g));
    }
    let annahmen = match torsionsansatz {
        Ok((_, werte)) => werte,
        Err(e) => {
            out["block"] = json!(e);
            return Ok(out);
        }
    };
    let a = Antwort {
        v,
        b: &b,
        moden: &modale,
        rho: modal::cqc(&modale.formen, v.daempfung),
        formen,
        torsion,
        statisch: l,
    };
    out["torsion"] = annahmen;
    out["CQC"] = json!(a.rho);
    out["loadBasis"] = json!(
        "G + ψ2 Q aus aktivierten Fällen. E ist eine skalare Hülle, jede Komponente separat."
    );
    out["gravityKN"] = json!(b
        .schwerkraft
        .iter()
        .zip(&l.faelle)
        .map(|(w, r)| -w * r.last[2])
        .sum::<f64>());
    let mut lager = vec![];
    for (j, &i) in m.lager.iter().enumerate() {
        lager.push(json!({"node":i,"effects":a.komponenten(6,false,|r,d|r.lager[j][d])?}));
    }
    out["supportReactions"] = Value::Array(lager);
    out["baseReaction"] = json!(a.komponenten(6, false, |r, d| r.reaktion[d])?);
    let mut drift = vec![];
    for (j, e) in b.ebenen.iter().enumerate() {
        let h = e.z - if j == 0 { v.basis } else { b.ebenen[j - 1].z };
        let diff = a.komponenten(2, true, |r, d| {
            a.decke(r, j, d) - if j == 0 { 0. } else { a.decke(r, j - 1, d) }
        })?;
        let ratio: Vec<_> = diff.iter().map(|x| v.nu * x.srss / (1000. * h)).collect();
        drift.push(json!({"name":v.ebenen[j].name,"heightM":h,"differenceMm":diff,"reducedDriftRatio":ratio,"limit":v.grenze,"exceeded":ratio.iter().any(|&x|x>v.grenze)}));
    }
    out["drift"] = json!(drift);
    let mut bars = vec![];
    let mut faces = vec![];
    let mut knoten = vec![];
    for (i, (_, _, _, _, id)) in m.staebe.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen".into());
        }
        bars.push(json!({"elementIndex":i,"memberId":id,"ends":a.komponenten(12,false,|r,j|r.enden[i][j])?}));
    }
    for (i, (_, _, id)) in m.schalen.iter().enumerate() {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen".into());
        }
        faces.push(json!({"faceIndex":i,"memberId":id,"centre":a.komponenten(8,false,|r,j|r.mitte[i][j])?}));
    }
    for i in 0..m.punkte.len() {
        if stop.load(Ordering::Relaxed) {
            return Err("Abgebrochen".into());
        }
        knoten.push(a.komponenten(3, true, |r, j| r.u[i][j])?);
    }
    out["barEffects"] = Value::Array(bars);
    out["faceEffects"] = Value::Array(faces);
    out["nodeDisplacementMm"] = json!(knoten);
    out["status"] = json!("horizontal berechnet · fachliche Prüfung offen");
    Ok(out)
}
fn dokument(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf, stop: &AtomicBool) -> Value {
    let mut out =
        berechnen(v, s, run, m, l, stop).unwrap_or_else(|e| json!({"status":"gesperrt","block":e}));
    out["schema"] = json!("kionov.ec8-response/1");
    out["run"] = json!(run);
    out["input"] = json!(v);
    out["designApproved"] = json!(false);
    out["fixtureOnly"] = json!(s.norm.as_ref().is_some_and(|n| n.probe));
    out["method"]=json!("Horizontale CQC je Anregung, ± statische Torsion, anschließend SRSS. Intervalle nur einzeln, keine simultanen Schnittgrößen. Schäden, Tragfähigkeit, Steifigkeit, Stabilität und vertikale Erfordernisse gesondert prüfen.");
    out["units"]=json!("kN, m, s, t. Verschiebungen mm. Stabenden lokal N Vy Vz Mt My Mz in kN und kNm. Schalen lokal Nx Ny Nxy Mx My Mxy Qx Qy in kN/m und kNm/m.");
    out
}
pub fn ausgabe(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    dokument(v, s, run, m, l, &AtomicBool::new(false))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        bilanz::Rolle,
        norm::{Aktion, Ansatz},
        plan::Plan,
        system::{Körper, Lager, Last},
    };
    #[test]
    fn gekoppelte_stuetzen() {
        let p = Plan::neu();
        let mut s = System {
            name: "Softwaretest".into(),
            revision: "1".into(),
            teilung: 1,
            pruefer: "Test".into(),
            ..Default::default()
        };
        let stab = |id: &str, a, b| Körper {
            id: id.into(),
            rolle: Rolle::Tragend,
            punkte: Some([a, b]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.25,
            h: 0.4,
            e_gpa: 30.,
            nu: Some(0.2),
            material: "Test".into(),
            ..Default::default()
        };
        for (id, x) in [("S1", 0.), ("S2", 4.)] {
            let a = [x, 0., 0.];
            let b = [x, 0., 3.];
            s.teile.push(stab(id, a, b));
            s.lager.push(Lager {
                ort: a,
                fix: [true; 6],
                ..Default::default()
            });
            for (k, mass) in [("G", 9.), ("Q", 4.)] {
                s.lasten.push(Last {
                    fall: k.into(),
                    id: id.into(),
                    punkt: Some(b),
                    v: [0., 0., -mass * G],
                    ..Default::default()
                });
            }
        }
        s.teile.push(stab("R", [0., 0., 3.], [4., 0., 3.]));
        let mut n = Ansatz {
            country: "DE".into(),
            region: "Bayern".into(),
            basis: "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12".into(),
            geltung: "Test".into(),
            generation: 1,
            probe: true,
            ..Default::default()
        };
        n.aktionen.insert(
            "G".into(),
            Aktion {
                art: Art::G,
                gamma: [1., 1.35],
                quelle: "Test".into(),
                kategorie: "G".into(),
                ..Default::default()
            },
        );
        n.aktionen.insert(
            "Q".into(),
            Aktion {
                art: Art::Q,
                gamma: [0., 1.5],
                psi: Some([0.7, 0.6, 0.5]),
                alpha: 1.,
                quelle: "Test".into(),
                kategorie: "Q".into(),
                ..Default::default()
            },
        );
        s.norm = Some(n);
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let mut v = Eingabe {
            erforderlich: Some(true),
            vertikal: Some(false),
            grund: "Test".into(),
            land: "DE".into(),
            region: "Bayern".into(),
            ausgabe: "DIN EN 1998-1/NA:2023-11".into(),
            ort: "Test".into(),
            boden: "Test".into(),
            bedeutung: "Test".into(),
            gefahr: "Test".into(),
            fundstelle: "Test".into(),
            steifigkeit: "Test".into(),
            ebenen: vec![Ebene {
                name: "OG".into(),
                z: 3.,
                lx: 4.,
                ly: 4.,
            }],
            spektrum: Spektrum {
                tabelle: vec![[0., 2.], [5., 2.]],
                ..Default::default()
            },
            daempfung: 0.05,
            qd: 1.,
            nu: 0.5,
            grenze: 0.005,
            exz: 0.05,
            lambda: 1.,
            ziel: 0.95,
            anzahl: 6,
            ..Default::default()
        };
        for name in ["G", "Q"] {
            v.massen.insert(
                name.into(),
                Quelle {
                    aktiv: Some(true),
                    phi: Some(0.5),
                    grund: "Test".into(),
                },
            );
        }
        let b = v.modell(&s, &m, &l).unwrap();
        let stop = AtomicBool::new(false);
        let mo = modal::loesen(&v, &m, &b, &stop).unwrap();
        v.bezugsform =
            std::array::from_fn(|d| 1 + mo.formen.iter().position(|f| f.anteil[d] > 0.99).unwrap());
        // Y: Beide Stützenköpfe verschieben und drehen gleich. Der Riegel bleibt unverformt.
        let k = 3. * 30e6 * (0.4 * 0.25_f64.powi(3) / 12.) / 27.;
        let period = std::f64::consts::TAU * (10. / k).sqrt();
        assert!((mo.formen[v.bezugsform[1] - 1].periode_s - period).abs() < 1e-8);
        v.stand = v.schluessel(&s.bestaetigt);
        let mut v: Eingabe = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        let r = ausgabe(&v, &s, &s.bestaetigt, &m, &l);
        assert!(r["block"].is_null(), "{r}");
        let nah = |x: &Value, y: f64| assert!((x.as_f64().unwrap() - y).abs() < 1e-6, "{x} ≠ {y}");
        nah(&r["movingMassT"], 20.);
        nah(&r["gravityKN"], 22. * G);
        nah(&r["baseReaction"][1]["srss"], 40.);
        nah(&r["torsion"][1]["levels"][0]["plusMinusMzKNm"], 8.);
        nah(&r["drift"][0]["differenceMm"][1]["srss"], 20000. / k);
        let ctx = eframe::egui::Context::default();
        crate::design::style(&ctx);
        let mut sicht = Sicht::default();
        let mut eingabe = Some(v.clone());
        for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
            use eframe::egui::*;
            let _ = ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default().show(ctx, |ui| {
                        ScrollArea::vertical().show(ui, |ui| {
                            sicht.zeigen(ui, &s, &mut eingabe, &s.bestaetigt, Some((&m, &l)))
                        });
                    });
                },
            );
        }
        v.qd = 2.;
        assert!(ausgabe(&v, &s, &s.bestaetigt, &m, &l)["block"].is_string());
        v.anzahl = 1;
        v.stand = v.schluessel(&s.bestaetigt);
        let block = ausgabe(&v, &s, &s.bestaetigt, &m, &l);
        assert!(block["block"].is_string() && block["barEffects"].is_null());
        // Dieselbe gekoppelte Tragstruktur mit verteilter Riegellast und 21 Massenfreiheitsgraden.
        // Vergleich vollständige Diagonalisierung gegen iterierten Unterraum.
        s.teilung = 6;
        s.lasten.push(Last {
            fall: "G".into(),
            id: "R".into(),
            v: [0., 0., -2. * G],
            ..Default::default()
        });
        s.bestaetigt = s.stand(&p);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let b = v.modell(&s, &m, &l).unwrap();
        assert!((b.gesamt - 28.).abs() < 1e-8);
        v.anzahl = 21;
        let voll = modal::loesen(&v, &m, &b, &stop).unwrap();
        v.anzahl = 3;
        let teil = modal::loesen(&v, &m, &b, &stop).unwrap();
        assert!(teil.schritte > 1);
        for (x, y) in teil.formen.iter().zip(voll.formen.iter()) {
            assert!((x.hz / y.hz - 1.).abs() < 1e-7);
            for d in 0..2 {
                assert!((x.anteil[d] - y.anteil[d]).abs() < 1e-5);
            }
        }
    }
    #[test]
    fn spektrum_und_korrelation() {
        let s = Spektrum {
            agr: 1.,
            gamma: 1.,
            boden: 1.,
            q: 2.,
            tb: 0.1,
            tc: 0.5,
            td: 2.,
            beta: 0.2,
            ..Default::default()
        };
        s.pruefen().unwrap();
        for (t, a) in [
            (0., 2. / 3.),
            (0.1, 1.25),
            (1., 0.625),
            (2., 0.3125),
            (4., 0.2),
        ] {
            assert!((s.sd(t).unwrap() - a).abs() < 1e-10)
        }
        let form = |hz: f64| modal::Form {
            periode_s: 1. / hz,
            hz,
            rest: 0.,
            gamma: [0.; 2],
            anteil: [0.; 2],
            sd: 1.,
            last: vec![],
        };
        let rho = modal::cqc(&[form(1.), form(1.), form(10.)], 0.05);
        assert!((rho[0][1] - 1.).abs() < 1e-10 && rho[1][2] < 0.001 && rho[1][2] == rho[2][1]);
    }
}
