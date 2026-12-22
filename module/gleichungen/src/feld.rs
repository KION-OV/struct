//! Ortsfeste Auswertung ebener Schalen. Kräfte und Momente stammen immer
//! gemeinsam aus einem Punkt und einem Lastfall. Die Extrema einer linearen
//! Kombination sind keine Schranken für eine nichtlineare Ausnutzung.
pub type Punkt = [f64; 2];
pub type Satz = [f64; 8];
pub type Randwerte = [[f64; 5]; 2];
pub mod wand;
pub const SCHEMA: &str = "kionov.surface-field/1";
pub const MITTENSPERRE: &str = "Schale mit inneren Drehungen. Ein Bemessungsansatz mit konstantem Dreiecksmoment würde örtliche Biegung übersehen. Feldverlauf und Schnittstreifen auswerten. Kein automatischer Querschnittsnachweis mit Schwerpunktwerten.";
pub const DREIECK: [Punkt; 3] = [[0., 0.], [1., 0.], [0., 1.]];

/// Alle Extremstellen einer quadratischen Funktion auf einem konvexen
/// Polygon. Die Dreiecke entstehen ausschließlich im bereits zugeschnittenen
/// Material. x,y sind die Anteile des zweiten und dritten Eckpunkts.
pub fn stellen(ring: &[Punkt], wert: impl Fn(Punkt) -> Satz) -> Result<Vec<(Punkt, Satz)>, String> {
    if ring.len() < 3 || ring.iter().flatten().any(|a| !a.is_finite()) {
        return Err("Für den Schalenverlauf fehlt ein gültiger Zuschnitt.".into());
    }
    let mut aus: Vec<(Punkt, Satz)> = Vec::new();
    let mut merken = |p: Punkt| -> Result<Satz, String> {
        let v = wert(p);
        if !v.iter().all(|x| x.is_finite()) {
            return Err("Ungültige Schnittgröße im Schalenfeld.".into());
        }
        if !aus.iter().any(|(q, _)| q[0] == p[0] && q[1] == p[1]) {
            aus.push((p, v));
        }
        Ok(v)
    };
    for k in 2..ring.len() {
        let [a, b, c] = [ring[0], ring[k - 1], ring[k]];
        let xy = |x: f64, y: f64| -> Punkt {
            std::array::from_fn(|j| a[j] + x * (b[j] - a[j]) + y * (c[j] - a[j]))
        };
        let [d, e, f] = [xy(0.5, 0.), xy(0.5, 0.5), xy(0., 0.5)];
        let knoten = [
            merken(a)?,
            merken(b)?,
            merken(c)?,
            merken(d)?,
            merken(e)?,
            merken(f)?,
        ];
        merken(xy(1. / 3., 1. / 3.))?;
        let mm = knoten.map(|v| {
            let [u, w, t] = [v[3], v[4], v[5]];
            [u, w, t, u + t, u - t, w + t, w - t, u + w, u - w]
        });
        let mut kandidaten = Vec::<Punkt>::new();
        for j in 0..mm[0].len() {
            let v = mm.map(|w| w[j]);
            // Ränder als eindimensionale Parabel. Die Werte werden vor
            // der Differenzbildung auf das erste Ende bezogen.
            let mut kante = [0.; 3];
            for i in 0..3 {
                let end = v[(i + 1) % 3] - v[i];
                let p = 2. * (end - 2. * (v[i + 3] - v[i]));
                kante[i] = p;
                if p != 0. {
                    let t = 0.5 * (1. - end / p);
                    if t > 0. && t < 1. {
                        kandidaten.push(match i {
                            0 => [t, 0.],
                            1 => [1. - t, t],
                            _ => [0., 1. - t],
                        });
                    }
                }
            }
            // f=f0+dx*x+dy*y+xx*x²+xy*x*y+yy*y².
            // Bei singulärer Hesse-Matrix erreicht jede innere
            // Extremgerade auch den Rand.
            let [xx, quer, yy] = kante;
            let gem = xx + yy - quer;
            let dx = (v[1] - v[0]) - xx;
            let dy = (v[2] - v[0]) - yy;
            let det = 4. * xx * yy - gem * gem;
            if det > 0. {
                let x = (gem * dy - 2. * yy * dx) / det;
                let y = (gem * dx - 2. * xx * dy) / det;
                if x > 0. && y > 0. && x + y < 1. {
                    kandidaten.push([x, y]);
                }
            }
        }
        let mut da = Vec::<Punkt>::new();
        for [x, y] in kandidaten {
            if !da
                .iter()
                .any(|p| (p[0] - x).abs() < 2e-13 && (p[1] - y).abs() < 2e-13)
            {
                merken(xy(x, y))?;
                da.push([x, y]);
            }
        }
    }
    Ok(aus)
}

/// Bei der kondensierten Drehblase verschwinden alle Biegeergänzungen
/// an den drei Ecken. Die Summe der drei gegenüberliegenden
/// Kantenmittenzuschläge ist null. Genauso addieren sich die affinen
/// Schubzuschläge der Ecken zu null. Zwei Sätze sind damit ausreichend.
pub fn bei(mitte: Satz, rand: &Randwerte, [x, y]: Punkt) -> Satz {
    let a = 1. - x - y;
    let mut f = mitte;
    for j in 0..3 {
        f[3 + j] += 4. * (x * (y - a) * rand[0][j] + a * (y - x) * rand[1][j]);
    }
    for j in 0..2 {
        f[6 + j] += (a - y) * rand[0][3 + j] + (x - y) * rand[1][3 + j];
    }
    f
}

