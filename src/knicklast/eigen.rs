//! Symmetrisches Eigenproblem über die elastische Cholesky-Zerlegung.
//! Nur das kleine projizierte Problem ist dicht. Große Systeme erhalten
//! eine orthogonale Block-Krylov-Basis mit Neustart über beide Spektralränder.
use super::*;
use crate::fem::profilfaktor;
use geometrie::{wert, Modell};
use std::collections::BTreeMap;

const DICHT: usize = 104;
const REST: f64 = 1e-7;
const UMLAEUFE: usize = 12;
const SICHERHEIT: f64 = 1e-5;
type Matrix = Vec<Vec<f64>>;

fn dot(x: &[f64], y: &[f64]) -> f64 {
    x.iter().zip(y).map(|(a, b)| a * b).sum()
}
fn add(x: &mut [f64], y: &[f64], c: f64) {
    for (a, b) in x.iter_mut().zip(y) {
        *a += c * b;
    }
}
fn laenge(x: &[f64]) -> f64 {
    dot(x, x).sqrt()
}

/// Jacobi-Rotationen, Eigenvektoren als Zeilen. Skalierung vor der Rotation
/// verhindert eine von kN oder m abhängige absolute Abbruchschranke.
fn jacobi(mut a: Matrix, stop: &AtomicBool) -> R<Vec<(f64, Vec<f64>)>> {
    let n = a.len();
    let mut v = vec![vec![0.; n]; n];
    for (i, z) in v.iter_mut().enumerate() {
        z[i] = 1.;
    }
    let mass = a.iter().flatten().map(|x| x.abs()).fold(0., f64::max);
    if mass == 0. {
        return Ok(vec![]);
    }
    if !mass.is_finite() {
        return Err("Skalierung des Eigenproblems ist nicht endlich.".into());
    }
    for x in a.iter_mut().flatten() {
        *x /= mass;
    }
    for _ in 0..64 {
        weiter(stop)?;
        let mut fertig = true;
        for i in 0..n {
            for j in i + 1..n {
                let b = a[i][j];
                if b.abs() <= 2. * f64::EPSILON {
                    continue;
                }
                fertig = false;
                let tau = (a[j][j] - a[i][i]) / (2. * b);
                let t = tau.signum() / (tau.abs() + tau.hypot(1.));
                let c = 1. / t.hypot(1.);
                let s = c * t;
                a[i][i] -= t * b;
                a[j][j] += t * b;
                a[i][j] = 0.;
                a[j][i] = 0.;
                for k in 0..n {
                    let x = v[i][k];
                    let y = v[j][k];
                    v[i][k] = c * x - s * y;
                    v[j][k] = s * x + c * y;
                    if k == i || k == j {
                        continue;
                    }
                    let x = a[i][k];
                    let y = a[j][k];
                    a[i][k] = c * x - s * y;
                    a[j][k] = s * x + c * y;
                    a[k][i] = a[i][k];
                    a[k][j] = a[j][k];
                }
            }
        }
        if fertig {
            let mut eigen: Vec<_> = v
                .into_iter()
                .enumerate()
                .map(|(i, x)| (a[i][i] * mass, x))
                .collect();
            eigen.sort_by(|x, y| y.0.abs().total_cmp(&x.0.abs()));
            return Ok(eigen);
        }
    }
    Err("Das symmetrische Teilproblem hat nicht konvergiert.".into())
}

