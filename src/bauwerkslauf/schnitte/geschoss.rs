//! Relative Wege zweier physischer Stellen. Keine neuen Knoten, keine
//! Starrscheibe und keine Rückwirkung auf die Steifigkeit der Konstruktion.
use super::*;
use crate::fem::biegelinie::Linie as Biegung;
mod bezug;
mod sicht;
pub(super) use sicht::{eingabe, zeigen};
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Default)]
#[serde(deny_unknown_fields)]
pub struct Messort {
    pub id: String,
    pub punkt: Punkt,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq, Default)]
pub enum Richtung {
    X,
    Y,
    Z,
    #[default]
    Horizontal,
    Raum,
    Laengs,
}
impl Richtung {
    fn wert(self, d: Punkt, e: Punkt) -> f64 {
        match self {
            Self::X => d[0],
            Self::Y => d[1],
            Self::Z => d[2],
            Self::Horizontal => d[0].hypot(d[1]),
            Self::Raum => norm(d),
            Self::Laengs => dot(d, e),
        }
    }
    fn text(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
            Self::Z => "Z",
            Self::Horizontal => "Betrag XY",
            Self::Raum => "Betrag XYZ",
            Self::Laengs => "In Richtung A → B",
        }
    }
}
const GZG: [&str; 3] = ["SLS_CHAR", "SLS_FREQ", "SLS_QP"];

#[derive(Clone, Debug, Serialize, Deserialize, Default, PartialEq)]
#[serde(deny_unknown_fields, default)]
pub struct Messung {
    pub name: String,
    pub a: Messort,
    pub b: Messort,
    /// Optionaler Vergleich mit einer waagrechten realen Platte.
    pub bezugsplatte: String,
    pub richtung: Richtung,
    /// Null bedeutet keine Grenze. Falls beide gesetzt sind, zählt die engere.
    pub grenze_mm: [f64; 3],
    pub laenge_durch: [f64; 3],
    pub grundlage: String,
}

