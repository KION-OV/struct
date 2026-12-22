//! Ebene PLAN-Ringe in lokalen Koordinaten. Alle Anschlüsse werden vor der
//! gleichmäßigen Verfeinerung in das Grobnetz eingefügt.
use crate::{
    fem::{norm, Netz, Punkt},
    system::{einheit, kreuz, minus, plus, Körper, R},
};
use std::collections::{BTreeMap, BTreeSet};
type XY = [f64; 2];
#[cfg(test)]
mod netzanschluss {
    use super::*;
    #[test]
    fn fensterwand_und_decke_mit_durchgehender_anschlusslinie() {
        let (w, d) = (String::from("W"), String::from("D"));
        let rechteck = |a, b, u, v| vec![[a, 0., u], [b, 0., u], [b, 0., v], [a, 0., v]];
        let mut wand = vec![rechteck(0., 12., 0., 3.08)];
        for [a, b] in [[0.8, 2.8], [4.4, 6.4], [8., 11.2]] {
            wand.push(rechteck(a, b, 1.12, 2.47));
        }
        let decke = vec![vec![
            [0., 0., 3.08],
            [12., 0., 3.08],
            [12., 3., 3.08],
            [0., 3., 3.08],
        ]];
        let ring = BTreeMap::from([(&w, wand), (&d, decke)]);
        let linien = ring
            .values()
            .flatten()
            .flat_map(|r| {
                r.iter()
                    .zip(r.iter().cycle().skip(1))
                    .map(|(&a, &b)| [a, b])
            })
            .collect::<Vec<_>>();
        for h in [None, Some(0.75), Some(0.4)] {
            let mut anker = linien.iter().map(|l| l[0]).collect::<Vec<_>>();
            anker.push([3.76, 0., 3.08]);
            let v = gemeinsam(&ring, &mut anker, &linien, h).unwrap();
            assert!((v[&w].netto - (12. * 3.08 - 7.2 * 1.35)).abs() < 1e-8);
            assert!((v[&d].netto - 36.).abs() < 1e-8);
            let kante = |r: &Rand| {
                let mut k = BTreeSet::new();
                for t in &r.dreiecke {
                    let p = t.map(|i| r.punkte[i]);
                    let a = norm(kreuz(minus(p[1], p[0]), minus(p[2], p[0])));
                    for j in 0..3 {
                        let [u, v] = [p[j], p[(j + 1) % 3]];
                        assert!(norm(minus(v, u)).powi(2) / a <= 60. + EPS);
                        if [u, v]
                            .iter()
                            .all(|q| q[1].abs() < EPS && (q[2] - 3.08).abs() < EPS)
                        {
                            let mut x = [u, v].map(|q| (q[0] * 1e6).round() as i64);
                            x.sort_unstable();
                            k.insert(x);
                            if let Some(h) = h {
                                assert!(norm(minus(v, u)) <= h + EPS);
                            }
                        }
                    }
                }
                k
            };
            let k = kante(&v[&w]);
            assert_eq!(k, kante(&v[&d]));
            assert_eq!(k.iter().map(|x| x[1] - x[0]).sum::<i64>(), 12_000_000);
            assert!(k.iter().any(|x| x[0] == 3_760_000));
        }
    }
}
const EPS: f64 = 1e-8;
pub fn dot(a: Punkt, b: Punkt) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
fn cross(a: XY, b: XY, c: XY) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}
fn dist(a: XY, b: XY) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}
fn kanten(r: &[XY]) -> impl Iterator<Item = (XY, XY)> + '_ {
    r.iter().copied().zip(r.iter().copied().cycle().skip(1))
}
fn flaeche(r: &[XY]) -> f64 {
    kanten(r).map(|(a, b)| cross([0.; 2], a, b)).sum::<f64>() / 2.
}
fn auf(a: XY, b: XY, p: XY) -> bool {
    cross(a, b, p).abs() <= EPS * dist(a, b)
        && (0..2).all(|j| p[j] >= a[j].min(b[j]) - EPS && p[j] <= a[j].max(b[j]) + EPS)
}
pub(crate) fn pruefe_ring_xy(r: &[Punkt]) -> R<()> {
    pruefe(&r.iter().map(|p| [p[0], p[1]]).collect::<Vec<_>>())
}
pub(crate) fn innen_xy(r: &[Punkt], p: Punkt) -> bool {
    drin(
        &r.iter().map(|a| [a[0], a[1]]).collect::<Vec<_>>(),
        [p[0], p[1]],
    )
}
fn drin(r: &[XY], p: XY) -> bool {
    let mut innen = false;
    for (a, b) in kanten(r) {
        if auf(a, b, p) {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && (cross(a, b, p) > 0.) == (b[1] > a[1]) {
            innen = !innen
        }
    }
    innen
}
fn schneidet(a: XY, b: XY, c: XY, d: XY) -> bool {
    let trennt = |a, b, c, d| {
        let h = EPS * dist(a, b);
        let (x, y) = (cross(a, b, c), cross(a, b, d));
        (x > h && y < -h) || (x < -h && y > h)
    };
    trennt(a, b, c, d) && trennt(c, d, a, b)
}
fn pruefe(r: &[XY]) -> R<()> {
    if r.len() < 3 || flaeche(r).abs() < 1e-9 {
        return Err("Rand ohne Fläche".into());
    }
    for (i, (a, b)) in kanten(r).enumerate() {
        if dist(a, b) < EPS {
            return Err("Doppelte Ecke".into());
        }
        let prev = r[(i + r.len() - 1) % r.len()];
        if auf(prev, a, b) || auf(a, b, prev) {
            return Err("Rückläufige Kante".into());
        }
        for (j, (c, d)) in kanten(r).enumerate().skip(i + 1) {
            if j == i + 1 || (i == 0 && j + 1 == r.len()) {
                continue;
            }
            if schneidet(a, b, c, d) || auf(a, b, c) || auf(a, b, d) || auf(c, d, a) || auf(c, d, b)
            {
                return Err("Selbstüberschneidung im Rand".into());
            }
        }
    }
    Ok(())
}
pub fn rechteck([a, b]: [Punkt; 2]) -> Vec<Punkt> {
    let mut c = a;
    let mut d = b;
    if a[2] == b[2] {
        c[0] = b[0];
        d[0] = a[0];
    } else {
        c[0] = b[0];
        c[1] = b[1];
        d[0] = a[0];
        d[1] = a[1];
    }
    vec![a, c, b, d]
}
pub fn ringe(t: &Körper) -> R<Vec<Vec<Punkt>>> {
    let mut r = vec![if !t.kontur.is_empty() {
        t.kontur.clone()
    } else {
        let [a, b] = t.punkte.ok_or("Flächenrand fehlt")?;
        // Die bisherigen lokalen Achsen für Zwei-Ecken-Rechtecke beibehalten.
        if (0..3).any(|i| a[i] == b[i]) {
            rechteck([
                std::array::from_fn(|i| a[i].min(b[i])),
                std::array::from_fn(|i| a[i].max(b[i])),
            ])
        } else {
            rechteck([a, b])
        }
    }];
    r.extend(t.loecher.iter().copied().map(rechteck));
    r.extend(t.aussparungen.clone());
    let mut anzahl = 0;
    for v in &mut r {
        if v.len() > 1 && norm(minus(v[0], *v.last().unwrap())) < EPS {
            v.pop();
        }
        anzahl += v.len();
        if v.len() < 3 || anzahl > 1500 {
            return Err("Mindestens drei Ecken pro Rand, höchstens 1500 insgesamt".into());
        }
        for a in v {
            *a = plus(*a, t.versatz.unwrap_or_default());
            if a.iter().any(|x| !x.is_finite() || x.abs() > 1e6) {
                return Err("Ungültige Koordinate".into());
            }
        }
    }
    Ok(r)
}
pub fn parameter(a: Punkt, b: Punkt, p: Punkt) -> Option<f64> {
    let d = minus(b, a);
    let v = minus(p, a);
    let u = dot(d, v) / dot(d, d);
    (u > 0. && u < 1. && norm(minus(v, d.map(|x| x * u))) < EPS).then_some(u)
}
fn teilen(tris: &mut Vec<[usize; 3]>, xy: &[XY], i: usize) {
    let p = xy[i];
    let mut neu = vec![];
    tris.retain(|&t| {
        if t.iter().any(|&j| dist(xy[j], p) < EPS) {
            return true;
        }
        let [a, b, c] = t.map(|j| xy[j]);
        let edges = [(a, b), (b, c), (c, a)];
        if edges
            .iter()
            .any(|&(u, v)| cross(u, v, p) < -EPS * dist(u, v))
        {
            return true;
        }
        for (k, (u, v)) in edges.into_iter().enumerate() {
            if cross(u, v, p) > EPS * dist(u, v) {
                neu.push([t[k], t[(k + 1) % 3], i]);
            }
        }
        false
    });
    tris.extend(neu);
}

// Diagonalen konvexer Nachbarpaare tauschen, bis der Anschluss eine Netzkante ist.
// Frühere Zwangskanten kreuzen das neue Teilstück nach dem Aufteilen nicht.
fn erzwingen(tris: &mut [[usize; 3]], xy: &[XY], a: usize, b: usize) -> R<()> {
    let mut zuletzt = BTreeMap::new();
    for schritt in 1..=tris.len().saturating_mul(4) {
        let mut offen = BTreeMap::new();
        let mut kandidaten = vec![];
        for (i, t) in tris.iter().enumerate() {
            if t.contains(&a) && t.contains(&b) {
                return Ok(());
            }
            for j in 0..3 {
                let (u, v, w) = (t[j], t[(j + 1) % 3], t[(j + 2) % 3]);
                if !schneidet(xy[a], xy[b], xy[u], xy[v]) {
                    continue;
                }
                if let Some((k, z)) = offen.remove(&(v, u)) {
                    if schneidet(xy[u], xy[v], xy[w], xy[z]) {
                        let neu = schneidet(xy[a], xy[b], xy[w], xy[z]);
                        kandidaten.push((
                            neu,
                            *zuletzt.get(&(u.min(v), u.max(v))).unwrap_or(&0),
                            i,
                            k,
                            u,
                            v,
                            w,
                            z,
                        ));
                    }
                } else {
                    offen.insert((u, v), (i, w));
                }
            }
        }
        let Some((_, _, i, k, u, v, w, z)) = kandidaten.into_iter().min() else {
            break;
        };
        tris[i] = [w, u, z];
        tris[k] = [w, z, v];
        zuletzt.insert((w.min(z), w.max(z)), schritt);
    }
    Err("Schnittkante nicht konform vernetzbar · Lage und Abstände prüfen".into())
}
/// Koinzidente Teilflächen würden sowohl Last als auch Steifigkeit verdoppeln.
pub fn ueberlappung(a: &Rand, b: &Rand) -> bool {
    if norm(kreuz(a.achsen[2], b.achsen[2])) > EPS {
        return false;
    }
    let o = a.punkte[0];
    if dot(minus(b.punkte[0], o), a.achsen[2]).abs() > EPS {
        return false;
    }
    let ort = |p: Punkt| [dot(minus(p, o), a.achsen[0]), dot(minus(p, o), a.achsen[1])];
    // Trennachsen aller sechs Dreiecksseiten, auch bei kollinearen Kanten.
    let getrennt = |q: [XY; 3], v: [XY; 3]| {
        kanten(&q).any(|(a, b)| {
            let h = EPS * dist(a, b);
            let positiv = q.iter().any(|&p| cross(a, b, p) > h);
            v.iter().all(|&p| {
                if positiv {
                    cross(a, b, p) <= h
                } else {
                    cross(a, b, p) >= -h
                }
            })
        })
    };
    let ziel: Vec<_> = b
        .dreiecke
        .iter()
        .map(|t| t.map(|i| ort(b.punkte[i])))
        .collect();
    for t in &a.dreiecke {
        let q = t.map(|i| ort(a.punkte[i]));
        for &v in &ziel {
            if !getrennt(q, v) && !getrennt(v, q) {
                return true;
            }
        }
    }
    false
}
pub struct Rand {
    pub achsen: [Punkt; 3],
    pub punkte: Vec<Punkt>,
    pub dreiecke: Vec<[usize; 3]>,
    pub netto: f64,
}
// Die Formzahl ist das Verhältnis der längsten Kante zu ihrer Höhe.
// Nur bei zu schlanken Zellen wird der bestehende Anschlussplan verbessert.
fn form(t: [usize; 3], xy: &[XY]) -> f64 {
    let [a, b, c] = t.map(|j| xy[j]);
    let twice = cross(a, b, c);
    if twice < 1e-10 {
        return f64::INFINITY;
    }
    dist(a, b).max(dist(b, c)).max(dist(c, a)).powi(2) / twice
}
fn drehen(tris: &mut [[usize; 3]], xy: &[XY], fest: &BTreeSet<(usize, usize)>, alle: bool) {
    if !alle && tris.iter().all(|&t| form(t, xy) <= 60.) {
        return;
    }
    // Je Durchgang jedes Dreieck höchstens einmal. Tausch nur bei konvexem
    // Viereck, freier Diagonale und strikt besserer schlechtester Formzahl.
    for _ in 0..64 {
        let mut kanten = BTreeMap::new();
        let mut benutzt = BTreeSet::new();
        for i in 0..tris.len() {
            let t = tris[i];
            for j in 0..3 {
                let [u, v, w] = [t[j], t[(j + 1) % 3], t[(j + 2) % 3]];
                if fest.contains(&(u.min(v), u.max(v))) {
                    continue;
                }
                let Some((k, z)) = kanten.remove(&(v, u)) else {
                    kanten.insert((u, v), (i, w));
                    continue;
                };
                if benutzt.contains(&k) || !schneidet(xy[u], xy[v], xy[w], xy[z]) {
                    continue;
                }
                let (a, b) = ([w, u, z], [w, z, v]);
                let vorher = form(t, xy).max(form(tris[k], xy));
                let nachher = form(a, xy).max(form(b, xy));
                if nachher < vorher * (1. - 1e-9) {
                    tris[i] = a;
                    tris[k] = b;
                    benutzt.extend([i, k]);
                    break;
                }
            }
        }
        if benutzt.is_empty() || !alle && tris.iter().all(|&t| form(t, xy) <= 60.) {
            break;
        }
    }
}
// Zerlege jede räumliche Verbindung an den bestehenden Anschlüssen und
// verwende danach in allen angrenzenden Flächen identische neue Knoten.
fn randpunkte(
    ringe: &BTreeMap<&String, Vec<Vec<Punkt>>>,
    linien: &[[Punkt; 2]],
    anker: &mut Vec<Punkt>,
    h: f64,
) -> R<()> {
    if !(0.001..=500.).contains(&h) {
        return Err("Zielweite zwischen 0,001 und 500 m wählen.".into());
    }
    let mut neu = BTreeMap::<[i64; 3], Punkt>::new();
    let umrandung = ringe.values().flatten().flat_map(|r| {
        r.iter()
            .zip(r.iter().cycle().skip(1))
            .map(|(&p, &q)| [p, q])
    });
    let mut aufwand = 0usize;
    for [a, b] in umrandung.chain(linien.iter().copied()) {
        let d = minus(b, a);
        let l = norm(d);
        if l <= h * (1. + EPS) {
            continue;
        }
        aufwand = aufwand.saturating_add(anker.len());
        if aufwand > 80_000_000 {
            return Err("Zu viele Kanten für die gewählte flächige Netzverdichtung.".into());
        }
        let mut t = vec![0., 1.];
        t.extend(anker.iter().filter_map(|&p| parameter(a, b, p)));
        t.sort_by(f64::total_cmp);
        t.dedup_by(|a, b| (*a - *b).abs() * l < 1e-8);
        for w in t.windows(2) {
            let n = (((w[1] - w[0]) * l / h) - 1e-8).ceil() as usize;
            if n > 6000 {
                return Err("Mehr als 6000 Teilungen an einer Kante. Zielweite vergrößern.".into());
            }
            for i in 1..n {
                let u = w[0] + (w[1] - w[0]) * i as f64 / n as f64;
                let p = plus(a, d.map(|x| x * u));
                neu.entry(p.map(|x| (x * 1e8).round() as i64)).or_insert(p);
            }
        }
        if neu.len() > 30000 {
            return Err("Mehr als 30000 zusätzliche Randpunkte. Zielweite vergrößern.".into());
        }
    }
    anker.extend(neu.into_values());
    Ok(())
}
fn randdist(p: XY, a: XY, b: XY) -> f64 {
    let (u, v) = (b[0] - a[0], b[1] - a[1]);
    let t = (((p[0] - a[0]) * u + (p[1] - a[1]) * v) / (u * u + v * v).max(1e-24)).clamp(0., 1.);
    dist(p, [a[0] + t * u, a[1] + t * v])
}
/// Regelmäßige Innenseeds mit versetzten Reihen. Auf den Schalenrändern
/// und Schnittlinien existieren bereits globale, gemeinsam genutzte Punkte.
fn innenpunkte(
    ringe: &[Vec<XY>],
    zwang: &[(XY, XY)],
    xy: &mut Vec<XY>,
    punkte: &mut Vec<Punkt>,
    [o, x, y]: [Punkt; 3],
    h: f64,
) -> R<()> {
    let grenze = |i: usize| {
        ringe[0]
            .iter()
            .map(|q| q[i])
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], v| {
                [a.min(v), b.max(v)]
            })
    };
    let ([x0, x1], [y0, y1]) = (grenze(0), grenze(1));
    let dy = h * 3f64.sqrt() / 2.;
    if (x1 - x0) * (y1 - y0) / (h * dy) > 18000.
        || (y1 - y0) / dy > 30000.
        || (x1 - x0) / h > 30000.
    {
        return Err("Zielweite für die Schale zu klein. Gröber vernetzen.".into());
    }
    let kanten: Vec<_> = ringe
        .iter()
        .flat_map(|r| kanten(r))
        .chain(zwang.iter().copied())
        .collect();
    let n = ((y1 - y0) / dy).round().max(1.) as usize;
    let m = ((x1 - x0) / h).round().max(1.) as usize;
    let dx = (x1 - x0) / m as f64;
    let dy = (y1 - y0) / n as f64;
    for j in 1..n {
        let yp = y0 + j as f64 * dy;
        for i in 0..m {
            let xp = x0 + (i as f64 + if j % 2 == 1 { 0.5 } else { 0. }) * dx;
            let q = [xp, yp];
            if !drin(&ringe[0], q)
                || ringe[1..].iter().any(|r| drin(r, q))
                || kanten.iter().any(|&(a, b)| randdist(q, a, b) < 0.42 * h)
                || xy.iter().any(|&a| dist(q, a) < 0.48 * h)
            {
                continue;
            }
            xy.push(q);
            punkte.push(plus(o, plus(x.map(|a| a * xp), y.map(|a| a * yp))));
            if xy.len() > 6000 {
                return Err("Mehr als 6000 Knoten in einer Fläche. Zielweite vergrößern.".into());
            }
        }
    }
    Ok(())
}

