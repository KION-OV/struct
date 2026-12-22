//! Ebenes Rohteil mit konstanter Dicke im gemeinsamen Achsensystem.
//! X läuft durch die Dicke. Y und Z spannen die Zuschnittsebene auf.
use super::{holzstand, Körper, System, R};
use crate::{
    fem::{norm, Punkt},
    polygon::{dot, ringe, Rand},
    system::{einheit, kreuz, minus, plus},
};
use holzwerk::{Abtrag, Plan, Teil};

type Paar = [f64; 2];
const GRENZE_MM: f64 = 1e-5;
fn skalieren(a: Punkt, k: f64) -> Punkt {
    a.map(|v| v * k)
}
fn eindeutig(v: Punkt) -> Punkt {
    let k = (0..3)
        .max_by(|&i, &j| v[i].abs().total_cmp(&v[j].abs()))
        .unwrap();
    if v[k] < 0. {
        skalieren(v, -1.)
    } else {
        v
    }
}
fn ebenenachsen(n: Punkt, r: &[Punkt]) -> [Punkt; 3] {
    // Wähle eine stabile Kante. Umgekehrter Umlauf oder eine andere erste
    // Ecke dürfen die beiden Plattenseiten nicht miteinander vertauschen.
    let x = eindeutig(n);
    let y = r
        .iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(&a, &b)| {
            let v = minus(b, a);
            let y = eindeutig(einheit(minus(v, skalieren(x, dot(v, x)))));
            let rank = [y[0].abs(), y[1].abs(), y[2].abs(), y[0], y[1], y[2]]
                .map(|m| (m * 1e8).round() as i64);
            (rank, y)
        })
        .max_by_key(|v| v.0)
        .unwrap()
        .1;
    [x, y, kreuz(x, y)]
}
fn rahmen(r: &[Paar]) -> (Paar, Paar) {
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for v in r {
        for j in 0..2 {
            lo[j] = lo[j].min(v[j]);
            hi[j] = hi[j].max(v[j]);
        }
    }
    (lo, hi)
}
fn gekuerzt(mut r: Vec<Paar>) -> Vec<Paar> {
    // Nur kollineare Zwischenpunkte aus der FEM-Kopplung entfernen.
    while r.len() > 3 {
        let n = r.len();
        if let Some(i) = (0..n).find(|&i| {
            let [a, b] = r[(i + n - 1) % n];
            let [c, d] = r[(i + 1) % n];
            let [e, f] = r[i];
            ((e - a) * (d - b) - (f - b) * (c - a)).abs() <= GRENZE_MM * (c - a).hypot(d - b)
                && (e - a) * (c - e) + (f - b) * (d - f) >= 0.
        }) {
            r.remove(i);
        } else {
            break;
        }
    }
    r
}
fn flaeche(r: &[Paar]) -> f64 {
    r.iter()
        .zip(r.iter().cycle().skip(1))
        .map(|(a, b)| a[0] * b[1] - a[1] * b[0])
        .sum::<f64>()
        .abs()
        * 0.5
}

pub(super) fn rohteil(s: &System, t: &Körper, p: &Plan) -> R<Teil> {
    if s.profile.contains_key(&t.id) || t.bogen.is_some() {
        return Err("Mehrere Mittelflächen, ein Bogen oder eine veränderliche Dicke benötigen einen eigenen Zuschnitt. PLAN-Profil im Werkeditor prüfen.".into());
    }
    if !t.b.is_finite() || t.b <= 0. {
        return Err("Die Plattendicke fehlt.".into());
    }
    let r = ringe(t)?;
    let rand = Rand::neu(&r, &[], &[]).or_else(|_| {
        let map = std::collections::BTreeMap::from([(&t.id, r.clone())]);
        crate::polygon::gemeinsam(&map, &mut vec![], &[], None)?
            .remove(&t.id)
            .ok_or_else(|| String::from("Ungültige Zuschnittsebene."))
    })?;
    let [x, y, z] = ebenenachsen(rand.achsen[2], r.get(1).unwrap_or(&r[0]));
    let o = r[0][0];
    let lokal = |q: Punkt| [y, z].map(|v| dot(v, minus(q, o)) * 1000.);
    let aussen = gekuerzt(r[0].iter().copied().map(lokal).collect());
    let (lo, hi) = rahmen(&aussen);
    let mass = [t.b * 1000., hi[0] - lo[0], hi[1] - lo[1]];
    let yz = |v: Paar| [v[0] - lo[0], v[1] - lo[1]];
    let umriss: Vec<_> = aussen.iter().copied().map(yz).collect();
    let mut netto = flaeche(&umriss);
    let mut abtrag = Vec::new();
    for (i, ring) in r.iter().skip(1).enumerate() {
        let v = gekuerzt(ring.iter().copied().map(lokal).map(yz).collect());
        let ([a, b], [c, d]) = rahmen(&v);
        if v.len() != 4
            || v.iter().any(|q| {
                (q[0] - a).abs().min((c - q[0]).abs()) > GRENZE_MM
                    || (q[1] - b).abs().min((d - q[1]).abs()) > GRENZE_MM
            })
        {
            return Err(format!("Öffnung {} ist kein Rechteck mit gemeinsamen Zuschnittsachsen. Kein automatischer Zuschnitt. Die Kontur im Werkeditor klären.",i+1));
        }
        let m = [mass[0], c - a, d - b];
        netto -= m[1] * m[2];
        abtrag.push(Abtrag {
            id: format!("Öffnung {}", i + 1),
            start: [0., a, b],
            mass: m,
            ..Default::default()
        });
    }
    if (rand.netto * 1e6 - netto).abs() > 0.01_f64.max(netto * 1e-8) {
        return Err("Abweichende Nettofläche mit Öffnungen. Zuschnitt kontrollieren.".into());
    }
    let mut mitte = skalieren(o, 1000.);
    for (u, l) in [
        (x, -mass[0] * 0.5),
        (y, (lo[0] + hi[0]) * 0.5),
        (z, (lo[1] + hi[1]) * 0.5),
    ] {
        mitte = plus(mitte, skalieren(u, l))
    }
    let mut teil = Teil::aus_tragwerk(
        p,
        &t.id,
        holzstand(t, s),
        s.revision.clone(),
        t.material.clone(),
        mass,
        mitte,
        [x, y, z],
    )?;
    teil.plattenkontur(umriss, abtrag)?;
    // Zweite, unabhängige Lagenkontrolle auch für schiefe und versetzte Platten.
    for q in r.iter().flatten() {
        let [a, b] = yz(lokal(*q));
        if norm(minus(teil.ort([mass[0] * 0.5, a, b]), skalieren(*q, 1000.))) > GRENZE_MM {
            return Err("Mittelfläche und Werkachsen weichen voneinander ab.".into());
        }
    }
    Ok(teil)
}
