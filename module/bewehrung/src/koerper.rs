//! Auswertung der PLAN-Profile in Weltkoordinaten, intern mm.
use super::*;
use serde_json::Value;
type V = [f64; 2];
fn plus(a: V, b: V) -> V {
    [a[0] + b[0], a[1] + b[1]]
}
fn minus(a: V, b: V) -> V {
    [a[0] - b[0], a[1] - b[1]]
}
fn mal(a: V, s: f64) -> V {
    [a[0] * s, a[1] * s]
}
fn kreuz(a: V, b: V) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn skalar(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn ort(p: Pt) -> V {
    [p.x * 1000., p.y * 1000.]
}
fn wert(v: &Value) -> R<f64> {
    v.as_f64()
        .filter(|n| n.is_finite() && n.abs() < 1e6)
        .ok_or("Ungültiges oder fehlendes PLAN-Maß.".into())
}
fn mm(v: &Value) -> R<f64> {
    Ok(1000. * wert(v)?)
}
fn pt(v: &Value) -> R<V> {
    Ok([mm(&v["x"])?, mm(&v["y"])?])
}
fn liste(v: &Value) -> R<&[Value]> {
    if v.is_null() {
        return Ok(&[]);
    }
    v.as_array()
        .map(Vec::as_slice)
        .ok_or("PLAN-Liste unlesbar.".into())
}
fn einheit(d: V) -> R<V> {
    let l = d[0].hypot(d[1]);
    if l < 1e-8 {
        return Err("Richtung oder Kante ohne Länge.".into());
    }
    Ok(mal(d, 1. / l))
}
fn polygon(v: &Value) -> R<Vec<V>> {
    let p = liste(v)?.iter().map(pt).collect::<R<Vec<_>>>()?;
    if !(3..=1024).contains(&p.len()) {
        return Err("Polygon mit 3 bis 1024 Punkten erforderlich.".into());
    }
    Ok(p)
}
fn flaeche(p: &[V]) -> f64 {
    p.iter()
        .zip(p.iter().cycle().skip(1))
        .map(|(&a, &b)| kreuz(a, b))
        .sum::<f64>()
        * 0.5
}
fn seite(a: V, b: V, c: V) -> f64 {
    kreuz(minus(b, a), minus(c, a))
}
fn dreiecke(mut p: Vec<V>) -> R<Vec<[V; 3]>> {
    if flaeche(&p) < 0. {
        p.reverse()
    }
    if flaeche(&p) < 1e-6 {
        return Err("Leere Kontur.".into());
    }
    let n = p.len();
    for i in 0..n {
        for j in i + 1..n {
            if j == i + 1 || (i == 0 && j == n - 1) {
                continue;
            }
            let (a, b, c, d) = (p[i], p[(i + 1) % n], p[j], p[(j + 1) % n]);
            if seite(a, b, c) * seite(a, b, d) <= 0.
                && seite(c, d, a) * seite(c, d, b) <= 0.
                && (0..2)
                    .all(|k| a[k].min(b[k]) <= c[k].max(d[k]) && c[k].min(d[k]) <= a[k].max(b[k]))
            {
                return Err("Kontur schneidet sich.".into());
            }
        }
    }
    let mut out = vec![];
    while p.len() >= 3 {
        let n = p.len();
        let mut gefunden = false;
        for i in 0..n {
            let a = p[(i + n - 1) % n];
            let b = p[i];
            let c = p[(i + 1) % n];
            if seite(a, b, c).abs() < 1e-7 {
                p.remove(i);
                gefunden = true;
                break;
            }
            if seite(a, b, c) < 0.
                || p.iter().any(|&x| {
                    x != a
                        && x != b
                        && x != c
                        && seite(a, b, x) >= -1e-7
                        && seite(b, c, x) >= -1e-7
                        && seite(c, a, x) >= -1e-7
                })
            {
                continue;
            }
            out.push([a, b, c]);
            p.remove(i);
            gefunden = true;
            break;
        }
        if !gefunden {
            return Err("Kontur nicht zerlegbar.".into());
        }
    }
    Ok(out)
}
fn clip(mut p: Vec<V>, t: [V; 3]) -> Vec<V> {
    for i in 0..3 {
        let (a, b) = (t[i], t[(i + 1) % 3]);
        let mut q = vec![];
        for (&x, &y) in p.iter().zip(p.iter().cycle().skip(1)) {
            let (u, v) = (seite(a, b, x), seite(a, b, y));
            if u >= 0. {
                q.push(x)
            }
            if u * v < 0. {
                q.push(plus(x, mal(minus(y, x), u / (u - v))))
            }
        }
        p = q;
    }
    p
}
fn rand(p: &[V], d: &[f64]) -> R<Vec<V>> {
    let n = p.len();
    let sign = flaeche(p).signum();
    let mut out = vec![];
    let linie = |j: usize| -> R<(V, V)> {
        let t = einheit(minus(p[(j + 1) % n], p[j]))?;
        Ok((mal([-t[1], t[0]], sign * d[j]), t))
    };
    for i in 0..n {
        let (a, u) = linie((i + n - 1) % n)?;
        let (b, v) = linie(i)?;
        let det = kreuz(u, v);
        if det.abs() < 1e-9 {
            out.push(plus(p[i], a));
            if a != b && minus(a, b).iter().any(|x| x.abs() > 1e-6) {
                out.push(plus(p[i], b))
            }
        } else {
            out.push(plus(plus(p[i], a), mal(u, kreuz(minus(b, a), v) / det)))
        }
    }
    if flaeche(&out) * sign <= 0. {
        return Err("Randanschlüsse ergeben keine nutzbare Schicht.".into());
    }
    Ok(out)
}
fn index(v: &Value, n: usize) -> R<usize> {
    v.as_u64()
        .map(|x| x as usize)
        .filter(|i| *i < n)
        .ok_or("Schicht oder Kante nicht zugeordnet.".into())
}
fn decke(k: &Koerper, b: &Basis, z: f64) -> R<Vec<Ziel>> {
    let d = &k.daten;
    let p = polygon(&d["kontur"])?;
    let schichten = liste(&d["typ"]["schichten"])?;
    let n = schichten.len();
    if n == 0 {
        return Err("Schichtaufbau fehlt.".into());
    }
    let mut ds = vec![vec![0.; p.len()]; n];
    let mut belegt = BTreeSet::new();
    for r in liste(&d["raender"])? {
        let i = index(&r["schicht"], n)?;
        let j = index(&r["kante"], p.len())?;
        if !belegt.insert((i, j)) {
            return Err("Doppelter Randanschluss.".into());
        }
        let a = &r["art"];
        ds[i][j] = match a["art"].as_str() {
            Some("buendig") => 0.,
            Some("ruecksprung") => mm(&a["abstand"])?,
            Some("randstreifen") => mm(&a["dicke"])?,
            Some("ueberstand") => -mm(&a["mass"])?,
            _ => return Err("Unbekannter Randanschluss.".into()),
        };
    }
    let mut delta = vec![[0.; 3]; n];
    for g in liste(&d["gefaelle"])? {
        let i = index(&g["schicht"], n)?;
        let s = mal(einheit(pt(&g["richtung"])?)?, wert(&g["neigung"])?);
        delta[i] = add(delta[i], [s[0], s[1], -skalar(s, pt(&g["tiefpunkt"])?)])
    }
    let mut unten = [0., 0., z + mm(&d["unterkante"])?];
    let mut out = vec![];
    for (i, s) in schichten.iter().enumerate() {
        let oben = add(unten, add(delta[i], [0., 0., mm(&s["dicke"])?]));
        let zelle = |punkte: &[V]| -> R<Zelle> {
            let mut welt = vec![];
            for &[x, y] in punkte {
                let a = dot(unten, [x, y, 1.]);
                let h = dot(oben, [x, y, 1.]);
                if h <= a {
                    return Err("Nichtpositive Schichtdicke.".into());
                }
                welt.extend([[x, y, a], [x, y, h]]);
            }
            Zelle::neu(b, welt, 0.)
        };
        let tris = dreiecke(rand(&p, &ds[i])?)?;
        let key = format!("{} · Schicht {i}", k.bezug);
        let mut zellen = vec![];
        for t in &tris {
            zellen.push(zelle(t)?)
        }
        out.push(Ziel {
            key: key.clone(),
            name: key.clone(),
            loch: false,
            zellen,
        });
        for o in liste(&d["oeffnungen"])? {
            if !o["schichten"].is_null() {
                let layer = liste(&o["schichten"])?
                    .iter()
                    .map(|v| index(v, n))
                    .collect::<R<Vec<_>>>()?;
                if layer.is_empty() {
                    return Err("Leere Schichtwahl an Öffnung.".into());
                }
                if !layer.contains(&i) {
                    continue;
                }
            }
            let mut zellen = vec![];
            for loch in dreiecke(polygon(&o["kontur"])?)? {
                for &t in &tris {
                    let poly = clip(loch.to_vec(), t);
                    if flaeche(&poly) > 1e-5 {
                        zellen.push(zelle(&poly)?)
                    }
                }
            }
            if !zellen.is_empty() {
                out.push(Ziel {
                    key: key.clone(),
                    name: format!(
                        "{key} · Öffnung {} {}",
                        o["id"].as_u64().ok_or("Öffnungs-ID fehlt.")?,
                        o["name"].as_str().unwrap_or("")
                    ),
                    loch: true,
                    zellen,
                })
            }
        }
        unten = oben;
    }
    Ok(out)
}

fn wand(k: &Koerper, w: &crate::plan::Wand, b: &Basis, z: f64) -> R<Vec<Ziel>> {
    let v = &k.daten;
    if !v["head"].is_null() {
        return Err("Dachgebundener Wandkopf benötigt die zugehörige Dachfläche.".into());
    }
    let a = ort(w.a);
    let d = minus(ort(w.b), a);
    let c = d[0].hypot(d[1]);
    let u = einheit(d)?;
    let n = [-u[1], u[0]];
    let bow = mm(&v["bow"])?;
    let lean = wert(&v["lean"])?;
    let curv = 8. * bow / (c * c + 4. * bow * bow);
    let len = if curv == 0. {
        c
    } else {
        4. * (2. * bow / c).atan() / curv
    };
    let d0 = w.dicke * 1000.;
    let h0 = w.hoehe * 1000.;
    let d1 = if v["end_depth"].is_null() {
        d0
    } else {
        mm(&v["end_depth"])?
    };
    let h1 = if v["end_height"].is_null() {
        h0
    } else {
        mm(&v["end_height"])?
    };
    if [d0, d1, h0, h1].iter().any(|x| *x <= 0.) || bow.abs() > 0.49 * c {
        return Err("Wandprofil oder Bogen ungültig.".into());
    }
    let taper = (d1 - d0) / len;
    let dh = (h1 - h0) / len;
    let dicke = d0.max(d1);
    let kappa = curv.abs();
    let reichweite = dicke / 2. + lean.abs() * h0.max(h1);
    if reichweite * kappa >= 1. {
        return Err("Wandprofil überschreitet den Bogenradius.".into());
    }
    let punkt = |s: f64, q: f64, h: f64| {
        let winkel = (s - len * 0.5) * curv;
        let (sin, cos) = winkel.sin_cos();
        let x = if curv == 0. { s } else { c / 2. + sin / curv };
        let y = if curv == 0. {
            0.
        } else {
            bow - 2. * (winkel / 2.).sin().powi(2) / curv
        };
        let offset = (q - 0.5) * (d0 + s * taper) + h * lean;
        let xy = plus(a, plus(mal(u, x + sin * offset), mal(n, y + cos * offset)));
        [xy[0], xy[1], z + h]
    };
    // Schranke der linearen Interpolation längs der Wand und quer zur Laibung.
    let zweit = kappa * (1. + kappa * reichweite + taper.abs() + 2. * lean.abs() * dh.abs());
    let bauen = |links: [f64; 2], rechts: [f64; 2], loch: Option<[f64; 2]>| -> R<Vec<Zelle>> {
        let ds = (links[0] - links[1])
            .abs()
            .max((rechts[0] - rechts[1]).abs());
        let quer = zweit * ds * ds + 2. * ds * (kappa * dicke + taper.abs());
        let breite = (rechts[0] - links[0]).max(rechts[1] - links[1]);
        let ns = (breite * (zweit / 0.4).sqrt()).ceil().max(1.) as usize;
        let nq = (quer / 0.4).sqrt().ceil().max(1.) as usize;
        if ns.saturating_mul(nq) > 5000 {
            return Err("Wand zu komplex für die sichere Zerlegung.".into());
        }
        let fehler = (zweit * (breite / ns as f64).powi(2) + quer / (nq as f64).powi(2)) / 8.;
        let mut out = vec![];
        for i in 0..ns {
            for j in 0..nq {
                let mut pts = vec![];
                for q in [j, j + 1].map(|j| j as f64 / nq as f64) {
                    let l = links[0] * (1. - q) + links[1] * q;
                    let r = rechts[0] * (1. - q) + rechts[1] * q;
                    if l < 0. || r > len + 1e-6 || l >= r {
                        return Err("Laibung liegt außerhalb der Wand.".into());
                    }
                    for t in [i, i + 1].map(|i| i as f64 / ns as f64) {
                        let s = l + (r - l) * t;
                        let oben = h0 + s * dh;
                        let [von, bis] = loch.unwrap_or([0., oben]);
                        if von < 0. || bis <= von || bis > oben + 1e-5 {
                            return Err("Höhe der Wandöffnung unplausibel.".into());
                        }
                        for h in [von, bis] {
                            pts.push(punkt(s, q, h))
                        }
                    }
                }
                out.push(Zelle::neu(b, pts, fehler)?)
            }
        }
        Ok(out)
    };
    let key = k.bezug.clone();
    let mut out = vec![Ziel {
        key: key.clone(),
        name: format!("Wand {key}"),
        loch: false,
        zellen: bauen([0.; 2], [len; 2], None)?,
    }];
    for o in &w.loecher {
        let m = mal(plus(ort(o.a), ort(o.b)), 0.5);
        let mitte = skalar(minus(m, a), u) / c * len;
        let p = minus(ort(o.a), ort(o.b));
        let halb = p[0].hypot(p[1]) / 2.;
        let sill = o.sill.ok_or("Brüstung der Wandöffnung fehlt.")? * 1000.;
        let laib = &v["openings"][o.id.to_string()];
        let (l, r) = if laib.is_null() {
            (0., 0.)
        } else {
            (mm(&laib["start"])?, mm(&laib["end"])?)
        };
        let links = [mitte - halb - l, mitte - halb];
        let rechts = [mitte + halb + r, mitte + halb];
        out.push(Ziel {
            key: key.clone(),
            name: format!("Wand {key} · Öffnung {}", o.token),
            loch: true,
            zellen: bauen(links, rechts, Some([sill, sill + o.hoehe * 1000.]))?,
        })
    }
    if let Some(oe) = v["openings"].as_object() {
        if oe
            .keys()
            .any(|id| !w.loecher.iter().any(|o| o.id.to_string() == *id))
        {
            return Err("Laibung ohne zugeordnete Öffnung.".into());
        }
    }
    Ok(out)
}
pub(super) fn lesen(k: &Koerper, b: &Basis, p: &Plan) -> R<Vec<Ziel>> {
    let z = p
        .hoehen
        .get(k.ebene)
        .and_then(|e| e.ffb_mm)
        .ok_or("PLAN-Geschosskote fehlt.")? as f64;
    if let Some(w) = &k.wand {
        wand(k, w, b, z)
    } else {
        decke(k, b, z)
    }
}
