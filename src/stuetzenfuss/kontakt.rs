//! Exakte Integration der einseitig belasteten Teilflächen einer starren Platte.
//! Gesucht sind die Verschiebung in der Mitte und beide Randverschiebungsanteile.
//! Druck hebt die Platte an. Anker in der Druckzone übernehmen keine Normalkraft.
use super::*;
type V = [f64; 3];
type M = [V; 3];

#[derive(Clone, Copy, Debug, Serialize)]
pub(super) struct Rechteck {
    pub von: Ort,
    pub bis: Ort,
}
impl Rechteck {
    fn polygon(self) -> Vec<Ort> {
        let [a, b] = self.von;
        let [c, d] = self.bis;
        vec![[a, b], [c, b], [c, d], [a, d]]
    }
    fn ohne(self, l: Self, ziel: &mut Vec<Self>) {
        let [a, b] = self.von;
        let [c, d] = self.bis;
        let [u, v] = [a.max(l.von[0]), b.max(l.von[1])];
        let [w, z] = [c.min(l.bis[0]), d.min(l.bis[1])];
        if w <= u || z <= v {
            ziel.push(self);
            return;
        }
        for (von, bis) in [
            ([a, b], [u, d]),
            ([w, b], [c, d]),
            ([u, b], [w, v]),
            ([u, z], [w, d]),
        ] {
            if bis[0] > von[0] && bis[1] > von[1] {
                ziel.push(Self { von, bis })
            }
        }
    }
}
pub(super) fn flaechen(v: &Fuss, q: &modell::Querschnitt, c: f64, mit_steg: bool) -> Vec<Rechteck> {
    // Überlappungen von beiden Flanschen und dem Steg genau einmal rechnen.
    let x = (q.b / 2. + c).min(v.b_mm / 2.);
    let y = (q.h / 2. + c).min(v.l_mm / 2.);
    let innen = (q.h / 2. - q.tf - c).max(0.);
    let steg = (q.tw / 2. + c).min(x);
    let mut r = if innen <= TOL {
        vec![Rechteck {
            von: [-x, -y],
            bis: [x, y],
        }]
    } else {
        vec![
            Rechteck {
                von: [-x, -y],
                bis: [x, -innen],
            },
            Rechteck {
                von: [-steg, -innen],
                bis: [steg, innen],
            },
            Rechteck {
                von: [-x, innen],
                bis: [x, y],
            },
        ]
    };
    if !mit_steg && innen > TOL {
        r.remove(1);
    }
    let t = v.loch_mm / 2.;
    // Ein umschreibendes Quadrat je Rundloch wird nicht als Pressfläche gezählt.
    for [u, w] in v.ankerorte() {
        let loch = Rechteck {
            von: [u - t, w - t],
            bis: [u + t, w + t],
        };
        let mut neu = vec![];
        for a in r {
            a.ohne(loch, &mut neu)
        }
        r = neu;
    }
    r
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Last {
    pub ort_mm: Ort,
    pub zug_kn: f64,
    pub quer_kn: Ort,
    pub weg_mm: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Zone {
    pub punkte_mm: Vec<Ort>,
    pub druck_mpa: Vec<f64>,
    pub flaeche_mm2: f64,
    pub kraft_kn: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Kontakt {
    pub mit_steg: bool,
    pub last_unten: [f64; 6],
    pub lager_n_mm3: f64,
    pub anker_kn_mm: f64,
    pub flaeche_mm2: f64,
    pub druckflaeche_mm2: f64,
    pub max_mpa: f64,
    pub druck_kn: f64,
    pub zug_kn: f64,
    pub mitte_mm: Option<Ort>,
    pub zugmitte_mm: Option<Ort>,
    pub ansatz_mm: V,
    pub neigung: Ort,
    pub abheben_mm: f64,
    pub iterationen: usize,
    pub rest_kn_knm: V,
    pub anker: [Last; 4],
    pub zonen: Vec<Zone>,
}
fn skalar(a: V, b: V) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn mal(m: M, x: V) -> V {
    m.map(|r| skalar(r, x))
}
fn summe(a: V, b: V, k: f64) -> V {
    std::array::from_fn(|i| a[i] + k * b[i])
}
fn betrag(a: V) -> f64 {
    a.into_iter().map(f64::abs).fold(0., f64::max)
}

fn schneiden(a: Rechteck, weg: impl Fn(Ort) -> f64) -> Vec<Ort> {
    let e = a.polygon();
    let mut p = Vec::with_capacity(5);
    for j in 0..4 {
        let x = e[j];
        let y = e[(j + 1) % 4];
        let (u, v) = (weg(x), weg(y));
        if u >= 0. {
            p.push(x)
        }
        if (u > 0. && v < 0.) || (u < 0. && v > 0.) {
            let t = u / (u - v);
            p.push([x[0] + t * (y[0] - x[0]), x[1] + t * (y[1] - x[1])]);
        }
    }
    p
}
// Exakte Momente bis zum Grad 2 über einen konvexen Polygonfächer.
// Koordinaten normiert, dA bleibt in mm². Keine Raster-, Vorzeichen- oder
// Auslöschungsfehler an der wandernden Nulllinie durch äußere Bezugspunkte.
fn momente(e: &[Ort], basis: impl Fn(Ort) -> V) -> M {
    let mut k = [[0.; 3]; 3];
    for j in 2..e.len() {
        let [u, w] = e[0];
        let [x, y] = e[j - 1];
        let [a, b] = e[j];
        let da = 0.5 * ((x - u) * (b - w) - (y - w) * (a - u)).abs();
        let p = [basis(e[0]), basis(e[j - 1]), basis(e[j])];
        let s = summe(summe(p[0], p[1], 1.), p[2], 1.);
        for i in 0..3 {
            for l in 0..3 {
                k[i][l] += da / 12. * (s[i] * s[l] + p.iter().map(|q| q[i] * q[l]).sum::<f64>());
            }
        }
    }
    k
}
fn loese(mut a: M, mut b: V) -> Option<V> {
    let norm = a.into_iter().map(betrag).fold(0., f64::max);
    if !norm.is_finite() || norm <= 0. {
        return None;
    }
    for j in 0..3 {
        let i = (j..3).max_by(|&i, &k| a[i][j].abs().total_cmp(&a[k][j].abs()))?;
        a.swap(i, j);
        b.swap(i, j);
        let d = a[j][j];
        if d.abs() < norm * 1e-12 {
            return None;
        }
        a[j] = a[j].map(|x| x / d);
        b[j] /= d;
        for i in 0..3 {
            if i == j {
                continue;
            }
            let x = a[i][j];
            a[i] = summe(a[i], a[j], -x);
            b[i] -= x * b[j];
        }
    }
    b.iter().all(|x| x.is_finite()).then_some(b)
}
pub(super) fn loesen(v: &Fuss, a: &Anker, p: &platte::Aufbau, w: &Wirkung) -> R<Kontakt> {
    let [n, vu, vv, mu, mv, mz] = w.unten(v.t_mm);
    let (u0, v0) = (v.b_mm / 2., v.l_mm / 2.);
    let basis = |[u, v]: Ort| [1., u / u0, v / v0];
    let last = [n, 1000. * mv / u0, -1000. * mu / v0];
    let kc = v.beton.ec_mpa / v.beton.tiefe_bettung_mm / 1000.;
    let kt = ES * a.as_mm2 / (a.hef_mm + v.beton.t_moertel_mm + v.t_mm) / 1000.;
    let pos = v.ankerorte();
    let mit_steg = mu
        .abs()
        .max(mv.abs())
        .max(w.oben[3].abs())
        .max(w.oben[4].abs())
        <= TOL;
    let druckteile = if mit_steg {
        &p.flaechen
    } else {
        &p.gurtflaechen
    };
    let tangent = |z: V| {
        let mut k = [[0.; 3]; 3];
        for &r in druckteile {
            let poly = schneiden(r, |x| skalar(basis(x), z));
            let m = momente(&poly, basis);
            for (row, mr) in k.iter_mut().zip(m) {
                *row = summe(*row, mr, kc)
            }
        }
        for x in pos.map(basis) {
            if skalar(x, z) <= 0. {
                for i in 0..3 {
                    k[i] = summe(k[i], x, kt * x[i])
                }
            }
        }
        k
    };
    // Druckresultierende minus Ankerzug = N. Erste Momente in u,v ergeben
    // Mv und −Mu. Das Potential ist stetig und stückweise quadratisch.
    let potential = |z: V, k: M| 0.5 * skalar(z, mal(k, z)) - skalar(last, z);
    let toleranz = 1e-9 * betrag(last).max(1.);
    let mut z = [0.; 3];
    let mut k = tangent(z);
    let mut schritte = 0;
    loop {
        let rest = summe(last, mal(k, z), -1.);
        if betrag(rest) <= toleranz {
            break;
        }
        if schritte >= 80 {
            return Err("Kontaktgleichgewicht konvergiert nicht. Ankeranordnung, Steifigkeiten und Lasten prüfen.".into());
        }
        let dz = loese(k, rest).ok_or(
            "Singuläre aktive Kontaktzone. Kippmechanismus oder unzulässige Konditionierung.",
        )?;
        let e = potential(z, k);
        let mut t = 1.;
        loop {
            let zz = summe(z, dz, t);
            let kk = tangent(zz);
            if potential(zz, kk) <= e - 0.0001 * t * skalar(rest, dz) + 1e-13 * e.abs() {
                z = zz;
                k = kk;
                break;
            }
            t *= 0.5;
            if t < 1e-9 {
                return Err("Kontaktgleichgewicht bleibt instabil.".into());
            }
        }
        schritte += 1;
    }
    if loese(k, last).is_none() || !betrag(z).is_finite() {
        return Err("Kontaktzustand nicht eindeutig.".into());
    }
    let weg = |x: Ort| skalar(basis(x), z);
    let mut zonen = vec![];
    let mut druck = [0.; 3];
    let mut max_mpa = 0_f64;
    let mut flaeche_mm2 = 0.;
    let mut druckflaeche_mm2 = 0.;
    for &r in druckteile {
        flaeche_mm2 += momente(&r.polygon(), basis)[0][0];
        let poly = schneiden(r, weg);
        let m = momente(&poly, basis);
        let d = mal(m, z).map(|x| x * kc);
        if d[0] <= 0. {
            continue;
        }
        druck = summe(druck, d, 1.);
        let druck_mpa: Vec<_> = poly
            .iter()
            .map(|&x| (weg(x) * kc * 1000.).max(0.))
            .collect();
        max_mpa = druck_mpa.iter().copied().fold(max_mpa, f64::max);
        druckflaeche_mm2 += m[0][0];
        zonen.push(Zone {
            punkte_mm: poly,
            druck_mpa,
            flaeche_mm2: m[0][0],
            kraft_kn: d[0],
        });
    }
    let ip = pos.iter().map(|[u, v]| u * u + v * v).sum::<f64>();
    let mut zug = [0.; 3];
    let anker = pos.map(|x| {
        let [u, v] = x;
        let zug_kn = (-kt * weg(x)).max(0.);
        zug = summe(zug, basis(x), zug_kn);
        Last {
            ort_mm: x,
            zug_kn,
            quer_kn: [vu / 4. - 1000. * mz * v / ip, vv / 4. + 1000. * mz * u / ip],
            weg_mm: weg(x),
        }
    });
    let mitte = |q: V| {
        if q[0] > TOL {
            Some([u0 * q[1] / q[0], v0 * q[2] / q[0]])
        } else {
            None
        }
    };
    let rest = summe(summe(druck, zug, -1.), last, -1.);
    if betrag(rest) > 2. * toleranz {
        return Err("Gleichgewicht zwischen Druckpolygon und Ankerzug ist nicht erfüllt.".into());
    }
    Ok(Kontakt {
        mit_steg,
        last_unten: w.unten(v.t_mm),
        lager_n_mm3: kc * 1000.,
        anker_kn_mm: kt,
        flaeche_mm2,
        druckflaeche_mm2,
        max_mpa,
        druck_kn: druck[0],
        zug_kn: zug[0],
        mitte_mm: mitte(druck),
        zugmitte_mm: mitte(zug),
        ansatz_mm: z,
        neigung: [z[1] / u0, z[2] / v0],
        abheben_mm: (z[1].abs() + z[2].abs() - z[0]).max(0.),
        iterationen: schritte,
        rest_kn_knm: [rest[0], -rest[2] * v0 / 1000., rest[1] * u0 / 1000.],
        anker,
        zonen,
    })
}
