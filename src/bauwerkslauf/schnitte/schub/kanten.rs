//! An einer durchgehenden Knotenreihe sind die Randwirkung auf der Linie
//! und die gesamte Anschlussaktion verschieden. Die lokale Arbeit der
//! Q*-Spur wird auf allen Kanten des betrachteten Ufers integriert.
//! Für jede lineare Testfunktion N_i muss gelten
//!
//!   Anschluss_i = Spur_i + übrige Kanten_i + Projektion_i.
//!
//! Auch die Hutfunktionen der Auswertestationen werden einmal physisch
//! und einmal als Interpolation an den FE-Knoten bilanziert. Beides
//! stimmt nur überein, wenn ihre Knicke auf Netzknoten liegen.
use super::*;

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Ast {
    pub to_node: usize,
    pub to_m: Punkt,
    pub contributions: usize,
    pub shear_kn: f64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Knoten {
    pub node: usize,
    pub x_m: f64,
    pub xyz_m: Punkt,
    pub trace_kn: f64,
    pub branch_kn: f64,
    pub projected_kn: f64,
    pub face_load_kn: f64,
    pub side_kn: f64,
    pub residual_kn: f64,
    /// Ein Eintrag je weiterer Netzkante. Bei einer inneren Kante stehen
    /// hier beide Normalspuren zusammen, also nur der Sprung.
    pub branches: Vec<Ast>,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Station {
    pub nodal_trace_kn: f64,
    pub interpolation_kn: f64,
    pub branch_kn: f64,
    pub projected_kn: f64,
    pub residual_kn: f64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Bilanz {
    pub nodes: Vec<Knoten>,
    pub trace_kn: f64,
    pub side_kn: f64,
    pub branch_kn: f64,
    pub branch_abs_kn: f64,
    pub projected_kn: f64,
    pub projected_abs_kn: f64,
    pub max_residual_kn: f64,
    pub interpolation_abs_kn: f64,
    pub interpolation_sum_kn: f64,
    pub interpolation_first_moment_knm: f64,
}

fn rest(r: f64, skala: f64, ort: &str) -> R<f64> {
    if !r.is_finite() || !skala.is_finite() || r.abs() > 2e-6 + 2e-9 * skala.abs() {
        return Err(format!(
            "Schubkontrolle · {ort} · offene Kantenbilanz {r:.6e}."
        ));
    }
    Ok(r.abs())
}

#[allow(clippy::too_many_arguments)]
pub(super) fn rechnen(
    faces: &[usize],
    positiv: bool,
    m: &Netz,
    basis: [Punkt; 3],
    achsen: [Punkt; 3],
    reihe: &naht::Anschluss,
    feld: &[Option<Feld>],
    stationen: &mut [zonen::Station],
) -> R<Bilanz> {
    let sign = if positiv { -1. } else { 1. };
    let mut b = Bilanz::default();
    let mut index = BTreeMap::new();
    for kn in &reihe.nodes {
        if index.insert(kn.index, b.nodes.len()).is_some() {
            return Err("Doppelter Knoten an der Messlinie.".into());
        }
        let v = if positiv { kn.positive } else { kn.negative };
        b.nodes.push(Knoten {
            node: kn.index,
            x_m: kn.x_m,
            xyz_m: kn.xyz_m,
            side_kn: dot([v[0], v[1], v[2]], achsen[2]),
            ..Default::default()
        });
    }
    let mut aeste = BTreeMap::<(usize, usize), Ast>::new();
    for &i in faces {
        let f = feld
            .get(i)
            .and_then(Option::as_ref)
            .ok_or("Fehlendes Schubfeld am Anschluss.")?;
        let e = &m.schalen[i].0;
        if e.len() != 3 {
            return Err("Kantenbilanz benötigt ebene Dreiecke.".into());
        }
        for j in 0..3 {
            let Some(&k) = index.get(&e[j]) else { continue };
            let node = &mut b.nodes[k];
            node.face_load_kn += f.flaechenlast[j];
            node.projected_kn += sign * f.projektion[j];
            for v in [(j + 1) % 3, (j + 2) % 3] {
                let t = minus(m.punkte[e[v]], node.xyz_m);
                let innen = minus(m.punkte[e[3 - j - v]], node.xyz_m);
                // Außenvektor mit Kantenlänge. Die Knotennummerierung
                // des ursprünglichen FE darf auch rechtsläufig sein.
                let a = kreuz(t, basis[2]);
                let n = mal(a, -dot(innen, a).signum());
                let q = std::array::from_fn(|h| (2. * f.ecken[j][h] + f.ecken[v][h]) / 6.);
                let wert = sign * produkt(q, [dot(n, basis[0]), dot(n, basis[1])]);
                if index.contains_key(&e[v]) {
                    node.trace_kn += wert;
                } else {
                    let p = aeste.entry((k, e[v])).or_insert_with(|| Ast {
                        to_node: e[v],
                        to_m: m.punkte[e[v]],
                        ..Default::default()
                    });
                    p.shear_kn += wert;
                    p.contributions += 1;
                }
            }
        }
    }
    for ((k, _), ast) in aeste {
        if ast.contributions > 2 {
            return Err("Mehr als zwei Dreiecke derselben Schale an einer Kante.".into());
        }
        b.branch_abs_kn += ast.shear_kn.abs();
        b.nodes[k].branch_kn += ast.shear_kn;
        // Gegensinnige innere Spuren bleiben in der Bilanz enthalten,
        // aber ihre Rundungsreste belegen keine eigene Einleitung.
        if ast.shear_kn.abs() > 1e-9 {
            b.nodes[k].branches.push(ast);
        }
    }
    for k in &mut b.nodes {
        k.side_kn -= sign * k.face_load_kn;
        k.residual_kn = k.side_kn - k.trace_kn - k.branch_kn - k.projected_kn;
        b.max_residual_kn = b.max_residual_kn.max(rest(
            k.residual_kn,
            k.side_kn.abs() + k.trace_kn.abs() + k.branch_kn.abs() + k.projected_kn.abs(),
            &format!("Knoten {}", k.node),
        )?);
        b.trace_kn += k.trace_kn;
        b.branch_kn += k.branch_kn;
        b.projected_kn += k.projected_kn;
        b.projected_abs_kn += k.projected_kn.abs();
        b.side_kn += k.side_kn;
    }
    let mut uebertragen = 0.;
    let mut spur = 0.;
    let mut skala = 0.;
    let mut laenge: f64 = 0.;
    for s in stationen {
        let mut r = Station::default();
        for &(i, w) in &s.nodes {
            let k = &b.nodes[index[&i]];
            r.nodal_trace_kn += w * k.trace_kn;
            r.branch_kn += w * k.branch_kn;
            r.projected_kn += w * k.projected_kn;
        }
        let ziel = s.corrected_side_shear_kn.ok_or("Anschlusswirkung fehlt.")?;
        r.interpolation_kn = r.nodal_trace_kn - s.recovered_weighted_kn;
        r.residual_kn = ziel - r.nodal_trace_kn - r.branch_kn - r.projected_kn;
        let l = ziel.abs() + r.nodal_trace_kn.abs() + r.branch_kn.abs() + r.projected_kn.abs();
        b.max_residual_kn = b.max_residual_kn.max(rest(r.residual_kn, l, "Station")?);
        b.interpolation_abs_kn += r.interpolation_kn.abs();
        b.interpolation_sum_kn += r.interpolation_kn;
        b.interpolation_first_moment_knm += r.interpolation_kn * s.x_m;
        uebertragen += ziel;
        spur += s.recovered_weighted_kn;
        skala += l;
        laenge = laenge.max(s.x_m);
        s.transfer = r;
    }
    for r in [
        uebertragen - b.side_kn,
        spur - b.trace_kn,
        b.interpolation_sum_kn,
    ] {
        b.max_residual_kn = b.max_residual_kn.max(rest(r, skala, "Knotenreihe")?);
    }
    rest(
        b.interpolation_first_moment_knm,
        skala * laenge,
        "Erstes Moment",
    )?;
    Ok(b)
}
