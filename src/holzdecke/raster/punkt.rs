//! Elastische Nachgiebigkeit und Einheitsimpuls an beliebigen Feldpunkten.
//! Die Rückwirkung des Querverbandes wird vom geschlossenen Einzelbalken
//! abgezogen. Das Ende der Reihe wird mit einer oberen Schranke erfasst.
use super::*;
const LAENGS: usize = 256;
const QUER: usize = 12;
const REIHE: usize = 96;

struct Ordinaten {
    statik: Matrix,
    impuls: Matrix,
    fehler: Vec<f64>,
    rest: Vec<f64>,
    fehler_v: Vec<f64>,
}
fn tafeln(d: Daten, q: &[Querform]) -> Ordinaten {
    let mut statik = vec![vec![0.; d.n]; LAENGS + 1];
    let mut impuls = statik.clone();
    let mut fehler = vec![0.; d.n];
    let mut rest = fehler.clone();
    let mut fehler_v = fehler.clone();
    let a = (d.l / PI).powi(4) / d.ei;
    let b = (d.l / PI).powi(2) / d.ga;
    let n = REIHE as f64;
    let kr = 2. * d.l.powi(3) / (3. * d.ei) + 2. * d.l / d.ga;
    for (j, &(lambda, _, _)) in q.iter().enumerate() {
        // 1/kp − 1/(kp+λ) ≤ λ/kp² mit 1/kp = a/p⁴ + b/p².
        rest[j] = 2. / d.l
            * lambda
            * (a * a / (7. * n.powi(7)) + 2. * a * b / (5. * n.powi(5)) + b * b / (3. * n.powi(3)));
        fehler[j] = kr;
        for i in 0..=LAENGS {
            let u = i as f64 / LAENGS as f64;
            let x = u * (1. - u);
            statik[i][j] = d.l.powi(3) / (3. * d.ei) * x * x + d.l / d.ga * x;
        }
    }
    for p in 1..=128 {
        if p > REIHE && d.hz(p, 0.) > 40. + 1e-9 {
            break;
        }
        let k = d.k(p);
        let z = PI * p as f64;
        for (j, &(lambda, _, _)) in q.iter().enumerate() {
            let c = if p <= REIHE {
                2. / d.l * lambda / (k * (k + lambda))
            } else {
                0.
            };
            let v = if d.hz(p, lambda) <= 40. + 1e-9 {
                2. / (d.mu * d.l)
            } else {
                0.
            };
            fehler[j] += 2. * z * z * c;
            fehler_v[j] += 2. * z * z * v;
            for i in 1..LAENGS {
                let s = (z * i as f64 / LAENGS as f64).sin().powi(2);
                statik[i][j] -= c * s;
                impuls[i][j] += v * s;
            }
        }
    }
    // Linearer Interpolationsfehler höchstens Δu² ||f''||∞ / 8.
    for e in fehler.iter_mut().chain(&mut fehler_v) {
        *e /= 8. * (LAENGS as f64).powi(2)
    }
    Ordinaten {
        statik,
        impuls,
        fehler,
        rest,
        fehler_v,
    }
}

#[derive(Default)]
struct Maximum {
    wert: f64,
    x: f64,
    y: f64,
}
impl Maximum {
    fn wert(&mut self, w: f64, x: usize, y: f64) {
        if w > self.wert {
            self.wert = w;
            self.x = x as f64 / LAENGS as f64;
            self.y = y
        }
    }
    fn ergebnis(&self, d: Daten, skala: f64) -> Punktwert {
        Punktwert {
            wert: self.wert * skala,
            ort: d.ort(self.x * d.l, self.y),
            bezug: format!(
                "Suchbereich bei x = {:.3} m, y = {:.3} m ab linkem Längsrand",
                self.x * d.l,
                self.y + d.s * 0.5
            ),
        }
    }
}
/// Die vier Bézier-Kontrollwerte umschließen den kubischen Verlauf der
/// Lastverteilung. Beide Antworten sind konvexe quadratische Formen dieses
/// Vektors. Das Maximum an den Kontrollwerten ist eine obere Schranke.
pub(super) fn suche(
    v: &Decke,
    d: Daten,
    quer: &Quer,
    q: &[Querform],
) -> R<(Punktwert, Punktwert, f64, f64)> {
    let tab = tafeln(d, q);
    let mut w = Maximum::default();
    let mut geschw = Maximum::default();
    let mut untergrenze = 0_f64;
    let lokal = if d.dq > 0. {
        d.s.powi(3) / (48. * d.dq * v.lastbreite_m)
    } else {
        0.
    };
    let mut pruefe = |faktor: &[f64], y: f64, lokal_oben: f64, lokal_unten: Option<f64>| {
        let ps = faktor.iter().map(|x| x * x).collect::<Vec<_>>();
        let ew = dot(&ps, &tab.fehler);
        let ev = dot(&ps, &tab.fehler_v);
        let tail = dot(&ps, &tab.rest);
        for i in 0..=LAENGS {
            let st = dot(&ps, &tab.statik[i]);
            let vt = dot(&ps, &tab.impuls[i]);
            w.wert(st + ew + lokal_oben, i, y);
            geschw.wert(vt + ev, i, y);
            if let Some(l) = lokal_unten {
                untergrenze = untergrenze.max(st - tail + l)
            }
        }
    };
    if d.dq == 0. {
        // Gleiche, ungekoppelte Balken. Die Nachgiebigkeit hat ihr
        // Maximum bei x=L/2, die Impulsreaktion ggf. an anderer Stelle.
        pruefe(&q[0].1, 0., 0., Some(0.));
        w.wert = d.l.powi(3) / (48. * d.ei) + d.l / (4. * d.ga);
        w.x = 0.5;
        untergrenze = w.wert;
    } else {
        for j in 0..=d.n {
            let y = quer.station[j];
            let h = quer.station[j + 1] - y;
            let lokalanteil =
                |t: f64| h.powi(3) * (t * (1. - t)).powi(2) / (3. * d.dq * v.lastbreite_m);
            let dt = 1. / QUER as f64;
            for i in 0..QUER {
                let l = i as f64 * dt;
                let r = (i + 1) as f64 * dt;
                let (a, da) = quer.form(j, l);
                let (b, db) = quer.form(j, r);
                let mut kontrolle = vec![vec![0.; d.n]; 4];
                for (k, (_, u, _)) in q.iter().enumerate() {
                    let x = dot(&a, u);
                    let z = dot(&b, u);
                    kontrolle[0][k] = x;
                    kontrolle[1][k] = x + dot(&da, u) * dt / 3.;
                    kontrolle[2][k] = z - dot(&db, u) * dt / 3.;
                    kontrolle[3][k] = z;
                }
                let oben = lokalanteil(0.5_f64.clamp(l, r));
                for (k, reihe) in kontrolle.iter().enumerate() {
                    let t = l + dt * k as f64 / 3.;
                    let unten = if k == 0 || k == 3 {
                        Some(lokalanteil(t))
                    } else {
                        None
                    };
                    pruefe(reihe, y + t * h, oben, unten);
                }
            }
        }
    }
    if !pos(w.wert) || !geschw.wert.is_finite() || !lokal.is_finite() {
        return Err("Nicht auswertbare Punktlast oder Impulsreaktion.".into());
    }
    Ok((
        w.ergebnis(d, 1e6),
        geschw.ergebnis(d, 1.),
        (w.wert - untergrenze).max(0.) * 1e6,
        lokal * 1e6,
    ))
}
