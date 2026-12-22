//! Physischer Schnitt durch eine ebene Schale. Dreiecksgrenzen, freie
//! Ränder und Öffnungen bleiben erhalten. Die Steigungen der Querkräfte
//! kommen aus dem FEM-Ansatz, nicht aus Nachbarwerten.
use super::*;
use crate::lastmanager::feld::schneide;
type XY = [f64; 2];
struct Stueck {
    i: usize,
    von: f64,
    bis: f64,
    knoten: [usize; 3],
    w: [[f64; 3]; 2],
}
pub(super) struct Geometrie {
    achsen: [Punkt; 3],
    laenge: f64,
    stuecke: Vec<Stueck>,
    pub(super) bereiche: Vec<[usize; 2]>,
    pub(super) streifen: Vec<(usize, f64, Punkt)>,
    rand: Vec<(usize, Vec<usize>)>,
}
impl Geometrie {
    pub(super) fn teile(&self) -> impl Iterator<Item = (usize, f64, f64)> + '_ {
        self.stuecke.iter().map(|q| (q.i, q.von, q.bis))
    }
    pub(super) fn anzahl_pro_fall(&self) -> usize {
        self.stuecke.len() + usize::from(!self.streifen.is_empty()) + self.rand.len()
    }
    pub(super) fn elemente_im_band(&self) -> usize {
        self.streifen.chunk_by(|a, b| a.0 == b.0).count()
    }
    fn mittel(&self, m: &Netz, f: &Fall, flaeche: f64) -> R<Option<[f64; 8]>> {
        if self.streifen.is_empty() {
            return Ok(None);
        }
        if !(flaeche.is_finite() && flaeche > 0.) {
            return Err("Entartete Fläche im Messstreifen.".into());
        }
        let mut wert = [0.; 8];
        // Alle zugeschnittenen Teilpolygone derselben Zelle stehen direkt
        // hintereinander. Feld und innere Unbekannte nur einmal aufbauen.
        for punkte in self.streifen.chunk_by(|a, b| a.0 == b.0) {
            let i = punkte[0].0;
            // Bei inneren Rotationen werden alle angeschnittenen Dreiecke
            // immer mit Dreipunktregel gespeichert. Ein einzelner Beitrag
            // stammt daher sicher vom ungeschnittenen Dreieck.
            if m.innenrotation && punkte.len() == 1 {
                let mittel = f.mitte.get(i).ok_or("Schalenmittel fehlt.")?;
                for j in 0..8 {
                    wert[j] += mittel[j] * punkte[0].1 / flaeche;
                }
            } else {
                let feld = Verlauf::neu(m, f, i)?;
                for &(_, a, p) in punkte {
                    let v = feld.bei(p);
                    for j in 0..8 {
                        wert[j] += v[j] * a / flaeche;
                    }
                }
            }
        }
        if !wert.iter().all(|v| v.is_finite()) {
            return Err("Nicht endlicher Streifenwert.".into());
        }
        Ok(Some(wert))
    }
    fn punkt(&self, a: Punkt, s: f64) -> Punkt {
        minus(a, mal(self.achsen[1], s))
    }
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Strecke {
    pub line: Linie,
    pub axes: [Punkt; 3],
    pub origin_m: Punkt,
    pub spans_m: Vec<[f64; 2]>,
    pub length_m: f64,
    pub solid_m: f64,
    pub strip_area_m2: f64,
    pub parts: Vec<(usize, f64, f64)>,
    pub strip: Vec<(usize, f64, Punkt)>,
    pub edge_nodes: Vec<usize>,
    pub section_reference: ufer::Bezug,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub span_references: Vec<ufer::Bezug>,
    pub cases: Vec<Schnittfall>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Schnittfall {
    pub case: String,
    pub family: &'static str,
    pub global: Kraft,
    pub local: Kraft,
    pub strips_mean: Option<[f64; 8]>,
    pub edge_internal: Option<Kraft>,
    pub section_force: Option<ufer::Ufer>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub span_residual_global: Option<Kraft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub joint_balance: Option<naht::Anschluss>,
    pub spans: Vec<Abschnitt>,
    pub samples: Vec<Station>,
    /// Für den quadratischen Verlauf je Teilstück zusätzlich der
    /// lokale Vektor in der Mitte. Zuordnung zu den Endwertepaaren.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub midpoints: Vec<Station>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub shear_check: Option<schub::zonen::Auswertung>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Abschnitt {
    pub center_m: Punkt,
    pub local_at_center: Kraft,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub balance: Option<ufer::Ufer>,
    pub global: Kraft,
    pub local: Kraft,
    pub u0_mm: Punkt,
    pub u1_mm: Punkt,
    pub chord_normal_mm: f64,
    pub chord_at_m: f64,
    pub chord_z_mm: f64,
    pub chord_z_at_m: f64,
    pub normal_mm: f64,
    pub normal_at_m: f64,
    pub shear_kn_m: f64,
    pub shear_at_m: f64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Station {
    pub face: usize,
    pub x_m: f64,
    pub u_mm: Punkt,
    pub chord_mm: Punkt,
    pub surface: [f64; 8],
    pub local_per_m: Kraft,
    /// Ntt, Mtt, Qt auf dem senkrecht zur Linie stehenden zweiten Ufer.
    pub transverse_per_m: [f64; 3],
}
fn bary(t: [XY; 3], p: XY) -> R<[f64; 3]> {
    let det =
        |u: XY, v: XY| (u[0] - t[0][0]) * (v[1] - t[0][1]) - (u[1] - t[0][1]) * (v[0] - t[0][0]);
    let d = det(t[1], t[2]);
    let a = det(p, t[2]) / d;
    let b = det(t[1], p) / d;
    let w = [1. - a - b, a, b];
    if w.iter()
        .any(|v| !v.is_finite() || *v < -1e-5 || *v > 1.00001)
    {
        return Err("Schnittpunkt außerhalb des Dreiecks. Linienlage prüfen.".into());
    }
    Ok(w)
}
impl Linie {
    pub(super) fn geometrie(&self, m: &Netz) -> R<Geometrie> {
        let id = &self.id;
        let l = norm(minus(self.b, self.a));
        let [links, rechts] = self.band;
        if !l.is_finite()
            || !(1e-6..=1e6).contains(&l)
            || self.band.iter().any(|v| !(0. ..=1e6).contains(v))
        {
            return Err(
                "Von A nach B eine Strecke und nichtnegative Streifenbreiten in m angeben.".into(),
            );
        }
        let erster = m
            .schalen
            .iter()
            .position(|v| &v.2 == id)
            .ok_or("Ebene, tragende Schale auswählen.")?;
        let basis = *m.basis(erster, id).ok_or("Schalenbezug fehlt.")?;
        let z = basis[2];
        let t = einheit(minus(self.b, self.a));
        let n = einheit(kreuz(z, t));
        let achsen = [n, mal(t, -1.), z];
        let ort = |p: XY| plus(self.a, plus(mal(t, p[0]), mal(n, p[1])));
        let lokal = |p| {
            let v = minus(p, self.a);
            [dot(t, v), dot(n, v)]
        };
        let flucht = |p| dot(z, minus(p, self.a)).abs() <= EPS;
        if !flucht(self.b) {
            return Err("Strecke liegt schräg zur Mittelfläche.".into());
        }
        let mut stuecke = vec![];
        let mut streifen = vec![];
        let mut rand = vec![];
        let band = [[0., -links], [l, -links], [l, rechts], [0., rechts]];
        for (i, (q, _, name)) in m.schalen.iter().enumerate().filter(|(_, r)| &r.2 == id) {
            let knoten: [usize; 3] = q
                .as_slice()
                .try_into()
                .map_err(|_| "Schnitt braucht Dreiecke.")?;
            let xyz = knoten.map(|j| m.punkte[j]);
            if !xyz.iter().copied().all(flucht)
                || m.basis(i, name)
                    .is_none_or(|a| a.iter().zip(basis).any(|(&u, v)| norm(minus(u, v)) > EPS))
            {
                return Err("A und B in der tatsächlichen ebenen Mittelfläche angeben. Bei Versätzen oder geknickten Schalen jede Teilfläche einzeln anlegen.".into());
            }
            let xy = xyz.map(lokal);
            if m.innenrotation
                && links + rechts > 0.
                && xy
                    .iter()
                    .all(|a| a[0] >= 0. && a[0] <= l && a[1] >= -links && a[1] <= rechts)
            {
                // Das mittlere Biegemoment der ganzen Zelle ist exakt der
                // Schwerpunktwert. Integral grad(27 N0 N1 N2) = 0, da die
                // Blase auf allen drei Rändern null ist. Q ist affin.
                let a = minus(xyz[1], xyz[0]);
                let b = minus(xyz[2], xyz[0]);
                streifen.push((
                    i,
                    0.5 * norm(kreuz(a, b)),
                    plus(xyz[0], mal(plus(a, b), 1. / 3.)),
                ));
            } else if links + rechts > 0. {
                let mut a = 0.;
                let mut mom = [0.; 2];
                for clip in [[band[0], band[1], band[2]], [band[0], band[2], band[3]]] {
                    schneide(xy, clip, |v, w| {
                        if m.innenrotation {
                            for k in 0..3 {
                                let e =
                                    std::array::from_fn(|j| 0.5 * (v[k][j] + v[(k + 1) % 3][j]));
                                streifen.push((i, w / 3., ort(e)));
                            }
                            return;
                        }
                        a += w;
                        for j in 0..2 {
                            mom[j] += w * (v[0][j] + v[1][j] + v[2][j]) / 3.
                        }
                    })
                }
                if a > 0. {
                    streifen.push((i, a, ort(mom.map(|v| v / a))))
                }
            }
            let innen = xy.iter().any(|p| p[1] > EPS);
            let aussen = xy.iter().any(|p| p[1] < -EPS);
            if self.anschluss {
                let idx = (0..3)
                    .filter(|&j| xy[j][1].abs() <= EPS && xy[j][0] >= -EPS && xy[j][0] <= l + EPS)
                    .collect::<Vec<_>>();
                if !idx.is_empty() {
                    rand.push((i, idx))
                }
            }
            if !(innen || aussen) {
                return Err("Entartete Zelle im Schalenstreifen.".into());
            }
            if !(innen && aussen) && innen != self.positive_seite {
                continue;
            }
            let mut s = vec![];
            for j in 0..3 {
                let (a, b) = (xy[j], xy[(j + 1) % 3]);
                if a[1].abs() <= EPS {
                    s.push(a[0])
                }
                if (a[1] > EPS && b[1] < -EPS) || (a[1] < -EPS && b[1] > EPS) {
                    s.push(a[0] + (b[0] - a[0]) * a[1] / (a[1] - b[1]));
                }
            }
            if s.len() < 2 {
                continue;
            }
            s.sort_by(f64::total_cmp);
            let (von, bis) = (s[0].max(0.), s.last().unwrap().min(l));
            if bis - von <= EPS {
                continue;
            }
            if (self.anschluss || self.netzkante)
                && (innen && aussen || s[0] < -EPS || s.last().unwrap() > &(l + EPS))
            {
                return Err("Die Linie ist keine Folge vollständiger Netzkanten. Anschlüsse, Geometrie, Endpunkte und Lage des Schnitts prüfen.".into());
            }
            let w = [bary(xy, [von, 0.])?, bary(xy, [bis, 0.])?];
            stuecke.push(Stueck {
                i,
                von,
                bis,
                knoten,
                w,
            });
        }
        if stuecke.is_empty() {
            return Err(
                "Kein Material auf der Linie. Bei einer Randkante die Feldseite wechseln.".into(),
            );
        }
        if links + rechts > 0. && streifen.is_empty() {
            return Err("Der Streifen trifft kein Material.".into());
        }
        stuecke.sort_by(|x, y| x.von.total_cmp(&y.von));
        let mut bereiche = vec![];
        let mut anfang = 0;
        for j in 1..stuecke.len() {
            let luecke = stuecke[j].von - stuecke[j - 1].bis;
            if luecke < -EPS {
                return Err(
                    "Doppelte Abdeckung auf der Linie. Schalen und Öffnungen prüfen.".into(),
                );
            }
            if luecke > EPS {
                bereiche.push([anfang, j]);
                anfang = j
            }
        }
        bereiche.push([anfang, stuecke.len()]);
        if self.anschluss {
            if bereiche.len() != 1
                || stuecke[0].von > EPS
                || (l - stuecke.last().unwrap().bis) > EPS
                || rand.is_empty()
            {
                return Err("Die optionale Knotensumme braucht einen durchgehenden, belegten Rand von A bis B.".into());
            }
            // Keine innenliegende Netzlinie als Auflagerrand ausgeben.
            let mut nachbarn = BTreeMap::new();
            for (i, idx) in &rand {
                if idx.len() == 2 {
                    let mut e = [m.schalen[*i].0[idx[0]], m.schalen[*i].0[idx[1]]];
                    e.sort();
                    *nachbarn.entry(e).or_insert(0) += 1;
                }
            }
            if nachbarn.len() != stuecke.len() || nachbarn.values().any(|&v| v != 1) {
                return Err("Knotensumme nur auf einseitig berandeter Schale. Für innere Schnitte deaktivieren.".into());
            }
        }
        Ok(Geometrie {
            achsen,
            laenge: l,
            stuecke,
            bereiche,
            streifen,
            rand,
        })
    }
}

// Wirkung auf den negativen Teil. Auf der positiven x-Fläche ist
// m = (-Mxy, Mx, 0), auf der y-Fläche m = (-My, Mxy, 0).
pub(super) fn wirkung(basis: [Punkt; 3], n: Punkt, v: [f64; 8]) -> [Punkt; 2] {
    let [x, y, z] = basis;
    let [nx, ny, nxy, mx, my, mxy, qx, qy] = v;
    let (a, b) = (dot(n, x), dot(n, y));
    let f = plus(
        plus(mal(x, a * nx + b * nxy), mal(y, a * nxy + b * ny)),
        mal(z, a * qx + b * qy),
    );
    let m = plus(mal(y, a * mx + b * mxy), mal(x, -a * mxy - b * my));
    [f, m]
}
impl Stueck {
    fn u(&self, f: &Fall, j: usize) -> Punkt {
        self.knoten
            .iter()
            .zip(self.w[j])
            .fold([0.; 3], |q, (&i, a)| plus(q, mal(f.u[i], a)))
    }
}
impl Linie {
    pub(super) fn rechnen(&self, s: &System, m: &Netz, l: &Lauf, stop: &AtomicBool) -> R<Strecke> {
        let g = self.geometrie(m)?;
        let origin_m = mitte(self.a, self.b);
        let section_reference = ufer::Bezug::neu(self, g.achsen, s, m, stop)?;
        let naht = naht::Reihe::neu(self, g.achsen, s, m, &section_reference, stop)?;
        let mut cases = Vec::new();
        let strip_area_m2 = g.streifen.iter().map(|z| z.1).sum::<f64>();
        let spans_m = g
            .bereiche
            .iter()
            .map(|&[a, b]| [g.stuecke[a].von, g.stuecke[b - 1].bis])
            .collect::<Vec<_>>();
        let mut edge_nodes = BTreeSet::new();
        let mut span_references = vec![];
        if spans_m.len() > 1 || !section_reference.full_width {
            for &[a, b] in &spans_m {
                abbrechen(stop)?;
                let mut v = self.clone();
                v.a = g.punkt(self.a, a);
                v.b = g.punkt(self.a, b);
                span_references.push(ufer::Bezug::ermitteln(&v, g.achsen, s, m, stop, true)?);
            }
        }
        for (i, u) in &g.rand {
            for &j in u {
                edge_nodes.insert(m.schalen[*i].0[j]);
            }
        }
        for (k, f) in l.faelle.iter().enumerate() {
            abbrechen(stop)?;
            let mut global = [0.; 6];
            let mut samples = vec![];
            let mut midpoints = vec![];
            let mut spans = vec![];
            for (&[anfang, ende], &[a, b]) in g.bereiche.iter().zip(&spans_m) {
                let u0 = g.stuecke[anfang].u(f, 0);
                let u1 = g.stuecke[ende - 1].u(f, 1);
                let mut teil = Abschnitt {
                    center_m: mitte(g.punkt(self.a, a), g.punkt(self.a, b)),
                    local_at_center: [0.; 6],
                    balance: None,
                    global: [0.; 6],
                    local: [0.; 6],
                    u0_mm: u0,
                    u1_mm: u1,
                    chord_normal_mm: 0.,
                    chord_at_m: a,
                    chord_z_mm: 0.,
                    chord_z_at_m: a,
                    normal_mm: 0.,
                    normal_at_m: a,
                    shear_kn_m: 0.,
                    shear_at_m: a,
                };
                for v in &g.stuecke[anfang..ende] {
                    let feld = Verlauf::neu(m, f, v.i)?;
                    let mut enden = [[0.; 6]; 2];
                    for (j, x) in [v.von, v.bis].into_iter().enumerate() {
                        let p = g.punkt(self.a, x);
                        let surface = feld.bei(p);
                        let [kraft, moment] = wirkung(feld.achsen, g.achsen[0], surface);
                        enden[j] = transport(kraft, moment, minus(p, origin_m));
                        let local_per_m = lokal(transport(kraft, moment, [0.; 3]), g.achsen);
                        let u = v.u(f, j);
                        let rel = minus(u, plus(u0, mal(minus(u1, u0), (x - a) / (b - a))));
                        let d = dot(rel, g.achsen[2]);
                        if d.abs() > teil.chord_normal_mm.abs() {
                            teil.chord_normal_mm = d;
                            teil.chord_at_m = x
                        }
                        if rel[2].abs() > teil.chord_z_mm.abs() {
                            teil.chord_z_mm = rel[2];
                            teil.chord_z_at_m = x
                        }
                        if dot(u, g.achsen[2]).abs() > teil.normal_mm.abs() {
                            teil.normal_mm = dot(u, g.achsen[2]);
                            teil.normal_at_m = x
                        }
                        if local_per_m[2].abs() > teil.shear_kn_m.abs() {
                            teil.shear_kn_m = local_per_m[2];
                            teil.shear_at_m = x
                        }
                        let [quer, _] = wirkung(feld.achsen, g.achsen[1], surface);
                        let transverse_per_m = [
                            surface[0] + surface[1] - local_per_m[0],
                            surface[3] + surface[4] - local_per_m[4],
                            dot(quer, g.achsen[2]),
                        ];
                        samples.push(Station {
                            face: v.i,
                            x_m: x,
                            u_mm: u,
                            chord_mm: rel,
                            surface,
                            local_per_m,
                            transverse_per_m,
                        });
                    }
                    // Die Querkraft ist affin. Durch den Hebelarm wird der
                    // Integrand des Moments quadratisch. Simpson ist hier exakt.
                    let p = g.punkt(self.a, (v.von + v.bis) * 0.5);
                    let surface = feld.bei(p);
                    let [kraft, moment] = wirkung(feld.achsen, g.achsen[0], surface);
                    if m.innenrotation {
                        let local_per_m = lokal(transport(kraft, moment, [0.; 3]), g.achsen);
                        let [quer, _] = wirkung(feld.achsen, g.achsen[1], surface);
                        let x_m = (v.von + v.bis) * 0.5;
                        let u_mm = mal(plus(v.u(f, 0), v.u(f, 1)), 0.5);
                        let chord_mm =
                            minus(u_mm, plus(u0, mal(minus(u1, u0), (x_m - a) / (b - a))));
                        midpoints.push(Station {
                            face: v.i,
                            x_m,
                            u_mm,
                            chord_mm,
                            surface,
                            local_per_m,
                            transverse_per_m: [
                                surface[0] + surface[1] - local_per_m[0],
                                surface[3] + surface[4] - local_per_m[4],
                                dot(quer, g.achsen[2]),
                            ],
                        });
                    }
                    let h = transport(kraft, moment, minus(p, origin_m));
                    for j in 0..6 {
                        teil.global[j] +=
                            (v.bis - v.von) / 6. * (enden[0][j] + 4. * h[j] + enden[1][j]);
                    }
                }
                teil.local = lokal(teil.global, g.achsen);
                let mut neu = [0.; 6];
                addiere(&mut neu, teil.global, minus(origin_m, teil.center_m), 1.);
                teil.local_at_center = lokal(neu, g.achsen);
                if let Some(q) = span_references.get(spans.len()) {
                    teil.balance = q.auswerten(
                        m,
                        f,
                        lastgrenze::Faktoren::neu(s, m, k),
                        g.achsen,
                        teil.center_m,
                        teil.local_at_center,
                    )?;
                }
                summe(&mut global, teil.global);
                spans.push(teil);
            }
            let strips_mean = g.mittel(m, f, strip_area_m2)?;
            let mut rand = [0.; 6];
            for (i, stellen) in &g.rand {
                let v = Verlauf::neu(m, f, *i)?;
                let q = &m.schalen[*i].0;
                let p = std::array::from_fn(|j| m.punkte[q[j]]);
                let w = v.knoten(p);
                for &j in stellen {
                    addiere(&mut rand, w[j], minus(p[j], origin_m), 1.);
                }
            }
            if global
                .iter()
                .chain(&rand)
                .chain(strips_mean.iter().flatten())
                .any(|x| !x.is_finite())
            {
                return Err(format!("{} · Ungültige Schnittintegration.", self.name));
            }
            let local = lokal(global, g.achsen);
            let section_force = section_reference.auswerten(
                m,
                f,
                lastgrenze::Faktoren::neu(s, m, k),
                g.achsen,
                origin_m,
                local,
            )?;
            let span_residual_global = section_force.as_ref().and_then(|gesamt| {
                if span_references.is_empty() || gesamt.load_correction.is_none() {
                    return None;
                }
                let mut rest = gesamt.global;
                for d in &spans {
                    let v = d.balance.as_ref()?;
                    v.load_correction?;
                    addiere(&mut rest, v.global, minus(d.center_m, origin_m), -1.);
                }
                Some(rest)
            });
            let joint_balance = match (&naht, &section_force) {
                (Some(n), Some(w)) => Some(n.rechnen(s, m, f, k, w)?),
                _ => None,
            };
            cases.push(Schnittfall {
                span_residual_global,
                joint_balance,
                section_force,
                case: m.faelle[k].clone(),
                family: familie(m, s, k),
                global,
                local,
                strips_mean,
                edge_internal: self.anschluss.then_some(rand),
                spans,
                samples,
                midpoints,
                shear_check: None,
            });
        }
        Ok(Strecke {
            line: self.clone(),
            axes: g.achsen,
            origin_m,
            solid_m: spans_m.iter().map(|p| p[1] - p[0]).sum(),
            spans_m,
            length_m: g.laenge,
            strip_area_m2,
            parts: g.stuecke.iter().map(|e| (e.i, e.von, e.bis)).collect(),
            strip: g.streifen,
            edge_nodes: edge_nodes.into_iter().collect(),
            section_reference,
            span_references,
            cases,
        })
    }
}

impl Linie {
    pub(crate) fn bild(
        &self,
        m: &Netz,
        f: Option<&Fall>,
        faktor: f64,
        mut zeichne: impl FnMut(usize, usize, [Punkt; 2], String),
    ) -> R<()> {
        let g = self.geometrie(m)?;
        let stationen = self.stationierung()?;
        for v in &g.stuecke {
            for (j, paar) in stationen.windows(2).enumerate() {
                let l = v.von.max(paar[0]);
                let h = v.bis.min(paar[1]);
                if h <= l + 1e-10 {
                    continue;
                }
                let anfang = g.punkt(self.a, l);
                let ende = g.punkt(self.a, h);
                let mut p = [anfang, ende];
                let mut info = format!(
                    "{} · Abschnitt {} · E{} · {:.3} bis {:.3} m ab A",
                    self.name,
                    j + 1,
                    v.i,
                    l,
                    h
                );
                if let Some(f) = f {
                    let feld = Verlauf::neu(m, f, v.i)?;
                    let q = p.map(|r| {
                        dot(
                            wirkung(feld.achsen, g.achsen[0], feld.bei(r))[0],
                            g.achsen[2],
                        )
                    });
                    info.push_str(&format!("\nQ entlang n {:+.4} → {:+.4} kN/m", q[0], q[1]));
                    if let Some(eq) = f
                        .schubfeld
                        .as_ref()
                        .and_then(|b| b.get(v.i))
                        .and_then(|x| x.as_ref())
                    {
                        let probe = p.map(|r| {
                            let [x, y] = eq.ort(m, v.i, r);
                            x * dot(feld.achsen[0], g.achsen[0])
                                + y * dot(feld.achsen[1], g.achsen[0])
                        });
                        info.push_str(&format!(
                            "\nQ* {:+.4} → {:+.4} kN/m · für dieses Teilstück {:+.4} kN",
                            probe[0],
                            probe[1],
                            0.5 * (h - l) * (probe[0] + probe[1])
                        ));
                    }
                    for (n, x) in [l, h].into_iter().enumerate() {
                        let t = (x - v.von) / (v.bis - v.von);
                        let u = plus(mal(v.u(f, 0), 1. - t), mal(v.u(f, 1), t));
                        p[n] = plus(p[n], mal(u, faktor * 0.001));
                    }
                }
                zeichne(v.i, j, p, info)
            }
        }
        Ok(())
    }
}
