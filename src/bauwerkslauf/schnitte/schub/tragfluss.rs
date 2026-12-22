//! Schnittkontrolle für ebene Schalen, getrennt vom Materialgesetz.
//!
//! Im lokalen Dreibein hat der Fluss sechs Zeilen. T ist eine Kraft pro
//! Länge, C das zugehörige Moment pro Länge direkt am Schnittrand.
//! Eine Kante trägt je Zeile die beiden Integrale ∫ N_i t ds, nicht
//! die beiden Punktwerte. Innere Kanten verschwinden beim Addieren bis
//! auf bekannte Lastsprünge und Schnittstellen. Positive Wirkung auf
//! das Innere mit nach außen zeigender Schnittnormalen.
//!
//! Affine Zeilen ergeben konstante Divergenz. Für den Momententransport
//! fehlt damit der lineare Anteil von −(e1×T1+e2×T2). Eine quadratische
//! Ergänzung ohne Normalspur stellt auch diesen Anteil her. Das ist
//! eine Gleichgewichtsdarstellung, kein zweites Werkstoffmodell. Weder
//! wird Symmetrie punktweise erzwungen noch ein Fehlermaß garantiert.
use super::{
    gleichgewicht::schneiden,
    topologie::{Dreieck, Winkel},
    *,
};