struct Operator<'a> {
    l: Matrix,
    modell: &'a Modell,
}
impl Operator<'_> {
    fn physisch(&self, x: &mut [f64]) {
        for (i, z) in self.l.iter().enumerate().rev() {
            let s = self.modell.k.links[i];
            x[i] /= z[i - s];
            let f = x[i];
            add(&mut x[s..i], z, -f);
        }
    }
    fn anwenden(&self, mut x: Vec<f64>) -> R<Vec<f64>> {
        self.physisch(&mut x);
        let mut v = vec![0.; x.len()];
        for p in &self.modell.g {
            let c = p.gewicht * wert(&p.b, &x);
            for &(j, t) in &p.b {
                v[j] += c * t;
            }
        }
        for (i, z) in self.l.iter().enumerate() {
            let s = self.modell.k.links[i];
            v[i] = (v[i] - dot(z, &v[s..i])) / z[i - s];
        }
        if v.iter().any(|a| !a.is_finite()) {
            return Err("Singuläre Transformation im Eigenproblem.".into());
        }
        Ok(v)
    }
}
/// Zweimal modifiziertes Gram-Schmidt. Mehrere unabhängige Startvektoren
/// erhalten auch Eigenräume mit mehrfachen Eigenwerten.
fn erweitern(q: &mut Matrix, mut v: Vec<f64>) -> bool {
    let a = laenge(&v);
    if !a.is_finite() || a == 0. {
        return false;
    }
    for _ in 0..2 {
        for z in q.iter() {
            let c = dot(&v, z);
            add(&mut v, z, -c);
        }
    }
    let t = laenge(&v);
    if t < 1e-11 * a || !t.is_finite() {
        return false;
    }
    for x in &mut v {
        *x /= t;
    }
    q.push(v);
    true
}
fn start(seed: &mut u64, n: usize) -> Vec<f64> {
    (0..n)
        .map(|_| {
            *seed = seed
                .wrapping_mul(6364136223846793005)
                .wrapping_add(1442695040888963407);
            (*seed >> 11) as f64 / (1_u64 << 52) as f64 - 1.
        })
        .collect()
}
fn kombi(q: &Matrix, koeff: &[f64]) -> Vec<f64> {
    let mut v = vec![0.; q[0].len()];
    for (z, &c) in q.iter().zip(koeff) {
        add(&mut v, z, c);
    }
    v
}
struct Vektor {
    mu: f64,
    rest: f64,
    v: Vec<f64>,
}
struct Spektrum {
    positiv: Vec<Vektor>,
    negativ: Vec<Vektor>,
    groesse: usize,
    schritte: usize,
    voll: bool,
}
impl Operator<'_> {
    fn suchen(&self, anzahl: usize, stop: &AtomicBool) -> R<Spektrum> {
        let n = self.l.len();
        let speichern = if n <= DICHT {
            n
        } else {
            n.min(64 + anzahl * 4)
        };
        if speichern.saturating_mul(n) > 20 * 1024 * 1024 {
            return Err("Der Eigenraum benötigt über 320 MiB Arbeitsspeicher. Zahl der Eigenformen oder inneren Stabformen reduzieren.".into());
        }
        let block = 2 * anzahl + 4;
        let mut seed = 0x5EED_7123_0A42_19D5u64;
        let mut q = Vec::new();
        let mut schritte = 0;
        let pos = self
            .modell
            .g
            .iter()
            .filter(|p| p.gewicht > 0.)
            .count()
            .min(anzahl);
        let neg = self
            .modell
            .g
            .iter()
            .filter(|p| p.gewicht < 0.)
            .count()
            .min(anzahl);
        for lauf in 1..=UMLAEUFE {
            if n == speichern {
                q = vec![vec![0.; n]; n];
                for (i, z) in q.iter_mut().enumerate() {
                    z[i] = 1.;
                }
            } else {
                for _ in q.len()..block + 2 {
                    erweitern(&mut q, start(&mut seed, n));
                }
            }
            let mut aq = Vec::new();
            for i in 0..speichern {
                weiter(stop)?;
                if i >= q.len() {
                    break;
                }
                let v = self.anwenden(q[i].clone())?;
                schritte += 1;
                if q.len() < speichern {
                    erweitern(&mut q, v.clone());
                }
                aq.push(v);
            }
            if q.is_empty() {
                return Err("Keine linear unabhängige Suchrichtung verfügbar.".into());
            }
            let k = q.len();
            let mut h = vec![vec![0.; k]; k];
            for i in 0..k {
                for j in 0..=i {
                    let a = dot(&q[i], &aq[j]);
                    h[i][j] = a;
                    h[j][i] = a;
                }
            }
            let eigen = jacobi(h, stop)?;
            let skala = eigen.first().map_or(0., |p| p.0.abs());
            let mut spektrum = Spektrum {
                positiv: vec![],
                negativ: vec![],
                groesse: k,
                schritte,
                voll: k == n,
            };
            let mut neu = vec![];
            let mut p = 0;
            let mut m = 0;
            for (mu, z) in eigen {
                if mu.abs() <= skala * 1e-12 {
                    break;
                }
                let (seite, zahl) = if mu > 0. {
                    (&mut spektrum.positiv, &mut p)
                } else {
                    (&mut spektrum.negativ, &mut m)
                };
                if *zahl >= anzahl + 2 {
                    continue;
                }
                *zahl += 1;
                let v = kombi(&q, &z);
                if n > k {
                    erweitern(&mut neu, v.clone());
                }
                if *zahl > anzahl {
                    continue;
                }
                let mut av = kombi(&aq, &z);
                let mu = dot(&v, &av) / dot(&v, &v);
                add(&mut av, &v, -mu);
                let rest = laenge(&av) / mu.abs();
                // Keine Lücke in der vorzeichengetrennten Reihenfolge zulassen.
                if rest <= REST && mu.is_finite() && mu != 0. && seite.len() + 1 == *zahl {
                    seite.push(Vektor { mu, rest, v });
                }
            }
            if k == n
                || lauf == UMLAEUFE
                || (spektrum.positiv.len() >= pos && spektrum.negativ.len() >= neg)
                // Bei einer nahezu einachsigen Membran können Rundungsreste
                // winzige Gegenanteile erzeugen. Das Lastbild bleibt vollständig.
                // Nur die diagnostische Lastumkehr bleibt dann unausgewertet.
                || (lauf >= 3 && m == 0 && pos > 0 && spektrum.positiv.len() >= pos)
                || (k < speichern
                    && lauf >= 3
                    && !neu.is_empty()
                    && p <= anzahl
                    && m <= anzahl
                    && spektrum.positiv.len() == p
                    && spektrum.negativ.len() == m)
            {
                return Ok(spektrum);
            }
            q = neu;
        }
        Err("Iteration ohne auswertbaren Eigenraum.".into())
    }
}