#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Daten {
    pub pair: Messung,
    pub length_m: f64,
    pub axis: Punkt,
    pub vertical: bool,
    pub endpoints: [Ort; 2],
    pub reference: Option<bezug::Geometrie>,
    pub cases: Vec<Zeile>,
    design_approved: bool,
}
#[derive(Serialize, Debug)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Zeile {
    pub case: String,
    pub family: &'static str,
    pub a_mm: Punkt,
    pub b_mm: Punkt,
    pub relative_mm: Punkt,
    pub horizontal_mm: f64,
    pub length_change_mm: f64,
    pub selected_mm: f64,
    pub limit_mm: Option<f64>,
    pub utilization: Option<f64>,
    pub relative_horizontal_mrad: Option<f64>,
    pub rotation: Option<bezug::Drehung>,
}
#[derive(Serialize, Debug, Clone, Copy)]
#[serde(tag = "source", rename_all = "camelCase")]
pub(crate) enum Ort {
    Node {
        index: usize,
    },
    Triangle {
        index: usize,
        nodes: [usize; 3],
        weights: [f64; 3],
    },
    Bar {
        index: usize,
        parameter: f64,
    },
}
impl Messort {
    pub(crate) fn finden(&self, m: &Netz) -> R<Ort> {
        let p = self.punkt;
        if self.id.is_empty() || p.iter().any(|x| !x.is_finite()) {
            return Err("Bauteil und endliche Weltkoordinaten in m angeben.".into());
        }
        let mut fund = None;
        // An einer gemeinsamen Kante sind benachbarte Dreiecke zulässig,
        // wenn sie dieselben Knoten mit denselben Gewichten verwenden.
        let mut netto: Option<BTreeMap<usize, f64>> = None;
        for (index, (q, _, id)) in m.schalen.iter().enumerate() {
            if *id != self.id {
                continue;
            }
            let [i, j, k]: [usize; 3] = q
                .as_slice()
                .try_into()
                .map_err(|_| "Messung benötigt Dreiecksschalen.")?;
            let a = m.punkte[i];
            let b = minus(m.punkte[j], a);
            let c = minus(m.punkte[k], a);
            let d = minus(p, a);
            let n = kreuz(b, c);
            let nn = dot(n, n);
            if nn <= 0. || dot(n, d).abs() > EPS * nn.sqrt() {
                continue;
            }
            let y = dot(kreuz(b, d), n) / nn;
            let x = dot(kreuz(d, c), n) / nn;
            let mut w = [1. - x - y, x, y];
            if w.iter().any(|&a| !(-1e-8..=1.00000001).contains(&a)) {
                continue;
            }
            for z in &mut w {
                if z.abs() < 1e-9 {
                    *z = 0.
                }
                *z = z.max(0.);
            }
            let sum = w.iter().sum::<f64>();
            let w = w.map(|x| x / sum);
            if norm(minus(d, plus(mal(b, w[1]), mal(c, w[2])))) > EPS {
                continue;
            }
            let nodes = [i, j, k];
            let belegt = nodes
                .into_iter()
                .zip(w)
                .filter(|(_, r)| *r > 1e-9)
                .collect::<BTreeMap<_, _>>();
            if let Some(alt) = &netto {
                if belegt.len() != alt.len()
                    || belegt
                        .iter()
                        .any(|(i, a)| alt.get(i).is_none_or(|b| (a - b).abs() > 1e-8))
                {
                    return Err("Mehrdeutige Zuordnung zu Schalenknoten.".into());
                }
                continue;
            }
            fund = Some(if belegt.len() == 1 {
                Ort::Node {
                    index: *belegt.keys().next().unwrap(),
                }
            } else {
                Ort::Triangle {
                    index,
                    nodes,
                    weights: w,
                }
            });
            netto = Some(belegt);
        }
        for (index, (i, j, _, _, id)) in m.staebe.iter().enumerate() {
            if *id != self.id {
                continue;
            }
            let a = m.punkte[*i];
            let d = minus(m.punkte[*j], a);
            let t = dot(minus(p, a), d) / dot(d, d);
            if !t.is_finite() || norm(minus(minus(p, a), mal(d, t.clamp(0., 1.)))) > EPS {
                continue;
            }
            let neu = if norm(minus(p, a)) <= EPS {
                Ort::Node { index: *i }
            } else if norm(minus(p, m.punkte[*j])) <= EPS {
                Ort::Node { index: *j }
            } else {
                if m.iteration.is_some() || m.verhalten.contains_key(&index) {
                    return Err(
                        "Bei nichtlinearen Stäben nur tatsächliche FE-Knoten messen.".into(),
                    );
                }
                Ort::Bar {
                    index,
                    parameter: t,
                }
            };
            if let Some(alt) = fund {
                if !matches!((alt,neu),(Ort::Node{index:a},Ort::Node{index:b}) if a==b) {
                    return Err("Mehrere mögliche Stabstellen oder überlagerte Bauteile.".into());
                }
            }
            fund = Some(neu);
        }
        fund.ok_or_else(||format!("{} · Punkt {:.5?} m trifft keine Materialfläche oder Stabachse dieses Teils. Öffnung, Versatz und Revision prüfen.",self.id,p))
    }
}
impl Ort {
    pub(crate) fn u(self, m: &Netz, f: &Fall, k: usize) -> R<Punkt> {
        let v=match self{
            Self::Node{index}=>f.u[index],
            Self::Triangle{nodes,weights,..}=> (0..3).fold([0.;3],|q,i|plus(q,mal(f.u[nodes[i]],weights[i]))),
            Self::Bar{index,parameter}=> Biegung::neu(m,f,k,index)
                .ok_or("Im Stabinneren wird eine eindeutige lineare Biegelinie benötigt. Echten FE-Knoten angeben.")?.u(parameter)
        };
        if v.iter().any(|x| !x.is_finite()) {
            return Err("Messweg ist nicht endlich.".into());
        }
        Ok(v)
    }
}

impl Messung {
    fn achse(&self) -> Punkt {
        minus(self.b.punkt, self.a.punkt)
    }
    fn ort(&self, m: &Netz) -> R<[Ort; 2]> {
        let a = self
            .a
            .finden(m)
            .map_err(|e| format!("{} · A · {e}", self.name))?;
        let b = self
            .b
            .finden(m)
            .map_err(|e| format!("{} · B · {e}", self.name))?;
        if norm(self.achse()) < 1e-5 {
            return Err(format!(
                "{} · Zwei verschiedene Messstellen wählen.",
                self.name
            ));
        }
        Ok([a, b])
    }
    fn grenze(&self, familie: &str) -> Option<f64> {
        let j = GZG.iter().position(|f| *f == familie)?;
        let mut v = self.grenze_mm[j];
        if self.laenge_durch[j] > 0. {
            let a = 1000. * norm(self.achse()) / self.laenge_durch[j];
            if v == 0. || a < v {
                v = a
            }
        }
        (v > 0.).then_some(v)
    }
    pub(crate) fn bild(
        &self,
        m: &Netz,
        f: Option<&Fall>,
        k: usize,
        faktor: f64,
    ) -> R<([Punkt; 2], String)> {
        let [a, b] = self.ort(m)?;
        let mut p = [self.a.punkt, self.b.punkt];
        let mut t = format!(
            "{} · Messpaar A → B · L {:.4} m",
            self.name,
            norm(self.achse())
        );
        if let Some(f) = f {
            let u = [a.u(m, f, k)?, b.u(m, f, k)?];
            for i in 0..2 {
                p[i] = plus(p[i], mal(u[i], faktor * 0.001));
            }
            t.push_str(&format!(" · Δu XYZ {:+.4?} mm", minus(u[1], u[0])));
        }
        Ok((p, t))
    }
}