pub(super) fn auswahl(s: &System, m: &Netz, stop: &AtomicBool) -> R<Vec<bool>> {
    let raeume = s
        .schnitte
        .iter()
        .flat_map(|p| &p.ebenen)
        .filter(|e| e.kasten.is_some())
        .map(Ebene::raum)
        .collect::<R<Vec<_>>>()?;
    let mut aus = vec![false; m.schalen.len()];
    if !raeume.is_empty() {
        for (i, (q, ..)) in m.schalen.iter().enumerate() {
            if i % 1024 == 0 {
                abbrechen(stop)?;
            }
            if let &[a, b, c] = q.as_slice() {
                let p = [a, b, c].map(|k| m.punkte[k]);
                aus[i] = raeume.iter().any(|r| r.teilt(p));
            }
        }
        let speicher = aus
            .iter()
            .filter(|v| **v)
            .count()
            .saturating_mul(m.faelle.len());
        if speicher > 480_000 {
            return Err("Mehr als 480.000 Dreiecks-Fall-Paare am Rand der Anschlussräume. Weniger Kontrollräume je Lauf untersuchen. Alle Einwirkungen beibehalten.".into());
        }
    }
    Ok(aus)
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Nachweis {
    schema: &'static str,
    method: &'static str,
    /// Ergebnisse in lokalen Bauteilachsen. Bei den Residuen handelt
    /// es sich um Beträge in kN bzw. kNm, keine Spannungen.
    pub max_vertex: Kraft,
    pub max_edge: Kraft,
    pub max_cell: Kraft,
    pub max_transport: Punkt,
    pub projected_abs: Kraft,
    pub corner_abs: Kraft,
    pub total_edge_actions: Kraft,
    pub distributed: Kraft,
    pub projected: Kraft,
    /// Antisymmetrie und freie Drehwirkung der Rekonstruktion ausweisen.
    pub max_membrane_skew_kn_m: f64,
    pub max_drilling_knm_m: f64,
    pub max_bending_skew_knm_m: f64,
    pub max_shear_difference_kn_m: f64,
    pub area_load_indices: Vec<usize>,
    pub edge_load_indices: Vec<usize>,
    pub projected_line_indices: Vec<usize>,
    pub saved_faces: usize,
    design_approved: bool,
}
type Fluss = [[f64; 2]; 6];

/// Nur die Dreiecke am Rand der Kontrollräume bleiben bis zur
/// Randintegration im Speicher. Indizes wie im ursprünglichen FE-Netz.
#[derive(Clone, Debug, Default)]
pub(crate) struct Feld6 {
    pub ecken: [Fluss; 3],
    pub verteilt: [Kraft; 3],
    pub projektion: [Kraft; 3],
    pub ecke: bool,
    pub innen: bool,
}
fn roh(v: [f64; 8]) -> Fluss {
    let [nx, ny, nxy, mx, my, mxy, qx, qy] = v;
    [
        [nx, nxy],
        [nxy, ny],
        [qx, qy],
        [-mxy, -my],
        [mx, mxy],
        [0.; 2],
    ]
}
fn axial(t: &Fluss) -> Punkt {
    // e1 × (Nx, Nyx, Qx) + e2 × (Nxy, Ny, Qy)
    [t[2][1], -t[2][0], t[1][0] - t[0][1]]
}
fn spur(t: &Fluss, n: XY) -> Kraft {
    t.map(|u| produkt(u, n))
}
fn lokalpunkt(a: Punkt, b: Punkt, basis: [Punkt; 3]) -> Punkt {
    let r = minus(a, b);
    basis.map(|x| dot(x, r))
}
fn welt(q: Punkt, basis: [Punkt; 3]) -> Punkt {
    std::array::from_fn(|j| (0..3).map(|h| q[h] * basis[h][j]).sum())
}
impl Feld6 {
    fn bei(&self, n: Punkt, p: [Punkt; 3]) -> Fluss {
        let mut t = [[0.; 2]; 6];
        for i in 0..3 {
            let j = (i + 1) % 3;
            let d = minus(p[j], p[i]);
            // div(λi λj (pj−pi))=λi−λj. Summation über alle drei
            // Kanten ergibt Sollwert minus Mittelwert der Divergenz.
            let a = minus(axial(&self.ecken[j]), axial(&self.ecken[i]));
            for h in 0..6 {
                for k in 0..2 {
                    t[h][k] += n[i] * self.ecken[i][h][k];
                    if h >= 3 {
                        t[h][k] += n[i] * n[j] * d[k] * a[h - 3] / 3.;
                    }
                }
            }
        }
        t
    }
    pub(crate) fn schnitt(
        &self,
        n: Punkt,
        p: [Punkt; 3],
        basis: [Punkt; 3],
        richtung: Punkt,
    ) -> [Punkt; 2] {
        let t = self.bei(n, p.map(|x| lokalpunkt(x, p[0], basis)));
        let v = spur(&t, [dot(richtung, basis[0]), dot(richtung, basis[1])]);
        zerlege(v).map(|u| welt(u, basis))
    }
}
#[derive(Default)]
struct Zustand {
    kraft: [Kraft; 3],
    last: [Kraft; 3],
    roh_ein: [Kraft; 3],
    roh_aus: [Kraft; 3],
    ein: [Kraft; 3],
    aus: [Kraft; 3],
    feld: Feld6,
}

fn max(x: &mut f64, y: f64) -> R<()> {
    if !y.is_finite() {
        return Err("Nicht endlicher Wert in der Randarbeit.".into());
    }
    *x = x.max(y.abs());
    Ok(())
}

impl Dreieck {
    fn anfang(
        &self,
        g: &Gebiet<'_>,
        m: &Netz,
        f: &Fall,
        faktoren: &[f64],
        polster: &BTreeMap<usize, Punkt>,
    ) -> R<Zustand> {
        let mut a = Zustand::default();
        let v = Verlauf::neu(m, f, self.i)?;
        let p = self.knoten.map(|i| m.punkte[i]);
        // Originalreihenfolge ist für die virtuelle Arbeit zwingend.
        let o = std::array::from_fn(|j| m.punkte[m.schalen[self.i].0[j]]);
        let k = v.knoten(o);
        let e = p.map(|x| roh(v.bei(x)));
        for j in 0..3 {
            let knoten = self.knoten[j];
            let h = self.folge[j];
            a.kraft[j] = lokal(k[h], g.basis);
            // Die Schubarbeit des Solvers liegt als eigene Größe vor.
            if (a.kraft[j][2] - f.schalen[self.i][h]).abs() > 2e-6 + 1e-8 * a.kraft[j][2].abs() {
                return Err(format!(
                    "E{} · Knotenquerkraft und virtuelle Arbeit widersprechen sich.",
                    self.i
                ));
            }
            a.kraft[j][2] = f.schalen[self.i][h];
            let mut druck = polster.get(&self.i).map_or(0., |w| w[h]);
            if let Some(q) = g.bettung {
                let w = -f.u[knoten][2];
                druck += if q.nur_druck { w.max(0.) } else { w } * q.ks * self.flaeche / 3.;
            }
            for r in 0..3 {
                a.last[j][r] = g.basis[r][2] * druck;
                for &(ix, w, v) in &self.lasten {
                    a.last[j][r] += w[j] * v[r] * faktoren[ix];
                }
            }
            a.feld.verteilt[h] = a.last[j];
            let b = (j + 1) % 3;
            let mitte = roh(v.bei(super::super::mitte(p[j], p[b])));
            // Simpson ist für das bis zu kubische Produkt N_i·C exakt.
            for r in 0..6 {
                let x = 2. * produkt(mitte[r], self.normal[j]);
                a.roh_aus[j][r] = (produkt(e[j][r], self.normal[j]) + x) * self.laenge[j] / 6.;
                a.roh_ein[b][r] = (produkt(e[b][r], self.normal[j]) + x) * self.laenge[j] / 6.;
            }
        }
        Ok(a)
    }
}

impl Gebiet<'_> {
    fn umlauf(
        &self,
        stern: &topologie::Stern,
        z: &mut [Zustand],
        faktoren: &[f64],
        bericht: &mut Nachweis,
    ) -> R<()> {
        let ring = &stern.ring;
        for r in 0..6 {
            let last = |w: &Winkel, eingang: bool| {
                if r >= 3 {
                    0.
                } else {
                    let dort = if eingang { &w.last_ein } else { &w.last_aus };
                    dort.iter().map(|(i, a)| faktoren[*i] * a[r]).sum()
                }
            };
            let innen = ring.iter().all(|w| w.ein6[r] + w.aus6[r] == 0.);
            let rest = ring
                .iter()
                .map(|w| {
                    let a = &z[w.t];
                    a.kraft[w.k][r] - a.last[w.k][r] - last(w, false) - last(w, true)
                })
                .sum::<f64>();
            if innen {
                bericht.projected_abs[r] += rest.abs();
                bericht.projected[r] += rest;
            }
            if stern.ecke {
                bericht.corner_abs[r] += rest.abs();
            }
            let (mut offset, mut zaehler, mut nenner) = (0., 0., 0.);
            for w in ring {
                let u = &mut z[w.t];
                let d = &self.dreiecke[w.t];
                let k = w.k;
                if innen {
                    let p = w.anteil * rest;
                    u.last[k][r] += p;
                    u.feld.projektion[d.folge[k]][r] = p;
                    u.feld.innen |= rest.abs() > 1e-7;
                }
                u.feld.ecke |= stern.ecke && rest.abs() > 1e-7;
                u.ein[k][r] = offset;
                u.aus[k][r] = u.kraft[k][r] - u.last[k][r] - offset;
                // Nur der Umlauf ist bei geschlossener Fächerfolge frei.
                let a = 1. / d.laenge[(k + 2) % 3];
                let b = 1. / d.laenge[k];
                zaehler += a * (u.roh_ein[k][r] - offset) + b * (u.aus[k][r] - u.roh_aus[k][r]);
                nenner += a + b;
                offset = w.aus6[r] * rest + last(w, false) - u.aus[k][r];
            }
            let start = ring[0].ein6[r] * rest + last(&ring[0], true);
            let umlauf = if stern.offen { start } else { zaehler / nenner };
            for w in ring {
                z[w.t].ein[w.k][r] += umlauf;
                z[w.t].aus[w.k][r] -= umlauf;
            }
            if stern.offen {
                max(
                    &mut bericht.max_edge[r],
                    z[ring[0].t].ein[ring[0].k][r] - start,
                )?;
                bericht.total_edge_actions[r] += start;
            }
            for (j, w) in ring.iter().enumerate() {
                let a = &z[w.t];
                let k = w.k;
                max(
                    &mut bericht.max_vertex[r],
                    a.ein[k][r] + a.aus[k][r] + a.last[k][r] - a.kraft[k][r],
                )?;
                let nach = &ring[(j + 1) % ring.len()];
                let gegen = if stern.offen && j + 1 == ring.len() {
                    0.
                } else {
                    z[nach.t].ein[nach.k][r]
                };
                let soll = w.aus6[r] * rest + last(w, false);
                max(&mut bericht.max_edge[r], a.aus[k][r] + gegen - soll)?;
                bericht.total_edge_actions[r] += soll;
            }
        }
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn ausgleichen(
        &self,
        m: &Netz,
        f: &Fall,
        faktoren: &[f64],
        polster: &BTreeMap<usize, Punkt>,
        schub: &[Option<Feld>],
        auswahl: &[bool],
        aus: &mut BTreeMap<usize, Feld6>,
        stop: &AtomicBool,
    ) -> R<Nachweis> {
        let mut b=Nachweis{
            schema:"kionov.shell-section-flux/1",
            method:"Lokale Achsen X,Y,Z. Je zwei Randintegrale pro Kraft und Moment. Affine Kräfte, Momente mit quadratischem Transportanteil. Lasten und projizierte Restaktionen als Resultierende mit statisch gleichwertigem Versatzmoment je Zelle. Reine Schnittkontrolle, keine Werkstoffspannungen.",
            area_load_indices:self.alle_lasten[0].clone(),
            edge_load_indices:self.alle_lasten[1].clone(),
            projected_line_indices:self.alle_lasten[2].clone(),
            ..Default::default()
        };
        if norm(minus(kreuz(self.basis[0], self.basis[1]), self.basis[2])) > 1e-8 {
            return Err("Für den Momentenbezug ist ein rechtshändiges orthonormales Achsensystem erforderlich.".into());
        }
        let mut z = Vec::with_capacity(self.dreiecke.len());
        let mut mass = [1.; 6];
        for (i, d) in self.dreiecke.iter().enumerate() {
            if i % 512 == 0 {
                abbrechen(stop)?;
            }
            let a = d.anfang(self, m, f, faktoren, polster)?;
            for k in 0..3 {
                summe(&mut b.distributed, a.last[k]);
                for r in 0..6 {
                    mass[r] += a.kraft[k][r].abs() + a.last[k][r].abs();
                }
            }
            z.push(a);
        }
        for (i, stern) in self.sterne.iter().enumerate() {
            if i % 512 == 0 {
                abbrechen(stop)?;
            }
            self.umlauf(stern, &mut z, faktoren, &mut b)?;
        }
        for (i, (d, mut a)) in self.dreiecke.iter().zip(z).enumerate() {
            if i % 512 == 0 {
                abbrechen(stop)?;
            }
            let q = schub[d.i].as_ref().ok_or("Schubkontrolle fehlt.")?;
            for j in 0..3 {
                let v = (j + 2) % 3;
                let n = (j + 1) % 3;
                let e = &mut a.feld.ecken[d.folge[j]];
                for r in 0..6 {
                    let ein = (4. * a.ein[j][r] - 2. * a.aus[v][r]) / d.laenge[v];
                    let aus = (4. * a.aus[j][r] - 2. * a.ein[n][r]) / d.laenge[j];
                    e[r] = schneiden(d.normal[v], d.normal[j], ein, aus)?;
                }
                max(
                    &mut b.max_shear_difference_kn_m,
                    betrag(ab(e[2], q.ecken[d.folge[j]])),
                )?;
                max(&mut b.max_membrane_skew_kn_m, e[0][1] - e[1][0])?;
            }
            // Unabhängige Kontrolle am vollständigen Element. Transport
            // um eine lokale Ecke vermeidet große Weltkoordinaten.
            let p = d
                .knoten
                .map(|i| lokalpunkt(m.punkte[i], m.punkte[d.knoten[0]], self.basis));
            let mut u = [[0.; 3]; 3];
            for j in 0..3 {
                u[d.folge[j]] = p[j];
            }
            let mut bilanz = [0.; 6];
            let mut moment = [0.; 3];
            let mut am = [0.; 3];
            for j in 0..3 {
                let k = (j + 1) % 3;
                let e = a.feld.ecken[d.folge[j]];
                let t = spur(&e, d.normal[j]);
                let v = spur(&a.feld.ecken[d.folge[k]], d.normal[j]);
                let li = std::array::from_fn(|r| (2. * t[r] + v[r]) * d.laenge[j] / 6.);
                let lj = std::array::from_fn(|r| (t[r] + 2. * v[r]) * d.laenge[j] / 6.);
                for r in 0..6 {
                    max(&mut b.max_edge[r], li[r] - a.aus[j][r])?;
                    max(&mut b.max_edge[r], lj[r] - a.ein[k][r])?;
                }
                addiere(&mut bilanz, li, p[j], 1.);
                addiere(&mut bilanz, lj, p[k], 1.);
                addiere(&mut bilanz, a.last[j], p[j], 1.);
                let mut n = [0.5; 3];
                n[d.folge[(j + 2) % 3]] = 0.;
                // Der Kantenmittelpunkt prüft unabhängig auch den
                // quadratischen Anteil vor der Schnittintegration.
                let mitte = a.feld.bei(n, u);
                for e in [e, mitte] {
                    max(&mut b.max_drilling_knm_m, betrag(e[5]))?;
                    max(&mut b.max_bending_skew_knm_m, e[4][1] + e[3][0])?;
                }
                let tt = spur(&mitte, d.normal[j]);
                for r in 0..6 {
                    max(
                        &mut b.max_edge[r],
                        (2. * tt[r] - v[r] - t[r]) * d.laenge[j] / 6.,
                    )?;
                }
                am = plus(am, mal(axial(&e), 1. / 3.));
                moment = plus(moment, zerlege(li)[1]);
                moment = plus(moment, zerlege(lj)[1]);
            }
            for j in 0..3 {
                let c = minus(p[j], mal(plus(p[1], p[2]), 1. / 3.));
                let [v, g] = zerlege(a.last[j]);
                moment = plus(moment, plus(g, kreuz(c, v)));
            }
            for r in 0..6 {
                max(&mut b.max_cell[r], bilanz[r])?;
            }
            for r in 0..3 {
                max(&mut b.max_transport[r], moment[r] + am[r] * d.flaeche)?;
            }
            if auswahl[d.i] {
                b.saved_faces += 1;
                aus.insert(d.i, a.feld);
            }
        }
        for r in 0..6 {
            let e = if r >= 3 {
                mass[r] + mass[0] + mass[1] + mass[2]
            } else {
                mass[r]
            };
            if !e.is_finite()
                || b.max_edge[r].max(b.max_vertex[r]).max(b.max_cell[r]) > 2e-6 + 1e-11 * e
                || (r >= 3 && b.max_transport[r - 3] > 2e-6 + 1e-11 * e)
            {
                return Err(format!("Gleichgewicht in Richtung {} offen. Knoten {:.4e}, Kante {:.4e}, Zelle {:.4e}.",r+1,b.max_vertex[r],b.max_edge[r],b.max_cell[r]));
            }
        }
        if b.max_shear_difference_kn_m > 1e-6 + mass[2] * 1e-11 {
            return Err(format!(
                "Die beiden Querarbeiten unterscheiden sich um {:.3e} kN/m.",
                b.max_shear_difference_kn_m
            ));
        }
        Ok(b)
    }
}
