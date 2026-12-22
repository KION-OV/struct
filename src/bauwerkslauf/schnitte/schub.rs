//! Lokale Gegenrechnung der Schalenquerkräfte. Die FEM-Lösung bleibt
//! unverändert. Zwischen den Dreiecken wird ein lineares Normalspurenfeld
//! aus den Kraftanteilen rekonstruiert. Keine Glättung von Eckspitzen.
use super::*;
use std::sync::Arc;
mod topologie;
use topologie::{kante, Gebiet};
mod gleichgewicht;
pub(crate) mod kanten;
mod sicht;
pub(crate) mod tragfluss;
pub(crate) mod vergleich;
pub(crate) mod zonen;

type XY = [f64; 2];
fn produkt(a: XY, b: XY) -> f64 {
    a[0] * b[0] + a[1] * b[1]
}
fn ab(a: XY, b: XY) -> XY {
    [a[0] - b[0], a[1] - b[1]]
}
fn betrag(a: XY) -> f64 {
    a[0].hypot(a[1])
}

/// Q* ist in lokalen Bauteilachsen affin (BDM1). Zwei unabhängige
/// Normalspuren in jeder Ecke bestimmen alle sechs Koeffizienten.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Feld {
    pub ecken: [XY; 3],
    pub flaechenlast: Punkt,
    /// Zusätzlich in den Innenstern eingeleitete, vorzeichenrichtige
    /// Knotenanteile. Sie sind keine ursprünglich angesetzte Flächenlast.
    pub projektion: Punkt,
    pub abstand: f64,
    pub sternlast: f64,
    pub sprung: f64,
    pub eckanteil: f64,
}
impl Feld {
    pub fn bei(&self, n: Punkt) -> XY {
        std::array::from_fn(|j| (0..3).map(|k| n[k] * self.ecken[k][j]).sum())
    }
    pub fn ort(&self, m: &Netz, i: usize, p: Punkt) -> XY {
        let q = &m.schalen[i].0;
        let a = m.punkte[q[0]];
        let [b, c, u] = [m.punkte[q[1]], m.punkte[q[2]], p].map(|v| minus(v, a));
        let z = kreuz(b, c);
        let x = dot(kreuz(u, c), z) / dot(z, z);
        let y = dot(kreuz(b, u), z) / dot(z, z);
        self.bei([1. - x - y, x, y])
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Spitze {
    pub value_kn_m: f64,
    pub face: usize,
    pub node: usize,
    pub xyz_m: Punkt,
    pub raw: XY,
    pub recovered: XY,
    pub affected_by_corner: bool,
    pub interior_projection: bool,
}
impl Spitze {
    fn setzen(&mut self, v: f64, i: usize, j: usize, m: &Netz, roh: XY, q: &Feld, k: usize) {
        if v > self.value_kn_m || self.value_kn_m == 0. {
            *self = Self {
                value_kn_m: v,
                face: i,
                node: j,
                xyz_m: m.punkte[j],
                raw: roh,
                recovered: q.ecken[k],
                affected_by_corner: q.eckanteil > 1e-7,
                interior_projection: q.sternlast > 1e-7,
            };
        }
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Befund {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub section_flux: Option<tragfluss::Nachweis>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh: Option<Vergleich>,
    pub faces: usize,
    pub area_m2: f64,
    pub axes: [Punkt; 3],
    pub load_indices: Vec<usize>,
    pub edge_load_indices: Vec<usize>,
    pub projected_line_indices: Vec<usize>,
    pub edge_load_kn: f64,
    pub face_load_kn: f64,
    pub bed_kn: f64,
    pub pad_kn: f64,
    pub interior_kn: f64,
    pub interior_abs_kn: f64,
    pub trace_kn: f64,
    pub trace_abs_kn: f64,
    pub corner_abs_kn: f64,
    pub corner_nodes: Vec<usize>,
    pub projected_nodes: usize,
    pub max_vertex_residual_kn: f64,
    pub max_cell_residual_kn: f64,
    pub max_trace_residual_kn: f64,
    pub max_fem_residual_kn: f64,
    pub force_residual_kn: f64,
    pub raw_rms_kn_m: f64,
    pub recovered_rms_kn_m: f64,
    pub discrepancy_rms_kn_m: f64,
    pub raw_peak: Spitze,
    pub recovered_peak: Spitze,
    pub discrepancy_peak: Spitze,
    pub limit_kn_m: Option<f64>,
    pub peak_limit_kn_m: Option<f64>,
    pub rms_exceeded: Option<bool>,
    pub peak_exceeded: Option<bool>,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Vergleich {
    pub difference_rms_kn_m: f64,
    pub max_difference_kn_m: f64,
    pub at_m: Punkt,
    pub faces: [usize; 2],
    pub reference: XY,
    pub refined: XY,
    pub area_m2: f64,
    pub rms_limit_kn_m: Option<f64>,
    pub max_limit_kn_m: Option<f64>,
    pub rms_exceeded: Option<bool>,
    pub max_exceeded: Option<bool>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Zeile {
    pub case: String,
    pub family: &'static str,
    pub members: BTreeMap<String, Befund>,
    #[serde(skip)]
    pub feld: Arc<Vec<Option<Feld>>>,
    #[serde(skip)]
    pub schnitt: BTreeMap<usize, tragfluss::Feld6>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Kontrolle {
    pub schema: &'static str,
    pub run: String,
    pub formulation: &'static str,
    pub method: &'static str,
    pub design_approved: bool,
    pub open: BTreeMap<String, String>,
    pub cases: Vec<Zeile>,
}
impl Kontrolle {
    // Nach den Linien- und Feldvergleichen nur die 3D-Daten des
    // dargestellten Laufs halten, keine parallelen Raster für B und fein.
    pub(crate) fn raster_freigeben(&mut self) {
        for z in &mut self.cases {
            z.feld = Arc::default();
            z.schnitt.clear();
        }
    }
    pub(crate) fn neu(
        s: &System,
        run: &str,
        m: &Netz,
        l: &Lauf,
        stop: &AtomicBool,
    ) -> R<Option<Self>> {
        if !s.schubkontrolle && !s.innenrotation {
            return Ok(None);
        }
        if m.schalen.is_empty() || l.faelle.len() != m.faelle.len() {
            return Err("Für die Schubkontrolle fehlen Schalen oder berechnete Lastfälle.".into());
        }
        let mut gruppen = BTreeMap::<&str, Vec<usize>>::new();
        let mut kanten = BTreeMap::new();
        for (i, (q, _, id)) in m.schalen.iter().enumerate() {
            gruppen.entry(id).or_default().push(i);
            for j in 0..q.len() {
                *kanten.entry(kante(q[j], q[(j + 1) % q.len()])).or_default() += 1;
            }
        }
        for &(a, b, ..) in &m.staebe {
            *kanten.entry(kante(a, b)).or_default() += 1;
        }
        let mut open = BTreeMap::new();
        let mut gebiete = vec![];
        let lager = crate::linienlager::spuren(s, m)?;
        for (id, indices) in gruppen {
            abbrechen(stop)?;
            match Gebiet::neu(id, &indices, s, m, &kanten, &lager, stop) {
                Ok(g) => gebiete.push(g),
                Err(e) => {
                    open.insert(id.to_owned(), e);
                }
            }
        }
        if s.stuetzwand.is_some() {
            open.insert("Erddruck".into(),"Erddruck und Wasserfelder sind in der Knotenrestaktion enthalten. Kein getrennter Flächendruck im rekonstruierten Feld.".into());
        }
        if s.ersatzbeben.is_some() {
            open.insert("Ersatzkräfte".into(),"Bebenkräfte gehen als Knotenwirkung ein. Keine Rückrechnung kontinuierlicher Trägheitslasten.".into());
        }
        let grenzen = s.schnitte.as_ref().and_then(|p| p.grenzen.as_ref());
        let schnittrand = tragfluss::auswahl(s, m, stop)?;
        let mut cases = Vec::with_capacity(m.faelle.len());
        for (k, f) in l.faelle.iter().enumerate() {
            abbrechen(stop)?;
            if f.mitte.len() != m.schalen.len()
                || f.schalen.len() != m.schalen.len()
                || f.u.len() != m.punkte.len()
            {
                return Err("Schubkontrolle · Schalen oder Verschiebungen unvollständig.".into());
            }
            let faktoren = lastgrenze::Faktoren::neu(s, m, k);
            let gewichte = s
                .lasten
                .iter()
                .map(|w| faktoren.wert(&w.fall))
                .collect::<Vec<_>>();
            let polster = crate::polster::elementanteile(m, f);
            let mut feld = vec![None; m.schalen.len()];
            let mut members = BTreeMap::new();
            let mut schnitt = BTreeMap::new();
            for g in &gebiete {
                abbrechen(stop)?;
                let mut b = g
                    .auswerten(m, f, &gewichte, &polster, &mut feld, grenzen, stop)
                    .map_err(|e| format!("Schubkontrolle · {} · {} · {e}", g.name, m.faelle[k]))?;
                if g.dreiecke.iter().any(|d| schnittrand[d.i]) {
                    b.section_flux = Some(
                        g.ausgleichen(
                            m,
                            f,
                            &gewichte,
                            &polster,
                            &feld,
                            &schnittrand,
                            &mut schnitt,
                            stop,
                        )
                        .map_err(|e| {
                            format!("Schnittgleichgewicht · {} · {} · {e}", g.name, m.faelle[k])
                        })?,
                    );
                }
                members.insert(g.name.to_owned(), b);
            }
            cases.push(Zeile {
                case: m.faelle[k].clone(),
                family: familie(m, s, k),
                members,
                feld: Arc::new(feld),
                schnitt,
            });
        }
        Ok(Some(Self{schema:"kionov.shell-equilibrium/1",run:run.to_owned(),
            formulation:if m.innenrotation{"flat-isotropic-rotation-bubble/1"}else{"edge-shear/1"},
            method:"BDM1 · Gleichgewicht je Dreieck und Knotenstern. Konforme Streckenlasten als Sprung der Normalspur. Restaktion nach Länge vorrangig auf Naht und Lagerkante, sonst am offenen Rand oder nach Fläche im inneren Stern. Keine Fehlerobergrenze und kein Ersatz für einen D-Bereich.",
            design_approved:false,open,cases}))
    }
    pub fn verbinden(&self, l: &mut Lauf) -> R<()> {
        if l.faelle.len() != self.cases.len() {
            return Err("Schubkontrolle · Fälle weichen ab.".into());
        }
        for (z, f) in self.cases.iter().zip(&mut l.faelle) {
            f.schubfeld = Some(z.feld.clone());
        }
        Ok(())
    }
}
