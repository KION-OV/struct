//! Lokale, explizit übernommene Schalen mit Bezug zum PLAN-Original.
use crate::{
    bilanz::Rolle,
    fem::{norm, Netz, Punkt},
    plan::{bim::Decke, Bauteil, Plan, Pt},
    polygon::{ringe, Rand},
    system::{einheit, hash, kreuz, minus, plus, Körper, System, R},
};
use eframe::egui::{pos2, vec2, DragValue, Rect, Sense, Shape, Stroke, Ui};
use serde::{Deserialize, Serialize};
use serde_json::Value;
#[path = "dach.rs"]
mod dach;
use dach::Dach;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Profil {
    teilung: usize,
    toleranz: f64,
    fuss: f64,
    kopf: f64,
    ende: Option<f64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    hoehen: Vec<[f64; 2]>,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    ziel: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    kanten: Vec<[Punkt; 2]>,
    pub ids: Vec<String>,
    stand: String,
    parameter: String,
}
impl Default for Profil {
    fn default() -> Self {
        Self {
            teilung: 1,
            toleranz: 0.01,
            fuss: 0.,
            kopf: 0.,
            ende: None,
            hoehen: vec![],
            ziel: String::new(),
            kanten: vec![],
            ids: vec![],
            stand: String::new(),
            parameter: String::new(),
        }
    }
}
pub fn quelle(p: &Plan, id: &str) -> String {
    let Some(i) = p.index(id) else {
        return String::new();
    };
    let t = &p.teile[i];
    let o: Vec<_> = p
        .teile
        .iter()
        .filter(|x| x.bezug.as_deref() == Some(id))
        .collect();
    if let Some(b) = &t.fach.bezugsdach {
        return hash(&(t, p.geschosse.get(t.geschoss), o, dach::datum(p, b)));
    }
    hash(&(t, p.geschosse.get(t.geschoss), o))
}
fn feld(t: &Körper, rand: Vec<Punkt>, b: f64, code: &str) -> Körper {
    Körper {
        id: format!("{}::{code}", t.id),
        geschoss: t.geschoss.clone(),
        rolle: Rolle::Tragend,
        flaeche: true,
        kontur: rand,
        b,
        material: t.material.clone(),
        e_gpa: t.e_gpa,
        nu: t.nu,
        wichte: t.wichte,
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        gesperrt: true,
        grund: format!(
            "PLAN {} · {code} · Mittelfläche, starrer Knotenanschluss",
            t.id
        ),
        ..Default::default()
    }
}
fn zahl(v: &Value, k: &str) -> R<f64> {
    v[k].as_f64().ok_or_else(|| format!("PLAN · {k} fehlt"))
}
fn punkt(v: &Value, k: &str) -> R<Pt> {
    serde_json::from_value(v[k].clone()).map_err(|_| format!("PLAN · {k} fehlt"))
}
impl Profil {
    fn key(&self) -> String {
        let basis = (self.teilung, self.toleranz, self.fuss, self.kopf, self.ende);
        if self.hoehen.is_empty() && self.ziel.is_empty() {
            hash(&basis)
        } else {
            hash(&(basis, &self.hoehen, &self.ziel))
        }
    }
    fn bauen(&self, p: &Plan, t: &Körper) -> R<(Vec<Körper>, f64)> {
        if !(1..=24).contains(&self.teilung) || !(0.00001..=1.).contains(&self.toleranz) {
            return Err("Teilung oder Abweichung prüfen".into());
        }
        let q = &p.teile[p.index(&t.id).ok_or("PLAN-Körper fehlt")?];
        let f = q.fach.bim_faktor.ok_or("Einheit fehlt")?;
        let v = q.fach.bim.as_ref().ok_or("Originalprofil fehlt")?;
        let z = p
            .geschosse
            .get(q.geschoss)
            .ok_or("Geschossbezug fehlt")?
            .ffb;
        let (teile, fehler) = match q.art.as_str() {
            "Wand" => self.wand(p, t, q, v, f, z)?,
            "Decke" => self.decke(
                t,
                serde_json::from_value(v.clone()).map_err(|e| e.to_string())?,
                f,
                z,
            )?,
            _ => return Err("Profiltyp nicht unterstützt".into()),
        };
        if teile.is_empty() || teile.len() > 1000 {
            return Err("1 bis 1000 Teilflächen erforderlich".into());
        }
        for k in &teile {
            if k.b <= 0. {
                return Err("Schalendicke fehlt".into());
            }
            Rand::neu(&ringe(k)?, &[], &[]).map_err(|e| format!("{} · {e}", k.id))?;
        }
        Ok((teile, fehler))
    }
    fn wand(
        &self,
        p: &Plan,
        t: &Körper,
        q: &Bauteil,
        v: &Value,
        f: f64,
        z: f64,
    ) -> R<(Vec<Körper>, f64)> {
        let c = q.laenge();
        let w = zahl(v, "bow")? * f;
        let lean = zahl(v, "lean")?;
        if c < 0.04 || w.abs() > 0.49 * c || lean.abs() > 0.65 {
            return Err("Wandachse, Stich oder Neigung prüfen".into());
        }
        let gebunden = !v["head"].is_null();
        if gebunden && (self.kopf != 0. || self.ende.is_some()) {
            return Err(
                "Bisherige pauschale Kopfhöhen entfernen oder eigenes Profil eingeben".into(),
            );
        }
        let dach = if gebunden && self.hoehen.is_empty() {
            Some(Dach::lesen(p, q)?)
        } else {
            None
        };
        if !self.hoehen.is_empty()
            && (self.hoehen.len() < 2
                || self.hoehen.len() > 256
                || self.hoehen[0][0] != 0.
                || self.hoehen.last().unwrap()[0] != 1.
                || self.hoehen.windows(2).any(|w| w[1][0] <= w[0][0]))
        {
            return Err("Kopfprofil mit aufsteigenden Stationen von 0 bis 1 eingeben".into());
        }
        let d0 = q.dicke;
        let d1 = v["end_depth"].as_f64().map_or(d0, |x| x * f);
        let h0 = q.hoehe + self.kopf;
        let h1 = self
            .ende
            .unwrap_or_else(|| v["end_height"].as_f64().map_or(q.hoehe, |x| x * f))
            + self.kopf;
        if d0.min(d1) <= 0. || (!gebunden && h0.min(h1) <= self.fuss) {
            return Err("Wanddicke oder obere Kote prüfen".into());
        }
        let r = 8. * w / (c * c + 4. * w * w);
        let l = if r.abs() < 1e-10 {
            c
        } else {
            4. * (2. * w / c).atan() / r
        };
        let dx = (q.b.x - q.a.x) / c;
        let dy = (q.b.y - q.a.y) / c;
        let ort = |u: f64, h: f64| {
            let a = (u - 0.5) * l * r;
            let (s, k) = a.sin_cos();
            let x = if r.abs() < 1e-10 {
                u * c
            } else {
                c / 2. + s / r
            };
            let y = if r.abs() < 1e-10 {
                0.
            } else {
                w - 2. * (a / 2.).sin().powi(2) / r
            };
            let x = x + lean * h * s;
            let y = y + lean * h * k;
            [q.a.x + dx * x - dy * y, q.a.y + dy * x + dx * y, z + h]
        };
        let normal = |u: f64| {
            let (s, k) = ((u - 0.5) * l * r).sin_cos();
            [dx * s - dy * k, dy * s + dx * k, 0.]
        };
        let kopf = |u: f64, seite: f64| {
            if let Some(d) = &dach {
                let n = normal(u);
                let a = plus(ort(u, 0.), n.map(|x| x * seite * (d0 + (d1 - d0) * u)));
                d.hoehe(a, n, lean) + self.kopf
            } else if !self.hoehen.is_empty() {
                let k = self.hoehen.windows(2).find(|k| k[1][0] >= u).unwrap();
                k[0][1] + (k[1][1] - k[0][1]) * (u - k[0][0]) / (k[1][0] - k[0][0]) + self.kopf
            } else {
                h0 + (h1 - h0) * u
            }
        };
        let n = (l / 0.025).ceil() as usize;
        if n > 100000
            || dach
                .as_ref()
                .is_some_and(|d| n.saturating_mul(d.ring.len()) > 3000000)
        {
            return Err("Dachkontur für Anschluss zu komplex".into());
        }
        let pruefe = |u: f64| -> R<()> {
            for seite in [-0.5, 0., 0.5] {
                let h = kopf(u, seite);
                if !h.is_finite() || h <= self.fuss || !(0.05..=100.).contains(&h) {
                    return Err(format!("Ungültige Kopfhöhe bei {:.3} m", l * u));
                }
                if let Some(d) = &dach {
                    d.pruefen(
                        plus(
                            ort(u, h),
                            normal(u).map(|x| x * seite * (d0 + (d1 - d0) * u)),
                        ),
                        u * l,
                    )?;
                }
            }
            Ok(())
        };
        if gebunden {
            for i in 0..=n {
                pruefe(i as f64 / n as f64)?;
            }
        }
        if let Some(laibungen) = v["openings"].as_object() {
            for key in laibungen.keys() {
                if !p.teile.iter().any(|o| {
                    o.bezug.as_ref() == Some(&q.token)
                        && o.fach.oeffnungs_id.map(|x| x.to_string()).as_ref() == Some(key)
                }) {
                    return Err(format!("Laibung {key} ohne Öffnung"));
                }
            }
        }
        let mut schnitt: Vec<_> = (0..=self.teilung)
            .map(|i| i as f64 / self.teilung as f64)
            .collect();
        schnitt.extend(self.hoehen.iter().map(|p| p[0]));
        let mut loch = vec![];
        for o in p.teile.iter().filter(|o| {
            o.bezug.as_ref() == Some(&q.token) && matches!(o.art.as_str(), "Tür" | "Fenster")
        }) {
            let id = o.fach.oeffnungs_id.ok_or("Öffnungs-ID fehlt")?;
            let laib = &v["openings"][id.to_string()];
            let u = (((o.a.x + o.b.x) / 2. - q.a.x) * dx + ((o.a.y + o.b.y) / 2. - q.a.y) * dy) / c;
            let a = u - (o.laenge() + laib["start"].as_f64().unwrap_or(0.) * f) / (2. * l);
            let b = u + (o.laenge() + laib["end"].as_f64().unwrap_or(0.) * f) / (2. * l);
            let unten = o.fach.bruestung_m.ok_or("Brüstung fehlt")?;
            let oben = unten + o.hoehe;
            if a < 0.
                || b > 1.
                || a >= b
                || unten < 0.
                || oben <= unten
                || oben > kopf(a, 0.).min(kopf(b, 0.))
                || (0..=n).any(|i| {
                    let u = a + (b - a) * i as f64 / n as f64;
                    oben > kopf(u, 0.)
                })
                || self
                    .hoehen
                    .iter()
                    .any(|x| x[0] > a && x[0] < b && oben > kopf(x[0], 0.))
            {
                return Err(format!("Öffnungsrand {} außerhalb der Wand", o.token));
            }
            schnitt.extend([a, b]);
            loch.push((a, b, unten, oben));
        }
        schnitt.sort_by(f64::total_cmp);
        schnitt.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        let mut teile = vec![];
        let mut max = 0_f64;
        for ab in schnitt.windows(2) {
            let (a, b) = (ab[0], ab[1]);
            let u = (a + b) / 2.;
            pruefe(a)?;
            pruefe(b)?;
            pruefe(u)?;
            let mut aus: Vec<_> = loch
                .iter()
                .filter(|o| o.0 < u && o.1 > u)
                .map(|o| (o.2, o.3))
                .collect();
            aus.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut unten = self.fuss;
            for (limit, weiter) in aus.into_iter().chain([(f64::INFINITY, 0.)]) {
                let ha = limit.min(kopf(a, 0.));
                let hb = limit.min(kopf(b, 0.));
                if ha.min(hb) < unten - 1e-8 {
                    return Err("Öffnungen überlagern sich oder Fuß liegt zu hoch".into());
                }
                if ha.max(hb) > unten + 1e-8 {
                    let [x, y, z1, z2] = [ort(a, unten), ort(b, unten), ort(b, hb), ort(a, ha)];
                    let dicke = |s: f64| (d0 + (d1 - d0) * s) / (1. + lean * lean).sqrt();
                    let mut add = |rand: Vec<Punkt>, s: f64| {
                        teile.push(feld(t, rand, dicke(s), &format!("W{}", teile.len() + 1)));
                    };
                    if ha > unten + 1e-8
                        && hb > unten + 1e-8
                        && norm(kreuz(minus(z2, x), minus(z1, y))) < 1e-9
                    {
                        add(vec![x, y, z1, z2], u);
                    } else {
                        if hb > unten + 1e-8 {
                            add(vec![x, y, z1], (a + 2. * b) / 3.);
                        }
                        if ha > unten + 1e-8 {
                            add(vec![x, z1, z2], (2. * a + b) / 3.);
                        }
                    }
                    for (h, left, right) in [
                        (unten, x, y),
                        (limit.min(kopf(u, 0.)), z2, z1),
                        ((unten + hb) / 2., x, z1),
                    ] {
                        max = max.max(norm(minus(ort(u, h), plus(left, right).map(|x| x / 2.))));
                    }
                    max = max.max((dicke(a) - dicke(b)).abs() * 2. / 3.);
                }
                unten = weiter;
            }
        }
        Ok((teile, max))
    }