/// Im Bedarfsfall lange Ränder teilen. Neue Punkte immer allen Schalen und
/// Stäben gleichzeitig vorlegen, damit keine einseitigen Zwischenknoten entstehen.
pub fn gemeinsam<'a>(
    ringe: &BTreeMap<&'a String, Vec<Vec<Punkt>>>,
    anker: &mut Vec<Punkt>,
    linien: &[[Punkt; 2]],
    zielweite: Option<f64>,
) -> R<BTreeMap<&'a String, Rand>> {
    if let Some(h) = zielweite.filter(|_| !ringe.is_empty()) {
        randpunkte(ringe, linien, anker, h)?;
    }
    for runde in 0..=8 {
        let mut bereit = BTreeMap::new();
        let mut weiter = vec![];
        let mut meldung = String::new();
        for (&id, ring) in ringe {
            let vorher = weiter.len();
            match Rand::versuch(ring, anker, linien, &mut weiter, zielweite) {
                Ok(r) => {
                    bereit.insert(id, r);
                }
                Err(e) if weiter.len() > vorher => {
                    meldung = format!("{id} · {e}");
                }
                Err(e) => return Err(format!("{id} · {e}")),
            }
        }
        if weiter.is_empty() {
            return Ok(bereit);
        }
        if runde == 8 {
            return Err(meldung);
        }
        let vorher = anker.len();
        for q in weiter {
            if !anker.iter().any(|&a| norm(minus(a, q)) < EPS) {
                anker.push(q);
                if anker.len() > 100000 || anker.len() - vorher > 6000 {
                    return Err("Netzverdichtung überschreitet die Knotengrenze.".into());
                }
            }
        }
        if vorher == anker.len() {
            return Err(meldung);
        }
    }
    unreachable!()
}

