use super::*;
pub(super) struct System2 {
    l: Vec<Vec<f64>>,
    frei: Vec<usize>,
    pub grad: usize,
    vektoren: Vec<(P, f64)>,
}
#[derive(Serialize)]
pub(super) struct Loesung {
    pub kraefte: Vec<f64>,
    pub reaktionen: Vec<P>,
    pub u_mm: Vec<P>,
    pub rest: Vec<P>,
    pub bilanz: [f64; 3],
}
fn cross(a: P, b: P) -> f64 {
    a[0] * b[1] - a[1] * b[0]
}
fn sk(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
// Trennachsen für die wirksame Strebenhülle und die rechteckige Aussparung.
fn trifft(a: P, b: P, d: P, halb: f64, r: [f64; 4]) -> bool {
    let [x, y, z, t] = r;
    for u in [[1., 0.], [0., 1.], d, [-d[1], d[0]]] {
        let w = halb * cross(d, u).abs();
        let von = sk(a, u).min(sk(b, u)) - w;
        let bis = sk(a, u).max(sk(b, u)) + w;
        let werte = [[x, z], [x, t], [y, z], [y, t]].map(|p| sk(p, u));
        if werte.iter().all(|&v| v <= von - 1e-8) || werte.iter().all(|&v| v >= bis + 1e-8) {
            return false;
        }
    }
    true
}
impl System2 {
    pub fn neu(m: &Modell) -> R<Self> {
        let mut frei = vec![];
        for (i, k) in m.knoten.iter().enumerate() {
            if leer(&k.name)
                || !k.p.iter().all(|x| x.is_finite() && x.abs() < 1e5)
                || m.knoten[..i]
                    .iter()
                    .any(|a| a.name.trim() == k.name.trim() || len(diff(a.p, k.p)) < 1e-5)
            {
                return Err("Eindeutige Knotennamen und getrennte Positionen erforderlich".into());
            }
            for j in 0..2 {
                if !k.fest[j] {
                    frei.push(2 * i + j)
                }
            }
        }
        for &[x, y, z, t] in &m.oeffnungen {
            if !(x < y && z < t) {
                return Err("Öffnungsgrenzen von links unten nach rechts oben prüfen".into());
            }
        }
        if frei.is_empty() || frei.len() > m.staebe.len() {
            return Err("Kinematik prüfen. Keine freien Bewegungen oder zu wenige Stäbe".into());
        }
        let n = m.knoten.len() * 2;
        let mut mat = vec![vec![0.; n]; n];
        let mut vektoren = vec![];
        for (i, k) in m.staebe.iter().enumerate() {
            if k.a == k.b
                || k.a >= n / 2
                || k.b >= n / 2
                || m.staebe[..i]
                    .iter()
                    .any(|p| [p.a, p.b] == [k.a, k.b] || [p.b, p.a] == [k.a, k.b])
                || leer(&k.beleg)
            {
                return Err(format!(
                    "Stab {} · Enden, doppelte Verbindung oder Beleg prüfen",
                    i + 1
                ));
            }
            let a = m.knoten[k.a].p;
            let b = m.knoten[k.b].p;
            let dx = diff(b, a);
            let l = len(dx);
            let d = dx.map(|v| v / l);
            let (ea, halb) = if k.zug {
                if k.anzahl == 0
                    || k.anzahl > 200
                    || !(6.0..=32.).contains(&k.d)
                    || !k.laenge.into_iter().all(ok)
                {
                    return Err(format!(
                        "Zugband {} · Anzahl, Ø 6–32 mm und Verankerung beider Enden prüfen",
                        i + 1
                    ));
                }
                let platz = k.anzahl as f64 * k.d
                    + (k.anzahl - 1) as f64 * k.d.max(m.korn + 5.).max(20.)
                    + 2. * m.deckung;
                if platz > m.dicke || m.deckung < k.d {
                    return Err(format!(
                        "Zugband {} passt nicht einlagig in die Bauteildicke oder Deckung",
                        i + 1
                    ));
                }
                (200000. * k.as_mm(), (k.d / 2. + m.deckung) / 1000.)
            } else {
                if k.risse >= 3
                    || !k.breite.into_iter().all(ok)
                    || k.quer_as.iter().any(|v| !v.is_finite() || *v < 0.)
                    || k.ausbreitung < k.breite[0].max(k.breite[1])
                    || !ok(k.ausbreitung)
                {
                    return Err(format!(
                        "Strebe {} · Breiten, Risszustand, Ausbreitung b und Querbewehrung prüfen",
                        i + 1
                    ));
                }
                let [x, y] = k.breite;
                let effektiv = if (x - y).abs() < 1e-6 {
                    x
                } else {
                    (x - y) / (x / y).ln()
                };
                (m.ecm * m.dicke * effektiv, k.ausbreitung / 2000.)
            };
            if m.oeffnungen.iter().any(|&r| trifft(a, b, d, halb, r)) {
                return Err(format!(
                    "Stab {} schneidet eine Öffnung einschließlich seiner wirksamen Breite",
                    i + 1
                ));
            }
            let c = ea / (1e6 * l);
            vektoren.push((d, c));
            let ids = [2 * k.a, 2 * k.a + 1, 2 * k.b, 2 * k.b + 1];
            let g = [-d[0], -d[1], d[0], d[1]];
            for r in 0..4 {
                for s in 0..4 {
                    mat[ids[r]][ids[s]] += c * g[r] * g[s]
                }
            }
        }
        let mut l = vec![vec![0.; frei.len()]; frei.len()];
        let max = frei.iter().map(|&i| mat[i][i]).fold(0., f64::max);
        for (i, &r) in frei.iter().enumerate() {
            for (j, &s) in frei[..=i].iter().enumerate() {
                let v = mat[r][s] - (0..j).map(|p| l[i][p] * l[j][p]).sum::<f64>();
                if i == j {
                    if v <= 1e-10 * max || !v.is_finite() {
                        return Err(format!(
                            "Mechanismus oder schlecht konditioniert bei Knoten {}, Richtung {}",
                            m.knoten[r / 2].name,
                            ["x", "y"][r % 2]
                        ));
                    }
                    l[i][j] = v.sqrt()
                } else {
                    l[i][j] = v / l[j][j]
                }
            }
        }
        Ok(Self {
            grad: m.staebe.len() - frei.len(),
            frei,
            l,
            vektoren,
        })
    }
    pub fn loesen(&self, m: &Modell, last: &[P]) -> R<Loesung> {
        let scale = last.iter().map(|&a| len(a)).sum::<f64>();
        let tol = scale.max(1.) * 1e-7;
        let mut a = vec![0.; self.frei.len()];
        for (i, &r) in self.frei.iter().enumerate() {
            a[i] = (last[r / 2][r % 2] - (0..i).map(|j| self.l[i][j] * a[j]).sum::<f64>())
                / self.l[i][i]
        }
        let mut u = vec![[0.; 2]; last.len()];
        for i in (0..a.len()).rev() {
            a[i] =
                (a[i] - (i + 1..a.len()).map(|j| self.l[j][i] * a[j]).sum::<f64>()) / self.l[i][i];
            let r = self.frei[i];
            u[r / 2][r % 2] = a[i];
        }
        let mut rest = last.to_vec();
        let mut kraefte = vec![];
        for (k, &(d, c)) in m.staebe.iter().zip(&self.vektoren) {
            let f = c * sk(diff(u[k.b], u[k.a]), d);
            if !f.is_finite() {
                return Err("Nicht endliche Stabkraft".into());
            }
            kraefte.push(f);
            for j in 0..2 {
                rest[k.a][j] += d[j] * f;
                rest[k.b][j] -= d[j] * f
            }
        }
        let mut reaktionen = vec![[0.; 2]; last.len()];
        let mut bilanz = [0.; 3];
        let mut arm = 1f64;
        for (i, k) in m.knoten.iter().enumerate() {
            let mut f = last[i];
            for j in 0..2 {
                if k.fest[j] {
                    reaktionen[i][j] = -rest[i][j];
                    rest[i][j] = 0.;
                }
                f[j] += reaktionen[i][j];
                bilanz[j] += f[j];
            }
            bilanz[2] += cross(k.p, f);
            arm = arm.max(len(k.p));
            if len(rest[i]) > tol {
                return Err(format!("Knotengleichgewicht bei {} verletzt", k.name));
            }
        }
        if bilanz[0].hypot(bilanz[1]) > tol || bilanz[2].abs() > arm * tol {
            return Err("Kräfte- oder Momentengleichgewicht verletzt".into());
        }
        Ok(Loesung {
            kraefte,
            reaktionen,
            u_mm: u,
            rest,
            bilanz,
        })
    }
}