    fn decke(&self, t: &Körper, d: Decke, f: f64, z: f64) -> R<(Vec<Körper>, f64)> {
        let layers = &d.typ.schichten;
        let mut steig = vec![[0.; 3]; layers.len()];
        for g in &d.gefaelle {
            let i = index(g, "schicht", layers.len())?;
            let a = punkt(g, "tiefpunkt")?;
            let v = punkt(g, "richtung")?;
            let l = v.x.hypot(v.y);
            if l < 1e-10 {
                return Err("Gefällerichtung fehlt".into());
            }
            let n = zahl(g, "neigung")? / l;
            steig[i] = plus(
                steig[i],
                [n * v.x, n * v.y, -f * n * (a.x * v.x + a.y * v.y)],
            );
        }
        for o in &d.oeffnungen {
            if o.schichten
                .as_ref()
                .is_some_and(|s| s.is_empty() || s.iter().any(|&i| i >= layers.len()))
            {
                return Err("Schichtbezug einer Öffnung fehlt".into());
            }
        }
        let mut unten = [0., 0., z + f * d.unterkante + self.fuss];
        let mut teile = vec![];
        let mut max = 0_f64;
        for (i, s) in layers.iter().enumerate() {
            let mut dh = steig[i];
            dh[2] += s.dicke * f;
            let mitte = plus(unten, dh.map(|x| x / 2.));
            unten = plus(unten, dh);
            if s.rolle != "tragschicht" {
                continue;
            }
            let ort = |p: Pt| [p.x * f, p.y * f, 0.];
            let heben = |[x, y, _]: Punkt| [x, y, x * mitte[0] + y * mitte[1] + mitte[2]];
            let dicke =
                |[x, y, _]: Punkt| (x * dh[0] + y * dh[1] + dh[2]) / norm([mitte[0], mitte[1], 1.]);
            let rand: Vec<_> = d.kontur.iter().copied().map(ort).collect();
            let n = rand.len();
            if n < 3 {
                return Err("Deckenkontur fehlt".into());
            }
            let mut dist = vec![None; n];
            for r in &d.raender {
                if index(r, "schicht", layers.len())? != i {
                    continue;
                }
                let e = index(r, "kante", n)?;
                let a = &r["art"];
                let v = match a["art"].as_str() {
                    Some("buendig") => 0.,
                    Some("ruecksprung") => zahl(a, "abstand")?,
                    Some("randstreifen") => zahl(a, "dicke")?,
                    Some("ueberstand") => -zahl(a, "mass")?,
                    _ => return Err("Unbekannter Schichtrand".into()),
                };
                if dist[e].replace(v * f).is_some() {
                    return Err("Doppelte Randregel".into());
                }
            }
            let drehsinn = (0..n)
                .map(|k| kreuz(rand[k], rand[(k + 1) % n])[2])
                .sum::<f64>()
                .signum();
            let linie = |j: usize| {
                let u = einheit(minus(rand[(j + 1) % n], rand[j]));
                let h = dist[j].unwrap_or(0.) * drehsinn;
                (plus(rand[j], [-h * u[1], h * u[0], 0.]), u)
            };
            let mut k = feld(t, vec![], 0., &format!("L{}", i + 1));
            k.material = s.stoff.clone();
            if k.material != t.material {
                k.e_gpa = 0.;
                k.nu = None;
                k.wichte = None;
            }
            for j in 0..n {
                let (a, u) = linie((j + n - 1) % n);
                let (b, v) = linie(j);
                let det = kreuz(u, v)[2];
                if det.abs() < 1e-10 {
                    if kreuz(minus(b, a), u)[2].abs() > 1e-8 {
                        return Err("Randstufe an gerader Kante manuell eingeben".into());
                    }
                    k.kontur.push(heben(b));
                } else {
                    let lambda = kreuz(minus(b, a), v)[2] / det;
                    k.kontur.push(heben(plus(a, u.map(|x| lambda * x))));
                }
            }
            k.aussparungen = d
                .oeffnungen
                .iter()
                .filter(|o| o.schichten.as_ref().is_none_or(|v| v.contains(&i)))
                .map(|o| o.kontur.iter().copied().map(ort).map(heben).collect())
                .collect();
            let r = Rand::neu(&ringe(&k)?, &[], &[])?;
            if r.punkte.iter().any(|&p| dicke(p) <= 0.) {
                return Err("Nicht positive Dicke am Schichtrand".into());
            }
            if dh[0].hypot(dh[1]) < 1e-12 {
                k.b = dicke(k.kontur[0]);
                teile.push(k);
            } else {
                let mut m = Netz::default();
                r.einbauen(
                    &mut m,
                    &k,
                    self.teilung,
                    &mut Default::default(),
                    &mut Default::default(),
                )?;
                for (j, (ids, _, _)) in m.schalen.iter().enumerate() {
                    let mut a = k.clone();
                    a.id = format!("{}-{}", k.id, j + 1);
                    a.aussparungen.clear();
                    a.kontur = ids.iter().map(|&i| m.punkte[i]).collect();
                    a.b = a.kontur.iter().map(|&p| dicke(p)).sum::<f64>() / 3.;
                    for &p in &a.kontur {
                        max = max.max((a.b - dicke(p)).abs());
                    }
                    teile.push(a);
                }
            }
        }
        Ok((teile, max))
    }
}
fn index(v: &Value, key: &str, n: usize) -> R<usize> {
    v[key]
        .as_u64()
        .map(|x| x as usize)
        .filter(|&i| i < n)
        .ok_or_else(|| format!("{key} · ungültige Zuordnung"))
}