impl Rand {
    pub fn neu(ringe: &[Vec<Punkt>], anker: &[Punkt], linien: &[[Punkt; 2]]) -> R<Self> {
        Self::versuch(ringe, anker, linien, &mut vec![], None)
    }
    fn versuch(
        ringe: &[Vec<Punkt>],
        anker: &[Punkt],
        linien: &[[Punkt; 2]],
        weiter: &mut Vec<Punkt>,
        zielweite: Option<f64>,
    ) -> R<Self> {
        let rand = &ringe[0];
        let o = rand[0];
        let x = minus(rand[1], o);
        let n = rand
            .windows(2)
            .map(|p| kreuz(minus(p[0], o), minus(p[1], o)))
            .fold([0.; 3], plus);
        if norm(x) < EPS || norm(n) < EPS {
            return Err("Keine eindeutige Flächenebene".into());
        }
        let x = einheit(x);
        let z = einheit(n);
        let y = kreuz(z, x);
        let proj = |p: Punkt| {
            let d = minus(p, o);
            [dot(x, d), dot(y, d)].map(|v| (v * 1e9).round() / 1e9)
        };
        let abstand = |p| dot(z, minus(p, o)).abs();
        let mut punkte = vec![];
        let mut xy = vec![];
        let mut start = vec![];
        let mut umrisse: Vec<Vec<XY>> = vec![];
        for r in ringe {
            if r.iter().any(|&p| abstand(p) > EPS) {
                return Err("Rand oder Öffnung liegt außerhalb der Ebene".into());
            }
            let v: Vec<_> = r.iter().copied().map(proj).collect();
            pruefe(&v)?;
            if !umrisse.is_empty() {
                if v.iter().any(|&q| !drin(&umrisse[0], q)) {
                    return Err("Öffnung außerhalb der Fläche".into());
                }
                for (j, alt) in umrisse.iter().enumerate() {
                    if kanten(alt).any(|(a, b)| kanten(&v).any(|(c, d)| schneidet(a, b, c, d)))
                        || j > 0
                            && (v.iter().any(|&q| drin(alt, q)) || alt.iter().any(|&q| drin(&v, q)))
                    {
                        return Err("Überschneidung am Öffnungsrand".into());
                    }
                }
                start.push(punkte.len());
            }
            punkte.extend_from_slice(r);
            xy.extend_from_slice(&v);
            umrisse.push(v);
        }
        let netto = flaeche(&umrisse[0]).abs()
            - umrisse
                .iter()
                .skip(1)
                .map(|r| flaeche(r).abs())
                .sum::<f64>();
        if netto <= EPS {
            return Err("Keine verbleibende Fläche".into());
        }
        let idx = earcutr::earcut(&xy.iter().flatten().copied().collect::<Vec<_>>(), &start, 2)
            .map_err(|_| "Rand nicht triangulierbar")?;
        let mut dreiecke: Vec<_> = idx
            .chunks_exact(3)
            .map(|t| {
                let mut q = [t[0], t[1], t[2]];
                if cross(xy[q[0]], xy[q[1]], xy[q[2]]) < 0. {
                    q.swap(1, 2)
                }
                q
            })
            .collect();
        for &p in anker {
            if abstand(p) > EPS {
                continue;
            }
            let v = proj(p);
            if !drin(&umrisse[0], v) || xy.iter().any(|&q| dist(q, v) < EPS) {
                continue;
            }
            xy.push(v);
            punkte.push(p);
            if xy.len() > 6000 {
                return Err("Zu viele Anschlüsse in einer Fläche".into());
            }
        }
        if let Some(h) = zielweite {
            let zuege: Vec<_> = linien
                .iter()
                .filter(|[a, b]| abstand(*a) <= EPS && abstand(*b) <= EPS)
                .map(|&[a, b]| (proj(a), proj(b)))
                .collect();
            innenpunkte(&umrisse, &zuege, &mut xy, &mut punkte, [o, x, y], h)?;
        }
        // Earcut darf kollineare Randpunkte entfernen. Auch diese wieder einfügen.
        for i in 0..xy.len() {
            teilen(&mut dreiecke, &xy, i);
        }
        let mut fest = BTreeSet::new();
        for &[a, b] in linien {
            if abstand(a) > EPS || abstand(b) > EPS {
                continue;
            }
            let (a, b) = (proj(a), proj(b));
            let mut ids: Vec<_> = (0..xy.len()).filter(|&i| auf(a, b, xy[i])).collect();
            ids.sort_by(|&i, &j| dist(a, xy[i]).total_cmp(&dist(a, xy[j])));
            for paar in ids.windows(2) {
                let (i, j) = (paar[0], paar[1]);
                let m = std::array::from_fn(|k| (xy[i][k] + xy[j][k]) / 2.);
                if drin(&umrisse[0], m) && !umrisse.iter().skip(1).any(|r| drin(r, m)) {
                    erzwingen(&mut dreiecke, &xy, i, j)?;
                    fest.insert((i.min(j), i.max(j)));
                }
            }
        }
        drehen(&mut dreiecke, &xy, &fest, zielweite.is_some());
        let mut eng = None;
        let mut sum = 0.;
        for t in &dreiecke {
            let [a, b, c] = t.map(|j| xy[j]);
            let twice = cross(a, b, c);
            let l = dist(a, b).max(dist(b, c)).max(dist(c, a));
            if twice < 1e-10 || l * l / twice > 60. {
                let p = t.map(|i| punkte[i]);
                let j = (0..3)
                    .max_by(|&u, &v| {
                        norm(minus(p[u], p[(u + 1) % 3]))
                            .total_cmp(&norm(minus(p[v], p[(v + 1) % 3])))
                    })
                    .unwrap();
                if twice >= 1e-10 && l > 1e-5 {
                    let start = p[j];
                    let d = minus(p[(j + 1) % 3], start);
                    let u = dot(minus(p[(j + 2) % 3], start), d) / (l * l);
                    let k = if (0.15..=0.85).contains(&u) { u } else { 0.5 };
                    weiter.push(plus(start, d.map(|x| x * k)));
                }
                eng = Some(format!(
                    "Zu schmales Dreieck zwischen {p:.5?} · Kanten und Anschlüsse prüfen"
                ));
            }
            let center = std::array::from_fn(|j| (a[j] + b[j] + c[j]) / 3.);
            if !drin(&umrisse[0], center) || umrisse.iter().skip(1).any(|r| drin(r, center)) {
                return Err("Netzzelle außerhalb der Nutzfläche".into());
            }
            sum += twice / 2.;
        }
        if let Some(e) = eng {
            return Err(e);
        }
        if (sum - netto).abs() > 1e-7 * netto {
            return Err("Netzfläche weicht von der Nettokontur ab".into());
        }
        Ok(Self {
            achsen: [x, y, z],
            punkte,
            dreiecke,
            netto,
        })
    }
    /// Ein Anschluss darf auf einer Folge von Dreieckskanten verlaufen.
    /// Bei einem Durchstoß muss das andere Bauteil dort geteilt werden.
    pub fn ungeteilt(&self, a: Punkt, b: Punkt) -> bool {
        let [x, y, n] = self.achsen;
        let ort = |p| {
            [
                dot(minus(p, self.punkte[0]), x),
                dot(minus(p, self.punkte[0]), y),
            ]
        };
        let h = |p| dot(minus(p, self.punkte[0]), n);
        let (u, v) = (h(a), h(b));
        let in_ebene = u.abs() <= EPS && v.abs() <= EPS;
        if !in_ebene && (u.min(v) >= -EPS || u.max(v) <= EPS) {
            return false;
        }
        let (a, b) = (ort(a), ort(b));
        for tri in &self.dreiecke {
            let t = tri.map(|k| ort(self.punkte[k]));
            if !in_ebene {
                let p = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * u / (u - v));
                if kanten(&t).all(|(c, d)| cross(c, d, p) >= -EPS * dist(c, d))
                    && t.iter().all(|&q| dist(q, p) > EPS)
                {
                    return true;
                }
            } else {
                // Offenes Dreiecksinnere als Schnitt dreier Halbebenen.
                let (mut lo, mut hi) = (0_f64, 1_f64);
                for (c, d) in kanten(&t) {
                    let tol = EPS * dist(c, d);
                    let (l, r) = (cross(c, d, a) - tol, cross(c, d, b) - tol);
                    if l.max(r) <= 0. {
                        hi = 0.;
                        break;
                    }
                    if l <= 0. {
                        lo = lo.max(l / (l - r))
                    }
                    if r <= 0. {
                        hi = hi.min(l / (l - r))
                    }
                }
                if hi > lo {
                    return true;
                }
            }
        }
        false
    }
    pub fn einbauen(
        &self,
        m: &mut Netz,
        t: &Körper,
        n: usize,
        anteile: &mut BTreeMap<usize, f64>,
        belegt: &mut BTreeSet<[usize; 4]>,
    ) -> R<()> {
        if self.dreiecke.len() * n * n + m.schalen.len() > crate::system::MAX_ELEMENTE {
            return Err(format!(
                "Mehr als {} Flächenelemente · Teilung reduzieren",
                crate::system::MAX_ELEMENTE
            ));
        }
        m.rahmen.insert(t.id.clone(), self.achsen);
        for tri in &self.dreiecke {
            let p = tri.map(|k| self.punkte[k]);
            let punkt = |i: usize, j: usize| {
                std::array::from_fn(|k| {
                    (p[0][k] * (n - i - j) as f64 + p[1][k] * i as f64 + p[2][k] * j as f64)
                        / n as f64
                })
            };
            let mut zelle = |q: [Punkt; 3]| -> R<()> {
                let ids = q.map(|x| m.knoten(x));
                let mut sort = ids;
                sort.sort_unstable();
                if !belegt.insert([sort[0], sort[1], sort[2], usize::MAX]) {
                    return Err("Doppelte Flächenbelegung".into());
                }
                let a = norm(kreuz(minus(q[1], q[0]), minus(q[2], q[0]))) / 2.;
                for k in ids {
                    *anteile.entry(k).or_default() += a / 3.;
                }
                m.schalen.push((ids.to_vec(), t.b, t.id.clone()));
                Ok(())
            };
            for i in 0..n {
                for j in 0..n - i {
                    zelle([punkt(i, j), punkt(i + 1, j), punkt(i, j + 1)])?;
                    if i + j + 1 < n {
                        zelle([punkt(i + 1, j), punkt(i + 1, j + 1), punkt(i, j + 1)])?;
                    }
                }
            }
        }
        if (anteile.values().sum::<f64>() - self.netto).abs() > 1e-7 * self.netto {
            return Err("Fehler in der Lastverteilung".into());
        }
        Ok(())
    }
}
