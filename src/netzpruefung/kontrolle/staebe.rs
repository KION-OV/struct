//! Stabschnitte am positiven x-Ufer. Jede Zwischenstation, jeder innere
//! Extremwert und beide Grenzwerte an Zwischenknoten bleiben getrennt.
use super::vergleich::Rechnung;
use super::*;
use crate::{stabschnitt, system::plus};

fn reihen(m: &Netz, id: &str) -> BTreeMap<String, Vec<usize>> {
    let mut ordnung = BTreeMap::new();
    for (i, (_, _, _, _, name)) in m.staebe.iter().enumerate() {
        if id.is_empty() || id == name {
            ordnung.entry(name.clone()).or_insert_with(Vec::new).push(i);
        }
    }
    ordnung
}
pub(super) fn messen(s: &System, r: &mut Rechnung, id: &str, cases: &mut [Fall]) -> R<()> {
    let a = reihen(r.m, id);
    let b = reihen(r.b, id);
    if a.keys().ne(b.keys()) {
        return Err("Kontrollnetz · Stabmenge geändert.".into());
    }
    for (name, indices) in &a {
        abbrechen(r.stop)?;
        let t = s
            .teile
            .iter()
            .find(|t| t.id == *name)
            .ok_or("Kontrollnetz · Stab fehlt im Modell.")?;
        if let Some(grenze) = stabschnitt::grenze(t) {
            r.offen.insert(name.to_owned(), grenze.to_owned());
            continue;
        }
        let x = stabschnitt::auswerten(t, r.m, r.l, indices)?;
        let y = stabschnitt::auswerten(t, r.b, r.g, &b[name])?;
        let [p, q] = t.punkte.ok_or("Kontrollnetz · Achse fehlt.")?;
        let achsen = stabschnitt::achsen(minus(q, p));
        let start = plus(p, t.versatz.ok_or("Kontrollnetz · Versatz fehlt.")?);
        let probe = |s: &stabschnitt::Probe| -> Probe {
            Probe {
                value: 0.,
                index: s.element_index,
                element: "Stab",
                id: name.to_owned(),
                xyz_m: plus(start, achsen[0].map(|v| v * s.x_m)),
                x_m: Some(s.x_m),
                side: s.side,
                axes: Some(achsen),
                vector: s.values.into(),
                weights: vec![],
                samples: vec![],
            }
        };
        for (k, f) in cases.iter_mut().enumerate() {
            let (alt, neu) = (&x.cases[k], &y.cases[k]);
            if alt.case != f.case || neu.case != f.case {
                return Err("Kontrollnetz · Stabfall weicht ab.".into());
            }
            for (fein, u, v) in [(false, alt, neu), (true, neu, alt)] {
                for e in &u.samples {
                    let z = v.gegenprobe(e.x_m, e.side)?;
                    for (j, &n) in [
                        "Stab N", "Stab Vy", "Stab Vz", "Stab Mt", "Stab My", "Stab Mz",
                    ]
                    .iter()
                    .enumerate()
                    {
                        let zeile = f.zeile(n, if j < 3 { "kN" } else { "kNm" });
                        zeile.spitze(fein, e.values[j], || probe(e));
                        if let Some(z) = &z {
                            let (w, h) = if fein { (z, e) } else { (e, z) };
                            zeile.paar(w.values[j], h.values[j], || (probe(w), probe(h)));
                        }
                    }
                    if id.is_empty() {
                        if let Some(z) = &z {
                            let (w, h) = if fein { (z, e) } else { (e, z) };
                            for j in 0..6 {
                                r.ziel.paar(
                                    name,
                                    if j < 3 { "Stab F" } else { "Stab M" },
                                    if j < 3 { "kN" } else { "kNm" },
                                    &f.case,
                                    f.family,
                                    ["N", "Vy", "Vz", "Mt", "My", "Mz"][j],
                                    e.side,
                                    w.values[j],
                                    h.values[j],
                                    || probe(w).xyz_m,
                                );
                            }
                        }
                    }
                }
            }
            feldwege(r, indices, &b[name], k, f, name, id.is_empty())?;
        }
    }
    Ok(())
}
fn feldwege(
    r: &mut Rechnung,
    a: &[usize],
    b: &[usize],
    k: usize,
    f: &mut Fall,
    name: &str,
    erfassen: bool,
) -> R<()> {
    use crate::fem::biegelinie::{wert, Linie};
    let m = r.m;
    let n = r.b;
    let (mut i, mut j, mut x, mut y) = (0, 0, 0_f64, 0_f64);
    let (mut belegt, mut identisch, mut kleiner) = (false, false, true);
    while i < a.len() && j < b.len() {
        let (Some(u), Some(v)) = (
            Linie::neu(m, &r.l.faelle[k], k, a[i]),
            Linie::neu(n, &r.g.faelle[k], k, b[j]),
        ) else {
            r.ziel.offen.insert(
                name.into(),
                "Kein durchgehender Biegelinienvergleich möglich.".into(),
            );
            return Ok(());
        };
        let (p, q) = (x + u.laenge, y + v.laenge);
        let (s, t) = (x.max(y), p.min(q));
        if t > s + 1e-10 {
            belegt = true;
            identisch |= (x - y).abs() <= 1e-9 && (p - q).abs() <= 1e-9;
            kleiner &= v.laenge < u.laenge * (1. - 1e-8);
            let h = u.bereich((s - x) / u.laenge, (t - x) / u.laenge);
            let l = v.bereich((s - y) / v.laenge, (t - y) / v.laenge);
            let diff = l.differenz(h);
            let start = m.punkte[m.staebe[a[i]].0];
            let d = crate::system::einheit(minus(m.punkte[m.staebe[a[i]].1], start));
            for (c, bez) in ["|u|", "ux", "uy", "uz"].into_iter().enumerate() {
                for w in diff
                    .innen(c)
                    .into_iter()
                    .chain(h.innen(c))
                    .chain(l.innen(c))
                    .chain([0., 1.])
                {
                    let (ua, ub) = (h.u(w), l.u(w));
                    let (alt, neu) = (wert(ua, c), wert(ub, c));
                    let station = s + (t - s) * w;
                    let ort = || plus(start, d.map(|a| a * (station - x)));
                    let probe = |index: usize, u: Punkt| Probe {
                        value: 0.,
                        index,
                        id: name.into(),
                        xyz_m: ort(),
                        element: "Stabfeld",
                        axes: None,
                        x_m: Some(station),
                        side: "inside",
                        weights: vec![],
                        samples: vec![],
                        vector: u.into(),
                    };
                    f.zeile(bez, "mm")
                        .paar(alt, neu, || (probe(a[i], ua), probe(b[j], ub)));
                    if erfassen {
                        r.ziel.paar(
                            name, "Stabweg", "mm", &f.case, f.family, bez, "inside", alt, neu, ort,
                        );
                    }
                }
            }
        }
        if p <= q + 1e-9 {
            if erfassen && k == 0 {
                if !belegt {
                    return Err(format!("{name} · Stababschnitt nicht belegt."));
                }
                r.ziel
                    .deckung(name, "m", b.len())?
                    .element(u.laenge, identisch, kleiner);
                (belegt, identisch, kleiner) = (false, false, true);
            }
            i += 1;
            x = p
        }
        if q <= p + 1e-9 {
            j += 1;
            y = q
        }
    }
    if i != a.len() || j != b.len() || (x - y).abs() > 1e-7 {
        return Err(format!(
            "{name} · Stabvergleich endet an verschiedenen Positionen."
        ));
    }
    Ok(())
}