/// Ergänzungen in der ursprünglichen lokalen FEM-Basis. p in m, θ in
/// rad, E in kN/m², h in m. Die Rotation ist um die Ebene ausgedrückt.
/// Innere Kondensation siehe auch Gleichgewichtszeile im Schalenkern.
/// Mit H = Kb/D hängt D βb nur noch vom mittleren Schub und der Form ab.
pub fn rekonstruieren(
    p: [Punkt; 3],
    theta: [Punkt; 3],
    e: f64,
    h: f64,
    nu: f64,
    innen: bool,
    q: Punkt,
) -> Result<Randwerte, String> {
    let d = (p[1][0] - p[0][0]) * (p[2][1] - p[0][1]) - (p[2][0] - p[0][0]) * (p[1][1] - p[0][1]);
    if !d.is_finite()
        || d.abs() <= 2e-14
        || !(e.is_finite() && e > 0. && h.is_finite() && h > 0. && nu > -1. && nu < 0.5)
    {
        return Err("Für den Schalenverlauf Geometrie, E, Dicke und Querdehnung prüfen.".into());
    }
    let g: [Punkt; 3] = std::array::from_fn(|i| {
        let [a, b] = [p[(i + 1) % 3], p[(i + 2) % 3]];
        [(a[1] - b[1]) / d, (b[0] - a[0]) / d]
    });
    let grad = |j: usize, k: usize| g.iter().map(|n| n[j] * n[k]).sum::<f64>() * 729. / 180.;
    let mu = (1. - nu) / 2.;
    let [u, v] = if innen {
        let a = grad(0, 0) + mu * grad(1, 1);
        let b = (nu + mu) * grad(0, 1);
        let c = grad(1, 1) + mu * grad(0, 0);
        let det = a * c - b * b;
        if !(det > 0. && det.is_finite()) {
            return Err("Entartete Drehblase.".into());
        }
        [
            (b * q[1] - c * q[0]) / (2. * det),
            (b * q[0] - a * q[1]) / (2. * det),
        ]
    } else {
        [0.; 2]
    };
    let curl = -(0..3)
        .map(|i| g[i][0] * theta[i][0] + g[i][1] * theta[i][1])
        .sum::<f64>();
    let alpha = curl * (if innen { 6e-4 } else { 1. }) * e * h * 5. / (24. * (1. + nu));
    let out: Randwerte = std::array::from_fn(|i| {
        let [dx, dy] = g[i].map(|z| 27. * 0.25 * z);
        let [x, y]: Punkt = std::array::from_fn(|j| {
            ((p[i][j] - p[(i + 1) % 3][j]) + (p[i][j] - p[(i + 2) % 3][j])) / 3.
        });
        [
            u * dx + nu * v * dy,
            v * dy + nu * u * dx,
            mu * (u * dy + v * dx),
            -y * alpha,
            x * alpha,
        ]
    });
    if out.iter().flatten().all(|z| z.is_finite()) {
        Ok(out)
    } else {
        Err("Schnittgrößenfeld nicht endlich.".into())
    }
}

#[test]
fn spitze_im_innern_auf_der_kante_und_gekappter_teil() {
    let s = |[x, y]: Punkt| {
        let mut v = [0.; 8];
        v[3] = 3. - (x - 0.18).powi(2) - 2. * (y - 0.67).powi(2);
        v[4] = 2. * x - x * x - 2. * y;
        v[5] = x * y;
        v[6] = x + 3. * y;
        v[7] = 3. * x - y;
        v
    };
    let a = stellen(&DREIECK, s).unwrap();
    let hoch = |i: usize| a.iter().map(|t| t.1[i]).reduce(f64::max).unwrap();
    assert!((hoch(3) - 3.).abs() < 1e-12 && (hoch(4) - 1.).abs() < 1e-12);
    assert_eq!(hoch(5), 0.25);
    for &(p, t) in &a {
        assert_eq!(s(p), t);
    }
    let b = stellen(&[[0., 0.], [1., 0.], [0.8, 0.2], [0., 0.2]], s).unwrap();
    assert!((b.iter().map(|q| q.1[3]).reduce(f64::max).unwrap() - s([0.18, 0.2])[3]).abs() < 1e-12);
    let z = rekonstruieren(
        DREIECK,
        [[0., 0.], [0.1, 0.], [0., 0.]],
        12.,
        1.,
        0.,
        false,
        [0.; 2],
    )
    .unwrap();
    let w = bei([0.; 8], &z, [1., 0.]);
    assert!((w[6] + 1. / 12.).abs() < 1e-10 && (w[7] + 1. / 6.).abs() < 1e-10);
    assert!(rekonstruieren([[0.; 2]; 3], [[0.; 2]; 3], 12., 1., 0., true, [1.; 2]).is_err());
}
