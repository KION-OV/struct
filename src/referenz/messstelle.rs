use super::*;
use crate::{
    bauwerkslauf::schnitte::geschoss::{Messort, Ort as Messart},
    fem::{norm, Netz},
    stabschnitt,
    system::{kreuz, minus, plus},
};
type Basis = [Punkt; 3];
const EPS: f64 = 1e-7;
const WEG: &[(&str, &str)] = &[("ux", "mm"), ("uy", "mm"), ("uz", "mm")];
const KRAFT: &[(&str, &str)] = &[
    ("Fx", "kN"),
    ("Fy", "kN"),
    ("Fz", "kN"),
    ("Mx", "kNm"),
    ("My", "kNm"),
    ("Mz", "kNm"),
];
const STAB: &[(&str, &str)] = &[
    ("N", "kN"),
    ("Vy", "kN"),
    ("Vz", "kN"),
    ("Mt", "kNm"),
    ("My", "kNm"),
    ("Mz", "kNm"),
];
const MITTE: &[(&str, &str)] = &[
    ("Nx", "kN/m"),
    ("Ny", "kN/m"),
    ("Nxy", "kN/m"),
    ("Mx", "kNm/m"),
    ("My", "kNm/m"),
    ("Mxy", "kNm/m"),
    ("Qx", "kN/m"),
    ("Qy", "kN/m"),
];
const DREH: &[(&str, &str)] = &[("rx", "rad"), ("ry", "rad"), ("rz", "rad")];
impl Ort {
    pub(super) const ALLE: [Self; 13] = [
        Self::Weg,
        Self::Drehung,
        Self::Auflager,
        Self::Lagersumme,
        Self::Gesamtlast,
        Self::Gesamtreaktion,
        Self::Stab,
        Self::Faser,
        Self::Schalenmitte,
        Self::Linie,
        Self::Schnitt,
        Self::Freischnitt,
        Self::Geschosspaar,
    ];
    pub(super) fn titel(self) -> &'static str {
        match self {
            Self::Weg => "Weg am Bauteil",
            Self::Drehung => "Drehung am Knoten",
            Self::Auflager => "Einzelreaktion am Knoten",
            Self::Lagersumme => "Lagergruppe um Bezugspunkt",
            Self::Gesamtlast => "Gesamtlast um Nullpunkt",
            Self::Gesamtreaktion => "Gesamtreaktion um Nullpunkt",
            Self::Stab => "Stabschnitt lokal",
            Self::Faser => "Elastische Stabfaser",
            Self::Schalenmitte => "Schalenmitte lokal",
            Self::Linie => "Linie · Schalenfeld global",
            Self::Schnitt => "Bauwerk · Knotenbilanz",
            Self::Freischnitt => "Bauwerk · geometrische Lastgrenze",
            Self::Geschosspaar => "Relativweg B minus A",
        }
    }
    pub(super) fn groessen(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Weg | Self::Geschosspaar => WEG,
            Self::Drehung => DREH,
            Self::Stab => STAB,
            Self::Faser => &[("εx", "µm/m"), ("σx", "MPa")],
            Self::Schalenmitte => MITTE,
            _ => KRAFT,
        }
    }
    pub(super) fn stab(self) -> bool {
        matches!(self, Self::Stab | Self::Faser)
    }
    pub(super) fn teil(self) -> bool {
        self.stab() || matches!(self, Self::Weg | Self::Drehung | Self::Schalenmitte)
    }
    pub(super) fn benannt(self) -> bool {
        self.teil()
            || matches!(
                self,
                Self::Linie | Self::Schnitt | Self::Freischnitt | Self::Geschosspaar
            )
    }
    pub(super) fn punkt(self) -> bool {
        matches!(
            self,
            Self::Weg | Self::Auflager | Self::Lagersumme | Self::Schalenmitte | Self::Drehung
        )
    }
    pub(super) fn lokal(self) -> bool {
        self.stab() || self == Self::Schalenmitte
    }
}
fn endlich(x: Punkt) -> bool {
    x.iter().all(|q| q.is_finite() && q.abs() <= 1e9)
}
fn gleich(x: Punkt, y: Punkt) -> bool {
    norm(minus(x, y)) <= EPS
}
pub(super) fn mitte(m: &Netz, i: usize) -> Punkt {
    let ids = &m.schalen[i].0;
    let a = m.punkte[ids[0]];
    let d = ids
        .iter()
        .fold([0.; 3], |q, &j| plus(q, minus(m.punkte[j], a)));
    plus(a, d.map(|x| x / (ids.len() as f64)))
}
fn schnitt(m: &Netz, id: &str, p: Punkt) -> R<usize> {
    let mut treffer = m
        .schalen
        .iter()
        .enumerate()
        .filter(|(i, (_, _, v))| v == id && gleich(mitte(m, *i), p));
    let (i, _) = treffer
        .next()
        .ok_or("Schalenmittelpunkt fehlt. Elementlage nach Netzänderung prüfen.")?;
    if treffer.next().is_some() {
        return Err("Mehr als eine passende Schale.".into());
    }
    Ok(i)
}
pub(super) fn lokal(q: &Punktwert, m: &Netz, s: &System) -> R<Basis> {
    match q.ort {
        Ort::Schalenmitte => m
            .basis(
                schnitt(m, &q.name, q.punkt_m.ok_or("Mittelpunkt fehlt.")?)?,
                &q.name,
            )
            .copied()
            .ok_or_else(|| "Schalenachsen fehlen.".into()),
        Ort::Stab | Ort::Faser => {
            let t = s
                .teile
                .iter()
                .find(|t| t.id == q.name)
                .ok_or("Stab fehlt.")?;
            let [a, b] = t.punkte.ok_or("Achse fehlt.")?;
            Ok(stabschnitt::achsen(minus(b, a)))
        }
        _ => Err("Keine lokalen Achsen.".into()),
    }
}
fn wohin(m: &Netz, p: Punkt) -> R<(usize, usize)> {
    let mut x = m
        .lager
        .iter()
        .enumerate()
        .filter(|(_, i)| gleich(m.punkte[**i], p));
    let (j, &k) = x
        .next()
        .ok_or_else(|| format!("Kein Lager an {p:.7?} m."))?;
    if x.next().is_some() {
        return Err("Mehrere Lager am selben Ort.".into());
    }
    Ok((j, k))
}
fn genau<'a, T>(mut liste: impl Iterator<Item = &'a T>) -> R<&'a T> {
    let x = liste.next().ok_or("Messung oder Schnitt nicht im Lauf.")?;
    if liste.next().is_some() {
        return Err("Messung oder Schnitt mehrdeutig.".into());
    }
    Ok(x)
}

