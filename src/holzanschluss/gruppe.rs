//! Lokale Anschlussgeometrie und Mindestabstände. Die Anordnung wird für
//! jede Holzseite in deren eigene Faserrichtung transformiert.
use super::*;

pub(super) type Punkt = [f64; 2];
fn drehen([u, v]: Punkt, grad: f64) -> Punkt {
    let (s, c) = grad.to_radians().sin_cos();
    [u * c + v * s, v * c - u * s]
}

#[derive(Serialize, Clone)]
pub(super) struct Seite {
    pub name: &'static str,
    pub t_mm: f64,
    pub h_mm: f64,
    pub l_mm: f64,
    pub grad: f64,
    pub punkte_mm: Vec<Punkt>,
    pub reihen: Vec<Vec<usize>>,
    pub anzahl_teile: usize,
}
impl Seite {
    fn neu(
        name: &'static str,
        t_mm: f64,
        h_mm: f64,
        l_mm: f64,
        grad: f64,
        punkte_mm: Vec<Punkt>,
        anzahl_teile: usize,
    ) -> R<Self> {
        if !gueltig(h_mm, 10., 1e6)
            || !gueltig(l_mm, 10., 1e6)
            || !gueltig(t_mm, 1., 5000.)
            || punkte_mm
                .iter()
                .any(|&[u, v]| !gueltig(u, 0., l_mm) || !gueltig(v, 0., h_mm))
        {
            return Err(format!(
                "{name} · Lage der Verbindungsmittel und Abmessungen prüfen."
            ));
        }
        let mut ids = (0..punkte_mm.len()).collect::<Vec<_>>();
        ids.sort_by(|&a, &b| punkte_mm[a][1].total_cmp(&punkte_mm[b][1]));
        let mut reihen: Vec<Vec<usize>> = Vec::new();
        for i in ids {
            if let Some(r) = reihen
                .last_mut()
                .filter(|r| (punkte_mm[r[0]][1] - punkte_mm[i][1]).abs() < EPS)
            {
                r.push(i)
            } else {
                reihen.push(vec![i])
            }
        }
        for r in &mut reihen {
            r.sort_by(|&a, &b| punkte_mm[a][0].total_cmp(&punkte_mm[b][0]));
            if r.windows(2)
                .any(|p| punkte_mm[p[1]][0] - punkte_mm[p[0]][0] < EPS)
            {
                return Err(format!(
                    "{name} · Zwei Verbindungsmittel liegen auf demselben Punkt."
                ));
            }
        }
        Ok(Self {
            name,
            t_mm,
            h_mm,
            l_mm,
            grad,
            punkte_mm,
            reihen,
            anzahl_teile,
        })
    }
    pub fn lokal(&self, f: Punkt) -> Punkt {
        drehen(f, self.grad)
    }
    pub fn achsabstand(&self, r: &[usize]) -> f64 {
        r.windows(2)
            .map(|p| self.punkte_mm[p[1]][0] - self.punkte_mm[p[0]][0])
            .fold(f64::INFINITY, f64::min)
    }
}
#[derive(Serialize)]
pub(super) struct Bild {
    pub haupt: Seite,
    pub lasche: Option<Seite>,
    pub achse_mm: Punkt,
    pub schwerpunkt_mm: Punkt,
    pub polar_mm2: f64,
    pub breite_mm: f64,
    pub fugen: usize,
}
impl Bild {
    pub fn aus(v: &Eingabe, t: &Körper) -> R<Self> {
        let [a, b] = t.punkte.ok_or("Stabachse fehlt.")?;
        let (breite_mm, h) = match v.ebene {
            Ebene::XZ => (t.b * 1000., t.h * 1000.),
            Ebene::XY => (t.h * 1000., t.b * 1000.),
        };
        let l = norm(minus(a, b)) * 1000. + v.ueberstand_mm;
        if !gueltig(v.ueberstand_mm, 0., 1e5) || !(1..=64).contains(&v.reihen.len()) {
            return Err("Holzüberstand und 1 bis 64 Verbindungsmittelreihen eingeben.".into());
        }
        let mut punkte = vec![];
        for r in &v.reihen {
            if !(1..=256).contains(&r.anzahl)
                || punkte.len() + r.anzahl > 256
                || (r.anzahl > 1 && !gueltig(r.a1_mm, 0.1, 1e5))
            {
                return Err(
                    "Positive Teilung und insgesamt 1 bis 256 Verbindungsmittel vorsehen.".into(),
                );
            }
            for i in 0..r.anzahl {
                punkte.push([r.u_mm + i as f64 * r.a1_mm, r.v_mm]);
            }
        }
        let n = punkte.len() as f64;
        let schwerpunkt_mm = std::array::from_fn(|i| punkte.iter().map(|p| p[i]).sum::<f64>() / n);
        let polar_mm2 = punkte
            .iter()
            .map(|p| (p[0] - schwerpunkt_mm[0]).powi(2) + (p[1] - schwerpunkt_mm[1]).powi(2))
            .sum();
        let fugen = v.aufbau.fugen();
        let lasche = if v.aufbau.holz() {
            let q = &v.lasche;
            if !gueltig(q.winkel_grad, -360., 360.)
                || !q.rand_mm.iter().all(|&x| gueltig(x, 0., 1e5))
            {
                return Err("Faserrichtung und vier Randabstände der Holzlasche prüfen.".into());
            }
            let mut z = punkte
                .iter()
                .map(|&p| drehen(p, q.winkel_grad))
                .collect::<Vec<_>>();
            let min: [f64; 2] =
                std::array::from_fn(|i| z.iter().map(|p| p[i]).fold(f64::INFINITY, f64::min));
            for p in &mut z {
                p[0] += q.rand_mm[0] - min[0];
                p[1] += q.rand_mm[2] - min[1];
            }
            let l = z.iter().map(|p| p[0]).fold(0., f64::max) + q.rand_mm[1];
            let h = z.iter().map(|p| p[1]).fold(0., f64::max) + q.rand_mm[3];
            Some(Seite::neu(
                "Holzlasche",
                q.t_mm,
                h,
                l,
                q.winkel_grad,
                z,
                fugen,
            )?)
        } else {
            None
        };
        let (t, n) = if v.aufbau == Aufbau::BlechInnen {
            if !gueltig(v.lasche.schlitz_mm, v.lasche.t_mm, breite_mm - 2.) {
                return Err("Die Schlitzbreite muss das Mittelblech aufnehmen und zwei gleich dicke Holzseiten belassen.".into());
            }
            ((breite_mm - v.lasche.schlitz_mm) / 2., 2)
        } else {
            (breite_mm, 1)
        };
        Ok(Self {
            haupt: Seite::neu("Hauptholz", t, h, l, 0., punkte, n)?,
            lasche,
            achse_mm: [v.ueberstand_mm, h / 2.],
            schwerpunkt_mm,
            polar_mm2,
            breite_mm,
            fugen,
        })
    }

