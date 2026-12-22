//! Blockinverse Iteration mit Rayleigh-Ritz auf sqrt(M) K^-1 sqrt(M).
use super::*;
type Matrix = Vec<Vec<f64>>;
fn dot(a: &[f64], b: &[f64]) -> f64 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}
fn norm(a: &[f64]) -> f64 {
    dot(a, a).sqrt()
}
fn orthogonal(mut w: Vec<f64>, q: &mut Matrix) {
    let alt = norm(&w);
    for _ in 0..2 {
        for v in q.iter() {
            let a = dot(v, &w);
            for (x, y) in w.iter_mut().zip(v) {
                *x -= a * y;
            }
        }
    }
    let n = norm(&w);
    if pos(n) && n > alt * 1e-11 {
        for x in &mut w {
            *x /= n;
        }
        q.push(w);
    }
}
// Spalten der Rotation als Zeilen gespeichert. Eigenwerte absteigend.
pub(crate) fn jacobi(mut a: Matrix) -> R<Vec<(f64, Vec<f64>)>> {
    let n = a.len();
    let mut u = vec![vec![0.; n]; n];
    let mut skala: f64 = 0.;
    for i in 0..n {
        u[i][i] = 1.;
        skala = skala.max(a[i][i].abs());
    }
    if !pos(skala) {
        return Err("Keine dynamisch wirksamen Freiheitsgrade".into());
    }
    for i in 0..n {
        for j in 0..i {
            if !a[i][j].is_finite() || (a[i][j] - a[j][i]).abs() > skala * 1e-7 {
                return Err("Nachgiebigkeitsmatrix verletzt Reziprozität".into());
            }
            let v = 0.5 * (a[i][j] + a[j][i]);
            a[i][j] = v;
            a[j][i] = v;
        }
    }
    for _ in 0..80 {
        let mut fertig = true;
        for i in 0..n {
            for j in i + 1..n {
                let x = a[i][j];
                if x.abs() <= skala * 1e-14 {
                    continue;
                }
                fertig = false;
                let tau = (a[j][j] - a[i][i]) / (2. * x);
                let t = tau.signum() / (tau.abs() + tau.hypot(1.));
                let c = 1. / t.hypot(1.);
                let s = t * c;
                a[i][i] -= t * x;
                a[j][j] += t * x;
                a[i][j] = 0.;
                a[j][i] = 0.;
                for k in 0..n {
                    let (p, r) = (u[i][k], u[j][k]);
                    u[i][k] = c * p - s * r;
                    u[j][k] = s * p + c * r;
                    if k == i || k == j {
                        continue;
                    }
                    let (p, r) = (a[i][k], a[j][k]);
                    a[i][k] = c * p - s * r;
                    a[k][i] = a[i][k];
                    a[j][k] = s * p + c * r;
                    a[k][j] = a[j][k];
                }
            }
        }
        if fertig {
            let mut paare: Vec<_> = u
                .into_iter()
                .enumerate()
                .map(|(i, x)| (a[i][i], x))
                .collect();
            if paare
                .iter()
                .any(|(x, _)| !x.is_finite() || *x < -1e-9 * skala)
            {
                return Err("Nicht positive Nachgiebigkeit".into());
            }
            paare.sort_by(|a, b| b.0.total_cmp(&a.0));
            paare.retain(|(v, _)| *v > skala * 1e-11);
            return Ok(paare);
        }
    }
    Err("Jacobi-Verfahren konvergiert nicht".into())
}
fn kombi(q: &Matrix, w: &[f64]) -> Vec<f64> {
    let mut y = vec![0.; q[0].len()];
    for (a, row) in w.iter().zip(q) {
        for (v, x) in y.iter_mut().zip(row) {
            *v += a * x;
        }
    }
    y
}
pub(super) fn statik(m: &Netz, rhs: &Matrix, stop: &AtomicBool) -> R<Vec<Fall>> {
    if stop.load(Ordering::Relaxed) {
        return Err("Abgebrochen".into());
    }
    let mut k = m.clone();
    k.linien.clear();
    k.segmentlast.clear();
    k.lasten.clear();
    k.design.clear();
    k.faelle = (0..rhs.len()).map(|i| format!("EC8-{}", i + 1)).collect();
    for (j, f) in rhs.iter().enumerate() {
        if f.len() != 3 * m.punkte.len() || f.iter().any(|x| !x.is_finite()) {
            return Err("Ungültige Erregerkräfte".into());
        }
        for (i, &x) in f.iter().enumerate() {
            if x != 0. {
                k.lasten.push((i / 3, i % 3, x, j));
            }
        }
    }
    Ok(fem::mit_abbruch(&k, false, stop)?.faelle)
}
#[derive(Serialize)]
pub(super) struct Form {
    pub periode_s: f64,
    pub hz: f64,
    pub rest: f64,
    pub gamma: [f64; 2],
    pub anteil: [f64; 2],
    pub sd: f64,
    #[serde(skip)]
    pub last: Vec<f64>,
}
pub(super) struct Moden {
    pub formen: Vec<Form>,
    pub schritte: usize,
    pub orth: f64,
    pub deckung: [f64; 2],
}
pub(super) fn loesen(v: &Eingabe, m: &Netz, b: &Modell, stop: &AtomicBool) -> R<Moden> {
    let operator = fem::Nachgiebigkeit::neu(m, stop)?;
    let mut moden = frei(v.anzahl, m, &b.masse, b.gesamt, &operator, stop, false)?;
    for f in &mut moden.formen {
        f.sd = v.spektrum.sd(f.periode_s)?;
    }
    Ok(moden)
}
/// Derselbe Operator auch für den Vergleich mit einer Bauwerksmessung.
/// Keine Festlegung eines Spektrums oder eines Verhaltensbeiwerts erforderlich.
pub(super) fn frei(
    anzahl: usize,
    m: &Netz,
    masse: &[f64],
    gesamt: f64,
    operator: &fem::Nachgiebigkeit<'_>,
    stop: &AtomicBool,
    horizontal: bool,
) -> R<Moden> {
    if anzahl == 0 || !pos(gesamt) || masse.len() != m.punkte.len() {
        return Err("Ungültiger Massenraum.".into());
    }
    let dofs: Vec<_> = masse
        .iter()
        .enumerate()
        .filter(|(_, mass)| **mass > 0.)
        .flat_map(|(i, mass)| {
            (0..if horizontal { 2 } else { 3 }).map(move |d| (3 * i + d, mass.sqrt()))
        })
        .collect();
    let breite = (anzahl + 8).min(dofs.len());
    let n = m.punkte.len() * 3;
    if breite * (m.punkte.len() + m.staebe.len() + m.schalen.len()) > 480000 {
        return Err(
            "Zu viele Netzobjekte × Suchvektoren für EC8 · Modell oder Formenanzahl prüfen".into(),
        );
    }
    let mut q = vec![];
    let mut seed = 173_441_u64;
    for j in 0..breite {
        let x = dofs
            .iter()
            .enumerate()
            .map(|(i, &(k, mass))| {
                if breite == dofs.len() {
                    return if i == j { 1. } else { 0. };
                }
                if j < 3 {
                    return if k % 3 == j { mass } else { 0. };
                }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1);
                (seed >> 11) as f64 / 4503599627370496. - 1.
            })
            .collect();
        orthogonal(x, &mut q);
    }
    let kraft = |x: &[f64]| {
        let mut f = vec![0.; n];
        for (&w, &(k, a)) in x.iter().zip(&dofs) {
            f[k] = w * a;
        }
        f
    };
    let mut rest: f64 = 0.;
    for schritte in 1..=64 {
        if q.is_empty() {
            return Err("Massenraum ohne Beweglichkeit".into());
        }
        let rhs = q.iter().map(|x| kraft(x)).collect::<Matrix>();
        let antwort = operator.verschieben(&rhs, stop)?;
        let y: Matrix = antwort
            .iter()
            .map(|r| dofs.iter().map(|&(k, a)| r[k] * a).collect())
            .collect();
        drop(antwort);
        let ritz = jacobi(
            q.iter()
                .map(|x| y.iter().map(|z| dot(x, z)).collect())
                .collect(),
        )?;
        let mut formen = vec![];
        let mut deckung = [0.; 2];
        let mut orth: f64 = 0.;
        rest = 0.;
        let mut vektoren: Matrix = vec![];
        for (d, w) in ritz.iter().take(anzahl) {
            let x = kombi(&q, w);
            let z = kombi(&y, w);
            let residuum = norm(&z.iter().zip(&x).map(|(a, b)| a - d * b).collect::<Vec<_>>()) / d;
            if !residuum.is_finite() {
                return Err("Unbestimmtes Eigenresiduum".into());
            }
            rest = rest.max(residuum);
            for alt in &vektoren {
                orth = orth.max(dot(alt, &x).abs());
            }
            orth = orth.max((dot(&x, &x) - 1.).abs());
            let last = kraft(&x);
            let gamma = std::array::from_fn(|i| last.iter().skip(i).step_by(3).sum::<f64>());
            let anteil = gamma.map(|a| a * a / gesamt);
            for i in 0..2 {
                deckung[i] += anteil[i];
            }
            let periode_s = std::f64::consts::TAU * d.sqrt();
            if !pos(periode_s) {
                return Err("Unzulässige Eigenperiode".into());
            }
            formen.push(Form {
                periode_s,
                hz: 1. / periode_s,
                rest: residuum,
                gamma,
                anteil,
                sd: 0.,
                last,
            });
            vektoren.push(x);
        }
        if rest <= 1e-6 && !formen.is_empty() {
            if orth > 1e-8 || deckung.iter().any(|&a| a > 1. + 1e-7) {
                return Err("Orthogonalität oder Massenbilanz verletzt".into());
            }
            if ritz.len() > anzahl
                && (ritz[anzahl - 1].0 - ritz[anzahl].0) < 1e-5 * ritz[anzahl - 1].0
            {
                return Err("Grenze schneidet eine Eigenwertgruppe · mehr Formen wählen".into());
            }
            return Ok(Moden {
                formen,
                schritte,
                orth,
                deckung,
            });
        }
        // Reorthogonalisieren in Ritz-Reihenfolge, inklusive der Reservevektoren.
        q.clear();
        for (_, w) in ritz {
            orthogonal(kombi(&y, &w), &mut q)
        }
    }
    Err(format!(
        "Eigenformen nach 64 Schritten nicht konvergiert · relatives Restmaß {rest:.3e}"
    ))
}
pub(super) fn cqc(f: &[Form], xi: f64) -> Matrix {
    f.iter()
        .map(|a| {
            f.iter()
                .map(|b| {
                    let r = a.hz.min(b.hz) / a.hz.max(b.hz);
                    let d = xi * xi;
                    8. * d * (1. + r) * r.powf(1.5)
                        / ((1. - r * r).powi(2) + 4. * d * r * (1. + r).powi(2))
                })
                .collect()
        })
        .collect()
}