fn konflikte(p: &Plan, s: &System, id: &str, teile: &[&Körper]) -> R<Vec<String>> {
    if !p.index(id).is_some_and(|i| p.teile[i].art == "Decke") {
        return Ok(vec![]);
    }
    let mut treffer = vec![];
    let projektion = |t: &Körper| -> R<(Rand, f64, f64)> {
        let mut r = ringe(t)?;
        let mut min = f64::INFINITY;
        let mut max = f64::NEG_INFINITY;
        let n = Rand::neu(&r, &[], &[])?.achsen[2][2].abs();
        if n < 1e-6 {
            return Err(format!("{} · keine projizierbare Platte", t.id));
        }
        for p in r.iter_mut().flatten() {
            min = min.min(p[2]);
            max = max.max(p[2]);
            p[2] = 0.;
        }
        Ok((
            Rand::neu(&r, &[], &[])?,
            min - t.b / (2. * n),
            max + t.b / (2. * n),
        ))
    };
    let neu = teile.iter().map(|t| projektion(t)).collect::<R<Vec<_>>>()?;
    for a in &s.teile {
        if a.id == id
            || a.rolle != Rolle::Tragend
            || !a.flaeche
            || teile.iter().any(|k| k.id == a.id)
        {
            continue;
        }
        let quelle = s
            .profile
            .iter()
            .find(|(_, g)| g.ids.contains(&a.id))
            .map_or(&a.id, |(k, _)| k);
        if !p
            .index(quelle)
            .is_some_and(|i| matches!(p.teile[i].art.as_str(), "Decke" | "Gründung" | "Dach"))
        {
            continue;
        }
        let (r, x, y) = projektion(a).map_err(|e| format!("{} · {e}", a.id))?;
        if neu
            .iter()
            .any(|(q, u, v)| *u < y - 1e-7 && *v > x + 1e-7 && crate::polygon::ueberlappung(&r, q))
        {
            treffer.push(a.id.clone());
        }
    }
    Ok(treffer)
}
pub fn pruefen(s: &System, p: &Plan) -> R<()> {
    for t in s.teile.iter().filter(|t| {
        t.rolle == Rolle::Tragend
            && p.index(&t.id)
                .is_some_and(|i| p.teile[i].art == "Decke" && p.teile[i].fach.bim.is_some())
    }) {
        let v = konflikte(p, s, &t.id, &[t])?;
        if !v.is_empty() {
            return Err(format!("{} · mögliche doppelte Platte mit {v:?}", t.id));
        }
    }
    let mut belegt = std::collections::BTreeSet::new();
    for (id, g) in &s.profile {
        if g.ids.is_empty() {
            return Err(format!("{id} · Profilvorschau übernehmen oder schließen"));
        }
        if g.stand != quelle(p, id) || g.parameter != g.key() {
            return Err(format!(
                "{id} · Profil oder Quelle geändert. Teilflächen prüfen."
            ));
        }
        let t = s
            .teile
            .iter()
            .find(|t| t.id == *id)
            .ok_or("Profilbezug fehlt")?;
        if t.rolle != Rolle::Ersetzt || t.ersatz != g.ids[0] {
            return Err(format!(
                "{id} · Profil und Original dürfen nicht gemeinsam tragen"
            ));
        }
        let mut teile = vec![];
        for key in &g.ids {
            if !belegt.insert(key) || p.index(key).is_some() {
                return Err(format!("{key} · mehrfache Profilzuordnung"));
            }
            let k = s
                .teile
                .iter()
                .find(|k| k.id == *key && k.flaeche && k.rolle == Rolle::Tragend)
                .ok_or_else(|| format!("{key} · tragende Profilfläche fehlt"))?;
            teile.push(k);
        }
        let doppelt = konflikte(p, s, id, &teile)?;
        if !doppelt.is_empty() {
            return Err(format!(
                "{id} · mögliche doppelte Platte mit {doppelt:?}. Rand, Lage oder Ersatz prüfen."
            ));
        }
        if s.lasten
            .iter()
            .any(|l| l.id == *id || l.quelle == *id && (l.eigengewicht || l.manuelles_gewicht))
        {
            return Err(format!(
                "{id} · Lasten den Teilflächen zuordnen und doppeltes Eigengewicht ausschließen"
            ));
        }
    }
    Ok(())
}
fn einsetzen(s: &mut System, p: &Plan, id: &str, mut g: Profil, teile: Vec<Körper>) -> R<()> {
    if g.ids.iter().any(|k| p.index(k).is_some()) {
        return Err("Neue PLAN-Kennung kollidiert mit den bisherigen Feldern".into());
    }
    if teile.is_empty() {
        return Err("Keine Teilflächen".into());
    }
    g.kanten.clear();
    if let Some(i) = p.index(id) {
        if let Ok(d) = Dach::lesen(p, &p.teile[i]) {
            if g.hoehen.is_empty() {
                for t in &teile {
                    for (&a, &b) in t.kontur.iter().zip(t.kontur.iter().cycle().skip(1)) {
                        if [a, b]
                            .iter()
                            .all(|&x| (x[2] - d.uk(x) + d.gap).abs() < 1e-7)
                        {
                            g.kanten.push([a, b]);
                        }
                    }
                }
            }
        }
    }
    let ids: Vec<_> = teile.iter().map(|t| t.id.clone()).collect();
    if ids
        .iter()
        .any(|k| p.index(k).is_some() || (!g.ids.contains(k) && s.teile.iter().any(|t| t.id == *k)))
    {
        return Err("Teilflächenkennung bereits vergeben".into());
    }
    if g.ids.iter().any(|k| {
        s.arme.iter().any(|a| a.id == *k || a.ziel == *k)
            || s.lasten.iter().any(|l| l.id == *k || l.quelle == *k)
    }) {
        return Err("Vor einer Neuteilung lokale Lasten und Versatzarme der Teilflächen lösen oder vorhandene Flächen manuell abgleichen.".into());
    }
    let t = s
        .teile
        .iter_mut()
        .find(|t| t.id == id)
        .ok_or("Original fehlt")?;
    t.rolle = Rolle::Ersetzt;
    t.ersatz = ids[0].clone();
    t.gesperrt = true;
    t.grund = format!(
        "PLAN · durch {} Profilflächen ersetzt. Liste und Parameter im Profil.",
        ids.len()
    );
    t.offen = "Profilflächen, Lasten, Anschlüsse und Ersatz der Geschossplatte prüfen".into();
    s.teile.retain(|t| !g.ids.contains(&t.id));
    s.teile.extend(teile);
    g.ids = ids;
    g.stand = quelle(p, id);
    g.parameter = g.key();
    s.profile.insert(id.to_owned(), g);
    Ok(())
}
fn bild(ui: &mut Ui, teile: &[Körper]) {
    let (r, p) = ui.allocate_painter(vec2(ui.available_width(), 195.), Sense::hover());
    let proj = |[x, y, z]: Punkt| vec2((x - 0.65 * y) as f32, (-z + 0.35 * y + 0.2 * x) as f32);
    let mut b = Rect::NOTHING;
    for t in teile {
        for &x in &t.kontur {
            b.extend_with(pos2(0., 0.) + proj(x));
        }
    }
    let a = ((r.rect.width() - 16.) / b.width().max(0.01)).min(178. / b.height().max(0.01));
    let ort = |x: Punkt| r.rect.center() + (proj(x) - b.center().to_vec2()) * a;
    for t in teile {
        for ring in std::iter::once(&t.kontur).chain(&t.aussparungen) {
            p.add(Shape::closed_line(
                ring.iter().copied().map(ort).collect(),
                Stroke::new(1.4_f32, ui.visuals().text_color()),
            ));
        }
    }
}
pub fn editor(
    ui: &mut Ui,
    s: &mut System,
    p: &Plan,
    id: &str,
    wahl: &mut Option<String>,
    meldung: &mut String,
) {
    if let Some(original) = s
        .profile
        .iter()
        .find(|(k, g)| p.index(k).is_none() && g.ids.iter().any(|k| k == id))
        .map(|(k, _)| k.clone())
    {
        if ui
            .button(format!(
                "{original} fehlt · Gruppe als lokale Bauteile weiterführen"
            ))
            .clicked()
        {
            s.profile.remove(&original);
        }
        return;
    }
    if let Some((original, gruppe)) = s
        .profile
        .iter()
        .find(|(_, g)| g.ids.iter().any(|k| k == id))
    {
        ui.label(format!("Teilfläche von {original}"));
        if let Some(t) = s.teile.iter().find(|t| t.id == id).cloned() {
            if !t.material.is_empty()&&t.e_gpa>0.&&t.nu.is_some()&&ui.button("Kennwerte auf Flächen dieser Gruppe mit gleichem Baustoff oder ohne Werkstoff übertragen").clicked(){
                for a in &mut s.teile{
                    if gruppe.ids.contains(&a.id)&&(a.material.is_empty()||a.material==t.material){
                        a.material=t.material.clone();a.wichte=t.wichte;a.e_gpa=t.e_gpa;a.nu=t.nu;
                    }
                }
            }
            if let Some(last) = s
                .lasten
                .iter()
                .find(|l| l.id == id && l.eigengewicht)
                .cloned()
            {
                if ui
                    .button(format!(
                        "Eigengewicht {} für alle Gruppenflächen ohne Eigenlast übernehmen",
                        last.fall
                    ))
                    .clicked()
                {
                    for k in &gruppe.ids {
                        if !s
                            .lasten
                            .iter()
                            .any(|l| l.id == *k && (l.eigengewicht || l.manuelles_gewicht))
                        {
                            let mut l = last.clone();
                            l.id = k.clone();
                            s.lasten.push(l);
                        }
                    }
                }
            }
        }
        if ui.button(format!("Zur PLAN-Quelle {original}")).clicked() {
            *wahl = Some(original.clone());
        }
        return;
    }
    let Some(i) = p.index(id) else {
        if s.profile.contains_key(id)
            && ui
                .button("Gelöschte Quelle lösen, Flächen als lokale Bauteile behalten")
                .clicked()
        {
            s.profile.remove(id);
        }
        return;
    };
    let q = &p.teile[i];
    if q.fach.bim.is_none() && !s.profile.contains_key(id) {
        return;
    }
    if !s.profile.contains_key(id) {
        if ui.button("Mittelflächen aus PLAN vorbereiten").clicked() {
            s.profile.insert(id.into(), Profil::default());
        }
        return;
    }
    let mut g = s.profile[id].clone();
    let Some(t) = s.teile.iter().find(|t| t.id == id).cloned() else {
        return;
    };
    ui.separator();
    ui.strong("Ableitung der Mittelflächen · Vorschau vor Übernahme");
    ui.horizontal_wrapped(|ui| {
        ui.label("Teilung");
        ui.add(DragValue::new(&mut g.teilung).range(1..=24));
        ui.label("Max. Abweichung");
        ui.add(
            DragValue::new(&mut g.toleranz)
                .speed(0.001)
                .suffix(" m")
                .range(0.00001..=1.),
        );
        ui.label(if q.art == "Wand" {
            "Fuß ab FFB"
        } else {
            "Höhenkorrektur"
        });
        ui.add(DragValue::new(&mut g.fuss).speed(0.005).suffix(" m"));
        if q.art == "Wand" && q.fach.bim.as_ref().is_none_or(|v| v["head"].is_null()) {
            ui.label("Kopfversatz");
            ui.add(DragValue::new(&mut g.kopf).speed(0.005).suffix(" m"));
            let mut an = g.ende.is_some();
            if ui.checkbox(&mut an, "Endhöhe vorgeben").changed() {
                g.ende = an.then_some(q.hoehe);
            }
            if let Some(h) = &mut g.ende {
                ui.add(DragValue::new(h).speed(0.01).suffix(" m"));
            }
            if let Some(eb) = p.geschosse.get(q.geschoss) {
                if ui.button("Fuß und Anfangshöhe an Plattenmitten").clicked() {
                    g.fuss = eb.mitte - eb.ffb;
                    g.kopf = eb.oben - eb.ffb - q.hoehe;
                }
            }
        }
    });
    let gebunden = q.art == "Wand" && q.fach.bim.as_ref().is_some_and(|v| !v["head"].is_null());
    if gebunden {
        if let Some(eb) = p.geschosse.get(q.geschoss) {
            if ui.button("Nur Wandfuß an Plattenmitte").clicked() {
                g.fuss = eb.mitte - eb.ffb;
            }
        }
        let dach = Dach::lesen(p, q);
        match &dach {
            Ok(d) => {
                ui.label(d.text());
            }
            Err(e) => {
                ui.label(e);
            }
        }
        if !g.ids.is_empty() && g.stand != quelle(p, id) {
            ui.strong("Geänderter Dach- oder Wandbezug · alte Flächen mit Vorschau abgleichen.");
        }
        let mut manuell = !g.hoehen.is_empty();
        if ui
            .checkbox(
                &mut manuell,
                "Eigenes Kopfprofil · Station 0 bis 1 und Höhe über FFB in m",
            )
            .changed()
        {
            g.hoehen = if manuell {
                vec![[0., 0.], [1., 0.]]
            } else {
                vec![]
            };
            g.ziel.clear();
            g.ende = None;
            g.kopf = 0.;
        }
        if manuell {
            let mut weg = None;
            let mut neu = None;
            let n = g.hoehen.len();
            for (i, k) in g.hoehen.iter_mut().enumerate() {
                ui.push_id(("station", i), |ui| {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_enabled(
                            i > 0 && i + 1 < n,
                            DragValue::new(&mut k[0]).speed(0.001).range(0.0..=1.),
                        );
                        ui.add(DragValue::new(&mut k[1]).speed(0.005).suffix(" m"));
                        if i + 1 < n && n < 256 && ui.button("Danach einfügen").clicked() {
                            neu = Some(i);
                        }
                        if i > 0 && i + 1 < n && ui.button("Entfernen").clicked() {
                            weg = Some(i);
                        }
                    })
                });
            }
            if let Some(i) = weg {
                g.hoehen.remove(i);
            } else if let Some(i) = neu {
                g.hoehen.insert(
                    i + 1,
                    std::array::from_fn(|j| (g.hoehen[i][j] + g.hoehen[i + 1][j]) / 2.),
                );
            }
            ui.label("Manuelle Ersatzgeometrie · Anschluss und Öffnungen separat prüfen.");
        } else if let Ok(d) = dach {
            if g.kopf != 0. || g.ende.is_some() {
                if ui
                    .button("Frühere Höhenkorrektur entfernen und PLAN-Dach verwenden")
                    .clicked()
                {
                    g.kopf = 0.;
                    g.ende = None;
                }
            }
            if d.gap == 0. && g.kopf == 0. {
                ui.label("Optional starr an die Dachmittelfläche koppeln. Einspannung und übrige Dachflächen fachlich prüfen.");
                eframe::egui::ComboBox::from_id_salt(("dachziel", id))
                    .selected_text(if g.ziel.is_empty() {
                        "Nur Geometrie"
                    } else {
                        &g.ziel
                    })
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut g.ziel, String::new(), "Nur Geometrie");
                        for a in &s.teile {
                            if a.id != id
                                && a.rolle == Rolle::Tragend
                                && a.flaeche
                                && !g.ids.contains(&a.id)
                            {
                                ui.selectable_value(&mut g.ziel, a.id.clone(), &a.id);
                            }
                        }
                    });
                match d.schale(&t.geschoss) {
                    Ok(k) if !s.teile.iter().any(|a| a.id == k.id) => {
                        if ui
                            .button(format!(
                                "{} als lokale Dachseite anlegen und starr anbinden",
                                k.id
                            ))
                            .clicked()
                        {
                            g.ziel = k.id.clone();
                            s.teile.push(k);
                        }
                    }
                    Err(e) => {
                        ui.label(e);
                    }
                    _ => {}
                }
            } else {
                ui.label("Kein automatischer Kraftschluss bei Abstand oder Kopfkorrektur.");
                if !g.ziel.is_empty() && ui.button("Dachkopplung lösen").clicked() {
                    g.ziel.clear();
                }
            }
        }
    }
    s.profile.insert(id.into(), g.clone());
    if g.ids.is_empty() && ui.button("Vorschau schließen").clicked() {
        s.profile.remove(id);
        return;
    }
    match g.bauen(p, &t) {
        Err(e) => {
            ui.label(e);
        }
        Ok((teile, max)) => {
            bild(ui, &teile);
            if gebunden {
                let band = |v: &[&Körper]| {
                    let mut z: Vec<_> = v
                        .iter()
                        .flat_map(|k| {
                            k.kontur
                                .iter()
                                .map(|a| a[2] + k.versatz.unwrap_or_default()[2])
                        })
                        .collect();
                    z.sort_by(f64::total_cmp);
                    z.last().copied()
                };
                if let Some(z) = band(&teile.iter().collect::<Vec<_>>()) {
                    ui.label(format!("Höchste Kote der Vorschau {z:.5} m"));
                    if let Some(alt) = band(
                        &s.teile
                            .iter()
                            .filter(|k| g.ids.contains(&k.id))
                            .collect::<Vec<_>>(),
                    ) {
                        ui.label(format!(
                            "Bisher {alt:.5} m · Δ Maximum {:+.2} mm",
                            (z - alt) * 1000.
                        ));
                    }
                }
                if let Ok(d) = Dach::lesen(p, q) {
                    let mut werte: Vec<_> = teile
                        .iter()
                        .flat_map(|k| k.kontur.iter().copied())
                        .filter(|a| (a[2] - d.uk(*a) + d.gap).abs() < 1e-7)
                        .collect();
                    werte.sort_by(|a, b| a[2].total_cmp(&b[2]));
                    if let (Some(a), Some(b)) = (werte.first(), werte.last()) {
                        ui.label(format!("PLAN-Kopfkoten {:.5} bis {:.5} m", a[2], b[2]));
                    }
                }
            }
            ui.label(format!("{} Flächen · größte Stichprobe an Kantenmitte oder Dicke {:.3} mm · Material und Anschlüsse prüfen",teile.len(),max*1000.));
            match konflikte(p, s, id, &teile.iter().collect::<Vec<_>>()) {
                Ok(v) if !v.is_empty() => {
                    ui.label(format!("Mögliche Doppelplatte {v:?}. Unter Bauteile den Bestand abgrenzen oder als ersetzt zuordnen."));
                }
                Err(e) => {
                    ui.label(e);
                }
                _ => {}
            }
            ui.collapsing("Neue Geometrie und Dicken in m", |ui| {
                for k in &teile {
                    ui.label(format!("{} · {:.5} · {:.4?}", k.id, k.b, k.kontur));
                }
            });
            if max > g.toleranz {
                ui.label("Abweichung zu groß. Teilung erhöhen.");
            } else if ui
                .button(if g.ids.is_empty() {
                    "Als bearbeitbare Ersatzflächen anlegen"
                } else {
                    "Alle bisherigen Teilflächen samt Korrekturen durch Vorschau ersetzen"
                })
                .clicked()
            {
                *meldung = einsetzen(s, p, id, g.clone(), teile)
                    .err()
                    .unwrap_or_default();
                return;
            }
        }
    }
    if g.ids.is_empty() {
        return;
    }
    if g.ids.iter().any(|k| p.index(k).is_some()) {
        ui.label("Teilflächenkennung kollidiert mit PLAN. Zuordnung prüfen.");
        return;
    }
    if g.stand != quelle(p, id)
        && g.ziel.is_empty()
        && g.key() == g.parameter
        && ui
            .button("Bestehende Teilflächen nach manuellem Quellenvergleich behalten")
            .clicked()
    {
        g.stand = quelle(p, id);
        s.profile.insert(id.into(), g.clone());
    }
    ui.collapsing("Übernommene Flächen bearbeiten", |ui| {
        for k in &g.ids {
            if ui.button(k).clicked() {
                *wahl = Some(k.clone());
            }
        }
    });
    if q.art == "Decke" {
        if let Some(eb) = p.geschosse.get(q.geschoss) {
            if let Some(b) = s.teile.iter_mut().find(|b| b.id == eb.platte) {
                ui.label(format!("Geschossplatte {} · {:?}. Bei Teilersatz zuerst die verbleibende Kontur bearbeiten.",b.id,b.rolle));
                if b.rolle != Rolle::Ersetzt
                    && ui
                        .button("Gesamte Geschossplatte durch Profilgruppe ersetzen")
                        .clicked()
                {
                    b.rolle = Rolle::Ersetzt;
                    b.ersatz = g.ids[0].clone();
                    b.gesperrt = true;
                    b.offen =
                        "Vollständigen Ersatz einschließlich Treppenöffnungen und Lasten prüfen"
                            .into();
                }
            }
        }
    }
    let geschwister: Vec<_> = s
        .teile
        .iter()
        .filter(|k| g.ids.contains(&k.id))
        .cloned()
        .collect();
    if geschwister.len() == g.ids.len() {
        ui.collapsing("Aktuelle Teilflächen", |ui| bild(ui, &geschwister));
    }
    if ui
        .button("Ersatzflächen entfernen und PLAN-Original wiederherstellen")
        .clicked()
    {
        if s.lasten
            .iter()
            .any(|l| g.ids.contains(&l.id) || g.ids.contains(&l.quelle))
            || s.arme
                .iter()
                .any(|a| g.ids.contains(&a.id) || g.ids.contains(&a.ziel))
        {
            *meldung = "Zuerst Lasten und Anschlüsse der Ersatzflächen lösen".into();
            return;
        }
        s.teile.retain(|t| !g.ids.contains(&t.id));
        if let Some(t) = s.teile.iter_mut().find(|t| t.id == id) {
            *t = System::quelle(p).teile[i].clone();
        }
        s.profile.remove(id);
    }
}

