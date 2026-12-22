//! Statisch verträgliches Feld aus diskreter Querarbeit, keine
//! Verbesserung der Verschiebungslösung und keine garantierte Fehlerschranke.
//! s(T,e,i) = ∫e Ni Q*·n_T. Je Dreieck gilt
//! s(T,ein,i)+s(T,aus,i) = g(T,i) − p(T,i).
//! g folgt aus K_T u, p aus dem zugehörigen Lastansatz. Für eine
//! innere Kante ohne Lasteinleitung müssen sich die beiden Spuren
//! an BEIDEN Enden aufheben. Das ist stärker als die bloße Resultierende.
use super::*;

#[derive(Default)]
struct Zustand {
    roh: [XY; 3],
    kraft: Punkt,
    last: Punkt,
    flaechenlast: Punkt,
    ein: Punkt,
    aus: Punkt,
    roh_ein: Punkt,
    roh_aus: Punkt,
    sternlast: f64,
    sprung: f64,
    eckanteil: f64,
}

fn spur(a: XY, b: XY, n: XY, l: f64) -> f64 {
    (2. * produkt(a, n) + produkt(b, n)) * l / 6.
}
pub(super) fn schneiden(a: XY, b: XY, f: f64, g: f64) -> R<XY> {
    let d = a[0] * b[1] - a[1] * b[0];
    if d.abs() <= 1e-10 {
        return Err("Parallele oder entartete Dreieckskanten.".into());
    }
    Ok([(f * b[1] - g * a[1]) / d, (g * a[0] - f * b[0]) / d])
}
impl Gebiet<'_> {
    #[allow(clippy::too_many_arguments)]
    pub(super) fn auswerten(
        &self,
        m: &Netz,
        f: &Fall,
        faktoren: &[f64],
        polster: &BTreeMap<usize, Punkt>,
        feld: &mut [Option<Feld>],
        grenzen: Option<&Grenzen>,
        stop: &AtomicBool,
    ) -> R<Befund> {
        let mut b = Befund {
            faces: self.dreiecke.len(),
            axes: self.basis,
            load_indices: self.flaechenlasten.clone(),
            edge_load_indices: self.randlasten.clone(),
            projected_line_indices: self.freie_linien.clone(),
            ..Default::default()
        };
        let mut z = Vec::with_capacity(self.dreiecke.len());
        let mut skal = 1.;
        for (h, d) in self.dreiecke.iter().enumerate() {
            if h % 1024 == 0 {
                abbrechen(stop)?;
            }
            let mut u = Zustand::default();
            let v = Verlauf::neu(m, f, d.i)?;
            if f.schalen[d.i].len() != 3 {
                return Err(format!("E{} · Querarbeit fehlt.", d.i));
            }
            b.area_m2 += d.flaeche;
            for &(ix, p, w) in &d.lasten {
                u.last = plus(u.last, mal(p, w[2] * faktoren[ix]));
            }
            b.face_load_kn += u.last.iter().sum::<f64>();
            for j in 0..3 {
                let k = d.knoten[j];
                let r = v.bei(m.punkte[k]);
                u.roh[j] = [r[6], r[7]];
                u.kraft[j] = f.schalen[d.i][d.folge[j]];
                if let Some(q) = self.bettung {
                    let a = -f.u[k][2];
                    let w = if q.nur_druck { a.max(0.) } else { a } * q.ks * d.flaeche / 3.
                        * self.basis[2][2];
                    u.last[j] += w;
                    b.bed_kn += w;
                }
                if let Some(w) = polster.get(&d.i) {
                    let wert = w[d.folge[j]] * self.basis[2][2];
                    u.last[j] += wert;
                    b.pad_kn += wert;
                }
                skal += u.kraft[j].abs() + u.last[j].abs();
            }
            // Das unveränderte affine Q hat Divergenz null. ∫∇Ni·Q muss
            // bei beiden Elementansätzen K_T u in Normalrichtung ergeben.
            for j in 0..3 {
                let p = (j + 2) % 3;
                u.roh_ein[j] = spur(u.roh[j], u.roh[p], d.normal[p], d.laenge[p]);
                u.roh_aus[j] = spur(u.roh[j], u.roh[(j + 1) % 3], d.normal[j], d.laenge[j]);
                let rest = (u.roh_ein[j] + u.roh_aus[j] - u.kraft[j]).abs();
                if !rest.is_finite()
                    || rest
                        > 1e-6 + 1e-8 * (u.kraft[j].abs() + u.roh_ein[j].abs() + u.roh_aus[j].abs())
                {
                    return Err(format!(
                        "E{} · Querarbeit und Schubfeld unterscheiden sich um {rest:.5e} kN.",
                        d.i
                    ));
                }
                b.max_fem_residual_kn = b.max_fem_residual_kn.max(rest);
            }
            u.flaechenlast = u.last;
            z.push(u);
        }

        let last = |a: &[(usize, Punkt)]| a.iter().map(|&(i, w)| faktoren[i] * w[2]).sum::<f64>();
        for stern in &self.sterne {
            let ring = &stern.ring;
            let linie =
                last(&ring[0].last_ein) + ring.iter().map(|w| last(&w.last_aus)).sum::<f64>();
            let rest = ring
                .iter()
                .map(|w| z[w.t].kraft[w.k] - z[w.t].last[w.k])
                .sum::<f64>()
                - linie;
            b.edge_load_kn += linie;
            if stern.innenlast {
                b.interior_kn += rest;
                b.interior_abs_kn += rest.abs();
                if rest.abs() > 1e-7 {
                    b.projected_nodes += 1;
                }
            } else {
                b.trace_kn += rest;
                b.trace_abs_kn += rest.abs();
            }
            if stern.ecke {
                b.corner_abs_kn += rest.abs();
                if rest.abs() > 1e-7 {
                    b.corner_nodes.push(stern.index);
                }
            }
            // Ausgehend von a=0 alle Teilkräfte bis auf einen Umlauf
            // berechnen. Bei offenem Stern ist die Anfangskraft vorgeschrieben.
            // Bei geschlossenem Stern wählt eine gewichtete kleinste Abweichung
            // zur Rohspur den einen noch freien Umlauf.
            let (mut offset, mut zaehler, mut nenner) = (0., 0., 0.);
            for w in ring {
                let u = &mut z[w.t];
                let d = &self.dreiecke[w.t];
                let k = w.k;
                if stern.innenlast {
                    let p = rest * w.anteil;
                    u.last[k] += p;
                    u.sternlast += p.abs();
                }
                if stern.ecke {
                    u.eckanteil += rest.abs();
                }
                u.sprung += rest.abs() * (w.ein + w.aus)
                    + last(&w.last_ein).abs()
                    + last(&w.last_aus).abs();
                u.ein[k] = offset;
                u.aus[k] = u.kraft[k] - u.last[k] - offset;
                let wi = 1. / d.laenge[(k + 2) % 3];
                let wo = 1. / d.laenge[k];
                zaehler += wi * (u.roh_ein[k] - offset) + wo * (u.aus[k] - u.roh_aus[k]);
                nenner += wi + wo;
                offset = w.aus * rest + last(&w.last_aus) - u.aus[k];
            }
            let anfang = if stern.offen {
                rest * ring[0].ein + last(&ring[0].last_ein)
            } else {
                zaehler / nenner
            };
            for w in ring {
                z[w.t].ein[w.k] += anfang;
                z[w.t].aus[w.k] -= anfang;
            }
            // Jede Naht enthält physische Knotenlasten höchstens einmal.
            // Beide Gleichungen kontrollieren, auch die schließende Kante.
            for (j, w) in ring.iter().enumerate() {
                let u = &z[w.t];
                let k = w.k;
                let delta = u.ein[k] + u.aus[k] + u.last[k] - u.kraft[k];
                b.max_vertex_residual_kn = b.max_vertex_residual_kn.max(delta.abs());
                let next = &ring[(j + 1) % ring.len()];
                let v = if stern.offen && j + 1 == ring.len() {
                    0.
                } else {
                    z[next.t].ein[next.k]
                };
                let soll = w.aus * rest + last(&w.last_aus);
                b.max_trace_residual_kn = b.max_trace_residual_kn.max((u.aus[k] + v - soll).abs());
                if !stern.offen || j + 1 < ring.len() {
                    z[next.t].sprung += soll.abs();
                }
            }
        }
        let mut integrale = [0.; 3];
        for (d, u) in self.dreiecke.iter().zip(z) {
            let mut q = Feld {
                sternlast: u.sternlast,
                sprung: u.sprung,
                eckanteil: u.eckanteil,
                ..Default::default()
            };
            for j in 0..3 {
                q.flaechenlast[d.folge[j]] = u.flaechenlast[j];
                q.projektion[d.folge[j]] = u.last[j] - u.flaechenlast[j];
                let p = (j + 2) % 3;
                // Inverse der linearen Kantenmassenmatrix ℓ/6 [2 1;1 2].
                let ein = (4. * u.ein[j] - 2. * u.aus[p]) / d.laenge[p];
                let aus = (4. * u.aus[j] - 2. * u.ein[(j + 1) % 3]) / d.laenge[j];
                q.ecken[d.folge[j]] = schneiden(d.normal[p], d.normal[j], ein, aus)?;
            }
            let mut delta = 0.;
            let mut kraft = u.last.iter().sum::<f64>();
            for j in 0..3 {
                let k = (j + 1) % 3;
                let a = q.ecken[d.folge[j]];
                let c = q.ecken[d.folge[k]];
                let e = spur(a, c, d.normal[j], d.laenge[j]);
                let g = spur(c, a, d.normal[j], d.laenge[j]);
                b.max_trace_residual_kn = b
                    .max_trace_residual_kn
                    .max((e - u.aus[j]).abs())
                    .max((g - u.ein[k]).abs());
                kraft += e + g;
                let roh = u.roh[j];
                let diff = ab(a, roh);
                b.raw_peak
                    .setzen(betrag(roh), d.i, d.knoten[j], m, roh, &q, d.folge[j]);
                b.recovered_peak
                    .setzen(betrag(a), d.i, d.knoten[j], m, roh, &q, d.folge[j]);
                b.discrepancy_peak
                    .setzen(betrag(diff), d.i, d.knoten[j], m, roh, &q, d.folge[j]);
                // Kantenmittenregel für das Quadrat der affinen Vektordifferenz.
                let mitte = |v: XY, w: XY| [(v[0] + w[0]) * 0.5, (v[1] + w[1]) * 0.5];
                let r = mitte(roh, u.roh[k]);
                let v = mitte(a, c);
                let fehler = ab(v, r);
                delta += produkt(fehler, fehler) / 3.;
                for (i, p) in [r, v, fehler].into_iter().enumerate() {
                    integrale[i] += d.flaeche / 3. * produkt(p, p);
                }
            }
            b.max_cell_residual_kn = b.max_cell_residual_kn.max(kraft.abs());
            q.abstand = delta.sqrt();
            if !q.abstand.is_finite() || !kraft.is_finite() {
                return Err(format!("E{} · Rekonstruktion nicht endlich.", d.i));
            }
            feld[d.i] = Some(q);
        }
        b.force_residual_kn =
            b.trace_kn + b.face_load_kn + b.edge_load_kn + b.interior_kn + b.bed_kn + b.pad_kn;
        if !skal.is_finite()
            || [
                b.max_trace_residual_kn,
                b.max_cell_residual_kn,
                b.max_vertex_residual_kn,
                b.force_residual_kn,
            ]
            .iter()
            .any(|a| !a.is_finite() || a.abs() > 1e-7 + 1e-11 * skal)
        {
            return Err("Gleichgewicht im Knotenstern, Element oder Bauteil unvollständig.".into());
        }
        [b.raw_rms_kn_m, b.recovered_rms_kn_m, b.discrepancy_rms_kn_m] =
            integrale.map(|v| (v / b.area_m2).sqrt());
        if let Some(g) = grenzen {
            let l = g.limit(b.raw_rms_kn_m, b.recovered_rms_kn_m, "kN/m");
            let h = g.limit(b.raw_peak.value_kn_m, b.recovered_peak.value_kn_m, "kN/m");
            b.limit_kn_m = Some(l);
            b.peak_limit_kn_m = Some(h);
            b.rms_exceeded = Some(b.discrepancy_rms_kn_m > l);
            b.peak_exceeded = Some(b.discrepancy_peak.value_kn_m > h);
        }
        Ok(b)
    }
}
