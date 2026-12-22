use super::*;
use crate::{
    polygon::{dot, ringe},
    system::{einheit, kreuz, minus},
};
const EPS: f64 = 1e-7;
const Z: Punkt = [0., 0., 1.];
pub(super) fn masse(a: &Körper, s: &System) -> R<[f64; 3]> {
    if a.rolle != Rolle::Tragend
        || a.gesperrt
        || s.schichtplatten.contains_key(&a.id)
        || !a.flaeche
        || a.bogen.is_some()
        || a.stahlprofil.is_some()
        || a.kaltprofil.is_some()
        || a.beton_gurt.is_some()
        || s.profile.values().any(|v| v.ids.contains(&a.id))
        || s.profile.contains_key(&a.id)
        || !positiv(a.b)
        || s.teile.iter().filter(|v| v.id == a.id).count() != 1
    {
        return Err("Eindeutige ebene tragende Wand ohne Sonderprofil auswählen".into());
    }
    let r = ringe(a)?;
    if r.len() != 1 || r[0].len() != 4 {
        return Err(
            "Nur einzelne Rechteckwand ohne Öffnungen. Wandpfeiler getrennt modellieren".into(),
        );
    }
    let p = &r[0];
    let mut l = 0.;
    let mut h = 0.;
    for j in 0..4 {
        let d = minus(p[(j + 1) % 4], p[j]);
        let g = minus(p[(j + 3) % 4], p[j]);
        let b = d[0].hypot(d[1]);
        if (b > EPS && d[2].abs() > EPS)
            || dot(d, g).abs() > EPS
            || dot(d, d) < EPS
            || dot(minus(d, minus(p[(j + 2) % 4], p[(j + 3) % 4])), d).abs() > EPS
        {
            return Err("Nur lotrechte Rechtecke mit horizontaler Lagerfuge".into());
        }
        if b > EPS {
            l = b
        } else {
            h = d[2].abs()
        }
    }
    if l <= EPS || h <= EPS {
        return Err("Wandhöhe und Länge prüfen".into());
    }
    Ok([l, h, a.b])
}
#[derive(Clone, Copy, Serialize)]
struct Teil {
    element: usize,
    von: f64,
    bis: f64,
    z: f64,
}
fn linie(
    m: &Netz,
    id: &str,
    x: Punkt,
    start: Punkt,
    b: f64,
    z: f64,
    oben: bool,
    t: f64,
) -> R<Vec<Teil>> {
    let mut teile = vec![];
    for (i, (k, d, a)) in m.schalen.iter().enumerate() {
        if a != id {
            continue;
        }
        if k.len() != 3 || m.segmentbasis.contains_key(&i) || (*d - t).abs() > EPS {
            return Err("Nur Dreiecksschalen gleicher Dicke und Basis".into());
        }
        let mut schnitt = vec![];
        for j in 0..3 {
            let p = *m.punkte.get(k[j]).ok_or("Schalenknoten fehlt")?;
            let q = *m.punkte.get(k[(j + 1) % 3]).ok_or("Schalenknoten fehlt")?;
            // Einseitige Grenzwerte an horizontalen Netzkanten.
            let seite = |v: f64| if (v - z).abs() < EPS { !oben } else { v > z };
            if seite(p[2]) != seite(q[2]) {
                let a = dot(minus(p, start), x);
                let b = dot(minus(q, start), x);
                schnitt.push(a + (b - a) * ((z - p[2]) / (q[2] - p[2])).clamp(0., 1.));
            }
        }
        if let [a, c] = schnitt[..] {
            if (a - c).abs() > EPS {
                teile.push(Teil {
                    element: i,
                    von: a.min(c),
                    bis: a.max(c),
                    z,
                })
            }
        }
    }
    teile.sort_by(|a, b| a.von.total_cmp(&b.von));
    let mut end = 0.;
    for p in &teile {
        if (p.von - end).abs() > EPS {
            return Err(format!(
                "Lücke oder Überdeckung im Wandschnitt bei z={z:.4} m"
            ));
        }
        end = p.bis;
    }
    if (end - b).abs() > EPS {
        return Err(format!("Schnittlinie bei z={z:.4} m unvollständig"));
    }
    Ok(teile)
}
fn integrieren(
    teile: &[Teil],
    m: &Netz,
    f: &crate::fem::Fall,
    b: f64,
    ax: [Punkt; 3],
    x: Punkt,
    start: Punkt,
) -> R<Schnitt> {
    let [u, v, _] = ax;
    let (a, c) = (u[2], v[2]);
    let (r, s) = (dot(u, x), dot(v, x));
    let mut sum = Schnitt::default();
    for p in teile {
        // Der Schwerpunkt ist im Allgemeinen kein Punkt auf der
        // Schnittlinie. Das affine Q und auch die quadratischen
        // Biegemomente der angereicherten Platte exakt integrieren.
        let feld = crate::fem::Verlauf::neu(m, f, p.element)?;
        let [l, c0, r0] = [p.von, 0.5 * (p.von + p.bis), p.bis]
            .map(|s| feld.bei([start[0] + s * x[0], start[1] + s * x[1], p.z]));
        let [nx, ny, nxy, mx, my, mxy, qx, qy] =
            std::array::from_fn(|j| (l[j] + 4. * c0[j] + r0[j]) / 6.);
        let dx = p.bis - p.von;
        let normal = -(nx * a * a + ny * c * c + 2. * nxy * a * c) * dx;
        sum.n += normal;
        sum.mw += normal * ((p.von + p.bis - b) / 2.);
        sum.m += (mx * a * a + my * c * c + 2. * mxy * a * c) * dx;
        sum.v += (nx * r * a + ny * s * c + nxy * (r * c + s * a)) * dx;
        sum.q += (qx * a + qy * c) * dx;
    }
    Ok(sum)
}
pub(super) fn lesen(id: &str, s: &System, (m, l): (&Netz, &Lauf)) -> R<(Vec<Fall>, Value)> {
    let t = s
        .teile
        .iter()
        .find(|t| t.id == id)
        .ok_or("FEM-Wand wählen")?;
    let [b, h, d] = masse(t, s)?;
    let n = s
        .norm
        .as_ref()
        .ok_or("EN-1990-Basis und Kombinationen fehlen")?;
    if m.regelstand != hash(&(n, &m.design, &s.kombinationen))
        || l.faelle.len() != m.faelle.len()
        || m.design.is_empty()
    {
        return Err("Lastzuordnung veraltet oder unvollständig".into());
    }
    let ax = *m.rahmen.get(id).ok_or("Lokale Wandbasis fehlt")?;
    if ax[2][2].abs() > EPS || ax.iter().any(|v| (dot(*v, *v) - 1.).abs() > EPS) {
        return Err("Keine lotrechte Schalenbasis".into());
    }
    let x = einheit(kreuz(Z, ax[2]));
    let r = ringe(t)?;
    let mut start = r[0][0];
    for &p in &r[0] {
        if dot(p, x) < dot(start, x) {
            start[0] = p[0];
            start[1] = p[1]
        }
        start[2] = start[2].min(p[2]);
    }
    let mut linien = vec![];
    for (z, oben) in [(0., true), (h / 2., false), (h / 2., true), (h, false)] {
        linien.push(linie(m, id, x, start, b, z + start[2], oben, d)?);
    }
    let mut out = vec![];
    for k in m
        .design
        .iter()
        .filter(|d| matches!(d.kind, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ"))
    {
        let i = m
            .faelle
            .iter()
            .position(|v| v == &k.case)
            .ok_or("Fall fehlt im Netz")?;
        let mut werte = [Schnitt::default(); 4];
        for (a, row) in werte.iter_mut().zip(&linien) {
            *a = integrieren(row, m, &l.faelle[i], b, ax, x, start)?
        }
        out.push(Fall {
            name: k.case.clone(),
            art: k.kind.into(),
            bezug: json!({"index":i,"combination":k}),
            werte,
        })
    }
    Ok((
        out,
        json!({"origin":start,"horizontal":x,"vertical":Z,"basis":ax,"cuts":linien,"material":t.material,"storey":t.geschoss,"E_MPa":t.e_gpa*1000.,"method":"one-sided raw triangle field, Simpson line integral","innerRotations":m.innenrotation,"rules":m.regelstand}),
    ))
}
