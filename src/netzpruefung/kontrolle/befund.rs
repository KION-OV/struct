//! Rückrechnung der transversalen Kraft eines Dreieckselements am Knoten.
//! Für ein lineares w gilt F_i = A grad(N_i) · Q_m. Keine Verteilung einer
//! Eckkraft auf eine fiktive Anschlussbreite.
use super::*;
use crate::{
    polygon::dot,
    system::{einheit, kreuz},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Hilfe {
    pub reference: Ort,
    pub refined: Ort,
    pub same_member: bool,
    pub distance_m: f64,
    pub peak_change_kn_m: f64,
    pub fixed_area_change_kn_m: f64,
    pub change_of_footprint_kn_m: f64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ort {
    pub area_m2: f64,
    pub corner_vectors: [[f64; 8]; 3],
    pub nodes: Vec<Knoten>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Knoten {
    pub index: usize,
    pub position_m: Punkt,
    pub support: bool,
    pub connected: BTreeSet<String>,
    pub opposite_m: f64,
    pub element_kn: f64,
    pub perpendicular_kn_m: f64,
    pub parallel_kn_m: f64,
    pub reconstruction_error_kn: f64,
}
impl Ort {
    fn neu(p: &Probe, m: &Netz, f: &fem::Fall) -> R<Self> {
        let i = p.index;
        let v = fem::Verlauf::neu(m, f, i)?;
        let q = &m.schalen[i].0;
        let pt: [Punkt; 3] = std::array::from_fn(|j| m.punkte[q[j]]);
        let area_m2 = norm(kreuz(minus(pt[1], pt[0]), minus(pt[2], pt[0]))) / 2.;
        let [x, y, z] = v.achsen;
        // Die Normale zur Gegenkante zeigt zum betrachteten Eckpunkt,
        // auch wenn das Dreieck abweichend von der Bezugsfläche umläuft.
        let orientierung = dot(kreuz(minus(pt[1], pt[0]), minus(pt[2], pt[0])), z).signum();
        let schub = std::array::from_fn(|j| x[j] * v.mitte[6] + y[j] * v.mitte[7]);
        let mut nodes = Vec::new();
        for (j, &index) in q.iter().enumerate() {
            let connected = m
                .schalen
                .iter()
                .filter(|t| t.0.contains(&index))
                .map(|t| t.2.clone())
                .chain(
                    m.staebe
                        .iter()
                        .filter(|t| t.0 == index || t.1 == index)
                        .map(|t| t.4.clone()),
                )
                .collect();
            let d = minus(pt[(j + 2) % 3], pt[(j + 1) % 3]);
            let opposite_m = norm(d);
            let richtung = einheit(d);
            let perpendicular_kn_m = orientierung * dot(kreuz(z, richtung), schub);
            let parallel_kn_m = dot(richtung, schub);
            let element_kn = *f
                .schalen
                .get(i)
                .and_then(|a| a.get(j))
                .ok_or("Schalenknotenkräfte fehlen.")?;
            let rest = (element_kn - 0.5 * opposite_m * perpendicular_kn_m).abs();
            if !rest.is_finite() || rest > 1e-6 + 1e-8 * element_kn.abs() {
                return Err(format!("{} · Querkraft in Element {i} widerspricht der Elementknotenkraft an K{index} um {rest:.6} kN.",p.id));
            }
            nodes.push(Knoten {
                index,
                position_m: pt[j],
                support: m.lager.contains(&index),
                connected,
                opposite_m,
                element_kn,
                perpendicular_kn_m,
                parallel_kn_m,
                reconstruction_error_kn: rest,
            });
        }
        nodes.sort_by(|a, b| {
            b.connected
                .len()
                .cmp(&a.connected.len())
                .then(b.support.cmp(&a.support))
                .then(b.element_kn.abs().total_cmp(&a.element_kn.abs()))
        });
        Ok(Self {
            area_m2,
            corner_vectors: pt.map(|p| v.bei(p)),
            nodes,
        })
    }
}
impl Hilfe {
    pub(super) fn neu(
        fall: &Fall,
        m: &Netz,
        f: &fem::Fall,
        b: &Netz,
        g: &fem::Fall,
    ) -> R<Option<Self>> {
        let Some(z) = fall.rows.get("Schale |Q|") else {
            return Ok(None);
        };
        let (Some(a), Some(n), Some(w)) = (&z.reference, &z.refined, &z.at_reference_peak) else {
            return Err("Gleiche Ausgangsfläche für die Querkraftspitze fehlt.".into());
        };
        Ok(Some(Self {
            reference: Ort::neu(a, m, f)?,
            refined: Ort::neu(n, b, g)?,
            same_member: a.id == n.id,
            distance_m: norm(minus(n.xyz_m, a.xyz_m)),
            peak_change_kn_m: n.value - a.value,
            fixed_area_change_kn_m: w.value - a.value,
            change_of_footprint_kn_m: n.value - w.value,
        }))
    }
    pub(super) fn erklaerung(&self) -> String {
        format!("{} · Abstand der Elementmitten {:.4} m. Δ der Spitzen {:+.2} kN/m. Auf derselben Ausgangsfläche {:+.2} kN/m. Zur neuen Spitze kommen {:+.2} kN/m durch den Wechsel der Vergleichsfläche hinzu.",
        if self.same_member {"Gleiches Bauteil"}else{"Spitze wechselt das Bauteil"},self.distance_m,self.peak_change_kn_m,
        self.fixed_area_change_kn_m,self.change_of_footprint_kn_m)
    }
}
