//! Physisch feste Messabschnitte. Das Aufteilen einer Schalenlinie
//! verändert weder die Lagerung noch den FE-Lastvektor.
//!
//! Zwei getrennte Auswertungen:
//! 1. Sektoren mit disjunktem Inneren, netto ohne Öffnungen.
//! 2. Lineare, überlappende virtuelle Verschiebungen auf der Knotenreihe.
//! Diese sind eine Partition der Eins. Die resultierenden Stationskräfte
//! addieren sich einschließlich Momententransport zur Anschlussbilanz.
use super::*;
use crate::lastmanager::feld::schneide;

impl Linie {
    pub(crate) fn stationierung(&self) -> R<Vec<f64>> {
        let l = norm(minus(self.b, self.a));
        let x = std::iter::once(0.)
            .chain(self.stationen_m.iter().copied())
            .chain([l])
            .collect::<Vec<_>>();
        if x.len() > 65
            || x.iter().any(|a| !a.is_finite())
            || x.windows(2).any(|p| p[1] - p[0] <= EPS)
        {
            return Err(format!(
                "{} · Bis zu 63 aufsteigende Zwischenstationen in m zwischen 0 und {l:.5} angeben.",
                self.name
            ));
        }
        Ok(x)
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Fenster {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mesh: Option<vergleich::Messung>,
    pub from_m: f64,
    pub to_m: f64,
    pub centre_m: Punkt,
    pub solid_m: f64,
    pub segments: usize,
    pub max_segment_m: f64,
    /// F und M um die Mitte des Auswerteintervalls, lokale Schnittachsen.
    pub raw_local: Kraft,
    pub u_mean_mm: Option<Punkt>,
    pub chord_normal_mean_mm: Option<f64>,
    pub recovered_shear_kn: f64,
    pub difference_kn: f64,
    pub difference_rms_kn_m: Option<f64>,
    pub raw_peak_signed_kn_m: Option<f64>,
    pub recovered_peak_signed_kn_m: Option<f64>,
    pub peak_x_m: [Option<f64>; 2],
    pub strip: Option<Band>,
    pub projection: bool,
    pub corner: bool,
    pub limit_kn: Option<f64>,
    pub exceeded: Option<bool>,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Band {
    pub area_m2: f64,
    pub faces: usize,
    pub largest_share: f64,
    /// Jeweils die beiden Schubkomponenten in den gleichen lokalen Schalenachsen.
    pub mean: XY,
    pub recovered_mean: XY,
    pub rms_kn_m: f64,
    pub recovered_rms_kn_m: f64,
    pub difference_rms_kn_m: f64,
    pub projection_m2: f64,
    pub corner_m2: f64,
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Station {
    pub transfer: kanten::Station,
    pub x_m: f64,
    pub xyz_m: Punkt,
    pub weight_length_m: f64,
    pub raw_weighted_kn: f64,
    pub recovered_weighted_kn: f64,
    pub nodes: Vec<(usize, f64)>,
    pub positive: Kraft,
    pub negative: Kraft,
    pub external: Kraft,
    pub supports: Kraft,
    pub adjacent: BTreeMap<String, Kraft>,
    pub arms: BTreeMap<String, Kraft>,
    pub residual: Kraft,
    pub side_face_load_kn: f64,
    pub corrected_side_shear_kn: Option<f64>,
    pub raw_minus_side_kn: Option<f64>,
    pub recovered_minus_side_kn: Option<f64>,
    pub limit_kn: Option<f64>,
    pub exceeded: Option<bool>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Auswertung {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub transfer: Option<kanten::Bilanz>,
    pub windows: Vec<Fenster>,
    /// Gleiche Reihenfolge wie die beiden Enden je Abschnitt in samples.
    pub recovered_samples_kn_m: Vec<f64>,
    pub weighted_joint: Vec<Station>,
    pub recovered_shear_kn: f64,
    pub raw_shear_kn: f64,
    pub joint_shear_kn: Option<f64>,
    pub closure: Kraft,
    pub edge_criterion: Option<bool>,
    pub open: Vec<String>,
}

fn ort(a: Punkt, achsen: [Punkt; 3], x: f64) -> Punkt {
    minus(a, mal(achsen[1], x))
}
fn richtung(b: [Punkt; 3], n: Punkt) -> XY {
    [dot(b[0], n), dot(b[1], n)]
}
fn wert(f: &[Option<Feld>], j: usize) -> R<&Feld> {
    f.get(j)
        .and_then(Option::as_ref)
        .ok_or_else(|| format!("E{j} · Kein Gleichgewichtsfeld."))
}
fn achse(v: Kraft, abstand: f64) -> Kraft {
    let [f, m] = zerlege(v);
    transport(f, m, [0., -abstand, 0.])
}
fn gewichte(x: f64, a: f64, b: f64) -> [f64; 2] {
    let t = ((x - a) / (b - a)).clamp(0., 1.);
    [1. - t, t]
}
struct Streifen {
    zone: usize,
    face: usize,
    sum: f64,
    teile: Vec<(Punkt, f64)>,
}

fn vorbereiten(v: &linie::Strecke, x: &[f64], m: &Netz) -> Vec<Streifen> {
    let [links, rechts] = v.line.band;
    let mut aus = vec![];
    if links + rechts == 0. {
        return aus;
    }
    let t = mal(v.axes[1], -1.);
    let n = v.axes[0];
    let lokal = |j| {
        let a = minus(m.punkte[j], v.line.a);
        [dot(a, t), dot(a, n)]
    };
    for (i, (q, _, _)) in m
        .schalen
        .iter()
        .enumerate()
        .filter(|(_, r)| r.2 == v.line.id)
    {
        let e = [q[0], q[1], q[2]].map(lokal);
        if e.iter().all(|p| p[1] < -links) || e.iter().all(|p| p[1] > rechts) {
            continue;
        }
        for (z, w) in x.windows(2).enumerate() {
            let (a, b) = (w[0], w[1]);
            if e.iter().all(|p| p[0] < a) || e.iter().all(|p| p[0] > b) {
                continue;
            }
            let r = [[a, -links], [b, -links], [b, rechts], [a, rechts]];
            let mut s = Streifen {
                zone: z,
                face: i,
                sum: 0.,
                teile: vec![],
            };
            for d in [[r[0], r[1], r[2]], [r[0], r[2], r[3]]] {
                schneide(e, d, |p, f| {
                    s.sum += f;
                    for k in 0..3 {
                        let [a, b] = std::array::from_fn(|j| 0.5 * (p[k][j] + p[(k + 1) % 3][j]));
                        s.teile
                            .push((plus(v.line.a, plus(mal(t, a), mal(n, b))), f / 3.));
                    }
                });
            }
            if s.sum > 0. {
                aus.push(s);
            }
        }
    }
    aus
}
fn streifen(
    teile: &[Streifen],
    m: &Netz,
    f: &Fall,
    q: &[Option<Feld>],
    fenster: &mut [Fenster],
) -> R<()> {
    for t in teile {
        let feld = wert(q, t.face)?;
        let v = Verlauf::neu(m, f, t.face)?;
        let b = fenster[t.zone].strip.get_or_insert_with(Default::default);
        b.faces += 1;
        b.area_m2 += t.sum;
        b.largest_share = b.largest_share.max(t.sum);
        if feld.sternlast > 1e-7 {
            b.projection_m2 += t.sum
        }
        if feld.eckanteil > 1e-7 {
            b.corner_m2 += t.sum
        }
        for &(u, a) in &t.teile {
            let z = v.bei(u);
            let r = [z[6], z[7]];
            let w = feld.ort(m, t.face, u);
            let d = ab(r, w);
            for j in 0..2 {
                b.mean[j] += a * r[j];
                b.recovered_mean[j] += a * w[j];
            }
            b.rms_kn_m += a * produkt(r, r);
            b.recovered_rms_kn_m += a * produkt(w, w);
            b.difference_rms_kn_m += a * produkt(d, d);
        }
    }
    for b in fenster.iter_mut().filter_map(|t| t.strip.as_mut()) {
        b.largest_share /= b.area_m2;
        for i in 0..2 {
            b.mean[i] /= b.area_m2;
            b.recovered_mean[i] /= b.area_m2;
        }
        b.rms_kn_m = (b.rms_kn_m / b.area_m2).sqrt();
        b.recovered_rms_kn_m = (b.recovered_rms_kn_m / b.area_m2).sqrt();
        b.difference_rms_kn_m = (b.difference_rms_kn_m / b.area_m2).sqrt();
        if !b.difference_rms_kn_m.is_finite() {
            return Err("Ungültige Schubintegration im Auswertestreifen.".into());
        }
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
fn abschnitte(
    m: &Netz,
    f: &Fall,
    q: &[Option<Feld>],
    a: Punkt,
    achsen: [Punkt; 3],
    c: &linie::Schnittfall,
    werte: &mut [Fenster],
    stationen: &mut [Station],
    g: Option<&Grenzen>,
) -> R<()> {
    for (index, w) in werte.iter_mut().enumerate() {
        let mut u = [0.; 3];
        let mut sehne = 0.;
        let mut delta = 0.;
        for st in c.samples.chunks_exact(2) {
            let i = st[0].face;
            let l = st[0].x_m.max(w.from_m);
            let h = st[1].x_m.min(w.to_m);
            if h <= l {
                continue;
            }
            let laenge = h - l;
            let feld = wert(q, i)?;
            let raw = Verlauf::neu(m, f, i)?;
            let n = richtung(raw.achsen, achsen[0]);
            w.projection |= feld.sternlast > 1e-7;
            w.corner |= feld.eckanteil > 1e-7;
            w.solid_m += laenge;
            w.segments += 1;
            w.max_segment_m = w.max_segment_m.max(laenge);
            // Simpson: Momententransport und Biegung quadratisch,
            // Schub×Hutfunktion und quadratische Abweichung ebenfalls.
            for (x, k) in [(l, 1.), ((l + h) * 0.5, 4.), (h, 1.)] {
                let b = laenge * k / 6.;
                let punkt = ort(a, achsen, x);
                let [r, v] = linie::wirkung(raw.achsen, achsen[0], raw.bei(punkt));
                let kraft = lokal(transport(r, v, minus(punkt, w.centre_m)), achsen);
                summe(&mut w.raw_local, kraft.map(|x| x * b));
                let fe = kraft[2];
                let eq = produkt(feld.ort(m, i, punkt), n);
                w.recovered_shear_kn += eq * b;
                delta += b * (fe - eq).powi(2);
                for (j, anteil) in gewichte(x, w.from_m, w.to_m).into_iter().enumerate() {
                    let stat = &mut stationen[index + j];
                    stat.weight_length_m += b * anteil;
                    stat.raw_weighted_kn += fe * b * anteil;
                    stat.recovered_weighted_kn += eq * b * anteil;
                }
                for (j, k) in gewichte(x, st[0].x_m, st[1].x_m).into_iter().enumerate() {
                    u = plus(u, mal(st[j].u_mm, b * k));
                    sehne += dot(st[j].chord_mm, achsen[2]) * b * k;
                }
                if w.raw_peak_signed_kn_m.is_none_or(|v| fe.abs() > v.abs()) {
                    w.raw_peak_signed_kn_m = Some(fe);
                    w.peak_x_m[0] = Some(x);
                }
                if w.recovered_peak_signed_kn_m
                    .is_none_or(|v| eq.abs() > v.abs())
                {
                    w.recovered_peak_signed_kn_m = Some(eq);
                    w.peak_x_m[1] = Some(x);
                }
            }
        }
        if w.solid_m > 0. {
            w.u_mean_mm = Some(mal(u, 1. / w.solid_m));
            w.chord_normal_mean_mm = Some(sehne / w.solid_m);
            w.difference_kn = w.recovered_shear_kn - w.raw_local[2];
            w.difference_rms_kn_m = Some((delta / w.solid_m).sqrt());
            w.limit_kn = g.map(|v| v.limit(w.recovered_shear_kn, w.raw_local[2], "kN"));
            w.exceeded = w.limit_kn.map(|v| w.difference_kn.abs() > v);
        }
    }
    Ok(())
}

fn pruefe_summe(a: Kraft, b: Kraft, bezug: &str) -> R<Kraft> {
    let delta: Kraft = std::array::from_fn(|j| a[j] - b[j]);
    if (0..6)
        .any(|j| !delta[j].is_finite() || delta[j].abs() > 1e-6 + 1e-9 * (a[j].abs() + b[j].abs()))
    {
        return Err(format!("{bezug} · Summe über die Messabschnitte weicht vom Gesamtschnitt ab. Differenz {delta:.8?}."));
    }
    Ok(delta)
}

fn anschluss(
    orte: &[f64],
    achsen: [Punkt; 3],
    positiv: bool,
    g: Option<&Grenzen>,
    a: &naht::Anschluss,
    lasten: &BTreeMap<usize, f64>,
    stationen: &mut [Station],
) -> R<()> {
    for kn in &a.nodes {
        let x = kn.x_m.clamp(0., *orte.last().unwrap());
        let index = orte
            .partition_point(|&v| v <= x)
            .saturating_sub(1)
            .min(orte.len() - 2);
        for (j, h) in gewichte(x, orte[index], orte[index + 1])
            .into_iter()
            .enumerate()
        {
            if h <= 0. {
                continue;
            }
            let stat = &mut stationen[index + j];
            stat.nodes.push((kn.index, h));
            let ort = stat.xyz_m;
            let add = |dst: &mut Kraft, v: Kraft| {
                let mut a = [0.; 6];
                addiere(&mut a, v, minus(kn.xyz_m, ort), h);
                summe(dst, lokal(a, achsen));
            };
            add(&mut stat.positive, kn.positive);
            add(&mut stat.negative, kn.negative);
            add(&mut stat.external, kn.external);
            add(&mut stat.supports, kn.supports);
            for (id, &v) in &kn.adjacent {
                add(stat.adjacent.entry(id.clone()).or_default(), v);
            }
            for (id, &v) in &kn.arms {
                add(stat.arms.entry(id.clone()).or_default(), v);
            }
            stat.side_face_load_kn += h * lasten.get(&kn.index).copied().unwrap_or_default();
        }
    }
    let mut rueck = [[0.; 6]; 5];
    let mut nachbarn = BTreeMap::<String, Kraft>::new();
    let mut arme = BTreeMap::<String, Kraft>::new();
    let l = *orte.last().unwrap();
    for w in stationen {
        let mut r = [0.; 6];
        for (j, f) in [w.positive, w.negative, w.external, w.supports]
            .into_iter()
            .enumerate()
        {
            summe(&mut rueck[j], achse(f, w.x_m - l / 2.));
            summe(&mut r, if j == 1 { f.map(|v| -v) } else { f });
        }
        for (src, dst) in [(&w.adjacent, &mut nachbarn), (&w.arms, &mut arme)] {
            for (id, &v) in src {
                summe(&mut r, v);
                summe(dst.entry(id.clone()).or_default(), achse(v, w.x_m - l / 2.));
            }
        }
        w.residual = r;
        if r.iter()
            .any(|v| !v.is_finite() || v.abs() > 1e-5 * (1. + w.nodes.len() as f64) * (1. + l))
        {
            return Err(format!(
                "Anschluss · Station {:.4} m nicht im Gleichgewicht.",
                w.x_m
            ));
        }
        summe(&mut rueck[4], achse(r, w.x_m - l / 2.));
        let kraft = if positiv {
            w.positive[2] + w.side_face_load_kn
        } else {
            w.negative[2] - w.side_face_load_kn
        };
        w.corrected_side_shear_kn = Some(kraft);
        w.raw_minus_side_kn = Some(w.raw_weighted_kn - kraft);
        w.recovered_minus_side_kn = Some(w.recovered_weighted_kn - kraft);
        w.limit_kn = g.map(|v| v.limit(w.recovered_weighted_kn, kraft, "kN"));
        w.exceeded = w
            .limit_kn
            .map(|v| (w.recovered_weighted_kn - kraft).abs() > v);
    }
    for (pruef, soll) in rueck
        .into_iter()
        .zip([a.positive, a.negative, a.external, a.supports, a.residual])
    {
        pruefe_summe(pruef, soll, "Anschluss")?;
    }
    for (summen, quelle) in [(&nachbarn, &a.adjacent), (&arme, &a.arms)] {
        for (id, &soll) in quelle {
            pruefe_summe(summen.get(id).copied().unwrap_or_default(), soll, id)?;
        }
    }
    Ok(())
}

pub(crate) fn auswerten(
    v: &mut linie::Strecke,
    q: &Kontrolle,
    s: &System,
    m: &Netz,
    l: &Lauf,
    stop: &AtomicBool,
) -> R<()> {
    if q.open.contains_key(&v.line.id) {
        return Ok(());
    }
    let x = v.line.stationierung()?;
    let band = vorbereiten(v, &x, m);
    let g = s.schnitte.as_ref().and_then(|b| b.grenzen.as_ref());
    let a = v.line.a;
    let achsen = v.axes;
    let l_m = v.length_m;
    let positiv = v.line.positive_seite;
    let basis = *m
        .basis(v.parts[0].0, &v.line.id)
        .ok_or("Schalenbezug für die Anschlusslinie fehlt.")?;
    for (k, c) in v.cases.iter_mut().enumerate() {
        abbrechen(stop)?;
        let f = &l.faelle[k];
        let d = q
            .cases
            .get(k)
            .filter(|r| r.case == c.case)
            .ok_or("Schubkontrolle · Fallzuordnung abweichend.")?;
        let felder = d.feld.as_slice();
        let n = richtung(basis, achsen[0]);
        let recovered_samples_kn_m = c
            .samples
            .iter()
            .map(|p| {
                let feld = wert(felder, p.face)?;
                Ok(produkt(feld.ort(m, p.face, ort(a, achsen, p.x_m)), n))
            })
            .collect::<R<Vec<f64>>>()?;
        let mut windows = x
            .windows(2)
            .map(|p| Fenster {
                from_m: p[0],
                to_m: p[1],
                centre_m: ort(a, achsen, (p[0] + p[1]) * 0.5),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        let mut weighted_joint = x
            .iter()
            .map(|&x_m| Station {
                x_m,
                xyz_m: ort(a, achsen, x_m),
                ..Default::default()
            })
            .collect::<Vec<_>>();
        abschnitte(
            m,
            f,
            felder,
            a,
            achsen,
            c,
            &mut windows,
            &mut weighted_joint,
            g,
        )?;
        streifen(&band, m, f, felder, &mut windows)?;
        let mut int = [0.; 6];
        let mut offen = vec![];
        let mut area = 0.;
        let mut material = 0.;
        let mut qs = 0.;
        for w in &windows {
            summe(
                &mut int,
                achse(w.raw_local, 0.5 * (w.from_m + w.to_m - l_m)),
            );
            area += w.strip.as_ref().map_or(0., |b| b.area_m2);
            material += w.solid_m;
            qs += w.recovered_shear_kn;
        }
        let closure = pruefe_summe(int, c.local, &v.line.name)?;
        if (area - v.strip_area_m2).abs() > 2e-7 * (1. + v.strip_area_m2)
            || (material - v.solid_m).abs() > 1e-7 * (1. + l_m)
        {
            return Err(format!(
                "{} · Die Auswerteabschnitte decken den Schnitt nicht ab.",
                v.line.name
            ));
        }
        let mut joint_shear_kn = None;
        let mut transfer = None;
        if let Some(reihe) = &c.joint_balance {
            // Alle Elemente der gewählten Seite einschließlich derer, die
            // nur einen Randpunkt berühren. Deren Flächenlast zählt auch.
            let mut lasten = BTreeMap::new();
            for &i in &v.section_reference.faces {
                let feld = wert(felder, i)?;
                for (j, &node) in m.schalen[i].0.iter().enumerate() {
                    *lasten.entry(node).or_default() +=
                        feld.flaechenlast[j] * dot(basis[2], achsen[2]);
                }
            }
            anschluss(&x, achsen, positiv, g, reihe, &lasten, &mut weighted_joint)?;
            let bilanz = kanten::rechnen(
                &v.section_reference.faces,
                positiv,
                m,
                basis,
                achsen,
                reihe,
                felder,
                &mut weighted_joint,
            )?;
            if bilanz.branch_abs_kn > 1e-6 {
                offen.push("Zur Wirkung der Knotenreihe tragen weitere Kanten bei. Diese Anteile hängen von der Eckaufteilung und von Einleitungen ab. Für den Anschluss die gesamte Reihe einschließlich Nachbarbauteilen kontrollieren.".into());
            }
            if bilanz.projected_abs_kn > 1e-6 {
                offen.push("Projizierte Knotenkräfte am gewählten Ufer. Lage und Verteilung der örtlichen Einleitung prüfen.".into());
            }
            transfer = Some(bilanz);
            joint_shear_kn = Some(
                weighted_joint
                    .iter()
                    .filter_map(|z| z.corrected_side_shear_kn)
                    .sum::<f64>(),
            );
            if weighted_joint
                .iter()
                .any(|z| z.nodes.is_empty() && z.weight_length_m > EPS)
            {
                offen.push("Eine Einflussbreite enthält keine Knoten der Anschlussreihe. Stationierung und lokale Netzweite prüfen.".into());
            }
            if s.lasten
                .iter()
                .any(|z| z.id == v.line.id && z.linie.is_some())
            {
                offen.push("Streckenlasten sind in der Stationsbilanz diskrete Knotenanteile. Die geometrische Aufteilung des Gesamtschnitts kann abweichen.".into());
            }
        } else {
            weighted_joint.clear();
            offen.push("Keine vollständige Knotenreihe. Für die Anschlussbilanz die ganze Schale entlang einer durchgehenden Netzkante schneiden.".into());
        }
        if windows.iter().any(|w| w.corner) {
            offen.push("Eine Ecke oder Verzweigung beeinflusst das Feld. Ihre Einzelkraft ist keiner einzelnen Kante eindeutig zuweisbar. Knotenreihe und D-Bereich prüfen.".into());
        }
        if windows.iter().any(|w| w.projection) {
            offen.push("Im Abschnitt liegen projizierte Knotenlasten. Wirksame Einleitungsfläche und Abstand zur Störung prüfen.".into());
        }
        if windows.iter().any(|w| w.segments == 1 && w.solid_m > EPS) {
            offen.push(
                "Mindestens ein Abschnitt berührt nur ein Element. Netzauflösung prüfen.".into(),
            );
        }
        if g.is_none() {
            offen.push("Numerische Ziele für die Gegenrechnung fehlen.".into());
        }
        let edge_criterion =
            joint_shear_kn.and_then(|j| g.map(|g| (qs - j).abs() > g.limit(qs, j, "kN")));
        c.shear_check = Some(Auswertung {
            transfer,
            windows,
            recovered_samples_kn_m,
            weighted_joint,
            recovered_shear_kn: qs,
            raw_shear_kn: int[2],
            joint_shear_kn,
            closure,
            edge_criterion,
            open: offen,
        });
    }
    Ok(())
}