    /// Gleich steife Stifte in einer starren, ebenen Anschlussgruppe.
    /// Wiederherstellung der Kraft- und Momentensumme mit unabhängiger Kontrolle.
    pub fn verteilen(&self, last: &Last) -> R<Vec<Punkt>> {
        let n = self.haupt.punkte_mm.len() as f64;
        let m = last.m_knm * 1000.;
        let [x, y] = self.schwerpunkt_mm;
        if self.polar_mm2 <= EPS && m.abs() > EPS {
            return Err("Ein einzelner Stift kann kein Gruppenmoment übertragen.".into());
        }
        let k = if self.polar_mm2 <= EPS {
            0.
        } else {
            m / self.polar_mm2
        };
        let mut summe = [0.; 3];
        let f = self
            .haupt
            .punkte_mm
            .iter()
            .map(|&[u, v]| {
                let fu = last.fu_kn / n - k * (v - y);
                let fv = last.fv_kn / n + k * (u - x);
                summe[0] += fu;
                summe[1] += fv;
                summe[2] += (u - x) * fv - (v - y) * fu;
                [fu, fv]
            })
            .collect::<Vec<_>>();
        for (wert, soll) in summe.into_iter().zip([last.fu_kn, last.fv_kn, m]) {
            if !wert.is_finite() || (wert - soll).abs() > 1e-6 * (1. + soll.abs()) {
                return Err(
                    "Die Kräfte der Anschlussgruppe erfüllen das Gleichgewicht nicht.".into(),
                );
            }
        }
        Ok(f)
    }
}
#[derive(Serialize, Clone)]
pub(super) struct Regel {
    pub a1: f64,
    pub a2: f64,
    pub rand: [f64; 4],
}
fn winkel([x, y]: Punkt) -> [f64; 2] {
    let f = x.hypot(y);
    if f < 1e-10 {
        [1., 1.]
    } else {
        [x.abs() / f, y.abs() / f]
    }
}
impl Regel {
    pub fn fuer(v: &Eingabe, st: &Stift, f: Punkt, axial: bool) -> Self {
        let [c, s] = winkel(f);
        let d = v.stift.d;
        let (mut a1, mut a2, mut a3t, mut a3c, mut a4t, mut a4c) = if v.stift.art.passung() {
            let ende = (7. * d).max(80.);
            (
                (3. + 2. * c) * d,
                3. * d,
                ende,
                (ende * s).max(3.5 * d).max(40.),
                ((2. + 2. * s) * d).max(3. * d),
                3. * d,
            )
        } else if st.klein {
            // Vorgebohrte Schrauben mit def ≤ 6 mm nach 8.3.1 und A2.
            // Keine Abminderung der Zwischenabstände am Stahlblech.
            (
                (4. + c) * d,
                (3. + s) * d,
                (7. + 5. * c) * d,
                7. * d,
                (3. + 4. * s) * d,
                3. * d,
            )
        } else {
            (
                (4. + c) * d,
                4. * d,
                (7. * d).max(80.),
                ((1. + 6. * s) * d).max(4. * d),
                ((2. + 2. * s) * d).max(3. * d),
                3. * d,
            )
        };
        if axial {
            a1 = a1.max(7. * d);
            a2 = a2.max(5. * d);
            a3t = a3t.max(10. * d);
            a3c = a3c.max(10. * d);
            a4t = a4t.max(4. * d);
            a4c = a4c.max(4. * d)
        }
        if let Some(p) = &v.at {
            let z = p.abstand_mm;
            a1 = a1.max(z[0]);
            a2 = a2.max(z[1]);
            a3t = a3t.max(z[2]);
            a3c = a3c.max(z[3]);
            a4t = a4t.max(z[4]);
            a4c = a4c.max(z[5]);
        }
        let rand = [
            if f[0] <= EPS { a3t } else { a3c },
            if f[0] >= -EPS { a3t } else { a3c },
            if f[1] <= EPS { a4t } else { a4c },
            if f[1] >= -EPS { a4t } else { a4c },
        ];
        Self { a1, a2, rand }
    }
}