pub(super) struct Werte<'a> {
    s: &'a System,
    e: &'a Ergebnis,
    faelle: BTreeMap<&'a str, usize>,
    staebe: BTreeMap<String, R<stabschnitt::Reihe>>,
    plaetze: usize,
    punkte: BTreeMap<(String, [u64; 3]), R<Messart>>,
}
impl<'a> Werte<'a> {
    pub(super) fn neu(s: &'a System, e: &'a Ergebnis) -> Self {
        Self {
            s,
            e,
            faelle: e
                .m
                .faelle
                .iter()
                .enumerate()
                .map(|(i, k)| (k.as_str(), i))
                .collect(),
            staebe: BTreeMap::new(),
            plaetze: 0,
            punkte: BTreeMap::new(),
        }
    }
    pub(super) fn wert(&mut self, q: &Punktwert) -> R<Antwort> {
        let s = self.s;
        let m = &self.e.m;
        let k = *self
            .faelle
            .get(q.fall.as_str())
            .ok_or("Kein gleichnamiger simultaner Fall im aktuellen Lauf.")?;
        let f = &self.e.l.faelle[k];
        let o = q.ort;
        let j = o
            .groessen()
            .iter()
            .position(|&(c, u)| q.komponente == c && q.einheit == u)
            .ok_or("Komponente oder Einheit passt nicht zur Messung.")?;
        if o.benannt() != !q.name.is_empty()
            || o.punkt() != q.punkt_m.is_some()
            || o.lokal() != q.achsen.is_some()
            || (o == Ort::Lagersumme) != !q.lager_m.is_empty()
            || o.stab() != q.station_m.is_some()
            || o.stab() != q.seite.is_some()
            || (o == Ort::Faser) != q.faser_yz_m.is_some()
        {
            return Err(
                "Angaben zu Ort, Bauteil, lokalen Achsen oder Schnittseite widersprechen einander."
                    .into(),
            );
        }
        let mut p = q.punkt_m.unwrap_or_default();
        if !endlich(p) || q.lager_m.iter().any(|&a| !endlich(a)) {
            return Err("Ungültige Weltkoordinate.".into());
        }
        if let Some(b) = q.achsen {
            let c = lokal(q, m, s)?;
            if b.into_iter()
                .zip(c)
                .any(|(x, y)| !endlich(x) || !gleich(x, y))
            {
                return Err(
                    "Lokale Achsen stimmen nicht überein. Vorzeichen oder Achsenbezug prüfen."
                        .into(),
                );
            }
        }
        let mut index = 0;
        let mut member = o.teil().then(|| q.name.clone());
        let (values, location) = match o {
            Ort::Weg | Ort::Drehung => {
                let x = self
                    .punkte
                    .entry((q.name.clone(), p.map(f64::to_bits)))
                    .or_insert_with(|| {
                        Messort {
                            id: q.name.clone(),
                            punkt: p,
                        }
                        .finden(m)
                    });
                let x = x.clone()?;
                index = match x {
                    Messart::Node { index }
                    | Messart::Triangle { index, .. }
                    | Messart::Bar { index, .. } => index,
                };
                let wert = if o == Ort::Weg {
                    x.u(m, f, k)?
                } else if let Messart::Node { .. } = x {
                    f.drehung[index]
                } else {
                    return Err("Drehungen nur an tatsächlichen FE-Knoten vergleichen.".into());
                };
                (wert.to_vec(), format!("{x:?} · XYZ"))
            }
            Ort::Auflager => {
                let (i, k) = wohin(m, p)?;
                index = k;
                (f.lager[i].to_vec(), format!("K{k} · am Knoten · XYZ"))
            }
            Ort::Lagersumme => {
                let mut sum = [0.; 6];
                let mut ids = BTreeSet::new();
                for &lager in &q.lager_m {
                    let (i, k) = wohin(m, lager)?;
                    if !ids.insert(k) {
                        return Err("Lager doppelt in derselben Reaktionssumme.".into());
                    }
                    let w = f.lager[i];
                    let delta = kreuz(minus(m.punkte[k], p), [w[0], w[1], w[2]]);
                    for j in 0..3 {
                        sum[j] += w[j];
                        sum[j + 3] += w[j + 3] + delta[j]
                    }
                }
                (
                    sum.to_vec(),
                    format!("Knoten {ids:?} · bezogen auf P · XYZ"),
                )
            }
            Ort::Gesamtlast => (f.last.to_vec(), "Fx bis Mz um (0,0,0)".into()),
            Ort::Gesamtreaktion => (f.reaktion.to_vec(), "Rx bis Mz um (0,0,0)".into()),
            Ort::Stab | Ort::Faser => {
                let x = q.station_m.unwrap();
                if !x.is_finite() || x < 0. {
                    return Err("Station in m ab A erforderlich.".into());
                }
                let t = s
                    .teile
                    .iter()
                    .find(|t| t.id == q.name)
                    .ok_or("Stab fehlt.")?;
                let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
                if x > norm(minus(b, a)) + EPS {
                    return Err("Station nach B.".into());
                }
                let seite = q.seite.unwrap().wert();
                if self.plaetze > 450000 && !self.staebe.contains_key(&q.name) {
                    self.staebe.clear();
                    self.plaetze = 0;
                }
                let st = self
                    .staebe
                    .entry(q.name.clone())
                    .or_insert_with(|| {
                        let ids = m
                            .staebe
                            .iter()
                            .enumerate()
                            .filter_map(|(i, d)| (d.4 == q.name).then_some(i))
                            .collect::<Vec<_>>();
                        let r = stabschnitt::auswerten(t, m, &self.e.l, &ids)?;
                        self.plaetze += r.cases.iter().map(|f| f.samples.len()).sum::<usize>();
                        Ok(r)
                    })
                    .as_ref()
                    .map_err(Clone::clone)?;
                let a = plus(a, t.versatz.unwrap_or_default());
                let g = st.cases[k]
                    .gegenprobe(x, seite)?
                    .ok_or("Am Stabknoten Grenzwert links oder rechts wählen.")?;
                index = g.element_index;
                let achsen = lokal(q, m, s)?;
                p = plus(a, achsen[0].map(|u| u * x));
                let mut ort = format!(
                    "Stab E{index} · {:.6} m ab A · {seite} · positive-x-face",
                    g.x_m
                );
                let werte = if let Some([y, z]) = q.faser_yz_m {
                    let (werte, info) = faser(t, m, y, z, g.values)?;
                    p = plus(p, plus(achsen[1].map(|a| y * a), achsen[2].map(|a| z * a)));
                    ort.push_str(&info);
                    werte
                } else {
                    g.values.to_vec()
                };
                (werte, ort)
            }
            Ort::Schalenmitte => {
                index = schnitt(m, &q.name, p)?;
                (
                    f.mitte[index].to_vec(),
                    format!(
                        "Schale E{index} · lokaler FE-Mittelwert am Mittelpunkt · ohne Glättung"
                    ),
                )
            }
            Ort::Linie => {
                let l = genau(
                    self.e
                        .schnitte
                        .lines
                        .iter()
                        .filter(|x| x.line.name == q.name),
                )?;
                let v = genau(l.cases.iter().filter(|v| v.case == q.fall))?;
                member = Some(l.line.id.clone());
                p = l.origin_m;
                (
                    v.global.to_vec(),
                    format!("{} · globales Feldintegral um P", q.name),
                )
            }
            Ort::Schnitt | Ort::Freischnitt => {
                let l = genau(
                    self.e
                        .schnitte
                        .cuts
                        .iter()
                        .filter(|x| x.plane.name == q.name),
                )?;
                let v = genau(l.cases.iter().filter(|v| v.case == q.fall))?;
                p = l.plane.punkt;
                let x = if o == Ort::Freischnitt {
                    v.geometric
                        .as_ref()
                        .ok_or("Die geometrische Lastabgrenzung ist offen.")?
                        .internal
                } else {
                    v.internal
                };
                (x.to_vec(), format!("{} · {} um P · XYZ", q.name, o.titel()))
            }
            Ort::Geschosspaar => {
                let l = genau(
                    self.e
                        .schnitte
                        .movement_pairs
                        .iter()
                        .filter(|x| x.pair.name == q.name),
                )?;
                let v = genau(l.cases.iter().filter(|v| v.case == q.fall))?;
                member = Some(l.pair.b.id.clone());
                p = l.pair.b.punkt;
                (
                    v.relative_mm.to_vec(),
                    format!("{} · {} minus {} · XYZ", q.name, l.pair.b.id, l.pair.a.id),
                )
            }
        };
        if !endlich(p) || values.iter().any(|x| !x.is_finite()) {
            return Err("Nicht endlicher Rechenwert.".into());
        }
        Ok(Antwort {
            value: values[j],
            point_m: p,
            location,
            member,
            components: values,
            axes: q.achsen,
            index,
            fall: k,
            j,
        })
    }
}

