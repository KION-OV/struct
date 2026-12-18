use super::*;
type Ort = [f64; 3];
fn bild(d: &V, out: &mut String, punkte: &[Ort], ansicht: usize) -> R<()> {
    let proj = |[x, y, z]: Ort| match ansicht {
        0 => [x, -y],
        1 => [x, -z],
        2 => [y, -z],
        _ => [(x - y) * 0.8660254037844386, (x + y) * 0.5 - z],
    };
    let p = punkte.iter().copied().map(proj).collect::<Vec<_>>();
    let mut lo = [f64::INFINITY; 2];
    let mut hi = [f64::NEG_INFINITY; 2];
    for q in &p {
        for i in 0..2 {
            lo[i] = lo[i].min(q[i]);
            hi[i] = hi[i].max(q[i])
        }
    }
    let faktor = (470. / (hi[0] - lo[0]).max(1e-8)).min(196. / (hi[1] - lo[1]).max(1e-8));
    let umrechnung = |v: &V| -> R<[f64; 2]> {
        let i = v.as_u64().ok_or("Ungültige Knotenkennung.")? as usize;
        let q = p.get(i).ok_or("Knoten im Modellbild fehlt.")?;
        Ok(std::array::from_fn(|j| {
            [270., 121.][j] + faktor * ((q[j] - lo[j]) - 0.5 * (hi[j] - lo[j]))
        }))
    };
    let name = [
        "Grundriss XY",
        "Aufriss XZ",
        "Aufriss YZ",
        "Räumliches Modell",
    ][ansicht];
    let _=write!(out,"<figure><figcaption>{name}</figcaption><svg viewBox='0 0 540 252' aria-label='{name}' role='img' xmlns='http://www.w3.org/2000/svg'>");
    for fl in seq(&d["faces"]) {
        let e = &fl[0];
        let [a, b] = umrechnung(&e[0])?;
        let [c, y] = umrechnung(&e[1])?;
        let [x, z] = umrechnung(&e[2])?;
        let _=write!(out,"<path class='shell' d='M{a:.2} {b:.2} L{c:.2} {y:.2} L{x:.2} {z:.2} Z'><title>{}</title></path>",txt(&fl[2]));
        begrenzen(out)?;
    }
    for st in seq(&d["bars"]) {
        let [a, b] = umrechnung(&st[0])?;
        let [c, y] = umrechnung(&st[1])?;
        let _ = write!(
            out,
            "<path class='bar' d='M{a:.2} {b:.2} L{c:.2} {y:.2}'><title>{}</title></path>",
            txt(&st[4])
        );
        begrenzen(out)?;
    }
    let mut orte = BTreeSet::new();
    for k in seq(&d["supportNodes"]) {
        let [x, y] = umrechnung(k)?;
        let _ = write!(
            out,
            "<path class='lager' d='M{x:.2} {y:.2} l-5 9 h10 Z'><title>K{}</title></path>",
            txt(k)
        );
        if orte.insert(((x / 44.).round() as i32, (y / 16.).round() as i32)) && orte.len() <= 36 {
            let _ = write!(
                out,
                "<text x='{x:.2}' y='{:.2}' text-anchor='middle'>K{}</text>",
                y + 21.,
                txt(k)
            );
        }
    }
    out.push_str("</svg></figure>");
    Ok(())
}
pub(super) fn modell(d: &V, out: &mut String) -> R<()> {
    let mut punkte = Vec::new();
    let mut min = [f64::INFINITY; 3];
    let mut max = [f64::NEG_INFINITY; 3];
    for p in seq(&d["pointsM"]) {
        let mut q = [0.; 3];
        for i in 0..3 {
            q[i] = p[i].as_f64().ok_or("Ungültiger Knoten im Modell.")?;
            min[i] = min[i].min(q[i]);
            max[i] = max[i].max(q[i]);
        }
        punkte.push(q)
    }
    if punkte.is_empty() {
        return Err("Modell ohne Knoten.".into());
    }
    let [x, y, z]: Ort = std::array::from_fn(|i| max[i] - min[i]);
    let wahl = if z <= x.min(y) {
        0
    } else if y <= x {
        1
    } else {
        2
    };
    out.push_str("<div class='bild'>");
    bild(d, out, &punkte, 3)?;
    bild(d, out, &punkte, wahl)?;
    let _=write!(out,"</div><p class='klein'>Unverformtes Netz · Stäbe dunkelblau · Schalen türkis · Auflager orange · Ausdehnung XYZ {} / {} / {} m. Beschriftung je nach Platz. Die Darstellung ist nicht maßstäblich.</p>",dez(x),dez(y),dez(z));
    Ok(())
}
