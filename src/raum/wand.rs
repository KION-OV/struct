//! Schematische Wandlagen nach Eingabe. Schneidet die Stabachse am Rand
//! des Nettoquerschnitts frei, einschließlich der Abstände an schrägen Kanten.
use super::{
    stahl::{dot, Art, Korb},
    *,
};
use crate::{
    betonwand::{Eingabe, Wand},
    polygon::ringe,
    system::R,
};
type P = [f64; 2];
type Streifen = [f64; 2];

fn schneiden(v: &mut Vec<Streifen>, a: f64, b: f64) {
    let mut neu = Vec::with_capacity(v.len() + 1);
    for [l, h] in v.drain(..) {
        if l < a {
            neu.push([l, h.min(a)])
        }
        if h > b {
            neu.push([l.max(b), h])
        }
    }
    *v = neu;
}
/// Horizontale Strecke in lokaler Stabrichtung. Erst per Gerade/Umlauf
/// schneiden, anschließend die Abstandszone jeder Kante abziehen.
pub(super) fn innen(ringe: &[Vec<P>], y: f64, abstand: f64) -> Vec<Streifen> {
    let kanten = || {
        ringe
            .iter()
            .flat_map(|r| r.iter().zip(r.iter().cycle().skip(1)))
    };
    let mut schnitt = vec![];
    for (&[a, b], &[c, d]) in kanten() {
        if (b > y) != (d > y) {
            schnitt.push(a + (c - a) * (y - b) / (d - b))
        }
    }
    schnitt.sort_by(f64::total_cmp);
    let mut v = schnitt
        .chunks_exact(2)
        .map(|p| [p[0], p[1]])
        .collect::<Vec<_>>();
    let r = (abstand - 1e-9).max(0.);
    for (&[a, b], &[c, d]) in kanten() {
        if v.is_empty() {
            break;
        }
        if (b - y).abs() < r {
            let dx = (r * r - (b - y).powi(2)).max(0.).sqrt();
            schneiden(&mut v, a - dx, a + dx);
        }
        let (u, w) = (c - a, d - b);
        let l = u.hypot(w);
        if l < 1e-9 {
            continue;
        }
        let (dx, dy) = (-w * r / l, u * r / l);
        let rand = [
            [a + dx, b + dy],
            [c + dx, d + dy],
            [c - dx, d - dy],
            [a - dx, b - dy],
        ];
        let mut x = vec![];
        for (&[a, b], &[c, d]) in rand.iter().zip(rand.iter().cycle().skip(1)) {
            if (b > y) != (d > y) {
                x.push(a + (c - a) * (y - b) / (d - b))
            }
        }
        if x.len() == 2 {
            schneiden(&mut v, x[0].min(x[1]), x[0].max(x[1]))
        }
    }
    v.retain(|p| p[1] - p[0] > 1e-7);
    v
}
pub(super) fn korb(e: &Eingabe, w: &Wand, t: &Körper, run: &str) -> R<Korb> {
    if t.bogen.is_some() || !t.flaeche || t.rolle != Rolle::Tragend || t.b <= 0. {
        return Err("Ebene, tragende Betonwand mit Dicke erforderlich".into());
    }
    if e.waende
        .iter()
        .filter(|a| a.id == t.id && a.fenster.is_none())
        .count()
        != 1
    {
        return Err(
            "Gesamtwand fehlt oder ist mehrfach zugeordnet. Ausschnitte sind Prüfbereiche.".into(),
        );
    }
    let ringe = ringe(t)?;
    let rand = super::darstellungsrand(&ringe)?;
    let n = rand.achsen[2];
    if n[2].abs() > 1e-7 {
        return Err("Nur lotrechte Wandlagen".into());
    }
    let z = [0., 0., 1.];
    let h = einheit(kreuz(z, n));
    let o = ringe[0][0];
    let tiefe = w.decke[0] + w.decke[1] + w.stahl.iter().flatten().map(|s| s.d).sum::<f64>();
    if tiefe >= t.b * 1000. || w.decke.iter().any(|c| *c <= 0.) {
        return Err("Beide Wandlagen und Deckungen passen nicht in die Wanddicke".into());
    }
    let mut k = Korb::neu(
        &t.id,
        "Wand · Gesamtfeld, Randdetails offen",
        !run.is_empty() && w.stand == w.key(e, run),
    );
    for (j, [u, v]) in [[h, z], [z, h]].into_iter().enumerate() {
        let rs = ringe
            .iter()
            .map(|p| {
                p.iter()
                    .map(|&q| {
                        let p = minus(q, o);
                        [dot(p, u), dot(p, v)]
                    })
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        for &[_, y] in &rs[0] {
            min = min.min(y);
            max = max.max(y)
        }
        for i in 0..2 {
            let s = w.stahl[i][j];
            if !(1. ..=80.).contains(&s.d) || !(s.d..=2000.).contains(&s.s) {
                return Err("Wand · Durchmesser und Teilung ergänzen".into());
            }
            let art = [Art::MinusX, Art::MinusY, Art::PlusX, Art::PlusY][2 * i + j];
            let d = (w.decke[i] + 0.5 * s.d) * 0.001;
            let subst = (max - min - 2. * d) / (s.s * 0.001);
            if !(0. ..=10000.).contains(&subst)
                || subst * (rs.iter().map(Vec::len).sum::<usize>() as f64) > 5e6
            {
                return Err("Wandteilung außerhalb des Anzeigebereichs".into());
            }
            let anzahl = subst.ceil().max(1.) as usize;
            let a = (t.b / 2. - w.lage(i, j) * 0.001) * if i == 0 { -1. } else { 1. };
            let mut gez = 0;
            for l in 0..=anzahl {
                let y = min + d + (max - min - 2. * d) * l as f64 / anzahl as f64;
                let start = plus(o, plus(mal(n, a), mal(v, y)));
                for [x1, x2] in innen(&rs, y, d) {
                    let pos = format!(
                        "{} · {} · s ≤ {:.1} mm",
                        ["−n", "+n"][i],
                        ["horizontal", "vertikal"][j],
                        s.s
                    );
                    k.stab(
                        art,
                        pos,
                        s.d,
                        vec![plus(start, mal(u, x1)), plus(start, mal(u, x2))],
                    )?;
                    gez += 1;
                }
            }
            if gez == 0 {
                return Err("Keine Stabachse innerhalb der Nettofläche".into());
            }
        }
    }
    Ok(k)
}

#[cfg(test)]
mod tests {
    #[test]
    fn fenster_und_schraege_auf_abstand() {
        let a = vec![[0., 0.], [4., 0.], [4., 3.], [0., 3.]];
        let f = vec![[1., 1.], [2., 1.], [2., 2.], [1., 2.]];
        let v = super::innen(&[a, f], 1.5, 0.04);
        assert_eq!(v.len(), 2);
        for (x, y) in v.iter().flatten().zip([0.04, 0.96, 2.04, 3.96]) {
            assert!((x - y).abs() < 1e-7)
        }
        let s = super::innen(&[vec![[0., 0.], [3., 0.], [0., 3.]]], 1., 0.05);
        assert!((s[0][1] - (2. - 0.05 * 2f64.sqrt())).abs() < 1e-7)
    }
}