#[cfg(test)]
pub fn profilfall(p: &Plan) {
    use crate::{
        entwurf,
        system::{Lager, Last},
    };
    let mut s = System::quelle(p);
    s.regeln(p);
    let id = "lokal/STRUCT-TEST/decke/9";
    let j = p.index(id).unwrap();
    let mut g = Profil::default();
    let wand = &s.teile[p.index("item/1").unwrap()];
    let (_, grob) = g.bauen(p, wand).unwrap();
    g.teilung = 6;
    let (wandteile, fein) = g.bauen(p, wand).unwrap();
    assert!(fein < grob && wandteile.len() == 12);
    assert!(wandteile[0].b < wandteile.last().unwrap().b);
    let t = s.teile[j].clone();
    let (teile, _) = g.bauen(p, &t).unwrap();
    assert_eq!(teile[0].aussparungen.len(), 1);
    let mut raw = p.teile[j].fach.bim.clone().unwrap();
    raw["typ"]["schichten"][0]["rolle"] = serde_json::json!("tragschicht");
    raw["oeffnungen"] = serde_json::json!([]);
    raw["gefaelle"] = serde_json::json!([{"schicht":0,"tiefpunkt":{"x":0,"y":0},"richtung":{"x":1,"y":0},"neigung":0.01}]);
    raw["raender"] =
        serde_json::json!([{"kante":0,"schicht":1,"art":{"art":"ruecksprung","abstand":0.3}}]);
    let (schichten, delta) = g
        .decke(&t, serde_json::from_value(raw).unwrap(), 1., 0.25)
        .unwrap();
    assert!(delta < 0.01 && delta > 0.);
    let oben = schichten.last().unwrap();
    assert_eq!(oben.id, format!("{id}::L2"));
    assert!((oben.kontur[0][1] - 0.3).abs() < 1e-8);
    assert!((oben.kontur[1][2] - oben.kontur[0][2] - 0.06).abs() < 1e-8);
    let rand = teile[0].kontur.clone();
    let feld = teile[0].id.clone();
    {
        use eframe::egui::{
            CentralPanel, Context, Event, Modifiers, PointerButton, Pos2, RawInput,
        };
        let ctx = Context::default();
        crate::design::style(&ctx);
        let mut wahl = Some(id.to_owned());
        let mut meldung = String::new();
        let mut frame = |events: Vec<Event>| {
            ctx.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 720.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    CentralPanel::default()
                        .show(ctx, |ui| editor(ui, &mut s, p, id, &mut wahl, &mut meldung));
                },
            )
        };
        for name in [
            "Mittelflächen aus PLAN vorbereiten",
            "Als bearbeitbare Ersatzflächen anlegen",
        ] {
            frame(vec![]);
            let pos = frame(vec![])
                .shapes
                .iter()
                .find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == name => {
                        Some(t.pos + t.galley.size() * 0.5)
                    }
                    _ => None,
                })
                .unwrap_or_else(|| panic!("Schaltfläche fehlt · {name}"));
            frame(vec![Event::PointerMoved(pos)]);
            for pressed in [true, false] {
                frame(vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }]);
            }
        }
        assert!(meldung.is_empty(), "{meldung}");
        assert_eq!(s.teile.last().unwrap(), &teile[0]);
    }
    assert!(pruefen(&s, p).unwrap_err().contains("doppelte Platte"));
    for k in &mut s.teile {
        k.offen.clear();
        if k.id == feld {
            k.e_gpa = 30.;
            k.nu = Some(0.2);
            k.wichte = Some(25.);
        } else if k.id != id {
            k.rolle = Rolle::Nichttragend;
        }
    }
    s.lager = rand
        .into_iter()
        .map(|ort| Lager {
            ort,
            fix: [true; 6],
            ..Default::default()
        })
        .collect();
    s.lasten = vec![Last {
        fall: "G".into(),
        id: feld,
        eigengewicht: true,
        ..Default::default()
    }];
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(p);
    let mut stand = entwurf::Stand::neu(p);
    stand.system = s;
    let path = std::env::temp_dir().join(format!("profil-{}.json", Plan::neu().bezug.projekt_id));
    entwurf::speichern(&path, p, &stand).unwrap();
    let gelesen = entwurf::lesen(&path, p).unwrap();
    std::fs::remove_file(path).unwrap();
    let bericht = crate::arbeit::erneut(p, &gelesen).unwrap();
    assert!((bericht["results"][0]["reaktion"][2].as_f64().unwrap() - 147.5).abs() < 1e-6);
    assert!(!bericht["objectResults"][j]["faceIndices"]
        .as_array()
        .unwrap()
        .is_empty());
}