/// Zug positiv. Aus dem Hebelarm (0,y,z) des Normalspannungsanteils am
/// positiven Schnittufer folgen My = ∫ z σx dA und Mz = −∫ y σx dA.
fn faser(
    t: &crate::system::Körper,
    m: &Netz,
    y: f64,
    z: f64,
    werte: [f64; 6],
) -> R<(Vec<f64>, String)> {
    use crate::stahlbau::Umriss;
    if t.beton_gurt.is_some()
        || t.kaltprofil.is_some()
        || t.verhalten.is_some()
        || m.iteration.is_some()
    {
        return Err("Faser nur am linearen, geraden, doppelsymmetrischen Voll- oder Profilstab mit einer elastischen Steifigkeit.".into());
    }
    let q = t.stabwerte()?;
    if m.querschnitte.get(&t.id).is_some_and(|x| *x != q)
        || t.stahlprofil.is_some() && !m.querschnitte.contains_key(&t.id)
    {
        return Err("Querschnitt stimmt nicht mit der FEM überein.".into());
    }
    let [a, iy, iz, _, _] = q;
    let (b, h, u, v) = (0.5 * t.b, 0.5 * t.h, y.abs(), z.abs());
    let tol = 1e-10;
    let voll = |b: f64, h: f64, r: f64, rand: f64| {
        u <= b + rand
            && v <= h + rand
            && (r <= 0. || (u - b + r).max(0.).hypot((v - h + r).max(0.)) <= r + rand)
    };
    let form = match &t.stahlprofil {
        Some(w) => w.umriss(t.b, t.h)?.1,
        None => Umriss::Voll,
    };
    let drin = match form {
        Umriss::Voll => voll(b, h, 0., tol),
        Umriss::Rund { wand } => {
            let r = u.hypot(v);
            r <= h + tol && r >= h - wand - tol
        }
        Umriss::Kasten {
            wand,
            aussen,
            innen,
        } => voll(b, h, aussen, tol) && !voll(b - wand, h - wand, innen, -tol),
        Umriss::I {
            steg,
            gurt,
            radius: r,
        } => {
            let (du, dv) = (u - 0.5 * steg, h - gurt - v);
            voll(b, h, 0., tol)
                && (du <= tol
                    || dv <= tol
                    || du <= r && dv <= r && (r - du).hypot(r - dv) >= r - tol)
        }
    };
    if !drin {
        return Err("Die Faser liegt außerhalb des Querschnittsmaterials.".into());
    }
    let [n, _, _, _, my, mz] = werte;
    let sp = n / a + my * z / iy - mz * y / iz; // kN/m²
    let mut aus = vec![sp / t.e_gpa, sp / 1000.];
    aus.extend(werte);
    Ok((aus,format!(" · y={y} z={z} m · A={a:.9} m² · Iy={iy:.9e} Iz={iz:.9e} m⁴ · E={} GPa · εx [µm/m], σx [MPa] aus N/A + My·z/Iy − Mz·y/Iz, danach N Vy Vz Mt My Mz · elastisch, ohne Wölbung oder freie Temperaturdehnung",t.e_gpa)))
}
