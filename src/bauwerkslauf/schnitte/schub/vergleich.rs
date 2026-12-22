//! Paarweiser Vergleich auf der gemeinsamen Unterteilung einer physischen Linie.
//! Eine Übereinstimmung des Integrals kann lokale Lastumlagerung verdecken.
use super::*;

/// Auf einem gemeinsamen Stück liegen a und b als Parabeln mit
/// Stützstellen 0, 1/2, 1 vor. Für den Überstand zählt
/// (1−ρ/2)|a−b| − ρ/2 |a+b| − absolut. Möglich sind die beiden
/// Randstellen, Knicke und die Scheitel der vorzeichenfesten Äste.
pub(crate) fn innenstellen(a: [f64; 3], b: [f64; 3], rho: f64) -> Vec<f64> {
    let koeff = |[z, m, h]: [f64; 3]| {
        let u = 2. * (z + h - 2. * m);
        [u, h - z - u, z]
    };
    let x = koeff(std::array::from_fn(|j| a[j] - b[j]));
    let y = koeff(std::array::from_fn(|j| a[j] + b[j]));
    let mut aus: Vec<f64> = vec![];
    let mut notiere = |t: f64| {
        if t > 0. && t < 1. && !aus.iter().any(|&v| (v - t).abs() < 2e-13) {
            aus.push(t);
        }
    };
    for [u, v, w] in [x, y] {
        if u == 0. {
            if v != 0. {
                notiere(-w / v);
            }
        } else {
            let d = v * v - 4. * u * w;
            if d >= 0. {
                let q = -0.5 * (v + d.sqrt().copysign(v));
                notiere(q / u);
                if q != 0. {
                    notiere(w / q);
                }
            }
        }
    }
    for r in [-rho / 2., rho / 2., 0.] {
        let u = (1. - rho / 2.) * x[0] + r * y[0];
        let v = (1. - rho / 2.) * x[1] + r * y[1];
        if u != 0. {
            notiere(-v / (2. * u));
        }
    }
    aus
}

// Kräfte und Momente im positiven Ufer der Schale, Transversalwerte
// in Richtung der Schalennormalen. Die Wege bleiben global bzw. relativ.
const WERTE: [(&str, &str); 13] = [
    ("Q", "kN/m"),
    ("Q*", "kN/m"),
    ("Nnn", "kN/m"),
    ("Nnt", "kN/m"),
    ("Mnn", "kNm/m"),
    ("Mnt", "kNm/m"),
    ("Ux", "mm"),
    ("Uy", "mm"),
    ("Uz", "mm"),
    ("Weg zur Sehne", "mm"),
    ("Q / Q* Grundnetz", "kN/m"),
    ("Q / Q* Kontrollnetz", "kN/m"),
    ("Qt", "kN/m"),
];

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Punktpaar {
    pub x_m: f64,
    pub faces: [usize; 2],
    pub reference: f64,
    pub control: f64,
    pub difference: f64,
    pub limit: Option<f64>,
}
impl Punktpaar {
    fn ueber(&self) -> f64 {
        self.difference.abs() - self.limit.unwrap_or_default()
    }
}
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Abgleich {
    pub component: &'static str,
    pub unit: &'static str,
    pub reference_rms: f64,
    pub control_rms: f64,
    pub difference_rms: f64,
    pub rms_limit: Option<f64>,
    pub max_absolute_difference: f64,
    pub governing: Punktpaar,
    pub exceeded: Option<bool>,
}
#[derive(Serialize, Default)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Messung {
    pub length_m: f64,
    pub pieces: usize,
    pub measures: Vec<Abgleich>,
    pub open: Vec<&'static str>,
    pub exceeded: Option<usize>,
}

