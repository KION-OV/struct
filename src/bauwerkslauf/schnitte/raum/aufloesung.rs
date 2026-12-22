//! Auf welcher Länge der physisch geschnittenen Schalen ändert sich
//! die Diskretisierung tatsächlich? Verglichen wird je Bauteil und
//! Kastenseite, unabhängig von Netznummerierung und Lastfall.
use super::*;

pub(crate) const NAMEN: [&str; 6] = ["+X", "−X", "+Y", "−Y", "+Z", "−Z"];

#[derive(Clone, Debug, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Paar {
    pub faces: [usize; 2],
    pub from_m: Punkt,
    pub to_m: Punkt,
    pub reference_m: [f64; 2],
    pub refined_m: [f64; 2],
    pub largest_ratio: f64,
}

#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Seite {
    pub member: String,
    pub side: &'static str,
    pub pieces: [usize; 2],
    pub length_m: f64,
    pub finer_m: f64,
    pub same_m: f64,
    pub other_m: f64,
    pub finer_share: f64,
    pub fully_finer: bool,
    /// Maximales Verhältnis Kontrolle / Referenz. Bei Gleichstand
    /// der längere gemeinsame Abschnitt, dann Rechenreihenfolge.
    pub critical: Option<Paar>,
}

struct Teil {
    start: f64,
    ende: f64,
    face: usize,
    // Projektion des *ganzen Dreiecks* auf Tangente und Normale der
    // Schnittlinie in der Schalenebene. Ein kurzer Anschnitt an einer
    // Dreiecksspitze sagt noch nichts über die Auflösung in Querrichtung.
    breite: [f64; 2],
}
type Gruppen<'a> = BTreeMap<(&'a str, usize), Vec<&'a Segment>>;
fn gruppen<'a>(m: &'a Netz, u: &'a Umfang) -> Gruppen<'a> {
    let mut map = Gruppen::new();
    for q in &u.segments {
        map.entry((&m.schalen[q.face].2, q.side))
            .or_default()
            .push(q);
    }
    map
}

#[derive(Clone, Copy)]
struct Gerade {
    start: Punkt,
    t: Punkt,
    n: Punkt,
}
impl Gerade {
    fn ort(&self, x: f64) -> Punkt {
        plus(self.start, mal(self.t, x))
    }
    fn teilen(&self, m: &Netz, liste: &[&Segment]) -> R<Vec<Teil>> {
        let mut v = Vec::with_capacity(liste.len());
        for s in liste {
            let koordinate = |p| -> R<f64> {
                let x = dot(minus(p, self.start), self.t);
                if norm(minus(p, self.ort(x))) > 1e-6 {
                    return Err(
                        "Die Schnittsegmente auf dieser Seite liegen nicht auf derselben Geraden."
                            .into(),
                    );
                }
                Ok(x)
            };
            if norm(minus(s.normal, self.n)) > 1e-6 {
                return Err("Abweichende Schnittnormalen im Kontrollnetz.".into());
            }
            let a = koordinate(s.a_m)?;
            let b = koordinate(s.b_m)?;
            let breite = [self.t, self.n].map(|r| {
                let mut min = f64::INFINITY;
                let mut max = f64::NEG_INFINITY;
                for &j in &m.schalen[s.face].0 {
                    let x = dot(minus(m.punkte[j], self.start), r);
                    min = min.min(x);
                    max = max.max(x);
                }
                max - min
            });
            if breite.iter().any(|d| !d.is_finite() || *d <= EPS) {
                return Err(
                    "Dreieck ohne messbare Ausdehnung entlang oder quer zum Schnitt.".into(),
                );
            }
            v.push(Teil {
                start: a.min(b),
                ende: a.max(b),
                face: s.face,
                breite,
            });
        }
        v.sort_by(|a, b| a.start.total_cmp(&b.start));
        if v.windows(2).any(|w| w[0].ende > w[1].start + EPS) {
            return Err("Doppelte Schnittstücke auf der gleichen Bauteilseite.".into());
        }
        Ok(v)
    }
}

