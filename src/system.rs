//! Vom unveränderten Quellstand zum gemeinsam vernetzten, prüfbaren Fachmodell.
use crate::{
    bilanz::{Achsen, Lastwert, Rolle},
    fem::{norm, Netz, Punkt},
    plan::Plan,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
pub type R<T> = Result<T, String>;
pub fn hash<T: Serialize>(v: &T) -> String {
    format!(
        "sha256:{:x}",
        Sha256::digest(serde_json::to_vec(v).unwrap())
    )
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct System {
    pub name: String,
    pub revision: String,
    pub teile: Vec<Körper>,
    pub lager: Vec<Lager>,
    pub lasten: Vec<Last>,
    pub kombinationen: Vec<Kombination>,
    pub teilung: usize,
    pub annahmen: String,
    pub hoehen: BTreeMap<String, f64>,
    pub pruefer: String,
    pub bestaetigt: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Körper {
    pub id: String,
    pub geschoss: String,
    pub rolle: Rolle,
    pub ersatz: String,
    pub flaeche: bool,
    pub punkte: Option<[Punkt; 2]>,
    pub loecher: Vec<[Punkt; 2]>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub kontur: Vec<Punkt>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub aussparungen: Vec<Vec<Punkt>>,
    pub versatz: Option<Punkt>,
    pub b: f64,
    pub h: f64,
    pub material: String,
    pub e_gpa: f64,
    pub nu: Option<f64>,
    pub wichte: Option<f64>,
    pub gelenke: Option<[bool; 2]>,
    pub gesperrt: bool,
    pub offen: String,
    pub grund: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Lager {
    pub ort: Punkt,
    pub fix: [bool; 6],
    pub feder: [f64; 6],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Last {
    pub fall: String,
    pub id: String,
    pub v: Punkt,
    pub punkt: Option<Punkt>,
    pub lokal: bool,
    pub eigengewicht: bool,
    pub manuelles_gewicht: bool,
    pub quelle: String,
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Kombination {
    pub name: String,
    pub faktoren: BTreeMap<String, f64>,
}
pub(crate) fn minus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] - b[i])
}
pub(crate) fn plus(a: Punkt, b: Punkt) -> Punkt {
    std::array::from_fn(|i| a[i] + b[i])
}
pub(crate) fn kreuz([a, b, c]: Punkt, [x, y, z]: Punkt) -> Punkt {
    [b * z - c * y, c * x - a * z, a * y - b * x]
}
pub(crate) fn einheit(a: Punkt) -> Punkt {
    let l = norm(a);
    a.map(|x| x / l)
}
impl Körper {
    pub fn grenzen(&self) -> Option<[Punkt; 2]> {
        if self.kontur.is_empty() {
            return self.punkte;
        }
        let a = *self.kontur.first()?;
        Some([a, *self.kontur.get(1)?])
    }
    fn eckpunkte(&self) -> Vec<Punkt> {
        if self.flaeche {
            crate::polygon::ringe(self)
                .ok()
                .and_then(|v| v.into_iter().next())
                .unwrap_or_default()
        } else {
            self.punkte
                .into_iter()
                .flatten()
                .map(|q| plus(q, self.versatz.unwrap_or_default()))
                .collect()
        }
    }
}
impl System {
    pub fn quelle(p: &Plan) -> Self {
        let mut s = Self {
            name: p.name.clone(),
            revision: p.bezug.revision.clone(),
            teilung: 2,
            ..Default::default()
        };
        for t in &p.teile {
            let q = &t.fach;
            let mut k = Körper {
                id: t.token.clone(),
                geschoss: p.ebenen[t.geschoss].clone(),
                rolle: q.rolle,
                flaeche: matches!(t.art.as_str(), "Decke" | "Wand" | "Gründung" | "Kern")
                    || !q.kontur.is_empty(),
                punkte: q.linie,
                versatz: q.exzentrizitaet_m,
                b: t.dicke,
                h: t.hoehe,
                material: q.material.clone().unwrap_or_default(),
                e_gpa: q.e_gpa.unwrap_or_default(),
                nu: q.nu,
                wichte: q.wichte,
                offen: q.annahmen.join(" · "),
                grund: format!("PLAN · {}", t.art),
                ..Default::default()
            };
            if !q.kontur.is_empty() {
                k.kontur = q.kontur.clone();
                k.punkte = None;
            } else if let Some([a, b]) = q.bereich {
                let (z0, z1) = if t.art == "Wand" {
                    (a, b)
                } else {
                    ((a + b) / 2., (a + b) / 2.)
                };
                k.punkte = Some([[t.a.x, t.a.y, z0], [t.b.x, t.b.y, z1]]);
            }
            k.aussparungen = q.aussparungen.clone();
            if q.anschluss.as_deref() == Some("starr") {
                k.gelenke = Some([false; 2]);
            }
            for l in &q.lasten {
                let f = match l.betrag {
                    Lastwert::PunktKn(_) => {
                        k.offen.push_str(" Punktlastort ergänzen.");
                        continue;
                    }
                    Lastwert::LinieKnM(v) if !k.flaeche => v,
                    Lastwert::FlaecheKnM2(v) if k.flaeche => v,
                    _ => {
                        k.offen.push_str(" Lastverteilung prüfen.");
                        continue;
                    }
                };
                s.lasten.push(Last {
                    id: t.token.clone(),
                    fall: l.fall.clone(),
                    v: l.richtung.map(|x| x * f),
                    lokal: l.achsen == Achsen::Lokal,
                    manuelles_gewicht: l.eigengewicht,
                    ..Default::default()
                });
            }
            s.teile.push(k)
        }
        s
    }
    pub fn regeln(&mut self, p: &Plan) {
        for k in &mut self.teile {
            if k.gesperrt {
                continue;
            }
            if let Some(i) = p.index(&k.id) {
                let t = &p.teile[i];
                if k.rolle == Rolle::Offen {
                    match t.art.as_str() {
                        "Linie" | "Maß" | "Kreis" => {
                            k.rolle = Rolle::Nichttragend;
                            k.grund = "Zeichenhilfe ohne eigenen Lastabtrag".into()
                        }
                        "Stütze" | "Träger" | "Dachstab" | "Wand" | "Decke" | "Gründung"
                        | "Kern" => {
                            k.rolle = Rolle::Tragend;
                            k.grund = format!(
                                "{} · mögliche Tragfunktion. Alternative als nichttragend prüfen.",
                                t.art
                            )
                        }
                        _ => {}
                    }
                }
                if t.art == "Wand"
                    && t.fach.linie.is_none()
                    && t.fach.kontur.is_empty()
                    && t.fach.bereich.is_none()
                {
                    if let Some(&z) = self.hoehen.get(&k.geschoss).filter(|_| t.hoehe > 0.) {
                        k.kontur = crate::polygon::rechteck([
                            [t.a.x, t.a.y, z],
                            [t.b.x, t.b.y, z + t.hoehe],
                        ]);
                        k.punkte = None;
                        k.loecher.clear();
                        k.offen = t.fach.annahmen.join(" · ");
                        for o in p
                            .teile
                            .iter()
                            .filter(|o| o.bezug.as_ref() == Some(&t.token))
                        {
                            if let Some(h) = o.fach.bruestung_m.filter(|_| o.hoehe > 0.) {
                                k.loecher
                                    .push([[o.a.x, o.a.y, z + h], [o.b.x, o.b.y, z + h + o.hoehe]]);
                            } else {
                                k.offen.push_str(&format!(
                                    " {} · Brüstung und Höhe ergänzen",
                                    o.token
                                ));
                            }
                        }
                        k.grund=format!("PLAN-Wandachse · Unterkante {z} m · Höhe {} m. Tragfunktion und Öffnungen prüfen.",t.hoehe);
                    } else if k.punkte.is_none() {
                        k.offen = "Höhenlage der Wand und Öffnungen prüfen".into();
                    }
                }
                if matches!(t.art.as_str(), "Fenster" | "Tür")
                    && t.bezug.is_some()
                    && k.rolle == Rolle::Offen
                {
                    k.rolle = Rolle::Nichttragend;
                    k.grund = format!(
                        "Öffnung in {}. Rand und Lasten prüfen.",
                        t.bezug.as_deref().unwrap_or_default()
                    );
                }
            }
            if k.rolle == Rolle::Tragend {
                if k.gelenke.is_none() {
                    k.gelenke = Some([false; 2]);
                    k.grund
                        .push_str(" Gemeinsame Knoten für durchgehende Wirkung. Gelenke prüfen.");
                }
                if k.versatz.is_none() {
                    k.versatz = Some([0.; 3]);
                    k.grund
                        .push_str(" Zentriert vorgeschlagen. Achslage prüfen.");
                }
            }
        }
        if self.lager.is_empty() {
            let tief = self
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend)
                .flat_map(Körper::eckpunkte)
                .map(|a| a[2])
                .fold(f64::INFINITY, f64::min);
            for t in self
                .teile
                .iter()
                .filter(|t| t.rolle == Rolle::Tragend && !t.gesperrt)
            {
                let ecken = t.eckpunkte();
                if let Some(a) = ecken.first() {
                    if ecken.iter().any(|b| a[2] != b[2]) {
                        for ort in ecken {
                            if ort[2] == tief && !self.lager.iter().any(|l| l.ort == ort) {
                                self.lager.push(Lager {
                                    ort,
                                    fix: [true; 6],
                                    ..Default::default()
                                });
                            }
                        }
                    }
                }
            }
            if !self.lager.is_empty() {
                self.annahmen.push_str(
                    " Vorschlag am tiefsten Fußpunkt eingespannt. Boden und Lagerfreiheit prüfen.",
                );
            }
        }
        self.bestaetigt.clear();
    }
    pub fn stand(&self, p: &Plan) -> String {
        let mut s = self.clone();
        s.bestaetigt.clear();
        hash(&(&p.bezug, s))
    }
    pub fn faelle(&self) -> Vec<String> {
        self.lasten
            .iter()
            .map(|l| l.fall.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect()
    }
    pub fn netz(&self, p: &Plan) -> R<Netz> {
        if self.teile.len() > 25000 || self.lasten.len() > 4096 || self.lager.len() > 6000 {
            return Err("Modell überschreitet die Kapazität des lokalen Solvers.".into());
        }
        if self.name.trim().is_empty() || self.revision.trim().is_empty() {
            return Err("Projekt und Revision ergänzen.".into());
        }
        if !(1..=24).contains(&self.teilung) {
            return Err("Teilung von 1 bis 24 wählen.".into());
        }
        let mut ids = BTreeSet::new();
        for t in &self.teile {
            if t.id.trim().is_empty() || !ids.insert(t.id.as_str()) {
                return Err(format!("Fehlende oder doppelte Kennung · {}", t.id));
            }
            if t.rolle == Rolle::Offen || !t.offen.trim().is_empty() {
                return Err(format!("{} · Zuordnung oder Annahme offen", t.id));
            }
            if t.rolle == Rolle::Ersetzt
                && !self
                    .teile
                    .iter()
                    .any(|x| x.id == t.ersatz && x.rolle == Rolle::Tragend)
            {
                return Err(format!("{} · tragender Ersatz fehlt", t.id));
            }
        }
        for t in &p.teile {
            if !ids.contains(t.token.as_str()) {
                return Err(format!("{} fehlt in der Bilanz", t.token));
            }
        }
        let mut m = Netz::default();
        m.faelle = self.faelle();
        if m.faelle.is_empty() || m.faelle.iter().any(|x| x.trim().is_empty()) {
            return Err("Lastfall mit Kennung ergänzen".into());
        }
        let basis = m.faelle.clone();
        for k in &self.kombinationen {
            if k.name.trim().is_empty()
                || m.faelle.contains(&k.name)
                || k.faktoren.keys().any(|x| !basis.contains(x))
                || !k.faktoren.values().any(|v| *v != 0.)
            {
                return Err(format!(
                    "Kombination {} · Name oder Faktoren prüfen",
                    k.name
                ));
            }
            m.faelle.push(k.name.clone());
        }
        if m.faelle.len() > 32 {
            return Err("Höchstens 32 Lastfälle einschließlich Kombinationen".into());
        }
        let raum = self.teile.iter().any(|t| {
            t.rolle == Rolle::Tragend
                && t.flaeche
                && (!t.kontur.is_empty()
                    || !t.aussparungen.is_empty()
                    || t.punkte.is_some_and(|[a, b]| (0..3).all(|i| a[i] != b[i])))
        });
        let mut anker = Vec::new();
        let mut ringe = BTreeMap::new();
        let mut raster: [Vec<f64>; 3] = Default::default();
        let mut add = |q: Punkt| {
            if raum {
                anker.push(q);
                return;
            }
            for i in 0..3 {
                raster[i].push(q[i]);
            }
        };
        for l in &self.lager {
            add(l.ort)
        }
        for l in &self.lasten {
            if let Some(o) = l.punkt {
                add(o)
            }
        }
        let mut aktiv = vec![];
        for t in self.teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
            let [mut a, mut b] = t
                .grenzen()
                .ok_or_else(|| format!("{} · räumliche Geometrie fehlt", t.id))?;
            let e = t
                .versatz
                .ok_or_else(|| format!("{} · Versatz fehlt", t.id))?;
            if [a, b, e]
                .iter()
                .flatten()
                .any(|v| !v.is_finite() || v.abs() > 1e6)
            {
                return Err(format!("{} · XYZ außerhalb des Rechenbereichs", t.id));
            }
            a = plus(a, e);
            b = plus(b, e);
            if t.gelenke.is_none() || t.flaeche && t.gelenke != Some([false; 2]) {
                return Err(format!("{} · Kopplung der Freiheitsgrade prüfen", t.id));
            }
            if t.material.trim().is_empty()
                || t.e_gpa <= 0.
                || !t.nu.is_some_and(|v| (-0.99..0.5).contains(&v))
            {
                return Err(format!("{} · Material, E oder ν fehlen", t.id));
            }
            if t.b <= 0. || (!t.flaeche && t.h <= 0.) || norm(minus(a, b)) < 1e-6 {
                return Err(format!("{} · Querschnitt oder Abmessungen prüfen", t.id));
            }
            m.material
                .insert(t.id.clone(), [t.e_gpa * 1e6, t.nu.unwrap()]);
            if !t.flaeche && (!t.kontur.is_empty() || !t.aussparungen.is_empty()) {
                return Err(format!("{} · Flächenränder an Stabachse", t.id));
            }
            if raum && t.flaeche {
                let r = crate::polygon::ringe(t).map_err(|e| format!("{} · {e}", t.id))?;
                for &q in r.iter().flatten() {
                    add(q)
                }
                ringe.insert(&t.id, r);
            }
            add(a);
            add(b);
            for l in &t.loecher {
                for q in l {
                    add(plus(*q, e));
                }
            }
            aktiv.push((t, a, b));
        }
        if aktiv.is_empty() {
            return Err("Keine tragenden Körper".into());
        }
        for v in &mut raster {
            v.sort_by(f64::total_cmp);
            v.dedup_by(|a, b| (*a - *b).abs() < 1e-8);
            if v.len() > 6001 {
                return Err("Zu viele Rasterebenen".into());
            }
            let grob = v.clone();
            for ab in grob.windows(2) {
                for j in 1..self.teilung {
                    v.push(ab[0] + (ab[1] - ab[0]) * j as f64 / self.teilung as f64)
                }
            }
            v.sort_by(f64::total_cmp);
        }
        let mut anteile: BTreeMap<String, BTreeMap<usize, f64>> = BTreeMap::new();
        let mut achsen = BTreeMap::new();
        let mut belegt = BTreeSet::new();
        let mut flaechen = vec![];
        let mut anschluesse = vec![];
        if raum {
            for (id, r) in &ringe {
                for rand in r {
                    for (&a, &b) in rand.iter().zip(rand.iter().cycle().skip(1)) {
                        anschluesse.push((*id, a, b));
                    }
                }
            }
            for &(t, a, b) in &aktiv {
                if !t.flaeche {
                    anschluesse.push((&t.id, a, b))
                }
            }
        }
        for (t, a, b) in aktiv {
            let weights = anteile.entry(t.id.clone()).or_default();
            let d = minus(b, a);
            if t.flaeche && raum {
                let rand = crate::polygon::Rand::neu(&ringe[&t.id], &anker)
                    .map_err(|e| format!("{} · {e}", t.id))?;
                for (id, alt) in &flaechen {
                    if crate::polygon::ueberlappung(alt, &rand) {
                        return Err(format!("{} und {id} · Schalen überlappen sich", t.id));
                    }
                }
                for &(id, start, ende) in &anschluesse {
                    if id != &t.id && rand.ungeteilt(start, ende) {
                        return Err(format!("{} und {id} · Anschluss schneidet eine Zelle. Am Schnitt teilen und gemeinsame Kanten anlegen.",t.id));
                    }
                }
                achsen.insert(&t.id, rand.achsen);
                rand.einbauen(&mut m, t, self.teilung, weights, &mut belegt)
                    .map_err(|e| format!("{} · {e}", t.id))?;
                flaechen.push((&t.id, rand));
            } else if t.flaeche {
                let [u, v, w] = if d[2] == 0. {
                    [0, 1, 2]
                } else if d[1] == 0. {
                    [0, 2, 1]
                } else if d[0] == 0. {
                    [1, 2, 0]
                } else {
                    return Err(format!("{} · nur XY-, XZ- oder YZ-Rechtecke", t.id));
                };
                if d[u] == 0. || d[v] == 0. {
                    return Err(format!("{} · Fläche ohne Breite", t.id));
                }
                let ort = |x: f64, y: f64| {
                    let mut q = a;
                    q[u] = x;
                    q[v] = y;
                    q
                };
                let x = minus(ort(a[u] + 1., a[v]), a);
                let y = minus(ort(a[u], a[v] + 1.), a);
                achsen.insert(&t.id, [x, y, kreuz(x, y)]);
                let mut innen = vec![];
                for loch in &t.loecher {
                    let [l, r] = loch.map(|q| plus(q, t.versatz.unwrap()));
                    if l[w] != a[w]
                        || r[w] != a[w]
                        || [u, v].iter().any(|&i| {
                            l[i] == r[i]
                                || l[i].min(r[i]) < a[i].min(b[i])
                                || l[i].max(r[i]) > a[i].max(b[i])
                        })
                    {
                        return Err(format!("{} · Öffnungsrand außerhalb der Fläche", t.id));
                    }
                    innen.push((l, r));
                }
                let bereich = |i: usize| {
                    raster[i]
                        .iter()
                        .copied()
                        .filter(|z| *z >= a[i].min(b[i]) - 1e-9 && *z <= a[i].max(b[i]) + 1e-9)
                        .collect::<Vec<_>>()
                };
                let xs = bereich(u);
                let ys = bereich(v);
                if xs.len() * ys.len() > 30000 {
                    return Err(format!("{} · Raster zu groß", t.id));
                }
                for xx in xs.windows(2) {
                    for yy in ys.windows(2) {
                        let [x, r] = [xx[0], xx[1]];
                        let [y, s] = [yy[0], yy[1]];
                        let c = ort((x + r) / 2., (y + s) / 2.);
                        if innen.iter().any(|(l, h)| {
                            [u, v]
                                .iter()
                                .all(|&i| c[i] > l[i].min(h[i]) && c[i] < l[i].max(h[i]))
                        }) {
                            continue;
                        }
                        let ratio = (r - x) / (s - y);
                        if !(0.05..=20.).contains(&ratio) {
                            return Err(format!(
                                "{} · Seitenverhältnis {:.2} am Punkt {c:?}",
                                t.id, ratio
                            ));
                        }
                        let q = [ort(x, y), ort(r, y), ort(r, s), ort(x, s)].map(|z| m.knoten(z));
                        if !belegt.insert(q) {
                            return Err(format!("{} · doppelte Schale", t.id));
                        }
                        for k in q {
                            *weights.entry(k).or_default() += (r - x) * (s - y) / 4.;
                        }
                        m.schalen.push((q.to_vec(), t.b, t.id.clone()));
                    }
                }
            } else {
                if !t.loecher.is_empty() {
                    return Err(format!(
                        "{} · Stab mit Öffnung gesondert idealisieren",
                        t.id
                    ));
                }
                let x = einheit(d);
                let z = einheit(kreuz(
                    x,
                    kreuz(
                        if x[2].abs() > 0.95 {
                            [1., 0., 0.]
                        } else {
                            [0., 0., 1.]
                        },
                        x,
                    ),
                ));
                achsen.insert(&t.id, [x, kreuz(z, x), z]);
                let mut schnitt = vec![0., 1.];
                for j in 0..3 {
                    if d[j] != 0. {
                        schnitt.extend(
                            raster[j]
                                .iter()
                                .map(|k| (k - a[j]) / d[j])
                                .filter(|r| *r > 0. && *r < 1.),
                        );
                    }
                }
                if raum {
                    schnitt.extend(
                        anker
                            .iter()
                            .filter_map(|&p| crate::polygon::parameter(a, b, p)),
                    );
                    schnitt.sort_by(f64::total_cmp);
                    schnitt.dedup_by(|x, y| (*x - *y).abs() < 1e-8);
                    let grob = schnitt.clone();
                    for paar in grob.windows(2) {
                        for j in 1..self.teilung {
                            schnitt.push(
                                paar[0] + (paar[1] - paar[0]) * j as f64 / self.teilung as f64,
                            );
                        }
                    }
                }
                schnitt.sort_by(f64::total_cmp);
                schnitt.dedup_by(|x, y| (*x - *y).abs() < 1e-8);
                for ab in schnitt.windows(2) {
                    let [i, j] = [ab[0], ab[1]].map(|r| m.knoten(plus(a, d.map(|x| x * r))));
                    let l = norm(minus(m.punkte[i], m.punkte[j]));
                    for k in [i, j] {
                        *weights.entry(k).or_default() += l / 2.;
                    }
                    let [ga, gb] = t.gelenke.unwrap();
                    m.frei
                        .insert(m.staebe.len(), [ga && ab[0] == 0., gb && ab[1] == 1.]);
                    if !belegt.insert([i.min(j), i.max(j), usize::MAX, usize::MAX]) {
                        return Err(format!("{} · doppelter Stab", t.id));
                    }
                    m.staebe.push((i, j, t.b, t.h, t.id.clone()));
                }
            }
            if weights.is_empty() {
                return Err(format!("{} · keine Elemente übrig", t.id));
            }
            if m.punkte.len() > 6000 || m.staebe.len() + m.schalen.len() > 12000 {
                return Err("Netz zu groß · Teilung reduzieren".into());
            }
        }
        for l in &self.lager {
            let i = m.knoten(l.ort);
            if !anteile.values().any(|w| w.contains_key(&i))
                || !m.lager.insert(i)
                || l.feder
                    .iter()
                    .enumerate()
                    .any(|(j, &c)| c < 0. || c > 0. && l.fix[j])
                || !(l.fix.iter().any(|x| *x) || l.feder.iter().any(|x| *x > 0.))
            {
                return Err(format!(
                    "Lager {:?} · Anschluss, Belegung oder Steifigkeit prüfen",
                    l.ort
                ));
            }
            m.fix.insert(i, l.fix);
            m.federn.insert(i, l.feder);
        }
        if m.lager.is_empty() {
            return Err("Keine Lager definiert".into());
        }
        let mut eigen = BTreeSet::new();
        for l in &self.lasten {
            let t = self
                .teile
                .iter()
                .find(|t| t.id == l.id)
                .ok_or_else(|| format!("Last {} · {} fehlt", l.fall, l.id))?;
            let w = anteile
                .get(&l.id)
                .ok_or_else(|| format!("Last auf {} · tragenden Empfänger auswählen", l.id))?;
            let mut v = l.v;
            if !l.quelle.is_empty() && !ids.contains(l.quelle.as_str()) {
                return Err(format!("{} · unbekannte Lastquelle {}", l.fall, l.quelle));
            }
            if l.manuelles_gewicht && (!eigen.insert(&l.id) || l.eigengewicht) {
                return Err(format!("{} · doppeltes Eigengewicht", t.id));
            }
            if l.eigengewicht {
                if !eigen.insert(&l.id) || l.punkt.is_some() || l.lokal || v != [0.; 3] {
                    return Err(format!(
                        "{} · doppeltes oder widersprüchliches Eigengewicht",
                        t.id
                    ));
                }
                let gamma = t
                    .wichte
                    .filter(|x| *x > 0.)
                    .ok_or_else(|| format!("{} · Wichte fehlt", t.id))?;
                v[2] = -gamma * t.b * if t.flaeche { 1. } else { t.h };
            }
            if norm(v) == 0. {
                return Err(format!("{} · Lastbetrag fehlt", t.id));
            }
            if l.lokal {
                let basis = achsen[&l.id];
                v = std::array::from_fn(|i| (0..3).map(|j| v[j] * basis[j][i]).sum())
            }
            let punkt = l.punkt.map(|q| m.knoten(q));
            if punkt.is_some_and(|i| !w.contains_key(&i)) {
                return Err(format!("{} · Punktlast ohne Anschluss", t.id));
            }
            let fall = basis.iter().position(|k| k == &l.fall).unwrap();
            if punkt.is_none() && !t.flaeche {
                let q = m
                    .linien
                    .entry(t.id.clone())
                    .or_insert_with(|| vec![[0.; 3]; m.faelle.len()]);
                q[fall] = plus(q[fall], v);
                for (k, c) in self.kombinationen.iter().enumerate() {
                    if let Some(r) = c.faktoren.get(&l.fall) {
                        let j = k + basis.len();
                        q[j] = plus(q[j], v.map(|x| x * r));
                    }
                }
                continue;
            }
            for (&i, &a) in w {
                if punkt.is_some_and(|k| k != i) {
                    continue;
                }
                for (j, &z) in v.iter().enumerate().filter(|(_, v)| **v != 0.) {
                    let f = z * if punkt.is_some() { 1. } else { a };
                    if m.lasten.len() > 1_000_000 {
                        return Err("Zu viele Lastanteile".into());
                    }
                    m.lasten.push((i, j, f, fall));
                    for (k, c) in self.kombinationen.iter().enumerate() {
                        if let Some(r) = c.faktoren.get(&l.fall) {
                            m.lasten.push((i, j, f * r, k + basis.len()))
                        }
                    }
                }
            }
        }
        m.pruefen()?;
        Ok(m)
    }
}

impl System {
    pub fn grundriss(&self, p: &Plan, ebene: usize) -> Plan {
        use crate::plan::{Bauteil, Pt};
        let mut ansicht = Plan::lokaler_stand(p.bezug.clone());
        ansicht.ebenen.clear();
        for t in &self.teile {
            let Some([a, b]) = t.grenzen() else { continue };
            let name = if t.geschoss.is_empty() {
                "Ohne Ebene"
            } else {
                t.geschoss.as_str()
            };
            let geschoss = ansicht
                .ebenen
                .iter()
                .position(|v| v == name)
                .unwrap_or_else(|| {
                    ansicht.ebenen.push(name.into());
                    ansicht.ebenen.len() - 1
                });
            let v = t.versatz.unwrap_or_default();
            let xy = |x: Punkt| Pt {
                x: x[0] + v[0],
                y: x[1] + v[1],
            };
            ansicht.teile.push(Bauteil {
                token: t.id.clone(),
                fach: if t.flaeche {
                    let mut fach = crate::bilanz::Quelle::default();
                    if let Ok(mut r) = crate::polygon::ringe(t) {
                        fach.kontur = r.remove(0);
                        fach.aussparungen = r;
                    }
                    fach
                } else {
                    Default::default()
                },
                art: if t.flaeche {
                    if a[2] == b[2] && t.kontur.iter().all(|p| p[2] == a[2]) {
                        "Decke"
                    } else {
                        "Wand"
                    }
                } else {
                    "Träger"
                }
                .into(),
                geschoss,
                a: xy(a),
                b: xy(b),
                dicke: t.b,
                hoehe: t.h,
                bezug: None,
            });
        }
        if ansicht.ebenen.is_empty() {
            ansicht.ebenen.push("Ohne Ebene".into());
        }
        ansicht.aktiv = ebene.min(ansicht.ebenen.len() - 1);
        ansicht
    }
    pub fn fortschreiben(&self, alt: &Plan, neu: &Plan) -> Self {
        let mut s = System::quelle(neu);
        s.teilung = self.teilung;
        s.hoehen = self.hoehen.clone();
        s.lager = self.lager.clone();
        s.lasten = self.lasten.clone();
        s.kombinationen = self.kombinationen.clone();
        s.annahmen = self.annahmen.clone();
        for k in &self.teile {
            match (alt.index(&k.id), neu.index(&k.id)) {
                (Some(i), Some(j)) if alt.teile[i] == neu.teile[j] => s.teile[j] = k.clone(),
                (Some(_), Some(j)) => {
                    if k.gesperrt {
                        s.teile[j] = k.clone();
                    }
                    s.teile[j].offen.push_str(
                        " Geänderte Quelle · Geometrie, Lasten und Anschluss abgleichen.",
                    );
                }
                (None, None) => s.teile.push(k.clone()),
                (None, Some(j)) => s.teile[j].offen.push_str(" Kennung vorher lokal vergeben."),
                _ => {}
            }
        }
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{entwurf, fem};
    fn teil(id: &str, a: Punkt, b: Punkt, flaeche: bool) -> Körper {
        Körper {
            id: id.into(),
            rolle: Rolle::Tragend,
            punkte: Some([a, b]),
            versatz: Some([0.; 3]),
            gelenke: Some([false; 2]),
            b: 0.2,
            h: 0.3,
            flaeche,
            material: "Test".into(),
            e_gpa: 28.,
            nu: Some(0.23),
            ..Default::default()
        }
    }
    #[test]
    fn geneigter_fluegel_mit_oeffnung() {
        let drehen = |[x, y, z]: Punkt| {
            [
                0.8 * x - 0.48 * y + 0.36 * z,
                0.6 * x + 0.64 * y - 0.48 * z,
                0.6 * y + 0.8 * z,
            ]
        };
        let mut referenz: Option<Vec<Punkt>> = None;
        for rotiert in [false, true] {
            let ort = |p| if rotiert { drehen(p) } else { p };
            let mut p = Plan::neu();
            for (id, art, rand, loch) in [
                (
                    "D",
                    "Decke",
                    vec![
                        [0., 0., 3.],
                        [6., 0., 3.],
                        [6., 2., 3.],
                        [4., 2., 3.],
                        [4., 4., 3.],
                        [0., 4., 3.],
                    ],
                    vec![vec![[1., 1., 3.], [2., 1., 3.], [2., 2., 3.], [1., 2., 3.]]],
                ),
                (
                    "W",
                    "Wand",
                    vec![
                        [0., 0., 0.],
                        [6., 0., 0.],
                        [6., 0., 3.],
                        [3., 0., 3.],
                        [0., 0., 3.],
                    ],
                    vec![],
                ),
            ] {
                let fach = crate::bilanz::Quelle {
                    kontur: rand.into_iter().map(ort).collect(),
                    aussparungen: loch
                        .into_iter()
                        .map(|v| v.into_iter().map(ort).collect())
                        .collect(),
                    material: Some("Test".into()),
                    e_gpa: Some(30.),
                    nu: Some(0.2),
                    ..Default::default()
                };
                p.teile.push(crate::plan::Bauteil {
                    token: id.into(),
                    art: art.into(),
                    geschoss: 0,
                    fach,
                    a: Default::default(),
                    b: Default::default(),
                    dicke: 0.25,
                    hoehe: 0.,
                    bezug: None,
                });
            }
            let mut s = System::quelle(&p);
            s.regeln(&p);
            s.lager = [[0., 0., 0.], [6., 0., 0.]]
                .map(|a| Lager {
                    ort: ort(a),
                    fix: [true; 6],
                    ..Default::default()
                })
                .to_vec();
            s.lasten.push(Last {
                fall: "Q".into(),
                id: "D".into(),
                v: [0., 0., -3.],
                lokal: true,
                ..Default::default()
            });
            let m = s.netz(&p).unwrap();
            let ids = |id: &str| {
                m.schalen
                    .iter()
                    .filter(|q| q.2 == id)
                    .flat_map(|q| q.0.iter().copied())
                    .collect::<BTreeSet<_>>()
            };
            assert_eq!(ids("W").intersection(&ids("D")).count(), 5);
            let l = fem::rechnen(&m, false).unwrap();
            let f = &l.faelle[0];
            for (i, w) in ort([0., 0., 57.]).iter().enumerate() {
                assert!((f.reaktion[i] - w).abs() < 1e-5);
            }
            if let Some(ref u) = referenz {
                for (a, b) in f.u.iter().zip(u) {
                    assert!(norm(minus(*a, drehen(*b))) < 1e-4);
                }
            } else {
                referenz = Some(f.u.clone());
            }
            let rand = crate::polygon::Rand::neu(&crate::polygon::ringe(&s.teile[0]).unwrap(), &[])
                .unwrap();
            assert!(rand.ungeteilt(ort([0., 0.5, 3.]), ort([6., 0.5, 3.])));
            assert!(crate::polygon::ueberlappung(&rand, &rand));
            s.teile[0].kontur[2][2] += 0.3;
            assert!(s.netz(&p).is_err());
        }
    }
    #[test]
    fn gebaeude_und_datei() {
        let p = Plan::neu();
        let mut s = System {
            name: "Eigenes Haus".into(),
            revision: "A".into(),
            teilung: 1,
            ..Default::default()
        };
        for (i, [x, y]) in [[0., 0.], [6., 0.], [6., 4.], [0., 4.]]
            .into_iter()
            .enumerate()
        {
            s.teile
                .push(teil(&format!("S{i}"), [x, y, 0.], [x, y, 3.], false));
            s.lager.push(Lager {
                ort: [x, y, 0.],
                fix: [true; 6],
                ..Default::default()
            });
        }
        let mut d = teil("D", [0., 0., 3.], [6., 4., 3.], true);
        d.loecher.push([[2., 1., 3.], [4., 3., 3.]]);
        s.teile.push(d);
        s.teile.push(teil("W", [0., 0., 0.], [0., 4., 3.], true));
        s.lasten.push(Last {
            fall: "Q".into(),
            id: "D".into(),
            v: [0., 0., -3.],
            ..Default::default()
        });
        s.kombinationen.push(Kombination {
            name: "K".into(),
            faktoren: BTreeMap::from([("Q".into(), 1.5)]),
        });
        let m = s.netz(&p).unwrap();
        assert_eq!(m.schalen.iter().filter(|v| v.2 == "D").count(), 8);
        let l = fem::rechnen(&m, false).unwrap();
        assert!((l.faelle[0].reaktion[2] - 60.).abs() < 1e-6);
        assert!((l.faelle[1].reaktion[2] - 90.).abs() < 1e-6);
        let mut stand = entwurf::Stand::neu(&p);
        stand.system = s;
        assert!(crate::arbeit::erneut(&p, &stand).is_err());
        stand.system.pruefer = "Softwaretest".into();
        stand.system.bestaetigt = stand.system.stand(&p);
        let path = std::env::temp_dir().join(format!("{}.json", p.bezug.projekt_id));
        entwurf::speichern(&path, &p, &stand).unwrap();
        let quelle = entwurf::lokal(&path).unwrap();
        let geladen = entwurf::lesen(&path, &quelle).unwrap();
        assert_eq!(stand, geladen);
        let bericht = crate::arbeit::erneut(&quelle, &geladen).unwrap();
        assert_eq!(bericht["memberResults"].as_array().unwrap().len(), 4);
        assert_eq!(bericht["designApproved"], false);
        std::fs::remove_file(path).unwrap();
    }
    #[test]
    fn r01_mit_linienlast() {
        let mut p = Plan::neu();
        p.name = "R-01".into();
        let mut s = System::quelle(&p);
        s.teile.push(teil("B", [0.; 3], [6., 0., 0.], false));
        s.lager.push(Lager {
            fix: [true, true, true, true, false, false],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: [6., 0., 0.],
            fix: [false, true, true, false, false, false],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "q".into(),
            id: "B".into(),
            v: [0., 0., -20.],
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let f = &l.faelle[0];
        for r in &f.lager {
            assert!((r[2] - 60.).abs() < 1e-7);
        }
        assert!((f.enden[0][10].abs() - 90.).abs() < 1e-7);
        assert!(f.enden[0][4].abs() < 1e-7);
    }
    #[test]
    fn kragarm() {
        let p = Plan::neu();
        let mut s = System {
            name: "Kontrolle".into(),
            revision: "A".into(),
            teilung: 2,
            ..Default::default()
        };
        s.teile.push(teil("Träger", [0.; 3], [3., 0., 0.], false));
        s.lager.push(Lager {
            fix: [true; 6],
            ..Default::default()
        });
        s.lasten.push(Last {
            fall: "P".into(),
            id: "Träger".into(),
            v: [0., 0., -5.],
            punkt: Some([3., 0., 0.]),
            ..Default::default()
        });
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let soll = 5000. * 27. / (3. * 28e6 * 0.2 * 0.3_f64.powi(3) / 12.);
        assert!((l.faelle[0].spitze().1 - soll).abs() < 1e-7);
    }
}