// Interpolation wird nur innerhalb ein und desselben FE-Stücks benutzt.
// Beide Grenzwerte an einem Knoten bleiben getrennt.
struct Stueck<'a> {
    ende: &'a [linie::Station],
    mitte: Option<&'a linie::Station>,
    eq: &'a [f64],
}
impl<'a> Stueck<'a> {
    fn neu(v: &'a linie::Schnittfall, j: usize) -> R<Self> {
        let ende = &v.samples[2 * j..2 * j + 2];
        let mitte = v.midpoints.get(j);
        let eq = &v
            .shear_check
            .as_ref()
            .ok_or("Keine zweite Querkraftspur.")?
            .recovered_samples_kn_m[2 * j..2 * j + 2];
        if ende[0].face != ende[1].face
            || ende[0].x_m >= ende[1].x_m
            || mitte.is_some_and(|p| {
                p.face != ende[0].face || (p.x_m - (ende[0].x_m + ende[1].x_m) * 0.5).abs() > 1e-8
            })
        {
            return Err("Fehlerhafte Schnittfolge zur Schubkontrolle.".into());
        }
        Ok(Self { ende, mitte, eq })
    }
    fn werte(&self, x: f64, z: Punkt) -> [f64; 11] {
        let [a, b] = [&self.ende[0], &self.ende[1]];
        let t = ((x - a.x_m) / (b.x_m - a.x_m)).clamp(0., 1.);
        let lin = |a: f64, b: f64| a + (b - a) * t;
        let schnitt = |i: usize| {
            let [l, r] = [a.local_per_m[i], b.local_per_m[i]];
            lin(l, r)
                + self.mitte.map_or(0., |m| {
                    4. * t * (1. - t) * (m.local_per_m[i] - 0.5 * (l + r))
                })
        };
        let u = |j: usize| lin(a.u_mm[j], b.u_mm[j]);
        [
            schnitt(2),
            lin(self.eq[0], self.eq[1]),
            schnitt(0),
            schnitt(1),
            schnitt(4),
            -schnitt(3),
            u(0),
            u(1),
            u(2),
            lin(dot(a.chord_mm, z), dot(b.chord_mm, z)),
            lin(a.transverse_per_m[2], b.transverse_per_m[2]),
        ]
    }
}
fn interpoliert([a, m, b]: [f64; 3], t: f64) -> f64 {
    a + (b - a) * t + 4. * t * (1. - t) * (m - 0.5 * (a + b))
}
impl Abgleich {
    fn buchen(
        &mut self,
        erstes: bool,
        bereich: [f64; 2],
        faces: [usize; 2],
        a: [f64; 3],
        b: [f64; 3],
        g: Option<&Grenzen>,
    ) {
        let [x, y] = bereich;
        // Für ein Quadrat einer Parabel ist die Dreipunkt-Gauß-Regel exakt.
        let u = 0.5 * 0.6_f64.sqrt();
        for (t, w) in [(0.5 - u, 5. / 18.), (0.5, 8. / 18.), (0.5 + u, 5. / 18.)] {
            let l = interpoliert(a, t);
            let r = interpoliert(b, t);
            self.reference_rms += w * (y - x) * l * l;
            self.control_rms += w * (y - x) * r * r;
            self.difference_rms += w * (y - x) * (r - l) * (r - l);
        }
        let rho = g.map_or(0., |v| v.relativ_prozent * 0.01);
        for t in [0., 1.].into_iter().chain(innenstellen(a, b, rho)) {
            let l = interpoliert(a, t);
            let r = interpoliert(b, t);
            let eintrag = Punktpaar {
                x_m: x + (y - x) * t,
                faces,
                reference: l,
                control: r,
                difference: r - l,
                limit: g.map(|v| v.limit(l, r, self.unit)),
            };
            if erstes && t == 0. || eintrag.ueber() > self.governing.ueber() {
                self.governing = eintrag;
            }
            self.max_absolute_difference = self.max_absolute_difference.max((r - l).abs());
        }
    }
    fn abschliessen(&mut self, len: f64, g: Option<&Grenzen>) -> R<()> {
        for v in [
            &mut self.reference_rms,
            &mut self.control_rms,
            &mut self.difference_rms,
        ] {
            *v = (*v / len).sqrt();
            if !v.is_finite() {
                return Err("Nicht endlicher Feldvergleich.".into());
            }
        }
        self.rms_limit = g.map(|v| v.limit(self.reference_rms, self.control_rms, self.unit));
        self.exceeded = self
            .rms_limit
            .map(|t| self.difference_rms > t || self.governing.ueber() > 0.);
        Ok(())
    }
}

