//! Prüfung am realen Schalenumriss einschließlich Löchern. Keine
//! Koordinatenrundung oder Verschiebung der physischen Bauteile.
use super::*;
const T: f64 = 1e-7;
fn skalar(a: Punkt, b: Punkt) -> f64 {
    (0..3).map(|j| a[j] * b[j]).sum()
}
fn nah(a: Punkt, b: Punkt) -> bool {
    norm(minus(a, b)) < T
}
#[derive(Clone)]
struct Flaeche {
    ursprung: Punkt,
    n: Punkt,
    u: Punkt,
    v: Punkt,
    ringe: Vec<Vec<Punkt>>,
}
impl Flaeche {
    fn eben(&self, p: Punkt) -> Punkt {
        let r = minus(p, self.ursprung);
        [skalar(r, self.u), skalar(r, self.v), skalar(r, self.n)]
    }
    fn neu(t: &Körper) -> R<Self> {
        let r = crate::polygon::ringe(t)?;
        let a = r[0][0];
        let laengster = |v: Vec<Punkt>| {
            v.into_iter()
                .max_by(|x, y| norm(*x).total_cmp(&norm(*y)))
                .filter(|x| norm(*x) > T)
                .map(crate::system::einheit)
        };
        let u = laengster(r[0].iter().map(|&b| minus(b, a)).collect()).ok_or("Rand zu kurz.")?;
        let n = laengster(r[0].iter().map(|&b| kreuz(u, minus(b, a))).collect())
            .ok_or("Keine eindeutige Ebene.")?;
        let mut f = Self {
            ursprung: a,
            u,
            v: kreuz(n, u),
            n,
            ringe: vec![],
        };
        let ringe = r
            .iter()
            .map(|q| q.iter().map(|&a| f.eben(a)).collect::<Vec<_>>())
            .collect::<Vec<_>>();
        if ringe.iter().flatten().any(|a| a[2].abs() > T) {
            return Err("Schale ist nicht eben.".into());
        }
        f.ringe = ringe;
        Ok(f)
    }
    fn projektion(&self, a: Punkt, max: f64) -> Option<(Punkt, f64)> {
        let q = self.eben(a);
        if q[2].abs() > max + T
            || !crate::polygon::innen_xy(&self.ringe[0], q)
            || self
                .ringe
                .iter()
                .skip(1)
                .any(|h| crate::polygon::innen_xy(h, q))
        {
            return None;
        }
        Some((minus(a, self.n.map(|x| x * q[2])), q[2].abs()))
    }
}
enum Form {
    Schale(Flaeche),
    Stab([Punkt; 2]),
    Hand,
}
struct Teil<'a> {
    t: &'a Körper,
    lo: Punkt,
    hi: Punkt,
    form: Form,
}
impl<'a> Teil<'a> {
    fn neu(t: &'a Körper, s: &System) -> Option<Self> {
        let kanten = t.eckpunkte();
        if kanten.len() < 2 {
            return None;
        }
        let form = if t.bogen.is_some() || s.profile.contains_key(&t.id) {
            Form::Hand
        } else if t.flaeche {
            Flaeche::neu(t).map(Form::Schale).unwrap_or(Form::Hand)
        } else {
            Form::Stab([kanten[0], kanten[1]])
        };
        let lo = std::array::from_fn(|j| kanten.iter().map(|a| a[j]).fold(f64::INFINITY, f64::min));
        let hi = std::array::from_fn(|j| {
            kanten
                .iter()
                .map(|a| a[j])
                .fold(f64::NEG_INFINITY, f64::max)
        });
        Some(Self { t, lo, hi, form })
    }
    fn nahe(&self, a: Punkt, d: f64) -> bool {
        (0..3).all(|j| self.lo[j] - d - T <= a[j] && self.hi[j] + d + T >= a[j])
    }
}

pub(super) struct Vorschlag {
    pub info: String,
    pub arm: Option<Anschluss>,
}
impl Vorschlag {
    pub fn key(&self) -> String {
        hash(&self.arm)
    }
}