/// In unabhängiger Rechnung wird die positive Definitheit von K − β G
/// nachgewiesen. Innere Biegefreiheitsgrade gehören stets zu einem Element.
/// Ihre Elimination vor den Knoten vermeidet eine künstliche Profilverbreiterung.
struct Verschoben {
    links: Vec<usize>,
    k: Matrix,
    innen: Vec<BTreeMap<usize, f64>>,
}
impl Verschoben {
    fn add(&mut self, i: usize, j: usize, x: f64) -> R<()> {
        if i >= self.k.len() {
            *self.innen[i - self.k.len()].entry(j).or_default() += x;
        } else {
            if j < self.links[i] || j > i {
                return Err("Profilgrenze der unabhängigen Kontrolle verletzt.".into());
            }
            self.k[i][j - self.links[i]] += x;
        }
        Ok(())
    }
    fn pivot(m: &Modell, beta: f64, stop: &AtomicBool) -> R<f64> {
        let n = m.grund;
        let mut links = m.k.links[..n].to_vec();
        // Für eine Exzentrizität können neue Rotationskopplungen hinzukommen.
        for p in &m.g {
            let min = p.b[0].0;
            for &(j, _) in &p.b {
                if j < n {
                    links[j] = links[j].min(min);
                }
            }
        }
        if links
            .iter()
            .enumerate()
            .map(|(i, j)| i + 1 - j)
            .sum::<usize>()
            > 32 * 1024 * 1024
        {
            return Err("Profil der unabhängigen Kontrolle über 256 MiB.".into());
        }
        let k = links
            .iter()
            .enumerate()
            .map(|(i, &s)| {
                let mut z = vec![0.; m.k.links[i] - s];
                z.extend_from_slice(&m.k.elastisch[i]);
                z
            })
            .collect();
        let innen = (n..m.k.links.len())
            .map(|i| {
                m.k.elastisch[i]
                    .iter()
                    .enumerate()
                    .map(|(j, &x)| (m.k.links[i] + j, x))
                    .collect()
            })
            .collect();
        let mut a = Self { links, k, innen };
        for p in &m.g {
            weiter(stop)?;
            for (h, &(i, u)) in p.b.iter().enumerate() {
                for &(j, v) in &p.b[..=h] {
                    a.add(i, j, -beta * p.gewicht * u * v)?;
                }
            }
        }
        let mut min = 1_f64;
        for i in (n..m.k.links.len()).rev() {
            weiter(stop)?;
            let mut z = std::mem::take(&mut a.innen[i - n]);
            let d = z
                .remove(&i)
                .ok_or("Diagonale der inneren Steifigkeit fehlt.")?;
            let rel = d / m.k.elastisch[i][i - m.k.links[i]];
            if !rel.is_finite() || rel <= 1e-10 {
                return Err("Innere Biegeform unterhalb des gefundenen Faktors oder unzureichende Kondition.".into());
            }
            min = min.min(rel);
            for (&j, &u) in &z {
                for (&k, &v) in z.range(..=j) {
                    a.add(j, k, -u * v / d)?;
                }
            }
        }
        Ok(min.min(profilfaktor(&mut a.k, &a.links, stop)?))
    }
}

