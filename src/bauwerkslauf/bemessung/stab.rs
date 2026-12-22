use super::*;
use crate::fem::{Lauf, Netz};
const EPS: f64 = 1e-8;

#[derive(Clone, Copy)]
struct Teil {
    i: usize,
    x: f64,
    l: f64,
    lo: f64,
    hi: f64,
}
impl Teil {
    fn feld(self, m: &Netz, lauf: &Lauf, k: usize) -> R<Linie> {
        Linie::neu(m, &lauf.faelle[k], k, self.i)
            .map(|w| w.bereich((self.lo - self.x) / self.l, (self.hi - self.x) / self.l))
            .ok_or_else(|| {
                format!(
                    "{} · Element {} · Schnittgrößen, Lastmodell und Biegelinie nicht konsistent.",
                    m.faelle[k], self.i
                )
            })
    }
    fn stelle(self, t: f64) -> f64 {
        self.lo + t * (self.hi - self.lo)
    }
    fn probe(self, c: &stabschnitt::Fall, t: f64) -> R<stabschnitt::Probe> {
        let x = self.stelle(t);
        let side = if (x - self.x).abs() <= EPS {
            "right"
        } else if (x - self.x - self.l).abs() <= EPS {
            "left"
        } else {
            "inside"
        };
        c.gegenprobe(x, side)?
            .filter(|p| p.element_index == self.i)
            .ok_or("Knotenseite im Feld nicht eindeutig.".into())
    }
}
fn laenge(m: &Netz, i: usize) -> f64 {
    let (a, b, ..) = &m.staebe[i];
    norm(minus(m.punkte[*b], m.punkte[*a]))
}
fn sehnenteil(v: Linie, a: f64, b: f64, u0: Punkt, u1: Punkt) -> Linie {
    let w = |q: f64| plus(u0, minus(u1, u0).map(|d| q * d));
    v.relativ(w(a), w(b))
}
impl Feld {
    pub(super) fn stab(&self, s: &System, t: &Körper, e: &Ergebnis, z: &mut Zeilen) -> R<()> {
        self.stabnetz(s, t, &e.m, &e.l, z)?;
        if let Some(v) = &e.vergleich {
            let (m, l) = v
                .stabdaten()
                .ok_or("Das zweite Stabfeld ist nicht verfügbar.")?;
            if m.faelle != e.m.faelle || m.faelle.len() != l.faelle.len() {
                return Err("Kontrollnetz · Abweichende Lastfälle im Stabfeld.".into());
            }
            let mut fein = Zeilen::default();
            self.stabnetz(s, t, m, l, &mut fein)
                .map_err(|e| format!("Kontrollnetz · {e}"))?;
            if fein.axes != z.axes
                || fein.complete_cases != z.complete_cases
                || fein.rows.len() != z.rows.len()
                || fein.rows.iter().zip(&z.rows).any(|(a, b)| {
                    a.kind != b.kind
                        || a.case != b.case
                        || a.companion != b.companion
                        || a.label != b.label
                        || a.unit != b.unit
                })
            {
                return Err("Kontrollnetz · Achsen, Kombinationen oder Auswertungsarten im Stabfeld weichen ab.".into());
            }
            z.method.push("Dieselbe Messstrecke auf beiden Gesamtnetzen. Die jeweilige Extremstelle kann wechseln. Die Elementnummern des Kontrollnetzes beziehen sich auf meshStudy.refinedBars.".into());
            for r in fein.rows {
                z.fuege(r, true)?;
            }
        }
        Ok(())
    }
    fn stabnetz(&self, s: &System, t: &Körper, m: &Netz, lauf: &Lauf, z: &mut Zeilen) -> R<()> {
        let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
        let anfang = plus(a, t.versatz.ok_or("Versatz fehlt.")?);
        let n = norm(minus(b, a));
        if !self.von_m.is_finite()
            || !self.bis_m.is_finite()
            || self.von_m < 0.
            || self.bis_m > n + EPS
            || self.bis_m - self.von_m < 0.01
        {
            return Err(format!("Messstrecke ab A von 0 bis {n:.5} m wählen."));
        }
        let l = self.bis_m - self.von_m;
        if !(0. ..=l * 100.).contains(&self.vorform_mm.abs()) {
            return Err("Vorform im Feld in mm prüfen.".into());
        }
        let holz = self.art == Art::Holz;
        let spannung = matches!(self.art, Art::Holz | Art::Stahl);
        if spannung {
            if t.kaltprofil.is_some()
                || t.beton_gurt.is_some()
                || holz && (t.stahlprofil.is_some() || m.querschnitte.contains_key(&t.id))
            {
                return Err("Holz als Vollrechteck, Stahl als doppelt symmetrisches Profil mit geprüften Außenmaßen eingeben.".into());
            }
            if self
                .spannung_mpa
                .iter()
                .any(|a| !(0.01..=2000.).contains(a))
            {
                return Err("Belegte Grenzen für elastische Druck- und Zugspannung als positive Werte in MPa eingeben.".into());
            }
            z.method.push("σx = (N/A + My·z/Iy − Mz·y/Iz) / 1000 in MPa. Vorzeichen aus positiven x-Schnittufern. Beide Enden und alle inneren Extrema an vier Grenzen ±b/2, ±h/2. Bei Radien konservative Umhüllung.".into());
            z.method.push("Projektbezogene Spannungsgrenze für alle STR-Stellungen. Überlagerung mit Schub, Stabilität, Materialinteraktion und Anschlüssen im Fachnachweis erforderlich.".into());
        }
        let kdef = if holz {
            if !self.gleiches_kriechen || !(1. ..=1e6).contains(&self.endwert_n) {
                return Err("Gleiches Kriechverhalten des linearen Systems bestätigen und Endwert L/n eingeben.".into());
            }
            z.method.push("Holz · uEnde = uChar + kdef · uQP derselben Laststellung. Vorform getrennt, kein lokaler Schubzuschlag im globalen Euler-Bernoulli-Modell. EC5-Fachnachweis für Schub- und Nettoverformung ergänzen.".into());
            self.kdef
                .filter(|x| (0. ..=10.).contains(x))
                .ok_or("Belegten kdef angeben.")?
        } else {
            0.
        };
        z.axes = stabschnitt::achsen(minus(b, a));
        let dir = self.richtung.achse(z.axes);
        let laengs = z.axes[0];
        let ort = |x: f64| plus(anfang, laengs.map(|v| v * x));
        let ids: Vec<_> = m
            .staebe
            .iter()
            .enumerate()
            .filter(|(_, r)| r.4 == self.id)
            .map(|(i, _)| i)
            .collect();
        let kette = stabschnitt::auswerten(t, m, lauf, &ids)?;
        let mut teile = vec![];
        let mut x = 0.;
        for i in ids {
            let dx = laenge(m, i);
            let lo = self.von_m.max(x);
            let hi = self.bis_m.min(x + dx);
            if hi - lo > EPS {
                teile.push(Teil {
                    i,
                    x,
                    l: dx,
                    lo,
                    hi,
                });
            }
            x += dx;
        }
        let first = *teile.first().ok_or("Leeres Messfeld.")?;
        let last = *teile.last().unwrap();
        if (first.lo - self.von_m).abs() > EPS || (last.hi - self.bis_m).abs() > EPS {
            return Err("Messstrecke durch FEM-Netz nicht abgedeckt.".into());
        }
        let [area, iy, iz, _] = m
            .querschnitte
            .get(&t.id)
            .map(|&[a, y, z, _, _]| [a, y, z, 0.])
            .unwrap_or_else(|| Netz::rechteck(t.b, t.h));
        if [t.b, t.h, area, iy, iz]
            .iter()
            .any(|x| !x.is_finite() || *x <= 0.)
        {
            return Err("Unbrauchbare Querschnittswerte.".into());
        }
        z.method.push(format!("Feld ab A {:.4} bis {:.4} m · Messachse {dir:?} · A {area:.7} m² · Iy {iy:.9}, Iz {iz:.9} m⁴. Absolutweg ohne Vorform, Sehne mit vorzeichenbehafteter Parabel.",self.von_m,self.bis_m));
        for d in &m.design {
            let k = m
                .faelle
                .iter()
                .position(|f| *f == d.case)
                .ok_or("Feld · Kombinationsname fehlt.")?;
            let c = &kette.cases[k];
            let weg =
                |j| -> R<_> { Ok((first.feld(m, lauf, j)?.u(0.), last.feld(m, lauf, j)?.u(1.))) };
            let (ua, ub) = weg(k)?;
            let eintrag =
                |q: stabschnitt::Probe, u, label, unit, value: f64, limit: Option<f64>, details| {
                    Wert {
                        kind: d.kind,
                        case: d.case.clone(),
                        case_index: k,
                        companion: None,
                        label,
                        unit,
                        element: q.element_index,
                        x_m: q.x_m,
                        xyz_m: ort(q.x_m),
                        displacement_mm: u,
                        side: q.side,
                        simultaneous: q.values,
                        value,
                        limit,
                        utilization: limit.map(|g| value.abs() / g),
                        details,
                    }
                };
            if d.kind == "ULS_STR" && spannung {
                let mut a: [Option<Wert>; 2] = [None, None];
                for teil in &teile {
                    let w = teil.feld(m, lauf, k)?;
                    for y in [-0.5 * t.b, 0.5 * t.b] {
                        for z_m in [-0.5 * t.h, 0.5 * t.h] {
                            let sigma = |p: stabschnitt::Probe| {
                                (p.values[0] / area + p.values[4] * z_m / iy - p.values[5] * y / iz)
                                    * 0.001
                            };
                            // Momentenverläufe sind quadratisch. Die Mitte
                            // liefert den quadratischen Term unabhängig vom Raster.
                            let [v0, vm, v1] =
                                [teil.probe(c, 0.)?, teil.probe(c, 0.5)?, teil.probe(c, 1.)?]
                                    .map(sigma);
                            let a2 = 2. * (v1 + v0 - 2. * vm);
                            let a1 = v1 - v0 - a2;
                            let innen = if a2 != 0. { -a1 / (2. * a2) } else { -1. };
                            for u in [0., 1., innen]
                                .into_iter()
                                .filter(|x| (0. ..=1.).contains(x))
                            {
                                let q = teil.probe(c, u)?;
                                let sig = sigma(q);
                                for (j, slot) in a.iter_mut().enumerate() {
                                    if slot.as_ref().is_none_or(|v| {
                                        if j == 0 {
                                            sig < v.value
                                        } else {
                                            sig > v.value
                                        }
                                    }) {
                                        let grenze = self.spannung_mpa[usize::from(sig >= 0.)];
                                        *slot = Some(eintrag(
                                            q,
                                            w.u(u),
                                            ["σ min", "σ max"][j],
                                            "MPa",
                                            sig,
                                            Some(grenze),
                                            json!({"fibreYZm":[y,z_m],"areaM2":area,"IyM4":iy,"IzM4":iz,"stressPolynomialMPa":[v0,a1,a2],"intervalM":[teil.lo,teil.hi]}),
                                        ));
                                    }
                                }
                            }
                        }
                    }
                }
                for v in a.into_iter().flatten() {
                    z.fuege(v, false)?;
                }
                z.complete_cases += 1;
            }
            let Some(j) = GZG.iter().position(|&a| a == d.kind) else {
                continue;
            };
            let ende = holz && j == 0;
            let qp = if ende {
                crate::holzbau::korrespondierend(d, s.norm.as_ref().unwrap(), &m.design)?
                    .map(|p| {
                        m.faelle
                            .iter()
                            .position(|v| *v == p.case)
                            .ok_or("Zugehöriger Kriechfall fehlt.")
                    })
                    .transpose()?
            } else {
                None
            };
            let (qa, qb) = qp.map(weg).transpose()?.unwrap_or_default();
            let mut max: [Option<Wert>; 3] = [None, None, None];
            for teil in &teile {
                let r = (teil.lo - self.von_m) / l;
                let b = (teil.hi - self.von_m) / l;
                let w = teil.feld(m, lauf, k)?;
                let rel = sehnenteil(w, r, b, ua, ub);
                let quasi = qp
                    .map(|i| teil.feld(m, lauf, i).map(|w| sehnenteil(w, r, b, qa, qb)))
                    .transpose()?;
                let fin = quasi.map_or(rel, |g| rel.ueberlagert(g, kdef));
                for (typ, slot) in max.iter_mut().enumerate() {
                    if typ == 2 && !ende {
                        continue;
                    }
                    let form = if typ == 1 { self.vorform_mm } else { 0. };
                    let g = [w, rel, fin][typ].richtung(dir, r, b, form);
                    for t in g.innen(1).into_iter().chain([0., 1.]) {
                        let value = g.u(t)[0];
                        if slot.as_ref().is_none_or(|v| value.abs() > v.value.abs()) {
                            let q = teil.probe(c, t)?;
                            let v = r + t * (b - r);
                            let grenze = [
                                (self.absolut_mm[j] > 0.).then_some(self.absolut_mm[j]),
                                self.weg(j, l),
                                ende.then(|| l * 1000. / self.endwert_n),
                            ][typ];
                            let mut a = eintrag(
                                q,
                                w.u(t),
                                ["Absolut", "Sehne mit Vorform", "Ende ohne Vorform"][typ],
                                "mm",
                                value,
                                grenze,
                                json!({"direction":dir,"uStartMm":ua,"uEndMm":ub,"elasticChordMm":dot(rel.u(t),dir),"camberMm":4.*v*(1.-v)*form,
                            "creepMm":if typ==2{quasi.map_or(0.,|h|kdef*dot(h.u(t),dir))}else{0.}}),
                            );
                            if typ == 2 {
                                a.companion = qp.map(|i| m.faelle[i].clone());
                            }
                            *slot = Some(a);
                        }
                    }
                }
            }
            for v in max.into_iter().flatten() {
                z.fuege(v, false)?;
            }
            z.complete_cases += 1;
        }
        Ok(())
    }
}