pub(super) fn suchen(s: &System, max: f64) -> R<Vec<Vorschlag>> {
    if !(1e-6..=5.).contains(&max) {
        return Err("Suchweite für den starren Arm von 0,001 mm bis 5 m eingeben.".into());
    }
    let mut teile = s
        .teile
        .iter()
        .filter(|t| t.rolle == Rolle::Tragend)
        .filter_map(|t| Teil::neu(t, s))
        .collect::<Vec<_>>();
    teile.sort_by(|a, b| a.lo[0].total_cmp(&b.lo[0]).then(a.t.id.cmp(&b.t.id)));
    let alt = s.anker()?;
    let mut aus = vec![];
    let mut geprueft = 0usize;
    for teil in &teile {
        let Form::Stab(p) = &teil.form else { continue };
        if teil.t.gesperrt || nah(p[0], p[1]) {
            continue;
        }
        'ende: for (i, &a) in p.iter().enumerate() {
            let innen = crate::system::einheit(minus(p[1 - i], a));
            if s.lager.iter().any(|l| nah(l.ort, a))
                || s.linienlager.iter().any(|l| {
                    nah(l.a, a) || nah(l.b, a) || crate::polygon::parameter(l.a, l.b, a).is_some()
                })
                || alt.iter().flatten().any(|&b| nah(a, b))
            {
                continue;
            }
            let mut treffer = vec![];
            let mut unklar = vec![];
            let mut nahbereich = vec![];
            for q in teile.iter().take_while(|q| q.lo[0] <= a[0] + max + T) {
                geprueft += 1;
                if geprueft > 20_000_000 {
                    return Err(
                        "Sehr viele benachbarte Teile. Anschlüsse in Gruppen einzeln prüfen."
                            .into(),
                    );
                }
                if q.t.id == teil.t.id || !q.nahe(a, max) {
                    continue;
                }
                match &q.form {
                    Form::Stab([b, c]) => {
                        if nah(*b, a)
                            || nah(*c, a)
                            || crate::polygon::parameter(*b, *c, a).is_some()
                        {
                            continue 'ende;
                        }
                        if nah(*b, *c) {
                            continue;
                        }
                        let r = minus(*c, *b);
                        let z = plus(
                            *b,
                            r.map(|d| d * (skalar(minus(a, *b), r) / skalar(r, r)).clamp(0., 1.)),
                        );
                        if norm(minus(z, a)) <= max + T {
                            unklar.push(format!("Nachbarstab {}", q.t.id));
                        }
                    }
                    Form::Hand => unklar.push(format!("Sondergeometrie {}", q.t.id)),
                    Form::Schale(f) => {
                        nahbereich.push((f, q.t.id.as_str()));
                        if let Some((b, d)) = f.projektion(a, max) {
                            if d < T {
                                continue 'ende;
                            }
                            // Endet die reale Achse erst hinter der Ebene,
                            // erfasst die konforme Vernetzung den Schnitt selbst.
                            if skalar(minus(b, a), innen) > T {
                                let nenner = skalar(innen, f.n);
                                if nenner.abs() > T {
                                    let w = skalar(minus(b, a), f.n) / nenner;
                                    if w > 0.
                                        && w <= norm(minus(p[1 - i], a))
                                        && f.projektion(plus(a, innen.map(|z| w * z)), T).is_some()
                                    {
                                        continue 'ende;
                                    }
                                }
                                continue;
                            }
                            if q.t.gesperrt {
                                unklar.push(format!("geschützter Bezug {}", q.t.id));
                                continue;
                            }
                            treffer.push((q.t.id.as_str(), b, d));
                        }
                    }
                }
            }
            if treffer.is_empty() {
                continue;
            }
            let name = format!("{} · {}", teil.t.id, ["A", "B"][i]);
            let (id, b, d) = treffer[0];
            for (f, z) in nahbereich {
                if z == id {
                    continue;
                }
                let delta = minus(b, a);
                let nenner = skalar(delta, f.n);
                if nenner.abs() > 1e-12 {
                    let u = skalar(minus(f.ursprung, a), f.n) / nenner;
                    if u >= 0.
                        && u <= 1. + T
                        && f.projektion(plus(a, delta.map(|x| x * u)), T).is_some()
                    {
                        unklar.push(format!("Hebelarm trifft {z}"));
                    }
                }
            }
            if treffer.len() > 1 || !unklar.is_empty() {
                let gruende = treffer
                    .iter()
                    .map(|x| x.0.to_owned())
                    .chain(unklar)
                    .collect::<Vec<_>>()
                    .join(", ");
                aus.push(Vorschlag {
                    arm: None,
                    info: format!("{name} · Bezug einzeln prüfen ({gruende}). Kein Arm angelegt."),
                });
            } else {
                let arm = Anschluss {
                    id: teil.t.id.clone(),
                    stelle: if i == 0 { Stelle::Anfang } else { Stelle::Ende },
                    ziel: id.into(),
                    bezug: Stelle::Global(b),
                };
                aus.push(Vorschlag {
                    arm: Some(arm),
                    info: format!("{name} → {id} · {d:.4} m · Ende {a:.4?} · Bezug {b:.4?} m"),
                });
            }
        }
    }
    Ok(aus)
}