fn schranke(
    m: &Modell,
    erster: Option<&Form>,
    positiv: bool,
    voll: bool,
    stop: &AtomicBool,
) -> Schranke {
    let ohne = |text: &str| Schranke {
        faktor: None,
        innen: None,
        pivot: None,
        hinweis: text.into(),
    };
    let Some(form) = erster else {
        return ohne(if !m.g.iter().any(|a| (a.gewicht > 0.) == positiv) {
            if positiv {
                "Keine destabilisierende Last im freien Raum."
            } else {
                "Keine destabilisierende Last bei Lastumkehr."
            }
        } else if voll {
            "Im vollständig gelösten Spektrum kein auflösbarer, konvergierter Faktor dieser Richtung."
        } else {
            "Kein konvergierter Faktor dieser Richtung im Suchraum. Kritische Last offen."
        });
    };
    let beta = form.faktor * (1. - SICHERHEIT);
    match Verschoben::pivot(m, beta, stop) {
        Ok(pivot) => Schranke {
            faktor: Some(form.faktor),
            innen: Some(beta),
            pivot: Some(pivot),
            hinweis:
                "K − β G positiv definit. Betrag des ersten diskreten Faktors zwischen |β| und |α|."
                    .into(),
        },
        Err(e) => ohne(&format!(
            "Erste Verzweigung offen. Unabhängige Kontrolle fehlgeschlagen. {e}"
        )),
    }
}

fn formen(op: &Operator<'_>, m: &Netz, v: Vec<Vektor>, stop: &AtomicBool) -> R<Vec<Form>> {
    let mut erg = Vec::new();
    for x in v {
        weiter(stop)?;
        let mut phi = x.v;
        let t = laenge(&phi);
        for z in &mut phi {
            *z /= t;
        }
        let mut a = op.anwenden(phi.clone())?;
        let mu = dot(&phi, &a);
        add(&mut a, &phi, -mu);
        let rest = (laenge(&a) / mu.abs()).max(x.rest);
        if rest > REST || !mu.is_finite() || x.mu * mu <= 0. || !rest.is_finite() {
            break;
        }
        op.physisch(&mut phi);
        erg.push(op.modell.normieren(m, &phi, 1. / mu, rest)?);
    }
    erg.sort_by(|x, y| x.faktor.abs().total_cmp(&y.faktor.abs()));
    Ok(erg)
}

pub(super) fn loesen(m: &Netz, modell: Modell, anzahl: usize, stop: &AtomicBool) -> R<Ergebnis> {
    let mut l = modell.k.elastisch.clone();
    let pivot = profilfaktor(&mut l, &modell.k.links, stop)?;
    let op = Operator { l, modell: &modell };
    let spektrum = if modell.g.is_empty() {
        Spektrum {
            positiv: vec![],
            negativ: vec![],
            groesse: 0,
            schritte: 0,
            voll: true,
        }
    } else {
        op.suchen(anzahl, stop)?
    };
    let positiv = formen(&op, m, spektrum.positiv, stop)?;
    let negativ = formen(&op, m, spektrum.negativ, stop)?;
    drop(op);
    let vorwaerts = schranke(&modell, positiv.first(), true, spektrum.voll, stop);
    let rueckwaerts = schranke(&modell, negativ.first(), false, spektrum.voll, stop);
    weiter(stop)?;
    let n = modell.k.links.len();
    let mut hinweise = vec![];
    if pivot < 1e-7 {
        hinweise.push(
            "Kleiner relativer Cholesky-Pivot. Lager, Mechanismen und Steifigkeitssprünge prüfen."
                .into(),
        );
    }
    if positiv.len() < anzahl || negativ.len() < anzahl {
        hinweise.push("Es erscheinen nur konvergierte und numerisch auflösbare Eigenformen. Fehlende Faktoren sind keine Reserven.".into());
    }
    if !spektrum.voll {
        hinweise.push("Teilraumverfahren. Die separate Definitheitskontrolle sichert nur den ersten Betrag jeder Richtung ab. Höhere Faktoren können Lücken enthalten.".into());
    }
    if vorwaerts.faktor.is_some_and(|x| x <= 1.) {
        hinweise.push(
            "Die ideale elastische Verzweigung liegt bereits im oder vor dem gewählten Lastniveau."
                .into(),
        );
    }
    if !m.schalen.is_empty() {
        hinweise.push("Schalenbeitrag über Membrankräfte und Normalverschiebung. Netzkonvergenz und lokale Beulformen gesondert beurteilen.".into());
    }
    Ok(Ergebnis {
        gleichungen: modell.grund,
        dimension: n,
        pivot,
        rangbeitraege: modell.g.len(),
        verfahren: if spektrum.schritte == 0 {
            "Keine geometrische Steifigkeit im freien Raum"
        } else if spektrum.voll {
            "Symmetrisches Vollspektrum · Jacobi"
        } else {
            "Block-Krylov · Rayleigh-Ritz · Jacobi"
        },
        teilraum: spektrum.groesse,
        anwendungen: spektrum.schritte,
        vorwaerts,
        rueckwaerts,
        positiv,
        negativ,
        hinweise,
        bezugszustand: modell.daten,
    })
}
