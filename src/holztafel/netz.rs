//! Konsistente Knotenkräfte ∫ Bᵀ n dA aus den konstanten Membrankräften.
//! Verformungen im globalen Lauf in mm, Geometrie in m, Kräfte in kN.
use super::*;

pub(super) fn geometrie(t: &Körper, m: &Netz) -> R<Geometrie> {
    let w = crate::betonwand::Wand {
        id: t.id.clone(),
        ..Default::default()
    };
    let g = Geometrie::neu(&w, t, m)?;
    if !nah(g.grenzen[0], 0.)
        || !nah(g.grenzen[2], 0.)
        || !ok(g.grenzen[1], 0.1, 150.)
        || !ok(g.grenzen[3], 0.1, 30.)
    {
        return Err("Wandabmessungen im lokalen Bezug prüfen.".into());
    }
    for r in &g.ringe {
        for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
            if !nah(a[0], b[0]) && !nah(a[1], b[1]) {
                return Err(
                    "Das diskrete Tafelmodell erfordert orthogonale Wand- und Öffnungskanten."
                        .into(),
                );
            }
        }
    }
    Ok(g)
}
pub(super) fn frei(g: &Geometrie, zusatz: &[[f64; 4]]) -> R<Vec<[f64; 2]>> {
    let [_, l, _, h] = g.grenzen;
    let mut x = g.ringe.iter().flatten().map(|p| p[0]).collect::<Vec<_>>();
    for &[a, b, c, d] in zusatz {
        if !ok(a, 0., l) || !ok(b, a + EPS, l) || !ok(c, 0., h) || !ok(d, c + EPS, h) {
            return Err(
                "Zusätzliche Aussparung in lokalen x- und z-Grenzen der Wand eintragen.".into(),
            );
        }
        x.extend([a, b]);
    }
    x.sort_by(f64::total_cmp);
    x.dedup_by(|a, b| nah(*a, *b));
    let mut aus = Vec::<[f64; 2]>::new();
    for p in x.windows(2) {
        let s = 0.5 * (p[0] + p[1]);
        let mut zz = vec![];
        for r in &g.ringe {
            for (a, b) in r.iter().zip(r.iter().cycle().skip(1)) {
                if (a[0] < s) != (b[0] < s) {
                    zz.push(a[1] + (s - a[0]) / (b[0] - a[0]) * (b[1] - a[1]));
                }
            }
        }
        zz.sort_by(f64::total_cmp);
        if zz.len() % 2 != 0 || zz.last().is_none_or(|&z| !nah(z, h)) {
            return Err("Unterbrochener Wandkopf. Lastübertragung durch den steifen Sammler separat modellieren.".into());
        }
        if zz.len() != 2 || !nah(zz[0], 0.) || zusatz.iter().any(|a| s > a[0] && s < a[1]) {
            continue;
        }
        if let Some(letztes) = aus.last_mut().filter(|v| nah(v[1], p[0])) {
            letztes[1] = p[1]
        } else {
            aus.push([p[0], p[1]])
        }
    }
    if aus.is_empty() {
        return Err("Kein über die volle Höhe geschlossenes Tafelstück vorhanden.".into());
    }
    Ok(aus)
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub(super) struct Knoten {
    pub id: usize,
    pub x_m: f64,
    pub z_m: f64,
    pub h_kn: f64,
    pub n_kn: f64,
    pub u_mm: f64,
    pub w_mm: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Last {
    pub h_kn: f64,
    pub n_kn: f64,
    pub m_knm: f64,
    pub druck_kn: f64,
    pub v_gegen_kn: [f64; 2],
    pub fuss: [f64; 3],
    pub fehler: [f64; 3],
    pub u_fem_mm: f64,
    pub spitze_mm: f64,
    pub spreizung_mm: f64,
    // Nur für frühere Leser. Fachliche Vergleiche getrennt nach Einheit.
    pub quer_max: [f64; 3],
    pub q_normal_max_kn_m: f64,
    pub momenten_max_knm_m: [f64; 3],
    pub knoten: Vec<Knoten>,
    pub membran_max_kn_m: [f64; 3],
}
impl Last {
    pub fn oben(&self) -> impl Iterator<Item = &Knoten> {
        self.knoten.iter().filter(|p| p.z_m > EPS)
    }
}
fn mittel(mut werte: Vec<(f64, f64)>) -> R<f64> {
    werte.sort_by(|a, b| a.0.total_cmp(&b.0));
    if werte.len() < 2 || werte.windows(2).any(|p| p[1].0 - p[0].0 <= EPS) {
        return Err(
            "Die Auflager- und Kopfknoten benötigen eindeutige horizontale Stationen.".into(),
        );
    }
    let laenge = werte.last().unwrap().0 - werte[0].0;
    Ok(werte
        .windows(2)
        .map(|p| (p[1].0 - p[0].0) * (p[1].1 + p[0].1) * 0.5)
        .sum::<f64>()
        / laenge)
}
pub(super) fn last(g: &Geometrie, t: &Körper, m: &Netz, f: &crate::fem::Fall) -> R<Last> {
    if f.mitte.len() != m.schalen.len()
        || f.u.len() != m.punkte.len()
        || !f.schritte.is_empty()
        || !f.fehler.is_finite()
    {
        return Err("Vollständige lineare Schalenrechnung erforderlich.".into());
    }
    let mut kn = BTreeMap::<usize, Knoten>::new();
    let mut momenten_max_knm_m = [0_f64; 3];
    let mut q_normal_max_kn_m = 0_f64;
    let mut membran_max_kn_m = [0_f64; 3];
    let mut skala = 0.;
    let [_, l, _, h] = g.grenzen;
    let [ex, ez, _] = g.achsen;
    let nu = t.nu.ok_or("Querdehnzahl der Ersatzschale fehlt.")?;
    let steif = t.e_gpa * 1e6 * t.b / (1. - nu * nu);
    for a in &g.felder {
        let d = a.dreieck;
        let p = g.drehen(f.mitte[a.index]);
        if p.iter().any(|x| !x.is_finite()) {
            return Err("Ungültige Membran- oder Plattenkräfte.".into());
        }
        for j in 0..3 {
            membran_max_kn_m[j] = membran_max_kn_m[j].max(p[j].abs());
        }
        // Die Scheibenkraft bleibt konstant. M kann trotz verschwindendem
        // Schwerpunktwert in Platte und Ständern eine Querwirkung auslösen.
        let vf = crate::fem::Verlauf::neu(m, f, a.index)?;
        for (_, v) in gleichungen::feld::stellen(&d, |p| g.drehen(vf.bei(g.welt(p))))? {
            for j in 0..3 {
                momenten_max_knm_m[j] = momenten_max_knm_m[j].max(v[j + 3].abs());
            }
            q_normal_max_kn_m = q_normal_max_kn_m.max(v[6].hypot(v[7]));
        }
        let det =
            (d[1][0] - d[0][0]) * (d[2][1] - d[0][1]) - (d[1][1] - d[0][1]) * (d[2][0] - d[0][0]);
        if det.abs() < 1e-14 || !det.is_finite() {
            return Err("Zu kleines Schalendreieck.".into());
        }
        let mut eps = [0.; 3];
        for i in 0..3 {
            let j = m.schalen[a.index].0[i];
            let u = f.u[j];
            if u.iter().any(|v| !v.is_finite()) {
                return Err("Ungültige Knotenverschiebung.".into());
            }
            let ort = kn.entry(j).or_insert_with(|| Knoten {
                id: j,
                x_m: d[i][0],
                z_m: d[i][1],
                u_mm: dot(u, ex),
                w_mm: dot(u, ez),
                ..Default::default()
            });
            let b = d[(i + 1) % 3];
            let c = d[(i + 2) % 3];
            let dx = (b[1] - c[1]) / det;
            let dz = (c[0] - b[0]) / det;
            let x = (dx * p[0] + dz * p[2]) * 0.5 * det.abs();
            let z = (dx * p[2] + dz * p[1]) * 0.5 * det.abs();
            ort.h_kn += x;
            ort.n_kn += z;
            skala += x.abs() + z.abs();
            eps[0] += dx * ort.u_mm * 0.001;
            eps[1] += dz * ort.w_mm * 0.001;
            eps[2] += (dz * ort.u_mm + dx * ort.w_mm) * 0.001;
        }
        let soll = [
            steif * (eps[0] + nu * eps[1]),
            steif * (eps[1] + nu * eps[0]),
            steif * 0.5 * (1. - nu) * eps[2],
        ];
        if (0..3).any(|j| !nah(soll[j], p[j])) {
            return Err(format!(
                "Schale {} · Schnittgrößen, Verschiebungen und Material widersprechen sich.",
                a.index
            ));
        }
    }
    let knoten = kn.into_values().collect::<Vec<_>>();
    let mut fuss = [0.; 3];
    let mut kopf = [0.; 3];
    let mut druck_kn = 0.;
    let mut v_gegen_kn = [0.; 2];
    let mut zwischen = 0.;
    let mut oben = vec![];
    let mut unten = vec![];
    for a in &knoten {
        let p = if a.z_m <= EPS {
            unten.push((a.x_m, a.u_mm));
            &mut fuss
        } else {
            if nah(a.z_m, h) {
                oben.push((a.x_m, a.u_mm))
            } else {
                zwischen += a.h_kn.abs()
            }
            druck_kn += (-a.n_kn).max(0.);
            v_gegen_kn[usize::from(a.h_kn < 0.)] += a.h_kn.abs();
            &mut kopf
        };
        p[0] += a.h_kn;
        p[1] += a.n_kn;
        p[2] += (a.x_m - l * 0.5) * a.n_kn - a.z_m * a.h_kn;
    }
    let fehler = std::array::from_fn(|j| kopf[j] + fuss[j]);
    if fehler
        .iter()
        .any(|f| !f.is_finite() || f.abs() > EPS * (1. + skala) * (1. + l + h))
    {
        return Err("Kopf und Fuß der Wand stehen nicht im Gleichgewicht.".into());
    }
    if zwischen > 1e-7 * (1. + v_gegen_kn.iter().sum::<f64>()) {
        return Err(format!("Horizontale Zwischenlasten von {zwischen:.5} kN. Verfahren A erfordert den Lastangriff am Wandkopf. Den Lastpfad gesondert untersuchen."));
    }
    let uf = mittel(unten.clone())?;
    let uk = mittel(oben.clone())?;
    let streu = |p: &[(f64, f64)], u: f64| p.iter().map(|q| (q.1 - u).abs()).fold(0., f64::max);
    let spreizung_mm = streu(&oben, uk) + streu(&unten, uf);
    let spitze_mm = [1., -1.]
        .map(|s| {
            oben.iter()
                .map(|p| p.1 * s)
                .fold(f64::NEG_INFINITY, f64::max)
                - unten.iter().map(|p| p.1 * s).fold(f64::INFINITY, f64::min)
        })
        .into_iter()
        .fold(0., f64::max);
    Ok(Last {
        h_kn: kopf[0],
        n_kn: kopf[1],
        m_knm: kopf[2],
        druck_kn,
        v_gegen_kn,
        fuss,
        fehler,
        u_fem_mm: uk - uf,
        spitze_mm,
        spreizung_mm,
        quer_max: [
            momenten_max_knm_m[0],
            momenten_max_knm_m[1],
            momenten_max_knm_m[2].max(q_normal_max_kn_m),
        ],
        q_normal_max_kn_m,
        momenten_max_knm_m,
        knoten,
        membran_max_kn_m,
    })
}
