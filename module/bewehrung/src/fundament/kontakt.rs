//! Druckbegrenzter Kontakt. Gleichgewicht in normierten Koordinaten,
//! Schnittintegrale danach mit dem tatsächlichen Druckpolygon in Metern.
use super::*;
type Matrix = [[f64; 3]; 3];
const ECKEN: [P; 4] = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]];
#[derive(Clone, Debug, Serialize)]
pub(super) struct Sohle {
    pub b_m: P,
    pub ebene_kpa: Ort,
    pub ecken_kpa: [f64; 4],
    pub polygon_m: Vec<P>,
    pub flaeche_m2: f64,
    pub n_kn: f64,
    pub stuetze_kn: f64,
    pub e_m: P,
    pub gewichte_kn: Ort,
    pub faktoren: Ort,
    pub zusatz_kn: f64,
    pub g_kpa: f64,
    pub iterationen: usize,
    pub rest: f64,
    pub momente_sohle_knm: P,
    pub momente_kopf_knm: P,
    pub torsion_knm: f64,
}
fn druck(a: Ort, p: P) -> f64 {
    a[0] + a[1] * p[0] + a[2] * p[1]
}
fn schnitt(poly: &[P], a: Ort) -> Vec<P> {
    let mut neu = Vec::with_capacity(poly.len() + 1);
    for j in 0..poly.len() {
        let x = poly[j];
        let y = poly[(j + 1) % poly.len()];
        let u = druck(a, x);
        let v = druck(a, y);
        if u >= 0.0 {
            neu.push(x)
        }
        if (u > 0.0 && v < 0.0) || (u < 0.0 && v > 0.0) {
            let t = u / (u - v);
            neu.push([x[0] + t * (y[0] - x[0]), x[1] + t * (y[1] - x[1])]);
        }
    }
    neu
}
fn produkt(k: Matrix, p: Ort) -> Ort {
    k.map(|a| a[0] * p[0] + a[1] * p[1] + a[2] * p[2])
}
/// Gram-Matrix der Basis 1, x, y. Das Polygon ist konvex.
fn momente(poly: &[P]) -> Matrix {
    let mut k = [[0.0; 3]; 3];
    for j in 2..poly.len() {
        let [a, b, c] = [poly[0], poly[j - 1], poly[j]];
        let fl = ((b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1])).abs() / 2.;
        let [sx, sy] = [a[0] + b[0] + c[0], a[1] + b[1] + c[1]];
        k[0][0] += fl;
        k[0][1] += fl * sx / 3.;
        k[0][2] += fl * sy / 3.;
        k[1][1] += fl * (sx * sx + a[0] * a[0] + b[0] * b[0] + c[0] * c[0]) / 12.;
        k[1][2] += fl * (sx * sy + a[0] * a[1] + b[0] * b[1] + c[0] * c[1]) / 12.;
        k[2][2] += fl * (sy * sy + a[1] * a[1] + b[1] * b[1] + c[1] * c[1]) / 12.;
    }
    k[1][0] = k[0][1];
    k[2][0] = k[0][2];
    k[2][1] = k[1][2];
    k
}
fn richtung(mut k: Matrix, mut z: Ort) -> R<Ort> {
    for j in 0..3 {
        let i = (j..3)
            .max_by(|&a, &b| k[a][j].abs().total_cmp(&k[b][j].abs()))
            .unwrap();
        k.swap(i, j);
        z.swap(i, j);
        let pivot = k[j][j];
        pruefe(
            pivot.is_finite() && pivot.abs() > 1e-14,
            "Druckkontakt praktisch auf der Kippkante. Kein belastbares Gleichgewicht.",
        )?;
        for l in j..3 {
            k[j][l] /= pivot;
        }
        z[j] /= pivot;
        for i in 0..3 {
            if i == j {
                continue;
            }
            let q = k[i][j];
            for l in j..3 {
                k[i][l] -= q * k[j][l];
            }
            z[i] -= q * z[j];
        }
    }
    Ok(z)
}
fn zustand(p: Ort, z: Ort) -> (Matrix, Ort, f64) {
    let k = momente(&schnitt(&ECKEN, p));
    let f = produkt(k, p);
    let r: Ort = std::array::from_fn(|i| z[i] - f[i]);
    let rest = r[0].hypot(r[1]).hypot(r[2]) / 4.0;
    (k, r, rest)
}
fn gleichgewicht(e: P) -> R<(Ort, usize, f64)> {
    let z = [4., 4. * e[0], 4. * e[1]];
    let mut p = [1., 3. * e[0], 3. * e[1]];
    for schritt in 0..100 {
        let (k, r, rest) = zustand(p, z);
        if rest < 1e-10 {
            return Ok((p, schritt, rest));
        }
        let dp = richtung(k, r)?;
        let mut t = 1.0;
        loop {
            let neu = std::array::from_fn(|i| p[i] + t * dp[i]);
            if zustand(neu, z).2 < rest {
                p = neu;
                break;
            }
            t *= 0.5;
            if t < 1e-10 {
                return Err(
                    "Die Druckzoneniteration stagniert. Exzentrizität und Kontakt prüfen.".into(),
                );
            }
        }
    }
    Err("Kontaktgleichgewicht nach 100 Schritten nicht bestätigt.".into())
}
impl Sohle {
    pub fn neu(f: &Fundament, l: &Last) -> R<Self> {
        let b = f.b.map(|x| x / 1000.);
        let fl = b[0] * b[1];
        let h = f.h / 1000.;
        let t = f.tiefe / 1000.;
        let w = l.wasser_mm / 1000.;
        pruefe(
            bereich(w, 0., t) && bereich(t, h, 100.) && bereich(f.beton, 1., 50.),
            "Gründungstiefe, Wichte oder Wasserstand prüfen.",
        )?;
        let nass = (w - h).max(0.);
        if t > h {
            pruefe(
                bereich(f.erde, 1., 50.),
                "Wichte des Bodens über dem Fundament fehlt.",
            )?
        }
        if w > 0. {
            pruefe(bereich(f.wasser, 1., 20.), "Wasserwichte fehlt.")?;
            if nass > 0. {
                pruefe(
                    bereich(f.satt, f.erde, 50.) && f.satt > f.wasser,
                    "Gesättigte Wichte prüfen.",
                )?
            }
        }
        let g = [
            f.beton * h * fl,
            ((t - h - nass) * f.erde + nass * f.satt) * fl,
            w * f.wasser * fl,
        ];
        let [gb, ge, gw] = l.faktoren;
        for i in 0..3 {
            let q = l.faktoren[i];
            pruefe(
                bereich(q, 0., 5.) && (g[i] == 0. || q > 0.) && (l.art == "ULS_STR" || q == 1.0),
                "Gewichtsfaktoren prüfen. Bei GZG ist jeder Faktor 1.",
            )?;
        }
        if let Some(q) = l.gewichte {
            pruefe(
                (0..3).all(|i| nah(q[i], g[i])),
                "Gewichte für Beton, Erdauflast und Auftrieb weichen vom STRUCT-Lauf ab.",
            )?
        }
        let zusatz = g[0] * gb + g[1] * ge - g[2] * gw;
        let [fx, fy, fz, mx, my, mz] = l.aktion;
        pruefe(
            l.aktion.iter().all(|v| bereich(*v, -1e10, 1e10)),
            "Auflagerkraft oder Moment ist ungültig.",
        )?;
        let n = zusatz - fz;
        pruefe(n>0.&&fz<0.,"Abheben oder Zug in der Stütze. Für diese Situation ist ein gesondertes Tragmodell erforderlich.")?;
        if let Some(q) = l.druck {
            pruefe(
                nah(q, n),
                "Resultierende mit Gewichten stimmt nicht mit STRUCT überein.",
            )?
        }
        let e = [my / n, -mx / n];
        let norm = [2. * e[0] / b[0], 2. * e[1] / b[1]];
        pruefe(
            norm.iter().all(|x| x.abs() < 1.),
            "Resultierende liegt außerhalb des Fundaments oder auf der Kippkante.",
        )?;
        let (p, iter, rest) = gleichgewicht(norm)?;
        let q = n / fl;
        let ebene = [p[0] * q, p[1] * q * 2. / b[0], p[2] * q * 2. / b[1]];
        let polygon_m = schnitt(&ECKEN, p)
            .iter()
            .map(|&[x, y]| [x * b[0] / 2., y * b[1] / 2.])
            .collect::<Vec<_>>();
        let mm = momente(&polygon_m);
        let test = produkt(mm, ebene);
        pruefe(
            nah(test[0], n)
                && (test[1] - my).abs() <= 1e-7 * n * b[0]
                && (test[2] + mx).abs() <= 1e-7 * n * b[1],
            "Kräfte- oder Momentengleichgewicht im Druckpolygon verletzt.",
        )?;
        let ecken = ECKEN.map(|x| druck(p, x).max(0.) * q);
        if let Some(q) = l.ecken {
            pruefe(
                (0..4).all(|i| nah(q[i], ecken[i])),
                "Exzentrizität oder Eckdrücke widersprechen dem STRUCT-Kontakt.",
            )?
        }
        let [x, y] = f.mitte.map(|x| x / 1000.);
        let fuss = [mx - y * fz, my + x * fz];
        Ok(Self {
            b_m: b,
            ebene_kpa: ebene,
            ecken_kpa: ecken,
            polygon_m,
            flaeche_m2: mm[0][0],
            n_kn: n,
            stuetze_kn: -fz,
            e_m: e,
            gewichte_kn: g,
            faktoren: l.faktoren,
            zusatz_kn: zusatz,
            g_kpa: zusatz / fl,
            iterationen: iter,
            rest,
            momente_sohle_knm: fuss,
            momente_kopf_knm: [fuss[0] + h * fy, fuss[1] - h * fx],
            torsion_knm: mz - x * fy + y * fx,
        })
    }