fn auswerten(
    p: &linie::Schnittfall,
    q: &linie::Schnittfall,
    z: Punkt,
    g: Option<&Grenzen>,
) -> R<Vec<Option<Messung>>> {
    let (a, b) = (
        p.shear_check.as_ref().unwrap(),
        q.shear_check.as_ref().unwrap(),
    );
    if p.case != q.case
        || p.family != q.family
        || a.windows.len() != b.windows.len()
        || [p, q].iter().zip([a, b]).any(|(r, h)| {
            r.samples.len() != h.recovered_samples_kn_m.len()
                || r.samples.len() % 2 != 0
                || !r.midpoints.is_empty() && r.midpoints.len() * 2 != r.samples.len()
        })
    {
        return Err("Messabschnitte, Fälle oder Schnittspuren weichen ab.".into());
    }
    let mut erg = Vec::with_capacity(a.windows.len());
    let mut i = 0;
    let mut j = 0;
    for (u, v) in a.windows.iter().zip(&b.windows) {
        if u.from_m != v.from_m || u.to_m != v.to_m {
            return Err("Messorte in beiden Netzen abweichend.".into());
        }
        let mut m = Messung {
            measures: WERTE
                .map(|(component, unit)| Abgleich {
                    component,
                    unit,
                    ..Default::default()
                })
                .into_iter()
                .collect(),
            ..Default::default()
        };
        while 2 * i < p.samples.len() && 2 * j < q.samples.len() {
            let l = Stueck::neu(p, i)?;
            let r = Stueck::neu(q, j)?;
            let start = l.ende[0].x_m.max(r.ende[0].x_m).max(u.from_m);
            let ende = l.ende[1].x_m.min(r.ende[1].x_m).min(u.to_m);
            if ende - start > 1e-10 {
                let x = [start, 0.5 * (start + ende), ende];
                let links = x.map(|t| l.werte(t, z));
                let rechts = x.map(|t| r.werte(t, z));
                for (n, test) in m.measures.iter_mut().enumerate() {
                    let [a, b] = match n {
                        10 => [links.map(|w| w[0]), links.map(|w| w[1])],
                        11 => [rechts.map(|w| w[0]), rechts.map(|w| w[1])],
                        _ => {
                            let k = if n == 12 { 10 } else { n };
                            [links.map(|w| w[k]), rechts.map(|w| w[k])]
                        }
                    };
                    test.buchen(
                        m.pieces == 0,
                        [start, ende],
                        [l.ende[0].face, r.ende[0].face],
                        a,
                        b,
                        g,
                    );
                }
                m.pieces += 1;
                m.length_m += ende - start;
            }
            if l.ende[1].x_m.min(r.ende[1].x_m) > u.to_m {
                break;
            }
            if l.ende[1].x_m <= r.ende[1].x_m {
                i += 1;
            }
            if r.ende[1].x_m <= l.ende[1].x_m {
                j += 1;
            }
        }
        if [u, v]
            .iter()
            .any(|e| (e.solid_m - m.length_m).abs() > 1e-7 * (1. + m.length_m))
        {
            return Err("Gemeinsames Ufer hat abweichende Materiallänge.".into());
        }
        if m.length_m <= 1e-10 {
            erg.push(None);
            continue;
        }
        for r in &mut m.measures {
            r.abschliessen(m.length_m, g)?;
        }
        if g.is_none() {
            m.open.push("Numerische Ziele fehlen.");
        }
        if u.corner || v.corner {
            m.open
                .push("Krafteinleitung an einer Ecke oder Verzweigung.");
        }
        if u.projection || v.projection {
            m.open.push("Projizierte Knotenlast im Auswertebereich.");
        }
        if v.segments <= 1 {
            m.open.push("Nur ein Element im Kontrollnetz.");
        }
        if v.max_segment_m >= u.max_segment_m - 1e-9 {
            m.open.push("Das längste Teilstück wurde nicht kürzer.");
        }
        if m.length_m + 1e-7 < u.to_m - u.from_m {
            m.open
                .push("Unterbrochener Abschnitt. Öffnungsränder gesondert beurteilen.");
        }
        m.exceeded = g.map(|_| {
            m.measures
                .iter()
                .filter(|t| t.exceeded == Some(true))
                .count()
        });
        erg.push(Some(m));
    }
    Ok(erg)
}

pub(crate) fn ergaenzen(
    a: &Bericht,
    b: &mut Bericht,
    g: Option<&Grenzen>,
    stop: &AtomicBool,
) -> R<()> {
    if a.lines.len() != b.lines.len() {
        return Err("Schubkontrolle · unterschiedliche Anzahl an Messlinien.".into());
    }
    for (u, v) in a.lines.iter().zip(&mut b.lines) {
        if u.line != v.line || u.axes != v.axes || u.cases.len() != v.cases.len() {
            return Err("Schubkontrolle · abweichende Messlinie.".into());
        }
        for (p, q) in u.cases.iter().zip(&mut v.cases) {
            abbrechen(stop)?;
            if p.shear_check.is_some() && q.shear_check.is_some() {
                let werte = auswerten(p, q, u.axes[2], g)?;
                for (w, r) in q
                    .shear_check
                    .as_mut()
                    .unwrap()
                    .windows
                    .iter_mut()
                    .zip(werte)
                {
                    w.mesh = r;
                }
            }
        }
    }
    Ok(())
}

#[test]
fn gegenlaeufige_spitzen_und_inneres_moment() {
    let g = Grenzen {
        relativ_prozent: 5.,
        kraft_kn_m: 0.1,
        moment_knm_m: 0.5,
        ..Default::default()
    };
    let mut q = Abgleich {
        unit: "kN/m",
        ..Default::default()
    };
    q.buchen(true, [1., 4.], [1, 2], [0.; 3], [-3., 0., 3.], Some(&g));
    q.abschliessen(3., Some(&g)).unwrap();
    // Integral null trotz eines linearen Fehlers von -3 bis +3.
    assert!((q.difference_rms - 3_f64.sqrt()).abs() < 1e-10);
    assert_eq!(q.exceeded, Some(true));
    let mut m = Abgleich {
        unit: "kNm/m",
        ..Default::default()
    };
    let parabola = |t: f64| 2. - 8. * (t - 0.375).powi(2);
    m.buchen(
        true,
        [1., 3.],
        [20, 12],
        [0.; 3],
        [0., 0.5, 1.].map(parabola),
        Some(&g),
    );
    m.abschliessen(2., Some(&g)).unwrap();
    assert!((m.governing.x_m - 1.75).abs() < 1e-12);
    assert!((m.max_absolute_difference - 2.).abs() < 1e-12);
    assert!((m.governing.limit.unwrap() - 0.6).abs() < 1e-12);
}
