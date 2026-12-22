//! Geschlossene, achstreue Stabkörper. Die Kontur wird im lokalen y/z-System
//! aufgebaut. Nur die Darstellung von Radien wird diskretisiert.
use super::{szene::Szene, *};
use std::f64::consts::{FRAC_PI_2, TAU};
type Paar = [f64; 2];
type Ring = Vec<Paar>;
pub(super) struct Profil {
    pub name: &'static str,
    pub ringe: Vec<Ring>,
}
fn ecken(v: &[(f64, f64, f64)]) -> Ring {
    let mut out = vec![];
    for (i, &(y, z, r)) in v.iter().enumerate() {
        if r == 0. {
            out.push([y, z]);
            continue;
        }
        let richtung = |(a, b, _): (f64, f64, f64)| {
            let l = (a - y).hypot(b - z);
            [(a - y) / l, (b - z) / l]
        };
        let [a, b] = richtung(v[(i + v.len() - 1) % v.len()]);
        let [c, d] = richtung(v[(i + 1) % v.len()]);
        let o = [y + r * (a + c), z + r * (b + d)];
        // Beide Tangentialpunkte und der Bogen dazwischen. Die Richtung der
        // Schenkel berücksichtigt sowohl Außen- als auch Walzinnenradien.
        for j in 0..=12 {
            let (s, k) = (FRAC_PI_2 * j as f64 / 12.).sin_cos();
            out.push([o[0] - r * (k * c + s * a), o[1] - r * (k * d + s * b)]);
        }
    }
    out
}
fn kasten(b: f64, h: f64, r: f64) -> Ring {
    let (u, v) = (b / 2., h / 2.);
    ecken(&[(-u, -v, r), (u, -v, r), (u, v, r), (-u, v, r)])
}
fn kreis(r: f64) -> Ring {
    (0..96)
        .map(|i| {
            let (s, c) = (TAU * i as f64 / 96.).sin_cos();
            [r * c, r * s]
        })
        .collect()
}
pub(super) fn kontur(t: &Körper) -> Result<Profil, String> {
    use crate::stahlbau::Umriss;
    let (b, h) = (t.b, t.h);
    if !b.is_finite() || !h.is_finite() || b <= 0. || h <= 0. {
        return Err("Breite oder Höhe fehlt".into());
    }
    let (u, v) = (b / 2., h / 2.);
    let (name, ringe) = match (&t.stahlprofil, &t.beton_gurt, &t.kaltprofil) {
        (None, None, None) => ("Rechteck", vec![kasten(b, h, 0.)]),
        (Some(p), None, None) => {
            let (name, form) = p.umriss(b, h)?;
            let ringe = match form {
                Umriss::Voll => vec![kasten(b, h, 0.)],
                Umriss::Rund { wand } => vec![kreis(u), kreis(u - wand)],
                Umriss::Kasten {
                    wand,
                    aussen,
                    innen,
                } => vec![
                    kasten(b, h, aussen),
                    kasten(b - 2. * wand, h - 2. * wand, innen),
                ],
                Umriss::I {
                    steg,
                    gurt,
                    radius: r,
                } => {
                    let (l, j) = (steg / 2., v - gurt);
                    vec![ecken(&[
                        (-u, -v, 0.),
                        (u, -v, 0.),
                        (u, -j, 0.),
                        (l, -j, r),
                        (l, j, r),
                        (u, j, 0.),
                        (u, v, 0.),
                        (-u, v, 0.),
                        (-u, j, 0.),
                        (-l, j, r),
                        (-l, -j, r),
                        (-u, -j, 0.),
                    ])]
                }
            };
            (name, ringe)
        }
        (None, Some(p), None) => {
            let [a, ..] = p.fem(b, h)?;
            let (w, d) = (p.steg_m, p.dicke_m);
            let z = (b * d * d / 2. + w * (h - d) * (d + h) / 2.) / a;
            let l = w / 2.;
            (
                "T · mitwirkende Breite",
                vec![vec![
                    [-l, z - h],
                    [l, z - h],
                    [l, z - d],
                    [u, z - d],
                    [u, z],
                    [-u, z],
                    [-u, z - d],
                    [-l, z - d],
                ]],
            )
        }
        (None, None, Some(p)) => {
            let [y0, z0] = p.achse(b, h)?;
            let (d, l, r) = (p.t_nom_mm * 0.001, p.lippe_mm * 0.001, p.radius_mm * 0.001);
            let f = if p.gespiegelt { -1. } else { 1. };
            let o = r + d;
            let e = if l > 0. {
                vec![
                    (b, -v + l, 0.),
                    (b, -v, o),
                    (0., -v, o),
                    (0., v, o),
                    (b, v, o),
                    (b, v - l, 0.),
                    (b - d, v - l, 0.),
                    (b - d, v - d, r),
                    (d, v - d, r),
                    (d, -v + d, r),
                    (b - d, -v + d, r),
                    (b - d, -v + l, 0.),
                ]
            } else {
                vec![
                    (b, -v, 0.),
                    (0., -v, o),
                    (0., v, o),
                    (b, v, 0.),
                    (b, v - d, 0.),
                    (d, v - d, r),
                    (d, -v + d, r),
                    (b, -v + d, 0.),
                ]
            };
            let ring = ecken(&e)
                .into_iter()
                .map(|[y, z]| [f * (y - d / 2.) - y0, z - z0])
                .collect();
            (
                if l > 0. {
                    "C mit Lippen · Nennkontur"
                } else {
                    "U · Nennkontur"
                },
                vec![ring],
            )
        }
        _ => return Err("Konkurrierende Querschnitte".into()),
    };
    Ok(Profil { name, ringe })
}
impl Szene {
    pub(super) fn profil(
        &mut self,
        a: Punkt,
        b: Punkt,
        p: &Profil,
        c: Rgb,
        id: u32,
    ) -> Result<(), String> {
        let [_, y, z] = crate::stabschnitt::achsen(minus(b, a));
        let offset = |[i, j]: Paar| plus(mal(y, i), mal(z, j));
        let v = p.ringe.iter().flatten().copied().collect::<Vec<_>>();
        let mut n = 0;
        let loecher = p
            .ringe
            .iter()
            .take(p.ringe.len() - 1)
            .map(|ring| {
                n += ring.len();
                n
            })
            .collect::<Vec<_>>();
        let dreiecke = earcutr::earcut(v.as_flattened(), &loecher, 2)
            .map_err(|_| "Profilkontur nicht triangulierbar")?;
        if dreiecke.is_empty() {
            return Err("Profilkontur ohne Fläche".into());
        }
        let rand = mix(c, [30, 49, 71], 0.57);
        for x in [a, b] {
            let welt = |j| plus(x, offset(v[j]));
            for tri in dreiecke.chunks_exact(3) {
                self.flaechen
                    .push(([welt(tri[0]), welt(tri[1]), welt(tri[2])], c, id));
            }
        }
        for ring in &p.ringe {
            for i in 0..ring.len() {
                let p = offset(ring[i]);
                let q = offset(ring[(i + 1) % ring.len()]);
                let r = offset(ring[(i + ring.len() - 1) % ring.len()]);
                let e = [plus(a, p), plus(a, q), plus(b, q), plus(b, p)];
                self.vier(e, c, id);
                for (u, v) in [(0, 1), (2, 3)] {
                    self.linie(e[u], e[v], rand, id, 0.9)
                }
                // Nur scharfe Längskanten, keine Netzlinien an runden Wänden.
                if norm(minus(einheit(minus(q, p)), einheit(minus(p, r)))) > 0.4 {
                    self.linie(e[0], e[3], rand, id, 0.85);
                }
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn flaeche(r: &Ring) -> f64 {
        r.iter()
            .zip(r.iter().cycle().skip(1))
            .map(|(a, b)| a[0] * b[1] - b[0] * a[1])
            .sum::<f64>()
            .abs()
            * 0.5
    }
    #[test]
    fn profilkontur_folgt_dem_rechenquerschnitt() {
        let mut t = Körper {
            b: 0.15,
            h: 0.3,
            stahlprofil: Some(crate::stahlbau::Profil::ipe300()),
            ..Default::default()
        };
        let test = |t: &Körper| {
            let p = kontur(t).unwrap();
            let a = flaeche(&p.ringe[0]) - p.ringe.iter().skip(1).map(flaeche).sum::<f64>();
            let soll = t.stahlprofil.as_ref().unwrap().fem(t.b, t.h).unwrap()[0];
            assert!((a / soll - 1.).abs() < 0.001, "{} · {a} / {soll}", p.name);
            let mut z = Szene::default();
            z.profil([1., 2., 3.], [1., 2., 6.], &p, [5, 6, 7], 1)
                .unwrap();
            let kappe = z
                .flaechen
                .iter()
                .filter(|(p, _, _)| p.iter().all(|q| q[2] == 3.))
                .map(|([x, y, z], _, _)| norm(kreuz(minus(*y, *x), minus(*z, *x))) * 0.5)
                .sum::<f64>();
            assert!((kappe - a).abs() < 1e-10);
        };
        test(&t);
        for (f, r, i) in [("KastenWarm", 12., 6.), ("RohrKalt", 0., 0.)] {
            t.h = t.b;
            t.stahlprofil=Some(serde_json::from_value(serde_json::json!({"form":f,"steg_mm":6.,"gurt_mm":0.,"radius_mm":r,"innenradius_mm":i})).unwrap());
            test(&t);
        }
        t.stahlprofil = None;
        t.b = 0.06;
        t.h = 0.18;
        t.kaltprofil = Some(crate::kaltprofil::Profil {
            lippe_mm: 18.,
            ..Default::default()
        });
        let a = kontur(&t).unwrap();
        t.kaltprofil.as_mut().unwrap().gespiegelt = true;
        let b = kontur(&t).unwrap();
        for (v, w) in a.ringe[0].iter().zip(&b.ringe[0]) {
            assert!((v[0] + w[0]).abs() < 1e-9 && (v[1] - w[1]).abs() < 1e-9)
        }
        let soll = t.kaltprofil.as_ref().unwrap().fem(t.b, t.h).unwrap()[0];
        assert!((flaeche(&a.ringe[0]) / soll - 1.).abs() < 0.002)
    }
}
