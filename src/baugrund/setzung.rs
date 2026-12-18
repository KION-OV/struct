use super::*;
use std::collections::BTreeMap;
fn lage(a: &Fundament, b: &Fundament) -> [f64; 2] {
    let (s, c) = b.winkel.to_radians().sin_cos();
    let (x, y) = (a.ort[0] - b.ort[0], a.ort[1] - b.ort[1]);
    [c * x + s * y, c * y - s * x]
}
pub(super) fn getrennt(a: &Fundament, b: &Fundament) -> bool {
    [(a, b), (b, a)].into_iter().any(|(a, b)| {
        let [x, y] = lage(a, b);
        let (s, c) = (a.winkel - b.winkel).to_radians().sin_cos();
        2. * x.abs() > b.bx + c.abs() * a.bx + s.abs() * a.by + 1e-7
            || 2. * y.abs() > b.by + c.abs() * a.by + s.abs() * a.bx + 1e-7
    })
}
// Über die rechteckige Lastfläche integrierter Boussinesq-Kern, vier vorzeichenbehaftete Ecken.
fn einfluss(a: &Fundament, b: &Fundament, z: f64) -> f64 {
    if z == 0. {
        return if a.id == b.id { 1. } else { 0. };
    }
    let [x, y] = lage(a, b);
    let mut sum = 0.;
    for u in [b.bx / 2. - x, b.bx / 2. + x] {
        for v in [b.by / 2. - y, b.by / 2. + y] {
            let r = u.hypot(v).hypot(z);
            sum += (u * v).atan2(z * r)
                + u * v * z / r * (1. / (u * u + z * z) + 1. / (v * v + z * z));
        }
    }
    (sum / std::f64::consts::TAU).clamp(0., 1.)
}
type Cache = BTreeMap<(usize, usize, usize), f64>;
fn mittel(a: &Fundament, b: &Fundament, z: f64, d: f64) -> R<f64> {
    let mut vor = 0.;
    for n in [8, 16, 32, 64, 128, 256, 512, 1024, 2048] {
        let mut t = 0.;
        for i in 0..=n {
            let k = if i == 0 || i == n {
                1.
            } else if i % 2 == 0 {
                2.
            } else {
                4.
            };
            t += k * einfluss(a, b, z + d * i as f64 / n as f64);
        }
        t /= 3. * n as f64;
        if n >= 32 && (t - vor).abs() < 1e-8 {
            return Ok(t);
        }
        vor = t;
    }
    Err("Tiefenintegration nicht konvergiert · Schicht unterteilen".into())
}
pub(super) fn fall(
    v: &Eingabe,
    g: &Basis,
    z: &Zustand,
    basis: &Value,
    m: &Netz,
    cache: &mut Cache,
) -> R<Value> {
    let [sl, dl, bl] = v.grenzen;
    if !v.grenzen.iter().copied().all(pos)
        || bl >= 1.
        || v.schichten
            .iter()
            .any(|a| !pos(a.es) || !pos(a.ew) || a.ew < a.es)
    {
        return Err("Toleranzen positiv, Verdrehung < 1 und 0 < Es ≤ Ew in kPa angeben".into());
    }
    let k = m
        .design
        .iter()
        .find(|k| k.case == z.fall && matches!(k.kind, "SLS_CHAR" | "SLS_FREQ" | "SLS_QP"))
        .ok_or("GZG-Kombination auswählen")?;
    let mut druck = vec![];
    let mut zustand = vec![];
    let mut pegel: Option<f64> = None;
    for (i, f) in g.fundamente.iter().enumerate() {
        let mut treffer = f.faelle.iter().enumerate().filter(|(_, r)| {
            r.bezug == Bezug::Lauf
                && r.fall == z.fall
                && matches!(
                    r.art,
                    ArtFall::Charakteristisch | ArtFall::Haeufig | ArtFall::Quasi
                )
        });
        let (j, r) = treffer
            .next()
            .ok_or_else(|| format!("{} · GZG-Fall in der Gründung ergänzen", f.id))?;
        if treffer.next().is_some() {
            return Err(format!("{} · GZG-Fall doppelt", f.id));
        }
        let c = &basis["foundations"][i]["cases"][j];
        if c["block"].is_string() || c["kind"] != k.kind || c["sourceCombination"] != z.fall {
            return Err(format!("{} · GZG-Zuordnung prüfen · {}", f.id, c["block"]));
        }
        for idx in [0, 1, 3, 4, 5] {
            if c["atBaseLocal"][idx]
                .as_f64()
                .is_none_or(|x| x.abs() > 1e-6)
            {
                return Err(format!("{} · nur zentrische Vertikalkraft zulässig", f.id));
            }
        }
        let h = if r.trocken {
            0.
        } else {
            r.gw.ok_or("Wasserstand fehlt")?
        };
        if pegel.is_some_and(|p| (p - h).abs() > 1e-7) {
            return Err("Unterschiedliche Wasserhöhen im selben GZG-Fall".into());
        }
        pegel = Some(h);
        let q0 = c["surchargeEffectiveKPa"]
            .as_f64()
            .ok_or("Vorbelastung fehlt")?;
        let end = c["netCompressionKN"].as_f64().ok_or("Sohldruck fehlt")? / (f.bx * f.by);
        druck.push((q0, end - q0));
        zustand.push(json!({"id":f.id,"case":r.name,"initialKPa":q0,"excavatedKPa":0.,"effectiveKPa":end,"netKPa":end-q0,"actions":c["contributions"],"foundationOpen":c["open"]}));
    }
    let mut s = vec![];
    let mut out = vec![];
    let mut eta = 0_f64;
    for (i, f) in g.fundamente.iter().enumerate() {
        let mut tiefe = 0.;
        let mut schichten = vec![];
        let mut mm = 0.;
        for (j, a) in v.schichten.iter().enumerate() {
            let mut ein = vec![];
            let (mut ab, mut net, mut eigen) = (0., 0., 0.);
            for (b, quelle) in g.fundamente.iter().enumerate() {
                if i != b && !v.interaktion {
                    continue;
                }
                let id = (i, j, b);
                let faktor = if let Some(&t) = cache.get(&id) {
                    t
                } else {
                    let t = mittel(f, quelle, tiefe, a.dicke)?;
                    cache.insert(id, t);
                    t
                };
                let q = faktor * druck[b].1;
                ab += faktor * druck[b].0;
                net += q;
                if i == b {
                    eigen = q
                }
                ein.push(json!({"from":quelle.id,"influence":faktor,"netKPa":q}));
            }
            let hub = -1000. * a.dicke * ab / a.ew;
            let wieder = 1000. * a.dicke * (ab + net.min(0.)) / a.ew;
            let neu = 1000. * a.dicke * net.max(0.) / a.es;
            let ds = if z.ab_aushub { 0. } else { hub } + wieder + neu;
            if !ds.is_finite() {
                return Err("Schichtrechnung außerhalb des Zahlenbereichs".into());
            }
            mm += ds;
            schichten.push(json!({"layer":a.name,"fromM":tiefe,"toM":tiefe+a.dicke,"sources":ein,"netKPa":net,"neighboursKPa":net-eigen,"excavationMm":hub,"reloadMm":wieder,"virginMm":neu,"settlementMm":ds}));
            tiefe += a.dicke;
        }
        eta = eta.max(mm.abs() / sl);
        out.push(json!({"id":f.id,"layers":schichten,"settlementMm":mm,"ratio":mm.abs()/sl}));
        s.push(mm);
    }
    let mut pairs = vec![];
    for (i, a) in g.fundamente.iter().enumerate() {
        for (j, b) in g.fundamente[..i].iter().enumerate() {
            let d = (a.ort[0] - b.ort[0]).hypot(a.ort[1] - b.ort[1]);
            let diff = s[i] - s[j];
            let beta = diff.abs() / 1000. / d;
            eta = eta.max(diff.abs() / dl).max(beta / bl);
            pairs.push(json!({"from":b.id,"to":a.id,"distanceM":d,"deltaMm":diff,"beta":beta,"ratios":[diff.abs()/dl,beta/bl]}))
        }
    }
    Ok(
        json!({"kind":k.kind,"combination":k,"waterAboveBaseM":pegel,"afterExcavation":z.ab_aushub,"pressures":zustand,"footings":out,"pairs":pairs,"ratio":eta,"exceeded":eta>1.}),
    )
}