    /// Nettoreaktion in kN und erste Momente in kNm um den Sohlenmittelpunkt.
    pub fn rechteck(&self, lo: P, hi: P) -> Ort {
        if lo[0] >= hi[0] || lo[1] >= hi[1] {
            return [0.; 3];
        }
        let p = [[lo[0], lo[1]], [hi[0], lo[1]], hi, [lo[0], hi[1]]];
        let mut a = produkt(momente(&schnitt(&p, self.ebene_kpa)), self.ebene_kpa);
        let g = (hi[0] - lo[0]) * (hi[1] - lo[1]) * self.g_kpa;
        a[0] -= g;
        for i in 0..2 {
            a[i + 1] -= g * (lo[i] + hi[i]) * 0.5;
        }
        a
    }
    #[cfg(test)]
    pub fn spannung(&self, p: P) -> f64 {
        druck(self.ebene_kpa, p).max(0.)
    }
    /// In geschlossenen Rundschnitten. Lokale erste Momente um die Stützenmitte.
    pub fn ring(&self, mitte: P, c: P, r: f64) -> R<Ort> {
        let [a, b] = c.map(|x| x / 2.);
        let q = druck(self.ebene_kpa, mitte);
        let [_, gx, gy] = self.ebene_kpa;
        let ausschlag = gx.abs() * a + gy.abs() * b + gx.hypot(gy) * r;
        let fl = 4. * a * b + 4. * r * (a + b) + PI * r * r;
        let gewicht = fl * self.g_kpa;
        if q + ausschlag <= 0. {
            return Ok([-gewicht, 0., 0.]);
        }
        if q - ausschlag >= 0. {
            let inertia = |a: f64, b: f64| {
                4. / 3. * (a.powi(3) * r + b * (a + r).powi(3))
                    + PI * a * a * r * r
                    + 8. / 3. * a * r.powi(3)
                    + PI * r.powi(4) / 4.
            };
            return Ok([q * fl - gewicht, gx * inertia(a, b), gy * inertia(b, a)]);
        }
        let mut sum = [-gewicht, 0., 0.];
        // Gerade Mitte über das Druckpolygon integrieren. Die beiden
        // Kreissegmente mit Winkelparameter vermeiden steile Randableitungen.
        let ebene = [q, gx, gy];
        let rand = [[-a, -b - r], [a, -b - r], [a, b + r], [-a, b + r]];
        let teil = produkt(momente(&schnitt(&rand, ebene)), ebene);
        for i in 0..3 {
            sum[i] += teil[i]
        }
        if r == 0. {
            return Ok(sum);
        }
        for zeichen in [-1., 1.] {
            let streifen = |t: f64| {
                let x = zeichen * (a + r * t.sin());
                let b = b + r * t.cos();
                let dx = r * t.cos();
                let p = q + gx * x;
                let (mut unten, mut oben) = (-b, b);
                if gy > 0. {
                    unten = unten.max(-p / gy)
                }
                if gy < 0. {
                    oben = oben.min(-p / gy)
                }
                if unten >= oben || gy == 0. && p <= 0. {
                    return [0.; 3];
                }
                let dy = oben - unten;
                let mid = (oben + unten) / 2.;
                let f = (p + gy * mid) * dy * dx;
                [f, x * f, f * mid + gy * dy.powi(3) * dx / 12.]
            };
            let mut add = [0.; 3];
            // Schnittpunkte der Nullgeraden mit den oberen und unteren
            // Viertelkreisen explizit einsetzen. So bleiben auch sehr schmale
            // Druckkeile und Knicke bei einachsiger Exzentrizität erhalten.
            let mut grenzen = (0..=8).map(|j| PI * j as f64 / 16.).collect::<Vec<_>>();
            for seite in [-1., 1.] {
                let sin = zeichen * gx * r;
                let cos = seite * gy * r;
                let radius = sin.hypot(cos);
                let mitte = sin.atan2(cos);
                let p = -(q + gx * zeichen * a + gy * seite * b);
                if radius > 0. && p.abs() <= radius {
                    let delta = (p / radius).acos();
                    for winkel in [mitte - delta, mitte + delta] {
                        let t = winkel.rem_euclid(2. * PI);
                        if t > 0. && t < PI / 2. {
                            grenzen.push(t);
                        }
                    }
                }
            }
            grenzen.sort_by(f64::total_cmp);
            grenzen.dedup_by(|a, b| (*a - *b).abs() < 1e-14);
            for abschnitt in grenzen.windows(2) {
                let (u, v) = (abschnitt[0], abschnitt[1]);
                let tol = 1e-10 * self.n_kn.max(1.) / 16.;
                let w = adaptiv(
                    &streifen,
                    u,
                    v,
                    [streifen(u), streifen((u + v) / 2.), streifen(v)],
                    tol,
                    22,
                )?;
                for i in 0..3 {
                    add[i] += w[i]
                }
            }
            for i in 0..3 {
                sum[i] += add[i]
            }
        }
        Ok(sum)
    }
}
fn adaptiv(
    f: &impl Fn(f64) -> Ort,
    a: f64,
    b: f64,
    werte: [Ort; 3],
    tol: f64,
    tiefe: u8,
) -> R<Ort> {
    let [u, m, v] = werte;
    let mitte = (a + b) / 2.;
    let l = f((a + mitte) / 2.);
    let r = f((mitte + b) / 2.);
    let mut aus = [0.; 3];
    let mut fehler: f64 = 0.;
    for i in 0..3 {
        let grob = (u[i] + 4. * m[i] + v[i]) * (b - a) / 6.;
        let fein = (u[i] + 4. * l[i] + 2. * m[i] + 4. * r[i] + v[i]) * (b - a) / 12.;
        let rest = (fein - grob) / 15.;
        fehler = fehler.max(rest.abs());
        aus[i] = fein + rest;
    }
    if fehler <= tol {
        return Ok(aus);
    }
    pruefe(
        tiefe > 0,
        "Sohldruckintegral im Rundschnitt nicht konvergiert.",
    )?;
    let x = adaptiv(f, a, mitte, [u, l, m], tol / 2., tiefe - 1)?;
    let y = adaptiv(f, mitte, b, [m, r, v], tol / 2., tiefe - 1)?;
    Ok(std::array::from_fn(|i| x[i] + y[i]))
}
