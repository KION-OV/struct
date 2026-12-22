use super::*;
use crate::{
    bauwerkslauf::schnitte::wandufer::{Wandstreifen, KOMPONENTEN, METHODE},
    polygon::dot,
    system::{einheit, kreuz, minus},
};
const EPS: f64 = 1e-7;
const Z: Punkt = [0., 0., 1.];
pub(super) fn masse(a: &Körper, s: &System, abschnitt: Option<&Pfeiler>) -> R<[f64; 3]> {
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
    let bild = pfeiler::Bild::neu(a)?;
    let g = bild.kasten(abschnitt);
    bild.flaeche(g)?;
    Ok([g[1] - g[0], g[3] - g[2], a.b])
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
            let von = a.min(c).max(0.);
            let bis = a.max(c).min(b);
            if bis - von > EPS {
                teile.push(Teil {
                    element: i,
                    von,
                    bis,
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
// In der EC6-Eingabe gilt Druck positiv, Mw verwendet den Hebel der
// Druckkraft. Mt beansprucht einen eigenen, hier nicht geführten Nachweis.
fn druck([n, v, q, m, _, mw]: [f64; 6]) -> Schnitt {
    Schnitt {
        n: -n,
        m,
        mw: -mw,
        v,
        q,
    }
}
fn abgleich(a: &Schnitt, b: &Schnitt) -> R<()> {
    let s = |v: &Schnitt| [v.n, v.v, v.q, v.m, v.mw];
    if s(a)
        .into_iter()
        .zip(s(b))
        .any(|(x, y)| (x - y).abs() > 1e-7 + 1e-8 * x.abs())
    {
        return Err(
            "Wandschnitt · Richtung oder Hebelarm des Feldintegrals widersprüchlich.".into(),
        );
    }
    Ok(())
}
pub(super) fn lesen(w: &Wand, s: &System, (m, l): (&Netz, &Lauf)) -> R<(Vec<Fall>, Value)> {
    let id = w.objekt.as_str();
    let t = s
        .teile
        .iter()
        .find(|t| t.id == id)
        .ok_or("FEM-Wand wählen")?;
    let [b, h, d] = masse(t, s, w.pfeiler.as_ref())?;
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
    let bild = pfeiler::Bild::neu(t)?;
    if dot(x, bild.x) < 1. - 1e-8 {
        return Err("Richtung des Wandpfeilers stimmt nicht mit der Schalenbasis überein.".into());
    }
    let g = bild.kasten(w.pfeiler.as_ref());
    let start = [
        bild.start[0] + x[0] * g[0],
        bild.start[1] + x[1] * g[0],
        bild.start[2] + g[2],
    ];
    let mut schnitte = vec![(0., true), (h / 2., false), (h / 2., true), (h, false)];
    if let Some(q) = &w.pfeiler {
        let mut zz = q.zusatzhoehen_m.clone();
        zz.sort_by(f64::total_cmp);
        zz.dedup_by(|a, b| (*a - *b).abs() < EPS);
        for z in zz.into_iter().filter(|z| (*z - h / 2.).abs() > EPS) {
            schnitte.extend([(z, false), (z, true)]);
        }
    }
    let mut linien = Vec::new();
    let mut kontrolle = Vec::new();
    for &(z, oben) in &schnitte {
        linien.push(linie(m, id, x, start, b, z + start[2], oben, d)?);
        let a = [start[0], start[1], start[2] + z];
        let ende = [a[0] + x[0] * b, a[1] + x[1] * b, a[2]];
        kontrolle.push(Wandstreifen::neu(s, m, id, a, ende, oben)?);
    }
    let mut out = vec![];
    for k in m
        .design
        .iter()
        .filter(|d| matches!(d.kind, "ULS_STR" | "SLS_CHAR" | "SLS_FREQ" | "SLS_QP"))
    {
        let i = m
            .faelle
            .iter()
            .position(|v| v == &k.case)
            .ok_or("Fall fehlt im Netz")?;
        let mut werte = [Schnitt::default(); 4];
        let mut pruefung = vec![];
        let mut lesen = |j: usize| -> R<Schnitt> {
            let roh = integrieren(&linien[j], m, &l.faelle[i], b, ax, x, start)?;
            let vergleich = kontrolle[j].vergleichen(s, m, &l.faelle[i], i)?;
            abgleich(&druck(vergleich.raw), &roh)?;
            let quelle = if vergleich.balanced.is_some() {
                "nodalCorrected"
            } else {
                "rawOnly"
            };
            let ansatz = vergleich.balanced.map(druck).unwrap_or(roh);
            pruefung.push(json!({"heightM":schnitte[j].0,"above":schnitte[j].1,"used":quelle,"control":vergleich,"compressionPositive":ansatz}));
            Ok(ansatz)
        };
        for (j, a) in werte.iter_mut().enumerate() {
            *a = lesen(j)?;
        }
        let mut zusatz = Vec::new();
        for (j, &(z, oben)) in schnitte.iter().enumerate().skip(4) {
            zusatz.push((z, oben, lesen(j)?));
        }
        let fuss = weg(&linien[0], m, &l.faelle[i], b, x, start)?;
        let kopf = weg(&linien[3], m, &l.faelle[i], b, x, start)?;
        let du = minus(kopf, fuss);
        let verschiebung = [dot(du, x), dot(du, ax[2]), -du[2]];
        let ziel = w.wege.as_ref().filter(|q| q.familie == k.kind);
        let ratio = ziel.map(|p| [0, 1, 2].map(|j| verschiebung[j].abs() / p.grenze_mm[j]));
        out.push(Fall {
            name: k.case.clone(),
            art: k.kind.into(),
            zusatz,
            bezug: json!({"index":i,"combination":k,"sectionControl":pruefung,"movement":{"baseMeanXYZmm":fuss,"topMeanXYZmm":kopf,
                "horizontalNormalShorteningMm":verschiebung,"relativeHorizontal":verschiebung[0]/(1000.*h),
                "target":ziel,"ratios":ratio,"exceeded":ratio.is_some_and(|r|r.iter().any(|u|*u>1.))}}),
            werte,
        })
    }
    Ok((
        out,
        json!({"origin":start,"grossOrigin":bild.start,"boundsM":g,"netWallAreaM2":bild.netto,"pierAreaM2":b*h,"contoursM":bild.rand,"coordinatesHeightSide":schnitte,"horizontal":x,"vertical":Z,"basis":ax,"cuts":linien,"material":t.material,"storey":t.geschoss,"E_MPa":t.e_gpa*1000.,"method":METHODE,"controlOrder":KOMPONENTEN,"references":kontrolle,"innerRotations":m.innenrotation,"rules":m.regelstand}),
    ))
}

// Längenmittel der linearen Verschiebungen auf dem tatsächlichen
// Horizontalabschnitt. Der Schwerpunkt eines angeschnittenen Dreiecks
// hat im Allgemeinen eine andere Lage als die Mitte der Schnittlinie.
fn weg(teile: &[Teil], m: &Netz, f: &crate::fem::Fall, b: f64, x: Punkt, start: Punkt) -> R<Punkt> {
    let mut sum = [0.; 3];
    for a in teile {
        let k = &m.schalen[a.element].0;
        let [i, j, h] = [k[0], k[1], k[2]];
        let p = [i, j, h].map(|i| [dot(minus(m.punkte[i], start), x), m.punkte[i][2] - start[2]]);
        let [u, v] = gleichungen::feld::wand::uv(p, [(a.von + a.bis) / 2., a.z - start[2]]);
        if !(u >= -1e-6 && v >= -1e-6 && u + v <= 1. + 1e-6) {
            return Err("Wegmessung außerhalb der FEM-Fläche.".into());
        }
        for (k, g) in [(i, 1. - u - v), (j, u), (h, v)] {
            let d = f.u.get(k).ok_or("Knotenweg im Wandschnitt fehlt.")?;
            for j in 0..3 {
                sum[j] += d[j] * g * (a.bis - a.von) / b;
            }
        }
    }
    if !sum.iter().all(|v| v.is_finite()) {
        return Err("Ungültiges Wegmittel am Pfeiler.".into());
    }
    Ok(sum)
}