pub(super) fn pruefen(wege: &[Messung], m: &Netz) -> R<()> {
    let mut ids = BTreeSet::new();
    for p in wege {
        p.ort(m)?;
        if p.grundlage.trim().is_empty() || p.grundlage.len() > 4096 {
            return Err(format!(
                "{} · Zweck der Messung und Beleg für die verwendeten Grenzen angeben.",
                p.name
            ));
        }
        if p.grenze_mm.iter().any(|a| !a.is_finite() || *a < 0.)
            || p.laenge_durch
                .iter()
                .any(|a| !a.is_finite() || (*a != 0. && *a < 1.))
        {
            return Err(format!("{} · Grenzweg in mm ab 0 und Teiler mindestens 1 eintragen. 0 bedeutet keine Vorgabe.",p.name));
        }
        if !p.bezugsplatte.is_empty() && ids.insert(p.bezugsplatte.as_str()) {
            bezug::Basis::neu(m, &p.bezugsplatte).map_err(|e| format!("{} · {e}", p.name))?;
        }
    }
    Ok(())
}

pub(super) fn auswerten(
    wege: &[Messung],
    s: &System,
    m: &Netz,
    l: &Lauf,
    stop: &AtomicBool,
) -> R<Vec<Daten>> {
    if wege.is_empty() {
        return Ok(vec![]);
    }
    if l.faelle.len() != m.faelle.len() || l.faelle.iter().any(|f| f.u.len() != m.punkte.len()) {
        return Err("Wegmessung · Knotenergebnisse unvollständig.".into());
    }
    let mut tafeln = BTreeMap::<&str, (bezug::Geometrie, Vec<bezug::Anteil>)>::new();
    let mut erg = Vec::new();
    for p in wege {
        abbrechen(stop)?;
        let ort = p.ort(m)?;
        let d = p.achse();
        let length_m = norm(d);
        let vertical = d[0].hypot(d[1]) <= EPS;
        let axis = einheit(d);
        if !p.bezugsplatte.is_empty() && !tafeln.contains_key(p.bezugsplatte.as_str()) {
            let tafel = bezug::Basis::neu(m, &p.bezugsplatte)?;
            let mut lagen = Vec::new();
            for f in &l.faelle {
                abbrechen(stop)?;
                lagen.push(tafel.fit(f)?)
            }
            tafeln.insert(&p.bezugsplatte, (tafel.geo, lagen));
        }
        let ref_bild = tafeln.get(p.bezugsplatte.as_str());
        let mut cases = Vec::with_capacity(m.faelle.len());
        for (i, f) in l.faelle.iter().enumerate() {
            let family = familie(m, s, i);
            let werte = |o: Ort| {
                o.u(m, f, i)
                    .map_err(|e| format!("{} · {} · {e}", p.name, m.faelle[i]))
            };
            let a_mm = werte(ort[0])?;
            let b_mm = werte(ort[1])?;
            let relative_mm = minus(b_mm, a_mm);
            let horizontal_mm = relative_mm[0].hypot(relative_mm[1]);
            let selected_mm = p.richtung.wert(relative_mm, axis);
            let length_change_mm = dot(relative_mm, axis);
            let limit_mm = p.grenze(family);
            let utilization = limit_mm.map(|v| selected_mm.abs() / v);
            let rotation = ref_bild.map(|(_, r)| r[i].anwenden(d, relative_mm));
            let relative_horizontal_mrad = vertical.then(|| horizontal_mm / d[2].abs());
            if [
                selected_mm,
                length_change_mm,
                norm(relative_mm),
                horizontal_mm,
            ]
            .iter()
            .any(|v| !v.is_finite())
                || limit_mm
                    .into_iter()
                    .chain(utilization)
                    .chain(relative_horizontal_mrad)
                    .any(|v| !v.is_finite())
            {
                return Err(format!(
                    "{} · Nicht endlicher Relativweg oder Grenzwert.",
                    p.name
                ));
            }
            cases.push(Zeile {
                case: m.faelle[i].clone(),
                family,
                a_mm,
                b_mm,
                relative_mm,
                horizontal_mm,
                length_change_mm,
                selected_mm,
                limit_mm,
                utilization,
                relative_horizontal_mrad,
                rotation,
            });
        }
        erg.push(Daten {
            pair: p.clone(),
            length_m,
            axis,
            vertical,
            endpoints: ort,
            reference: ref_bild.map(|(t, _)| t.clone()),
            cases,
            design_approved: false,
        });
    }
    Ok(erg)
}
