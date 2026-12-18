//! Starres Rechteck auf zugfreier linearer Bettung. Koordinaten normiert auf ±1.
use super::*;
type Matrix = [[f64; 3]; 3];
#[derive(Serialize, Debug)]
pub(super) struct Kontakt {
    pub flaeche_m2: f64,
    pub anteil: f64,
    pub ecken_kpa: [f64; 4],
    pub maximum_kpa: f64,
    pub polygon_m: Vec<[f64; 2]>,
    pub ebene_kpa: Punkt,
    pub schritte: usize,
    pub rest: f64,
}
fn druck(p: Punkt, a: Punkt) -> f64 {
    p[0] + p[1] * a[1] + p[2] * a[2]
}
const RAND: [Punkt; 4] = [[1., -1., -1.], [1., 1., -1.], [1., 1., 1.], [1., -1., 1.]];
fn integral(p: Punkt) -> (Vec<Punkt>, Matrix) {
    let mut poly = vec![];
    for i in 0..4 {
        let a = RAND[i];
        let b = RAND[(i + 1) % 4];
        let d = druck(p, a);
        let e = druck(p, b);
        if d >= 0. {
            poly.push(a);
        }
        if (d >= 0.) != (e >= 0.) {
            poly.push(std::array::from_fn(|j| a[j] + (b[j] - a[j]) * d / (d - e)));
        }
    }
    let mut k = [[0.; 3]; 3];
    for i in 2..poly.len() {
        let t = [poly[0], poly[i - 1], poly[i]];
        let [a, b, c] = t;
        let f = ((b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2])).abs() / 8.;
        for j in 0..3 {
            for l in 0..3 {
                k[j][l] += f / 12.
                    * ((a[j] + b[j] + c[j]) * (a[l] + b[l] + c[l])
                        + a[j] * a[l]
                        + b[j] * b[l]
                        + c[j] * c[l]);
            }
        }
    }
    (poly, k)
}
fn loese(mut a: Matrix, mut f: Punkt) -> R<Punkt> {
    for i in 0..3 {
        let d = a[i][i];
        if !d.is_finite() || d < 1e-14 {
            return Err("Kontaktfläche numerisch zu klein".into());
        }
        for j in i..3 {
            a[i][j] /= d;
        }
        f[i] /= d;
        for k in 0..3 {
            if k == i {
                continue;
            }
            let r = a[k][i];
            for j in i..3 {
                a[k][j] -= r * a[i][j];
            }
            f[k] -= r * f[i];
        }
    }
    Ok(f)
}
fn rest(k: Matrix, p: Punkt, z: Punkt) -> f64 {
    fem::norm(std::array::from_fn(|i| {
        (0..3).map(|j| k[i][j] * p[j]).sum::<f64>() - z[i]
    }))
}
pub(super) fn kontakt(b: f64, l: f64, n: f64, ex: f64, ey: f64) -> R<Kontakt> {
    if !positiv(n) || ex.abs() >= b / 2. || ey.abs() >= l / 2. {
        return Err("Kein stabiler Druckkontakt innerhalb der Sohle".into());
    }
    let z = [1., 2. * ex / b, 2. * ey / l];
    let mut p = [1., 3. * z[1], 3. * z[2]];
    let q = n / (b * l);
    for schritte in 0..80 {
        let (poly, k) = integral(p);
        let r = rest(k, p, z);
        if r < 1e-9 {
            let ecken = RAND.map(|x| q * druck(p, x).max(0.));
            return Ok(Kontakt {
                flaeche_m2: k[0][0] * b * l,
                anteil: k[0][0],
                ecken_kpa: ecken,
                maximum_kpa: ecken.into_iter().fold(0., f64::max),
                polygon_m: poly
                    .iter()
                    .map(|a| [a[1] * b / 2., a[2] * l / 2.])
                    .collect(),
                ebene_kpa: [q * p[0], 2. * q * p[1] / b, 2. * q * p[2] / l],
                schritte,
                rest: r,
            });
        }
        let ziel = loese(k, z)?;
        let mut schritt = 1.;
        loop {
            let neu = std::array::from_fn(|i| p[i] + schritt * (ziel[i] - p[i]));
            if rest(integral(neu).1, neu, z) < r {
                p = neu;
                break;
            }
            schritt *= 0.5;
            if schritt < 1e-8 {
                return Err("Kontaktiteration stagniert · Randnähe prüfen".into());
            }
        }
    }
    Err("Kontakt nach 80 Iterationen nicht im Gleichgewicht".into())
}
pub(super) fn tragfaehigkeit(f: &Fall, w: &Wirkung, q: f64) -> R<(f64, Value)> {
    if f.boden == Boden::Gutachten {
        if !positiv(f.rd) {
            return Err("Fallbezogenen Bemessungswiderstand in kPa angeben".into());
        }
        return Ok((
            f.rd,
            json!({"method":"projektbezogener Bruttowiderstand","qRdKPa":f.rd}),
        ));
    }
    if f.boden != Boden::AnhangD
        || !(1.0..=50.).contains(&f.phi)
        || !(f.phi / 2.0..=f.phi).contains(&f.delta)
        || !positiv(f.wichte)
        || f.c < 0.
        || !f.c.is_finite()
        || f.rv < 1.
        || !positiv(f.rv)
        || q < 0.
    {
        return Err("Anhang D · drainiert, raue Sohle φ′/2 ≤ δ ≤ φ′, φ′ 1–50°, c′ ≥ 0, wirksame Wichte und γRv ≥ 1 prüfen".into());
    }
    let phi = f.phi.to_radians();
    let tan = phi.tan();
    let nq =
        (std::f64::consts::PI * tan).exp() * (std::f64::consts::FRAC_PI_4 + phi / 2.).tan().powi(2);
    let nc = (nq - 1.) / tan;
    let ng = 2. * (nq - 1.) * tan;
    let [x, y] = w.effektiv_m;
    let (b, l, hb, hl) = if x <= y {
        (x, y, w.kraft[0], w.kraft[1])
    } else {
        (y, x, w.kraft[1], w.kraft[0])
    };
    let ratio = b / l;
    let sq = 1. + ratio * phi.sin();
    let sg = 1. - 0.3 * ratio;
    let sc = (sq * nq - 1.) / (nq - 1.);
    let mb = (2. + ratio) / (1. + ratio);
    let ml = (2. + 1. / ratio) / (1. + 1. / ratio);
    let m = if w.h > 0. {
        mb * (hb / w.h).powi(2) + ml * (hl / w.h).powi(2)
    } else {
        mb
    };
    let basis = 1. - w.h / (w.n + b * l * f.c / tan);
    if basis <= 0. {
        return Err("Lastneigung außerhalb von Anhang D".into());
    }
    let iq = basis.powf(m);
    let ig = basis.powf(m + 1.);
    let ic = iq - (1. - iq) / (nq - 1.);
    if f.c > 0. && ic < 0. {
        return Err("Negativer Neigungsbeiwert für Kohäsion".into());
    }
    let teile = [
        f.c * nc * sc * ic,
        q * nq * sq * iq,
        0.5 * f.wichte * b * ng * sg * ig,
    ];
    let rd = teile.iter().sum::<f64>() / f.rv;
    if !positiv(rd) {
        return Err("Kein plausibler Bodenwiderstand".into());
    }
    Ok((
        rd,
        json!({"method":"EN 1997-1 Annex D.4, drained","effectiveBL":[b,l],"N_c_q_gamma":[nc,nq,ng],"s_c_q_gamma":[sc,sq,sg],"i_c_q_gamma":[ic,iq,ig],"m":m,"surchargeKPa":q,"termsKPa":teile,"qRdKPa":rd}),
    ))
}
