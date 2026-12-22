//! Wand in lokalen h/v-Koordinaten. Einmal für die Schalenbemessung und
//! nochmals mit der tatsächlich verlegten Bewehrung ausgewertet.
use super::{stellen, Punkt, Satz};

pub fn uv([a, b, c]: [Punkt; 3], p: Punkt) -> Punkt {
    let [u, v, w] = [b, c, p].map(|t| [t[0] - a[0], t[1] - a[1]]);
    let det = u[0] * v[1] - u[1] * v[0];
    [
        (w[0] * v[1] - w[1] * v[0]) / det,
        (w[1] * u[0] - w[0] * u[1]) / det,
    ]
}

/// Streckenmittel einschließlich Mv und Mhv. Auch am Rand beim
/// Übergang in ein anderes Dreieck immer das einseitige Feld verwenden.
pub fn mittel(a: f64, b: f64, z: f64, wert: impl Fn(Punkt) -> Satz) -> Satz {
    let [p, q, r] = [a, (a + b) * 0.5, b].map(|x| wert([x, z]));
    std::array::from_fn(|i| (p[i] + 4. * q[i] + r[i]) / 6.)
}

pub struct Feld<T> {
    pub ort: Punkt,
    pub satz: Satz,
    pub detail: T,
    pub eta: f64,
    pub alle: bool,
    pub stellen: usize,
    pub variabel: bool,
    pub schub: Option<Schub>,
}
pub struct Schub {
    pub ecken: Vec<(Punkt, Punkt, Punkt, Option<f64>)>,
    pub index: usize,
    /// Mindestwiderstand je Richtung im gesamten Restpolygon.
    pub mindest: Punkt,
    pub schranke: Option<f64>,
}
fn quer(q: Punkt, vr: Punkt) -> Option<f64> {
    let mut eta = 0.;
    for i in 0..2 {
        if vr[i] > 0. {
            eta += q[i].abs() / vr[i]
        } else if q[i].abs() > 1e-9 {
            return None;
        }
    }
    eta.is_finite().then_some(eta)
}

/// Die Prüfung liefert pro Punkt (Rechenweg, Quotient, Kriterien, VRd).
/// N ist konstant. Für das verwendete 45°-Modell ist der Zugzuschlag
/// |Nhd/2−2000 Mhv/h|+|Nhd/2+2000 Mhv/h| = max(|Nhd|,4000 |Mhv|/h).
/// Somit ist bei k1>=0 jeder VRdc am größten |Mhv| minimal. Mit diesen
/// beiden Widerständen ist Σ|Q|/VRdc konvex und an den Polygonknoten
/// begrenzt. Die Schranke ist keine gleichzeitig auftretende Belastung.
pub fn pruefen<T>(
    ring: &[Punkt],
    wert: impl Fn(Punkt) -> Satz,
    uls: bool,
    pruefe: impl Fn(Satz) -> (T, f64, bool, Punkt),
) -> Result<Feld<T>, String> {
    let orte = stellen(ring, &wert)?;
    let mut spitze = None::<(Punkt, Satz, T, f64)>;
    let mut alle = true;
    let mut mindest = [f64::INFINITY; 2];
    let mut ecken = Vec::new();
    let mut max = -1.;
    let mut index = 0;
    let basis = orte.first().ok_or("Kein auswertbares Schalenfeld.")?.1;
    let mut variabel = false;
    let mut punkt_max = 0_f64;
    for &(p, w) in &orte {
        if (3..6).any(|j| (w[j] - basis[j]).abs() > 1e-10 * (1. + w[j].abs())) {
            variabel = true;
        }
        let (detail, eta, ok, vr) = pruefe(w);
        if !eta.is_finite() || eta < 0. || vr.iter().any(|a| !a.is_finite() || *a < 0.) {
            return Err("Ungültige Ausnutzung oder Widerstand im Wandfeld.".into());
        }
        alle &= ok;
        if spitze.as_ref().is_none_or(|s| eta > s.3) {
            spitze = Some((p, w, detail, eta));
        }
        if uls {
            for j in 0..2 {
                mindest[j] = mindest[j].min(vr[j]);
            }
            let q = [w[6], w[7]];
            if ring.contains(&p) {
                let u = quer(q, vr);
                let r = u.unwrap_or(f64::INFINITY);
                if r > max {
                    max = r;
                    index = ecken.len();
                }
                ecken.push((p, q, vr, u));
            }
            punkt_max = punkt_max.max(quer(q, vr).unwrap_or(f64::INFINITY));
        }
    }
    let schub = if uls {
        if ecken.is_empty() {
            return Err("Ecken des Wandzuschnitts fehlen.".into());
        }
        let oben = ecken
            .iter()
            .try_fold(0_f64, |u, q| Some(u.max(quer(q.1, mindest)?)));
        // Ein fehlender Widerstand an einer Stelle mit Q=0 darf nicht
        // als endlicher Grenzwert an den Nachbarpunkten erscheinen.
        alle &= oben.is_some_and(|u| u <= 1.);
        if let Some(grenze) = oben {
            if punkt_max > grenze + 1e-8 * (1. + grenze) {
                return Err(
                    "Querkraftausnutzung über der berechneten Schranke. Ansatz und Feld prüfen."
                        .into(),
                );
            }
        }
        Some(Schub {
            ecken,
            index,
            mindest,
            schranke: oben,
        })
    } else {
        None
    };
    let (ort, satz, detail, eta) = spitze.ok_or("Kein gültiger Prüfpunkt im Wandfeld.")?;
    Ok(Feld {
        ort,
        satz,
        detail,
        eta,
        alle,
        stellen: orte.len(),
        variabel,
        schub,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn schranke_und_integral_bei_innenmaximum() {
        let wert = |[x, y]: Punkt| [0., 0., 0., 0., x * x, 4. * x * (1. - x - y), 2. - x, 0.];
        let f = pruefen(&super::super::DREIECK, wert, true, |w| {
            let vr = 2.2 - w[5].abs();
            let u = w[6].abs() / vr;
            (w, u, u <= 1., [vr, 3.])
        })
        .unwrap();
        let q = f.schub.unwrap();
        assert!(!f.alle && f.variabel && f.eta > 1.);
        assert!(q.ecken.iter().all(|e| e.3.unwrap() < 1.));
        assert!((q.schranke.unwrap() - 2. / 1.2).abs() < 1e-12);
        let m = mittel(0., 1., 0., wert);
        assert!((m[4] - 1. / 3.).abs() < 1e-12 && (m[5] - 2. / 3.).abs() < 1e-12);
    }
}