fn vergleich(member: &str, side: usize, gerade: Gerade, a: &[Teil], b: &[Teil]) -> R<Seite> {
    let mut v = Seite {
        member: member.into(),
        side: NAMEN[side],
        pieces: [a.len(), b.len()],
        ..Seite::default()
    };
    let (mut i, mut j) = (0, 0);
    let mut schlechteste_laenge = 0.;
    let mut laengen = [0.; 2];
    for (n, t) in [a, b].into_iter().enumerate() {
        laengen[n] = t.iter().map(|q| q.ende - q.start).sum::<f64>();
    }
    while let (Some(u), Some(w)) = (a.get(i), b.get(j)) {
        let links = u.start.max(w.start);
        let rechts = u.ende.min(w.ende);
        let l = rechts - links;
        if l > 2e-9 {
            let d = u.breite;
            let e = w.breite;
            let faktor = (e[0] / d[0]).max(e[1] / d[1]);
            if (0..2).all(|k| e[k] + EPS < d[k]) {
                v.finer_m += l;
            } else if (0..2).all(|k| (e[k] - d[k]).abs() <= EPS) {
                v.same_m += l;
            } else {
                v.other_m += l;
            }
            if v.critical.as_ref().is_none_or(|p| {
                faktor > p.largest_ratio + 1e-10
                    || (faktor - p.largest_ratio).abs() <= 1e-10 && l > schlechteste_laenge
            }) {
                v.critical = Some(Paar {
                    faces: [u.face, w.face],
                    from_m: gerade.ort(links),
                    to_m: gerade.ort(rechts),
                    reference_m: d,
                    refined_m: e,
                    largest_ratio: faktor,
                });
                schlechteste_laenge = l;
            }
        }
        if u.ende <= w.ende {
            i += 1;
        }
        if w.ende <= u.ende {
            j += 1;
        }
    }
    v.length_m = v.finer_m + v.same_m + v.other_m;
    if v.critical.is_none()
        || laengen
            .iter()
            .any(|l| (*l - v.length_m).abs() > 1e-7 * (1. + l))
    {
        return Err("Die tatsächlichen Schnittgebiete stimmen nicht überein. Öffnungen und Schnittlage prüfen.".into());
    }
    v.finer_share = v.finer_m / v.length_m;
    v.fully_finer = v.same_m == 0. && v.other_m == 0.;
    Ok(v)
}
impl Umfang {
    pub(crate) fn aufloesung(&mut self, vor: &Self, m: &Netz, fein: &Netz) -> R<()> {
        let alt = gruppen(m, vor);
        let neu = gruppen(fein, self);
        if alt.keys().ne(neu.keys()) {
            return Err(
                "Nicht dieselben Schalen und Kastenseiten im Anschlussraum geschnitten.".into(),
            );
        }
        let mut deckung = Vec::with_capacity(alt.len());
        for ((id, j), a) in alt {
            let b = &neu[&(id, j)];
            let laenge = |p: &&Segment| norm(minus(p.a_m, p.b_m));
            let h = a
                .iter()
                .max_by(|u, v| laenge(u).total_cmp(&laenge(v)))
                .unwrap();
            let g = Gerade {
                start: h.a_m,
                t: einheit(minus(h.b_m, h.a_m)),
                n: h.normal,
            };
            let auswerten = || vergleich(id, j, g, &g.teilen(m, &a)?, &g.teilen(fein, b)?);
            deckung.push(auswerten().map_err(|e| format!("{id} · Seite {} · {e}", NAMEN[j]))?);
        }
        self.mesh_resolution = deckung;
        Ok(())
    }
}

#[test]
fn schnittstuecke_beide_richtungen_und_oeffnung() {
    let g = Gerade {
        start: [10., 5., 8.],
        t: [0., -1., 0.],
        n: [0., 0., 1.],
    };
    let t = |face, start, ende, breite| Teil {
        face,
        start,
        ende,
        breite,
    };
    let vor = [t(0, 0., 1., [1., 2.]), t(1, 2., 3., [1., 1.])];
    let nach = [
        t(3, 0., 0.4, [0.5, 1.]),
        t(4, 0.4, 1., [0.6, 2.]),
        t(7, 2., 3., [1., 1.]),
    ];
    let v = vergleich("W", 4, g, &vor, &nach).unwrap();
    assert_eq!(
        (v.length_m, v.finer_m, v.same_m, v.other_m),
        (2., 0.4, 1., 0.6)
    );
    assert_eq!(v.finer_share, 0.2);
    assert!(!v.fully_finer);
    let a = v.critical.unwrap();
    assert_eq!(
        (a.faces, a.from_m, a.to_m),
        ([1, 7], [10., 3., 8.], [10., 2., 8.])
    );
    let verschoben = [t(1, 0., 0.9, [1., 1.]), t(2, 1.9, 3., [1.1, 1.])];
    assert!(vergleich("W", 4, g, &vor, &verschoben).is_err());
}