#[derive(Serialize)]
pub(super) struct Abstand {
    pub art: &'static str,
    pub stift: usize,
    pub nachbar: Option<usize>,
    pub vorhanden_mm: f64,
    pub erforderlich_mm: f64,
}
impl Abstand {
    pub fn knapp(&self) -> bool {
        self.vorhanden_mm + EPS < self.erforderlich_mm
    }
}
#[derive(Serialize)]
pub(super) struct Reihenlast {
    pub stifte: Vec<usize>,
    pub a1_mm: Option<f64>,
    pub nef_parallel: f64,
    pub parallel_kn: f64,
    pub widerstand_kn: f64,
    pub eta: f64,
}
#[derive(Serialize)]
pub(super) struct Kontrolle {
    pub seite: &'static str,
    pub engste: BTreeMap<&'static str, Abstand>,
    pub reihen: Vec<Reihenlast>,
    pub reihenfaktor: Vec<f64>,
}
fn n0(st: &Stift, n: f64, a: f64, d: f64) -> f64 {
    if n <= 1. {
        1.
    } else if st.klein {
        let r = a / d;
        let k = if r >= 14. {
            1.
        } else if r >= 10. {
            0.85 + 0.15 * (r - 10.) / 4.
        } else if r >= 7. {
            0.7 + 0.15 * (r - 7.) / 3.
        } else {
            0.5 + 0.2 * (r - 4.).max(0.) / 3.
        };
        n.powf(k)
    } else {
        (n.powf(0.9) * (a / (13. * d)).powf(0.25)).min(n)
    }
}
impl Seite {
    pub fn pruefen(&self, v: &Eingabe, st: &Stift, parallel_rd_kn: f64, f: &[Punkt]) -> Kontrolle {
        let mut engste = BTreeMap::<&'static str, Abstand>::new();
        let mut pruefe = |art: &'static str, i: usize, j: Option<usize>, ist: f64, soll: f64| {
            if engste
                .get(art)
                .is_some_and(|a| a.vorhanden_mm * soll <= ist * a.erforderlich_mm)
            {
                return;
            }
            engste.insert(
                art,
                Abstand {
                    art,
                    stift: i + 1,
                    nachbar: j.map(|k| k + 1),
                    vorhanden_mm: ist,
                    erforderlich_mm: soll,
                },
            );
        };
        let axial = v.stift.art == Mittel::Schraube && (v.stift.seil || v.stift.schraube.zug);
        let anforderung = f
            .iter()
            .map(|&x| Regel::fuer(v, st, x, axial))
            .collect::<Vec<_>>();
        let mut reihen = Vec::new();
        let mut reihenfaktor = vec![1.; f.len()];
        let extra = v.at.as_ref().map_or(1., |p| p.reihenfaktor);
        let mut vorige: Option<(usize, f64)> = None;
        let kopf = if v.stift.art.scheibe() {
            v.stift.scheibe_mm
        } else if v.stift.art == Mittel::Schraube {
            v.stift.schraube.kopf_mm
        } else {
            v.stift.d
        };
        for r in &self.reihen {
            let n = r.len() as f64;
            let a = self.achsabstand(r);
            let ne = n0(st, n, a, v.stift.d);
            let mut parallel_kn = 0.;
            let mut eng = r[0];
            for &i in r {
                let [x, y] = self.punkte_mm[i];
                let [fu, fv] = f[i];
                parallel_kn += fu.abs();
                let alpha = fv.abs().atan2(fu.abs()) * 2. / PI;
                // Bei Bolzen/Dübeln gilt die lineare Winkelinterpolation. Für
                // kleine Schrauben bleibt die Abminderung in der Reihenprüfung.
                let nef = if st.klein { n } else { ne + (n - ne) * alpha };
                reihenfaktor[i] = nef / n * extra;
                let an = &anforderung[i];
                if an.a2 > anforderung[eng].a2 {
                    eng = i
                }
                for (j, art) in [
                    "Hirnholz links",
                    "Hirnholz rechts",
                    "Rand unten",
                    "Rand oben",
                ]
                .into_iter()
                .enumerate()
                {
                    pruefe(
                        art,
                        i,
                        None,
                        [x, self.l_mm - x, y, self.h_mm - y][j],
                        an.rand[j].max(kopf / 2.),
                    );
                }
            }
            for w in r.windows(2) {
                let (i, j) = (w[0], w[1]);
                pruefe(
                    "a1",
                    i,
                    Some(j),
                    self.punkte_mm[j][0] - self.punkte_mm[i][0],
                    anforderung[i].a1.max(anforderung[j].a1),
                )
            }
            if let Some((j, wert)) = vorige {
                pruefe(
                    "a2",
                    eng,
                    Some(j),
                    self.punkte_mm[eng][1] - self.punkte_mm[j][1],
                    wert.max(anforderung[eng].a2),
                )
            }
            vorige = Some((eng, anforderung[eng].a2));
            let widerstand_kn = parallel_rd_kn * ne * extra;
            reihen.push(Reihenlast {
                stifte: r.iter().map(|i| i + 1).collect(),
                a1_mm: (n > 1.).then_some(a),
                nef_parallel: ne * extra,
                parallel_kn,
                widerstand_kn,
                eta: parallel_kn / widerstand_kn,
            });
        }
        // Köpfe und Unterlegscheiben können bei versetzten Reihen auch
        // diagonal zusammenstoßen. Räumliche Abstände sind lastunabhängig.
        for (i, p) in self.punkte_mm.iter().enumerate() {
            for (j, q) in self.punkte_mm[..i].iter().enumerate() {
                pruefe(
                    "Kopf oder Scheibe",
                    i,
                    Some(j),
                    (p[0] - q[0]).hypot(p[1] - q[1]),
                    kopf,
                );
            }
        }
        Kontrolle {
            seite: self.name,
            engste,
            reihen,
            reihenfaktor,
        }
    }
}