fn anschluss(s: &System, p: &Plan, id: &str, g: &Profil) -> R<Dach> {
    let d = Dach::lesen(p, &p.teile[p.index(id).ok_or("Dachbezug fehlt")?])?;
    if d.gap != 0. || g.kopf != 0. || !g.hoehen.is_empty() || g.kanten.is_empty() {
        return Err(format!("{id} · starre Dachbindung nur bei direktem PLAN-Kontakt ohne Spalt oder manuelle Korrektur"));
    }
    let t = s
        .teile
        .iter()
        .find(|t| t.id == g.ziel && t.rolle == Rolle::Tragend && t.flaeche && t.bogen.is_none())
        .ok_or_else(|| format!("{id} · Dachschale {} fehlt", g.ziel))?;
    if (t.b - d.dicke).abs() > 1e-7
        || ringe(t)?
            .iter()
            .flatten()
            .any(|&a| (a[2] - d.uk(a) - d.tiefe / 2.).abs() > 1e-7)
    {
        return Err(format!(
            "{id} · Dachschale {} stimmt in Dicke oder Lage nicht mit PLAN überein",
            g.ziel
        ));
    }
    for [a, b] in &g.kanten {
        if !s
            .teile
            .iter()
            .filter(|t| g.ids.contains(&t.id))
            .any(|t| t.versatz == Some([0.; 3]) && t.kontur.contains(a) && t.kontur.contains(b))
        {
            return Err(format!("{id} · Wandkopf verändert, Dachbindung neu prüfen"));
        }
    }
    Ok(d)
}
pub fn dachlinien(
    s: &System,
    p: &Plan,
    anker: &mut Vec<Punkt>,
    linien: &mut Vec<[Punkt; 2]>,
) -> R<()> {
    for (id, g) in &s.profile {
        if g.ziel.is_empty() {
            continue;
        }
        let d = anschluss(s, p, id, g)?;
        let hub = [0., 0., d.tiefe / 2.];
        let basis = anker.clone();
        for &[a, b] in &g.kanten {
            let [x, y] = [a, b].map(|v| plus(v, hub));
            linien.push([x, y]);
            anker.extend([x, y]);
            for &k in &basis {
                if crate::polygon::parameter(a, b, k).is_some() {
                    anker.push(plus(k, hub));
                }
                if crate::polygon::parameter(x, y, k).is_some() {
                    anker.push(minus(k, hub));
                }
            }
        }
        if anker.len() > 100000 {
            return Err("Zu viele Dachanschlüsse".into());
        }
    }
    Ok(())
}
pub fn dacharme(s: &System, p: &Plan, m: &mut Netz) -> R<()> {
    for (id, g) in &s.profile {
        if g.ziel.is_empty() {
            continue;
        }
        let d = anschluss(s, p, id, g)?;
        let vektor = [0., 0., d.tiefe / 2.];
        let mut verbunden = std::collections::BTreeSet::new();
        let mut knoten = std::collections::BTreeMap::new();
        for (q, _, k) in &m.schalen {
            if g.ids.contains(k) {
                for &i in q {
                    knoten.insert(i, k.clone());
                }
            }
        }
        for &[a, b] in &g.kanten {
            let mut anzahl = 0;
            for (&bezug, k) in &knoten {
                let x = m.punkte[bezug];
                if norm(minus(a, x)) > 1e-8
                    && norm(minus(b, x)) > 1e-8
                    && crate::polygon::parameter(a, b, x).is_none()
                {
                    continue;
                }
                anzahl += 1;
                if !verbunden.insert(bezug) {
                    continue;
                }
                let ziel = plus(x, vektor);
                let ende=m.punkte.iter().position(|&y|norm(minus(y,ziel))<1e-8).filter(|i|m.schalen.iter().any(|(q,_,k)|k==&g.ziel&&q.contains(i))).ok_or_else(||format!("{id} · kein passender Dachknoten bei {ziel:.5?} auf {}. Aussparungen und Netz prüfen.",g.ziel))?;
                if !m.arme.iter().any(|r| r.bezug == bezug && r.ende == ende) {
                    m.arme.push(crate::fem::Arm {
                        id: g.ziel.clone(),
                        ziel: k.clone(),
                        bezug,
                        ende,
                        vektor: minus(m.punkte[ende], x),
                    });
                }
            }
            if anzahl < s.teilung + 1 {
                return Err(format!("{id} · unterbrochene Kopfkante"));
            }
        }
    }
    Ok(())
}

