//! Lastanteil im tatsächlichen Halbraum, bezogen auf das diskrete Schnittufer.
//! Die äußere Last wird nur im Freischnitt ersetzt. Weder der globale
//! Lastvektor noch die Verschiebungslösung wird dabei geändert.
use super::*;
use crate::{
    lastmanager::feld::{gewichte, Gebiet},
    lastmodelle::Zonenfeld,
    streckenlast::Linie as Lastlinie,
    system::{Körper, Last},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Korrektur {
    pub load_index: usize,
    pub case: String,
    pub member: String,
    pub delta: Kraft,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct Geometrisch {
    pub load_correction: Kraft,
    #[serde(skip_serializing_if = "BTreeMap::is_empty")]
    pub pad_corrections: BTreeMap<usize, Kraft>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub corrected_supports: Option<Kraft>,
    pub external: Kraft,
    pub internal: Kraft,
    pub local: Kraft,
    pub residual: Kraft,
    pub contributions: BTreeMap<String, Kraft>,
}

pub(super) fn clip(poly: &[Punkt], werte: Punkt) -> Vec<Punkt> {
    let mut neu = vec![];
    for i in 0..poly.len() {
        let a = poly[i];
        let b = poly[(i + 1) % poly.len()];
        let u = dot(a, werte);
        let v = dot(b, werte);
        if u <= 0. {
            neu.push(a);
        }
        if (u <= 0.) != (v <= 0.) {
            neu.push(plus(a, mal(minus(b, a), u / (u - v))))
        }
    }
    neu
}
pub(super) struct Druck {
    band: Option<[f64; 2]>,
    raum: Option<Gebiet>,
    zonen: Option<Zonenfeld>,
}
impl Druck {
    pub(super) fn neu(l: &Last, t: &Körper) -> R<Self> {
        let raum = l
            .raum
            .as_ref()
            .filter(|v| !v.kontur.is_empty())
            .map(|v| Gebiet::neu(&v.kontur))
            .transpose()?;
        Ok(Self {
            band: l.gewichtshoehe,
            raum,
            zonen: Zonenfeld::neu(l, t)?,
        })
    }
    fn teil(&self, p: [Punkt; 3], rand: &[Punkt]) -> Punkt {
        let mut f = [0.; 3];
        for i in 2..rand.len() {
            let tri = [rand[0], rand[i - 1], rand[i]];
            let x = tri.map(|a| {
                plus(
                    p[0],
                    plus(mal(minus(p[1], p[0]), a[1]), mal(minus(p[2], p[0]), a[2])),
                )
            });
            let area = norm(kreuz(minus(x[1], x[0]), minus(x[2], x[0]))) / 2.;
            if area <= 1e-16 {
                continue;
            }
            // Die Teilfläche hat ihre eigenen lokalen Formfunktionen.
            // Anschließend erfolgt die Abbildung zurück auf die drei Knoten
            // des ungeschnittenen Elements. Damit stimmen alle ersten Momente.
            let w = if let Some(r) = &self.raum {
                let xy = x.map(|[x, y, _]| [x, y]);
                let mut a = [0.; 3];
                r.schnitt(xy, |d, s| {
                    for q in d {
                        a = plus(a, mal(gewichte(xy, q), s / 3.));
                    }
                });
                a
            } else if let Some(q) = &self.zonen {
                q.auf(x, area)
            } else {
                [area / 3.; 3]
            };
            for j in 0..3 {
                f = plus(f, mal(tri[j], w[j]));
            }
        }
        f
    }
    pub(super) fn gesamt(&self, p: [Punkt; 3]) -> Punkt {
        let mut a = vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        if let Some([lo, hi]) = self.band {
            a = clip(&a, p.map(|x| lo - x[2]));
            a = clip(&a, p.map(|x| x[2] - hi));
        }
        self.teil(p, &a)
    }
    fn delta(&self, p: [Punkt; 3], raum: raum::Raum, innen: [bool; 3]) -> Punkt {
        let mut a = vec![[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]];
        if let Some([lo, hi]) = self.band {
            a = clip(&a, p.map(|x| lo - x[2]));
            a = clip(&a, p.map(|x| x[2] - hi));
        }
        let gesamt = self.teil(p, &a);
        for g in raum.grenzen() {
            let h = p.map(|x| g.abstand(x));
            if !raum.rand && h == [0.; 3] {
                a.clear();
                break;
            }
            a = clip(&a, h);
        }
        let negativ = self.teil(p, &a);
        std::array::from_fn(|i| negativ[i] - if innen[i] { gesamt[i] } else { 0. })
    }
}

impl raum::Raum {
    fn linienanteil(&self, z: &Lastlinie, v: Punkt) -> Kraft {
        let Some([von, bis]) = self.strecke(z.a, z.b) else {
            return [0.; 6];
        };
        self.intervall(z, v, von, bis)
    }
    fn intervall(&self, z: &Lastlinie, v: Punkt, von: f64, bis: f64) -> Kraft {
        if bis <= von {
            return [0.; 6];
        }
        // Linearer Lastverlauf. Zweipunkt-Gauß integriert einschließlich
        // Hebelarm auch gegenläufige Randwerte ohne Division durch die Kraft.
        let mut kraft = [0.; 6];
        let h = (bis - von) * 0.5;
        for g in [-1., 1.] {
            let t = von + h * (1. + g / 3_f64.sqrt());
            let f = mal(v, h * z.laenge() * (1. + t * (z.faktor_b - 1.)));
            let r = plus(minus(z.a, self.mitte), mal(minus(z.b, z.a), t));
            summe(&mut kraft, transport(f, [0.; 3], r));
        }
        kraft
    }
}

impl Ebene {
    pub(super) fn lastanteile(
        &self,
        s: &System,
        m: &Netz,
        innen: &[bool],
        teile: &[usize],
        stop: &AtomicBool,
    ) -> R<(Vec<Korrektur>, Option<String>)> {
        self.lastgrenze(s, m, innen, teile, stop, false)
    }
    pub(super) fn lastgrenze(
        &self,
        s: &System,
        m: &Netz,
        innen: &[bool],
        teile: &[usize],
        stop: &AtomicBool,
        getrennt: bool,
    ) -> R<(Vec<Korrektur>, Option<String>)> {
        if s.stuetzwand.is_some() {
            return Ok((vec![],Some("Erddruckfelder der Stützwand erfordern eine eigene Lastabgrenzung. Nur der diskrete Schnitt ist ausgewiesen.".into())));
        }
        if s.lasten.is_empty() && !m.lasten.is_empty() {
            return Ok((
                vec![],
                Some("Keine vollständigen Quelldaten zu den Knotenlasten.".into()),
            ));
        }
        let mut schalen = BTreeMap::<&str, Vec<usize>>::new();
        for &i in teile {
            schalen.entry(&m.schalen[i].2).or_default().push(i)
        }
        let raum = self.raum()?;
        let mut liste = vec![];
        for (index, l) in s.lasten.iter().enumerate() {
            let Some(indices) = schalen.get(l.id.as_str()) else {
                continue;
            };
            if l.thermisch || l.punkt.is_some() {
                continue;
            }
            abbrechen(stop)?;
            let t = s
                .teile
                .iter()
                .find(|t| t.id == l.id)
                .ok_or("Schale der Last fehlt.")?;
            if !t.flaeche
                || t.bogen.is_some()
                || indices.iter().any(|i| m.segmentbasis.contains_key(i))
            {
                return Ok((vec![],Some(format!("{} · Lastintegration nur auf ebenen Schalen, diskrete Schnittkräfte bleiben erhalten.",l.id))));
            }
            let mut v = l.v;
            if l.eigengewicht {
                v = [0., 0., -t.b * t.wichte.ok_or("Wichte des Bauteils fehlt.")?]
            }
            if l.lokal {
                let basis = m.rahmen.get(&l.id).ok_or("Schalenbezug fehlt.")?;
                v = std::array::from_fn(|j| (0..3).map(|k| basis[k][j] * v[k]).sum());
            }
            let mut delta = [0.; 6];
            if let Some(linie) = &l.linie {
                if getrennt {
                    // Bei einem durch ein Loch getrennten Schnitt gehört
                    // nur die auf den ausgewählten Schnittzellen liegende
                    // Strecke zu dieser Korrektur. Keine ganze Last je Pfeiler.
                    let auswahl = indices.iter().copied().collect::<BTreeSet<_>>();
                    let intervall = raum.strecke(linie.a, linie.b);
                    linie.aufteilen(m, &t.id, |i, [a, b], k, w| {
                        if !auswahl.contains(&i) {
                            return;
                        }
                        if let Some([von, bis]) = intervall {
                            summe(&mut delta, raum.intervall(linie, v, a.max(von), b.min(bis)));
                        }
                        for (i, wert) in k.into_iter().zip(w) {
                            if innen[i] {
                                summe(
                                    &mut delta,
                                    transport(
                                        mal(v, -wert),
                                        [0.; 3],
                                        minus(m.punkte[i], self.punkt),
                                    ),
                                )
                            }
                        }
                    })?;
                } else {
                    delta = raum.linienanteil(linie, v);
                    for (i, w) in linie.anteile(m, &t.id)? {
                        if innen[i] {
                            summe(
                                &mut delta,
                                transport(mal(v, -w), [0.; 3], minus(m.punkte[i], self.punkt)),
                            );
                        }
                    }
                }
            } else {
                let last = Druck::neu(l, t)?;
                for &i in indices {
                    let ids: [usize; 3] = m.schalen[i]
                        .0
                        .as_slice()
                        .try_into()
                        .map_err(|_| "Dreieck erwartet.")?;
                    let p = ids.map(|j| m.punkte[j]);
                    let z = last.delta(p, raum, ids.map(|k| innen[k]));
                    for j in 0..3 {
                        summe(
                            &mut delta,
                            transport(mal(v, z[j]), [0.; 3], minus(p[j], self.punkt)),
                        );
                    }
                }
            }
            if delta.iter().any(|v| !v.is_finite()) {
                return Err(format!("{} · Lastabgrenzung nicht endlich.", l.id));
            }
            liste.push(Korrektur {
                load_index: index,
                case: l.fall.clone(),
                member: l.id.clone(),
                delta,
            })
        }
        Ok((liste, None))
    }
}
pub(super) struct Faktoren<'a> {
    name: &'a str,
    faktor: Option<&'a BTreeMap<String, f64>>,
}
impl<'a> Faktoren<'a> {
    pub(super) fn neu(s: &'a System, m: &'a Netz, k: usize) -> Self {
        let name = &m.faelle[k];
        let faktor = m
            .design
            .iter()
            .find(|f| &f.case == name)
            .map(|f| &f.factors)
            .or_else(|| {
                s.kombinationen
                    .iter()
                    .find(|f| &f.name == name)
                    .map(|f| &f.faktoren)
            });
        Self { name, faktor }
    }
    pub(super) fn wert(&self, fall: &str) -> f64 {
        self.faktor.map_or_else(
            || if fall == self.name { 1. } else { 0. },
            |q| q.get(fall).copied().unwrap_or_default(),
        )
    }
}
impl Geometrisch {
    pub(super) fn neu(
        s: &System,
        m: &Netz,
        k: usize,
        anteile: &[Korrektur],
        a: &super::bauwerk::Bilanz,
        achsen: [Punkt; 3],
        pad_corrections: BTreeMap<usize, Kraft>,
    ) -> R<Self> {
        let name = &m.faelle[k];
        let faktor = Faktoren::neu(s, m, k);
        let mut contributions = a.contributions.clone();
        let mut load_correction = [0.; 6];
        for v in anteile {
            let f = faktor.wert(&v.case);
            let teil = contributions
                .get_mut(&v.member)
                .ok_or("Korrigierter Schnitt ohne Referenzbauteil.")?;
            for j in 0..6 {
                let diff = f * v.delta[j];
                load_correction[j] += diff;
                teil[j] -= diff;
            }
        }
        let mut supports = a.supports;
        for (&idx, &korrektur) in &pad_corrections {
            let feld = &s.auflagerflaechen[idx];
            let ziel = contributions
                .get_mut(&feld.id)
                .ok_or("Geteilte Auflagerfläche ohne Schalenbezug.")?;
            for j in 0..6 {
                supports[j] += korrektur[j];
                ziel[j] -= korrektur[j];
            }
        }
        let external = std::array::from_fn(|j| a.external[j] + load_correction[j]);
        let mut internal = [0.; 6];
        for z in contributions.values() {
            summe(&mut internal, *z);
        }
        let residual: Kraft = std::array::from_fn(|j| external[j] + supports[j] + internal[j]);
        if residual.iter().enumerate().any(|(j, y)| {
            !y.is_finite()
                || y.abs()
                    > 1e-5 + 1e-9 * (external[j].abs() + supports[j].abs() + internal[j].abs())
        }) {
            return Err(format!(
                "{name} · Gleichgewicht des geometrischen Schnitts verletzt."
            ));
        }
        Ok(Self {
            corrected_supports: (!pad_corrections.is_empty()).then_some(supports),
            pad_corrections,
            load_correction,
            external,
            internal,
            local: lokal(internal, achsen),
            residual,
            contributions,
        })
    }
}
#[test]
fn geometrische_kraft_und_hebelarm() {
    let e = Ebene {
        name: "P".into(),
        punkt: [1., 0., 0.],
        normale: [1., 0., 0.],
        kasten: None,
        einschliessen: false,
    };
    let t = [[0., 0., 0.], [2., 0., 0.], [0., 2., 0.]];
    let druck = Druck {
        band: None,
        raum: None,
        zonen: None,
    };
    let probe = |p: &Druck, innen: [bool; 3]| {
        let w = p.delta(t, e.raum().unwrap(), innen);
        let mut f = [0.; 6];
        for i in 0..3 {
            summe(
                &mut f,
                transport([0., 0., -6. * w[i]], [0.; 3], minus(t[i], e.punkt)),
            );
        }
        f
    };
    // Fläche 2 m² · die linke Hälfte der Grundkante enthält 1,5 m².
    // Um P lauten [Fz,Mx,My] diskret [-8,-8,-8], geometrisch [-9,-7,-5].
    let f = probe(&druck, [true, false, true]);
    for (x, y) in f.into_iter().zip([0., 0., -1., 1., 3., 0.]) {
        assert!((x - y).abs() < 1e-10)
    }
    let raum = Druck {
        band: None,
        raum: Some(Gebiet::neu(&[[0., 0.], [1., 0.], [1., 1.], [0., 1.]]).unwrap()),
        zonen: None,
    };
    // 1 m² links. Der Knoten außerhalb erhält 1/4 der Kraft.
    let f = probe(&raum, [true, false, true]);
    assert!((f[2] + 1.5).abs() < 1e-9 && (f[4] - 1.5).abs() < 1e-9);
    let q = Lastlinie {
        a: t[0],
        b: t[1],
        faktor_b: 2.,
    };
    let a = e.raum().unwrap().linienanteil(&q, [0., 0., -6.]);
    assert!((a[2] + 7.5).abs() < 1e-9 && (a[4] + 3.5).abs() < 1e-9);
}

#[test]
fn gedrehter_kontrollraum_ohne_innere_lasteckpunkte() {
    use super::raum::Kasten;
    // Rotation um Z. Die Begrenzung ist vollständig innerhalb eines
    // einzigen Dreiecks. Keine Ecklast darf dabei verloren gehen.
    let x = [0.6, 0.8, 0.];
    let y = [-0.8, 0.6, 0.];
    let p = [11., -2., 5.];
    let ort = |a, b| plus(p, plus(mal(x, a), mal(y, b)));
    let mut e = Ebene {
        name: "Gedreht".into(),
        punkt: p,
        normale: x,
        einschliessen: false,
        kasten: Some(Kasten {
            halb_m: [0.5, 0.2, 0.1],
            quer: plus(x, y),
            grundlage: "Geometrische Lastabgrenzung".into(),
        }),
    };
    let r = e.raum().unwrap();
    let t = [ort(-3., -3.), ort(3., -3.), ort(0., 3.)];
    assert!(r.teilt(t));
    assert!(t.iter().all(|&x| !r.innen(x)));
    let last = Druck {
        band: None,
        raum: None,
        zonen: None,
    };
    let w = last.delta(t, r, [false; 3]);
    assert!((w.iter().sum::<f64>() - 0.4).abs() < 1e-10);
    let s = (0..3).fold([0.; 3], |a, i| plus(a, mal(minus(t[i], p), w[i])));
    assert!(norm(s) < 1e-10);
    let q = Lastlinie {
        a: ort(-1., 0.),
        b: ort(1., 0.),
        faktor_b: 3.,
    };
    let v = r.linienanteil(&q, [0., 0., -6.]);
    // −6 (2+x) von −1/2 bis 1/2, M_y, lokal = +0,5 kNm.
    for (a, b) in lokal(v, r.achsen).iter().zip([0., 0., -12., 0., 0.5, 0.]) {
        assert!((a - b).abs() < 1e-10);
    }
    assert!(r.strecke(ort(-1., 0.2), ort(1., 0.2)).is_none());
    e.einschliessen = true;
    let [a, b] = e
        .raum()
        .unwrap()
        .strecke(ort(-1., 0.2), ort(1., 0.2))
        .unwrap();
    assert!((a - 0.25).abs() + (b - 0.75).abs() < 1e-10);
    e.kasten.as_mut().unwrap().quer = x;
    assert!(e.raum().is_err());
}
