use super::*;
type Zeile = [f64; 6];
pub(super) struct Modell {
    b: Vec<Zeile>,
    k: Vec<Zeile>,
    f: Vec<f64>,
    l: Vec<Vec<f64>>,
}
pub(super) struct Antwort {
    pub weg: Zeile,
    pub last: Vec<[f64; 3]>,
    pub kopf: Vec<[f64; 3]>,
    pub rest: Zeile,
}
fn chol(mut a: Vec<Vec<f64>>) -> R<Vec<Vec<f64>>> {
    for i in 0..a.len() {
        for j in 0..=i {
            let mut x = a[i][j];
            for k in 0..j {
                x -= a[i][k] * a[j][k]
            }
            if !x.is_finite() || i == j && x <= 1e-10 * a[i][i].abs() {
                return Err("Instabile Pfahlstellung oder nicht positiv definite Interaktion · Lage, Bettungen und Paarwerte prüfen".into());
            }
            a[i][j] = if i == j { x.sqrt() } else { x / a[j][j] };
        }
    }
    Ok(a)
}
fn loese(l: &[Vec<f64>], mut b: Vec<f64>) -> Vec<f64> {
    for i in 0..b.len() {
        for j in 0..i {
            b[i] -= l[i][j] * b[j]
        }
        b[i] /= l[i][i];
    }
    for i in (0..b.len()).rev() {
        for j in i + 1..b.len() {
            b[i] -= l[j][i] * b[j]
        }
        b[i] /= l[i][i];
    }
    b
}
fn dot(a: Zeile, b: Zeile) -> f64 {
    a.into_iter().zip(b).map(|(x, y)| x * y).sum()
}
impl Modell {
    pub fn neu(g: &Gruppe, typen: &[&Typ]) -> R<Self> {
        let n = typen.len();
        let mut b = vec![];
        for p in &g.pfaehle {
            let [x, y] = p.xy;
            b.extend([
                [1., 0., 0., 0., 0., -y],
                [0., 1., 0., 0., 0., x],
                [0., 0., 1., y, -x, 0.],
            ]);
        }
        let mut k = vec![[0.; 6]; 3 * n];
        let mut f = vec![0.; 3 * n];
        for axis in [0, 2] {
            let mut c = vec![vec![0.; n]; n];
            for (i, t) in typen.iter().enumerate() {
                c[i][i] = 1. / if axis == 0 { t.kh } else { t.kz };
            }
            let index = |id: &str| {
                g.pfaehle
                    .iter()
                    .position(|p| p.id == id)
                    .ok_or_else(|| format!("{id} · Interaktionspartner fehlt"))
            };
            let mut paare = BTreeSet::new();
            for p in &g.paare {
                let i = index(&p.a)?;
                let j = index(&p.b)?;
                let alpha = if axis == 0 { p.ah } else { p.az };
                if i == j || !paare.insert((i.min(j), i.max(j))) || !ok(alpha, 0., 0.999999) {
                    return Err("Interaktionspaar doppelt, identisch oder α außerhalb [0,1)".into());
                }
                c[i][j] = alpha * (c[i][i] * c[j][j]).sqrt();
                c[j][i] = c[i][j];
            }
            let l = chol(c)?;
            for j in axis..if axis == 0 { 2 } else { 3 } {
                for h in 0..6 {
                    let v = loese(&l, (0..n).map(|i| b[3 * i + j][h]).collect());
                    for i in 0..n {
                        k[3 * i + j][h] = v[i]
                    }
                }
                if j == 2 {
                    let v = loese(
                        &l,
                        g.pfaehle.iter().map(|p| -p.frei.unwrap() / 1000.).collect(),
                    );
                    for i in 0..n {
                        f[3 * i + 2] = v[i]
                    }
                }
            }
        }
        let mut kap = vec![vec![0.; 6]; 6];
        for i in 0..6 {
            for j in 0..6 {
                kap[i][j] = b.iter().zip(&k).map(|(u, v)| u[i] * v[j]).sum()
            }
        }
        Ok(Self {
            b,
            k,
            f,
            l: chol(kap)?,
        })
    }
    pub fn rechnen(&self, last: Zeile) -> R<Antwort> {
        let mut rhs = last;
        for (a, q) in self.b.iter().zip(&self.f) {
            for i in 0..6 {
                rhs[i] += a[i] * q
            }
        }
        let weg: Zeile = loese(&self.l, rhs.to_vec()).try_into().unwrap();
        let mut rest = last;
        let mut kraft = vec![];
        let mut kopf = vec![];
        for i in 0..self.b.len() / 3 {
            let mut p = [0.; 3];
            let mut u = [0.; 3];
            for j in 0..3 {
                let h = 3 * i + j;
                u[j] = dot(self.b[h], weg) * 1000.;
                p[j] = dot(self.k[h], weg) - self.f[h];
                for (r, v) in rest.iter_mut().zip(self.b[h]) {
                    *r -= p[j] * v
                }
            }
            kraft.push(p);
            kopf.push(u)
        }
        if rest
            .iter()
            .zip(last)
            .any(|(x, y)| !x.is_finite() || x.abs() > 1e-6 * (1. + y.abs()))
        {
            return Err("Räumliches Kräfte- oder Momentengleichgewicht nicht erreicht".into());
        }
        Ok(Antwort {
            weg,
            last: kraft,
            kopf,
            rest,
        })
    }
}