#[cfg(test)]
pub fn dachfall(p: &Plan) -> System {
    use crate::{
        entwurf,
        system::{Lager, Last},
    };
    let mut s = System::quelle(p);
    for a in &mut s.teile {
        a.rolle = Rolle::Nichttragend;
        a.offen.clear();
    }
    let i = p.index("item/1").unwrap();
    let d = Dach::lesen(p, &p.teile[i]).unwrap();
    let mut g = Profil::default();
    let k = d.schale("EG").unwrap();
    g.ziel = k.id.clone();
    s.teile.push(k);
    let (teile, _) = g.bauen(p, &s.teile[i]).unwrap();
    let h = 0.25 + 0.2 + 0.25 - 0.2 * 1.0625_f64.sqrt();
    assert!((teile[0].kontur[3][2] - h).abs() < 1e-8);
    assert!((teile[0].kontur[2][2] - h - 1.5).abs() < 1e-8);
    for &ort in &teile[0].kontur[..2] {
        s.lager.push(Lager {
            ort,
            fix: [true; 6],
            ..Default::default()
        });
    }
    s.lasten.push(Last {
        fall: "Dach".into(),
        id: g.ziel.clone(),
        v: [0., 0., -2.],
        ..Default::default()
    });
    einsetzen(&mut s, p, "item/1", g, teile).unwrap();
    for a in &mut s.teile {
        a.offen.clear();
        a.material = "Test".into();
        a.e_gpa = 30.;
        a.nu = Some(0.2);
    }
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(p);
    let mut stand = entwurf::Stand::neu(p);
    stand.system = s.clone();
    let path = std::env::temp_dir().join(format!("dach-{}.json", Plan::neu().bezug.projekt_id));
    entwurf::speichern(&path, p, &stand).unwrap();
    let gelesen = entwurf::lesen(&path, p).unwrap();
    std::fs::remove_file(path).unwrap();
    let bericht = crate::arbeit::erneut(p, &gelesen).unwrap();
    assert_eq!(bericht["rigidLinks"].as_array().unwrap().len(), 3);
    assert!(
        (bericht["results"][0]["reaktion"][2].as_f64().unwrap() - 64. * 1.0625_f64.sqrt()).abs()
            < 1e-5
    );
    s
}
#[cfg(test)]
pub fn spaltfall(p: &Plan) {
    let s = System::quelle(p);
    let i = p.index("item/1").unwrap();
    let mut g = Profil::default();
    let (teile, _) = g.bauen(p, &s.teile[i]).unwrap();
    assert!((teile[0].kontur[3][2] - (0.70 - 0.2 * 1.0625_f64.sqrt() - 0.08)).abs() < 1e-8);
    g.hoehen = vec![[0., 3.], [0.4, 4.], [1., 3.5]];
    let (teile, _) = g.bauen(p, &s.teile[i]).unwrap();
    assert_eq!(teile.len(), 2);
    assert!((teile[0].kontur[2][2] - p.geschosse[0].ffb - 4.).abs() < 1e-8);
}
