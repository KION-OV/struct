//! Örtlicher Vergleich der Elementfelder. Keine Nodalglättung.
//! Für jedes alte Dreieck werden die tatsächlichen Überschneidungen mit
//! demselben Bauteil des Kontrollnetzes in seiner lokalen Ebene integriert.
use super::*;
use crate::{lastmanager::feld::schneide, polygon::dot, system::kreuz};

pub(super) struct Flächen {
    teile: Vec<Vec<(usize, f64, Punkt)>>,
    pub(super) punkte: Vec<Messpunkt>,
    pub(super) zellen: Vec<Schnittzelle>,
}
pub(super) struct Schnittzelle {
    pub i: usize,
    pub j: usize,
    pub area: f64,
    pub ps: [Punkt; 3],
    pub orte: [usize; 3],
}

/// Vergleich der vollständigen Vektorfelder über dieselbe Wand oder Platte.
/// Die lokale Basis ist pro überdecktem Dreieckspaar identisch. Bei gefalteten
/// Schalen gehen nur Quadrate von Beträgen in die gemeinsame Summe ein.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Schubfeld {
    pub area_m2: f64,
    pub cells: usize,
    #[serde(skip)]
    integral: [f64; 3],
    pub reference_rms: f64,
    pub refined_rms: f64,
    pub difference_rms: f64,
    pub relative_to_refined: Option<f64>,
    pub max_difference: f64,
    pub reference_max: f64,
    pub refined_max: f64,
    pub max_limit: Option<f64>,
    pub max_exceeded: bool,
    pub xyz_m: Punkt,
    pub elements: [usize; 2],
    pub axes: [Punkt; 3],
    pub reference_q: [f64; 2],
    pub refined_q: [f64; 2],
    pub limit: Option<f64>,
    pub exceeded: bool,
}
impl Schubfeld {
    fn integrieren(&mut self, z: &Schnittzelle, a: &fem::Verlauf, b: &fem::Verlauf) -> [f64; 3] {
        let mut sum = [[0.; 2]; 3];
        let mut quadrat = [0.; 3];
        for p in z.ps {
            let r = a.bei(p);
            let s = b.bei(p);
            let qa = [r[6], r[7]];
            let qb = [s[6], s[7]];
            let d = [s[6] - r[6], s[7] - r[7]];
            self.reference_max = self.reference_max.max(qa[0].hypot(qa[1]));
            self.refined_max = self.refined_max.max(qb[0].hypot(qb[1]));
            let betrag = d[0].hypot(d[1]);
            if self.cells == 0 && p == z.ps[0] || betrag > self.max_difference {
                self.xyz_m = p;
                self.reference_q = qa;
                self.refined_q = qb;
                self.elements = [z.i, z.j];
                self.axes = a.achsen;
                self.max_difference = betrag;
            }
            for (k, v) in [qa, qb, d].into_iter().enumerate() {
                for j in 0..2 {
                    sum[k][j] += v[j];
                    quadrat[k] += v[j] * v[j];
                }
            }
        }
        // Exaktes Integral des Quadrats einer affinen Funktion über das
        // Schnittdreieck, mit ∫Nᵢ²=A/6 und ∫NᵢNⱼ=A/12 für i≠j.
        let teil = std::array::from_fn(|k| {
            z.area / 12. * (quadrat[k] + sum[k][0].powi(2) + sum[k][1].powi(2))
        });
        for (sum, wert) in self.integral.iter_mut().zip(teil) {
            *sum += wert
        }
        self.area_m2 += z.area;
        self.cells += 1;
        teil
    }
    fn auswerten(
        &mut self,
        id: &str,
        fall: &str,
        familie: &'static str,
        ziel: &mut ziel::Pruefung,
        gesamt: bool,
    ) -> R<()> {
        let [a, b, d] = self.integral.map(|v| (v / self.area_m2).sqrt());
        if ![a, b, d, self.max_difference].iter().all(|v| v.is_finite()) || self.cells == 0 {
            return Err(format!(
                "{id} · {fall} · ungültiges Schubfeld im Netzvergleich."
            ));
        }
        self.reference_rms = a;
        self.refined_rms = b;
        self.difference_rms = d;
        self.relative_to_refined = (b > 1e-12).then(|| d / b);
        self.limit = ziel.limits.as_ref().map(|g| g.limit(a, b, "kN/m"));
        self.exceeded = self.limit.is_some_and(|x| d > x);
        // Auf jedem gemeinsamen Teildreieck ist die Vektordifferenz affin.
        // Für ihre größte Norm zählen beide einseitigen Eckwerte.
        self.max_limit = ziel
            .limits
            .as_ref()
            .map(|g| g.limit(self.reference_max, self.refined_max, "kN/m"));
        self.max_exceeded = self.max_limit.is_some_and(|v| self.max_difference > v);
        if !gesamt {
            return Ok(());
        }
        ziel.zaehlen(
            false,
            familie,
            "Schubfeld",
            "kN/m",
            id,
            fall,
            "RMS der Vektordifferenz",
            d,
            self.limit,
        );
        if self.exceeded {
            ziel.offen.entry(id.to_owned()).or_insert_with(||format!("{fall} · Schubfeld · RMS der Vektordifferenz {:.4} kN/m über Ziel {:.4} kN/m. Weitere Fälle im Feldvergleich.",d,self.limit.unwrap_or_default()));
        }
        ziel.zaehlen(
            false,
            familie,
            "Schubfeld Maximum",
            "kN/m",
            id,
            fall,
            "Maximale Vektordifferenz",
            self.max_difference,
            self.max_limit,
        );
        if self.max_exceeded {
            ziel.offen.entry(id.to_owned()).or_insert_with(|| {
                format!(
                    "{fall} · Größte örtliche Vektordifferenz {:.4} kN/m über Ziel {:.4} kN/m.",
                    self.max_difference,
                    self.max_limit.unwrap_or_default()
                )
            });
        }
        Ok(())
    }
}
pub(super) struct Messpunkt {
    p: Punkt,
    pub alt: (usize, [f64; 3]),
    pub neu: (usize, [f64; 3]),
}
pub(super) fn interpolieren(m: &Netz, f: &fem::Fall, (i, w): (usize, [f64; 3])) -> Punkt {
    let q = &m.schalen[i].0;
    std::array::from_fn(|j| (0..3).map(|k| w[k] * f.u[q[k]][j]).sum())
}
struct Zelle<'a> {
    name: &'a str,
    achsen: [Punkt; 3],
    ecken: [Punkt; 3],
    min: Punkt,
    max: Punkt,
    area: f64,
    laenge: f64,
    t: f64,
}

/// Lage des anderen Dreiecks relativ zu den drei Kanten dieser Zelle.
/// Die Koordinaten beider Netze liegen auf dem 1-nm-Raster von Netz::knoten.
/// Zwei jeweils um höchstens √3/2 nm gerundete Punkte können daher einen
/// rechnerischen Überlappungsstreifen bilden, obwohl nur die Kante gemein ist.
enum Lage {
    Getrennt,
    Innen,
    Teil,
}
// Raumindex pro Bauteil. Die Grobsuche verwirft ausschließlich Paare,
// die auch der Hüllquader-Test in Zelle::anteil verwirft.
struct Index {
    min: Punkt,
    max: Punkt,
    bereich: std::ops::Range<usize>,
    kinder: Option<Box<[Index; 2]>>,
}
impl Index {
    fn neu(f: &[Zelle<'_>], ids: &mut [usize], start: usize) -> Self {
        let mut min = [f64::INFINITY; 3];
        let mut max = [f64::NEG_INFINITY; 3];
        for &i in ids.iter() {
            for k in 0..3 {
                min[k] = min[k].min(f[i].min[k]);
                max[k] = max[k].max(f[i].max[k]);
            }
        }
        let bereich = start..start + ids.len();
        let kinder = if ids.len() <= 12 {
            None
        } else {
            let k = (0..3)
                .max_by(|&a, &b| (max[a] - min[a]).total_cmp(&(max[b] - min[b])))
                .unwrap();
            let h = ids.len() / 2;
            let mitte = |i: usize| f[i].min[k] + f[i].max[k];
            ids.select_nth_unstable_by(h, |&a, &b| mitte(a).total_cmp(&mitte(b)).then(a.cmp(&b)));
            let (l, r) = ids.split_at_mut(h);
            Some(Box::new([
                Self::neu(f, l, start),
                Self::neu(f, r, start + h),
            ]))
        };
        Self {
            min,
            max,
            bereich,
            kinder,
        }
    }
    fn kandidaten(&self, q: &Zelle<'_>, ids: &[usize], ziel: &mut Vec<usize>) {
        if (0..3).any(|k| self.max[k] + 1e-8 < q.min[k] || q.max[k] + 1e-8 < self.min[k]) {
            return;
        }
        if let Some(a) = &self.kinder {
            for ast in a.iter() {
                ast.kandidaten(q, ids, ziel)
            }
        } else {
            ziel.extend_from_slice(&ids[self.bereich.clone()]);
        }
    }
}
impl<'a> Zelle<'a> {
    fn neu(m: &'a Netz, i: usize) -> R<Self> {
        let (q, t, name) = &m.schalen[i];
        let &[a, b, c] = q.as_slice() else {
            return Err(format!("{name} · Kontrollnetz verlangt Dreiecksschalen."));
        };
        let ecken = [a, b, c].map(|j| m.punkte[j]);
        let achsen = *m
            .basis(i, name)
            .ok_or("Kontrollnetz · lokale Schalenachsen fehlen.")?;
        let [a, b, c] = ecken;
        let area = 0.5 * norm(kreuz(minus(b, a), minus(c, a)));
        let laenge = norm(minus(b, a))
            .max(norm(minus(c, b)))
            .max(norm(minus(a, c)));
        if !area.is_finite()
            || area <= 1e-14
            || !laenge.is_finite()
            || achsen.iter().any(|&v| (norm(v) - 1.).abs() > 1e-7)
            || norm(minus(kreuz(achsen[0], achsen[1]), achsen[2])) > 1e-7
        {
            return Err(format!(
                "{name} · Schalenachsen oder Fläche ungeeignet für den Vergleich."
            ));
        }
        Ok(Self {
            name,
            achsen,
            ecken,
            area,
            laenge,
            t: *t,
            min: std::array::from_fn(|j| a[j].min(b[j]).min(c[j])),
            max: std::array::from_fn(|j| a[j].max(b[j]).max(c[j])),
        })
    }
    fn gewichte(&self, p: Punkt) -> [f64; 3] {
        let [a, b, c] = self.ecken;
        let v = minus(p, a);
        let u = dot(kreuz(v, minus(c, a)), self.achsen[2]) / (2. * self.area);
        let w = dot(kreuz(minus(b, a), v), self.achsen[2]) / (2. * self.area);
        [1. - u - w, u, w]
    }
    fn lage(&self, b: &Self) -> Lage {
        let mut innen = true;
        for i in 0..3 {
            let a = self.ecken[i];
            let e = minus(self.ecken[(i + 1) % 3], a);
            let n = kreuz(self.achsen[2], e);
            let vorzeichen = dot(n, minus(self.ecken[(i + 2) % 3], a)).signum();
            let abstand = b.ecken.map(|p| vorzeichen * dot(n, minus(p, a)));
            // Vergleich der senkrechten Abstände in m, ohne die Kante zu
            // normieren. Auch an langen Kanten dieselbe geometrische Schwelle.
            let eps = 2e-9 * norm(n);
            if abstand.iter().all(|&d| d <= eps) {
                return Lage::Getrennt;
            }
            innen &= abstand.iter().all(|&d| d >= -eps);
        }
        if innen {
            Lage::Innen
        } else {
            Lage::Teil
        }
    }

    fn anteil(&self, b: &Self, mut zelle: impl FnMut([Punkt; 3], f64)) -> Option<(f64, Punkt)> {
        if (0..3).any(|j| self.max[j] + 1e-8 < b.min[j] || b.max[j] + 1e-8 < self.min[j])
            || self.t != b.t
            || self
                .achsen
                .iter()
                .zip(&b.achsen)
                .any(|(&x, &y)| norm(minus(x, y)) > 1e-8)
        {
            return None;
        }
        let o = self.ecken[0];
        let [x, y, n] = self.achsen;
        if b.ecken.iter().any(|p| dot(minus(*p, o), n).abs() > 1e-7) {
            return None;
        }
        // Ein Grenzwert darf nur mit dem Wert desselben Ufers verglichen
        // werden. Separierende Kanten beider Dreiecke prüfen. Eine reine
        // Flächenschwelle würde lange, schmale Rasterreste durchlassen.
        let ganz = match (self.lage(b), b.lage(self)) {
            (Lage::Getrennt, _) | (_, Lage::Getrennt) => return None,
            (Lage::Innen, _) if b.area <= self.area => Some(b),
            (_, Lage::Innen) if self.area <= b.area => Some(self),
            _ => None,
        };
        if let Some(q) = ganz {
            let p = std::array::from_fn(|j| q.ecken.iter().map(|x| x[j]).sum::<f64>() / 3.);
            zelle(q.ecken, q.area);
            return Some((q.area, p));
        }
        let lokal = |p| {
            let d = minus(p, o);
            [dot(d, x), dot(d, y)]
        };
        let mut a = 0.;
        let mut moment = [0.; 2];
        schneide(self.ecken.map(lokal), b.ecken.map(lokal), |p, s| {
            zelle(
                p.map(|u| std::array::from_fn(|j| o[j] + x[j] * u[0] + y[j] * u[1])),
                s,
            );
            a += s;
            for j in 0..2 {
                moment[j] += s * (p[0][j] + p[1][j] + p[2][j]) / 3.;
            }
        });
        (a > 0.).then(|| {
            (
                a,
                std::array::from_fn(|j| o[j] + (x[j] * moment[0] + y[j] * moment[1]) / a),
            )
        })
    }
    fn kontrollieren(&self, v: f64, i: usize) -> R<()> {
        // Die FEM speichert Knoten auf dem Nanometerraster. Fehlende oder
        // doppelte Teile dürfen keinesfalls auf volle Deckung normiert werden.
        if !v.is_finite()
            || v <= 0.
            || (v - self.area).abs() > (1e-8 * self.laenge + 1e-8 * self.area).min(1e-5 * self.area)
        {
            return Err(format!("{} · Element {i} · Fläche {:.9} m², im anderen Netz {:.9} m² identisch belegt. Geometrie, Dicke und Achsen prüfen.",self.name,self.area,v));
        }
        Ok(())
    }
}
impl Flächen {
    pub(super) fn schubfelder(
        &self,
        m: &Netz,
        b: &Netz,
        alt: &schnitte::Bericht,
        neu: &mut schnitte::Bericht,
        ziel: &mut ziel::Pruefung,
        stop: &AtomicBool,
    ) -> R<()> {
        let (Some(a), Some(q)) = (&alt.shear_recovery, &mut neu.shear_recovery) else {
            return if alt.shear_recovery.is_none() && neu.shear_recovery.is_none() {
                Ok(())
            } else {
                Err("Schubkontrolle nur auf einer Netzstufe.".into())
            };
        };
        if a.cases.len() != q.cases.len() || a.formulation != q.formulation {
            return Err("Schubkontrolle · unterschiedliche Fälle oder Formulierungen.".into());
        }
        for (teil, grund) in a.open.iter().chain(&q.open) {
            ziel.offen.insert(teil.clone(), grund.clone());
        }
        for (f, g) in a.cases.iter().zip(&mut q.cases) {
            abbrechen(stop)?;
            if f.case != g.case || f.family != g.family {
                return Err("Schubkontrolle · Fälle stimmen nicht überein.".into());
            }
            for z in &self.zellen {
                let id = &m.schalen[z.i].2;
                let (Some(v), Some(w)) = (&f.feld[z.i], &g.feld[z.j]) else {
                    continue;
                };
                let d = g
                    .members
                    .get_mut(id)
                    .ok_or("Schubfeld ohne Bauteil.")?
                    .mesh
                    .get_or_insert_with(Default::default);
                let mut sum = [0.; 2];
                let mut quadrat = 0.;
                // Q* ist auf beiden Seiten der Überdeckung affin. Die
                // Dreiecksecken erfassen beide Grenzwerte an Sprüngen.
                for p in z.ps {
                    let r = v.ort(m, z.i, p);
                    let s = w.ort(b, z.j, p);
                    let mut delta = 0.;
                    for j in 0..2 {
                        let u = s[j] - r[j];
                        sum[j] += u;
                        delta += u * u;
                    }
                    quadrat += delta;
                    if delta.sqrt() >= d.max_difference_kn_m {
                        d.max_difference_kn_m = delta.sqrt();
                        d.at_m = p;
                        d.faces = [z.i, z.j];
                        d.reference = r;
                        d.refined = s;
                    }
                }
                d.difference_rms_kn_m +=
                    z.area / 12. * (quadrat + sum[0] * sum[0] + sum[1] * sum[1]);
                d.area_m2 += z.area;
            }
            for (id, new) in &mut g.members {
                let Some(old) = f.members.get(id) else {
                    continue;
                };
                let d = new.mesh.as_mut().ok_or("Kein überdecktes Schubfeld.")?;
                d.difference_rms_kn_m = (d.difference_rms_kn_m / d.area_m2).sqrt();
                if !d.difference_rms_kn_m.is_finite()
                    || (d.area_m2 - old.area_m2).abs() > 1e-5 * old.area_m2
                {
                    return Err(format!(
                        "{id} · Schubkontrolle geometrisch nicht vergleichbar."
                    ));
                }
                d.rms_limit_kn_m = ziel
                    .limits
                    .as_ref()
                    .map(|x| x.limit(old.recovered_rms_kn_m, new.recovered_rms_kn_m, "kN/m"));
                d.max_limit_kn_m = ziel.limits.as_ref().map(|x| {
                    x.limit(
                        old.recovered_peak.value_kn_m,
                        new.recovered_peak.value_kn_m,
                        "kN/m",
                    )
                });
                d.rms_exceeded = d.rms_limit_kn_m.map(|v| d.difference_rms_kn_m > v);
                d.max_exceeded = d.max_limit_kn_m.map(|v| d.max_difference_kn_m > v);
                for (typ, wert, grenze) in [
                    (
                        "Gleichgewichtsfeld",
                        d.difference_rms_kn_m,
                        d.rms_limit_kn_m,
                    ),
                    (
                        "Gleichgewichtsfeld Maximum",
                        d.max_difference_kn_m,
                        d.max_limit_kn_m,
                    ),
                    (
                        "FEM gegen Gleichgewicht im Grundnetz",
                        old.discrepancy_rms_kn_m,
                        old.limit_kn_m,
                    ),
                    (
                        "FEM gegen Gleichgewicht im Kontrollnetz",
                        new.discrepancy_rms_kn_m,
                        new.limit_kn_m,
                    ),
                    (
                        "Örtliche Differenz im Grundnetz",
                        old.discrepancy_peak.value_kn_m,
                        old.peak_limit_kn_m,
                    ),
                    (
                        "Örtliche Differenz im Kontrollnetz",
                        new.discrepancy_peak.value_kn_m,
                        new.peak_limit_kn_m,
                    ),
                ] {
                    ziel.zaehlen(
                        false, f.family, typ, "kN/m", id, &f.case, "ΔQ", wert, grenze,
                    );
                    if grenze.is_some_and(|x| wert > x) {
                        ziel.offen.entry(id.to_owned()).or_insert_with(||format!("{} · {typ} · {:.4} kN/m über Ziel. Örtliche Krafteinleitung und Messbereiche prüfen.",f.case,wert));
                    }
                }
            }
        }
        schnitte::schub::vergleich::ergaenzen(alt, neu, ziel.limits.as_ref(), stop)
    }
    pub(super) fn abbilden(
        m: &Netz,
        b: &Netz,
        stop: &AtomicBool,
        ziel: &mut ziel::Pruefung,
    ) -> R<Self> {
        let mut auswahl = BTreeMap::<&str, Vec<usize>>::new();
        let fein = (0..b.schalen.len())
            .map(|i| Zelle::neu(b, i))
            .collect::<R<Vec<_>>>()?;
        let mut summen = vec![0.; fein.len()];
        for (i, q) in fein.iter().enumerate() {
            auswahl.entry(q.name).or_default().push(i);
        }
        let mut index = BTreeMap::new();
        for (&name, ids) in &mut auswahl {
            abbrechen(stop)?;
            index.insert(name, Index::neu(&fein, ids, 0));
        }
        let mut kandidaten = Vec::new();
        let mut teile = Vec::with_capacity(m.schalen.len());
        let mut punkte = vec![];
        let mut zellen = vec![];
        let mut gesehen = BTreeMap::new();
        for i in 0..m.schalen.len() {
            abbrechen(stop)?;
            let q = Zelle::neu(m, i)?;
            let mut anteile = Vec::new();
            let mut sum = 0.;
            let ids = auswahl
                .get(q.name)
                .ok_or_else(|| format!("{} · Bauteil fehlt im Kontrollnetz.", q.name))?;
            kandidaten.clear();
            index[q.name].kandidaten(&q, ids, &mut kandidaten);
            // Stabile Summierung, gleiche Messpunkte wie bei der Vollsuche.
            kandidaten.sort_unstable();
            for &j in &kandidaten {
                if let Some((a, p)) = q.anteil(&fein[j], |ps, area| {
                    if b.innenrotation {
                        // Die Momente sind quadratisch. Vollständig erfasste
                        // und beschnittene Zellen werden gleich integriert.
                        for k in 0..3 {
                            anteile.push((
                                j,
                                area / 3.,
                                std::array::from_fn(|r| 0.5 * (ps[k][r] + ps[(k + 1) % 3][r])),
                            ));
                        }
                    }
                    let orte = ps.map(|p| {
                        let key = (q.name, p.map(|x| (x * 1e9).round() as i64));
                        *gesehen.entry(key).or_insert_with(|| {
                            punkte.push(Messpunkt {
                                p,
                                alt: (i, q.gewichte(p)),
                                neu: (j, fein[j].gewichte(p)),
                            });
                            punkte.len() - 1
                        })
                    });
                    zellen.push(Schnittzelle {
                        i,
                        j,
                        area,
                        ps,
                        orte,
                    });
                }) {
                    sum += a;
                    summen[j] += a;
                    if !b.innenrotation {
                        anteile.push((j, a, p));
                    }
                }
            }
            q.kontrollieren(sum, i)?;
            // Ob ein alter Bereich wirklich feiner abgebildet ist, hängt
            // von der Fläche jedes ihn schneidenden Kontrolldreiecks ab.
            // Unverändert nur bei denselben drei Weltpunkten in jeder Folge.
            let gleich = anteile
                .iter()
                .any(|&(j, _, _)| q.ecken.iter().all(|p| fein[j].ecken.contains(p)));
            let kleiner = anteile
                .iter()
                .all(|&(j, _, _)| fein[j].area < q.area * (1. - 1e-8));
            ziel.deckung(q.name, "m²", auswahl[q.name].len())?
                .element(q.area, gleich, kleiner);
            for (_, v, _) in &mut anteile {
                *v /= sum;
            }
            teile.push(anteile);
        }
        for (i, q) in fein.iter().enumerate() {
            q.kontrollieren(summen[i], i)?;
        }
        if punkte.iter().any(|h| {
            h.alt
                .1
                .iter()
                .chain(&h.neu.1)
                .any(|x| !x.is_finite() || *x < -1e-5 || *x > 1.00001)
        }) {
            return Err(
                "Kontrollnetz · Stützstelle liegt außerhalb der gemeinsamen Fläche.".into(),
            );
        }
        Ok(Self {
            teile,
            punkte,
            zellen,
        })
    }
    pub(super) fn messen(
        &self,
        m: &Netz,
        b: &Netz,
        f: &fem::Fall,
        g: &fem::Fall,
        id: &str,
        fall: &mut Fall,
        ziel: &mut ziel::Pruefung,
    ) -> R<()> {
        let name = [
            "Schale Nx",
            "Schale Ny",
            "Schale Nxy",
            "Schale Mx",
            "Schale My",
            "Schale Mxy",
            "Schale Qx",
            "Schale Qy",
            "Schale |M₁,₂|max",
            "Schale |Q|",
        ];
        let probe = |netz: &Netz, i: usize, v: [f64; 8]| {
            let (q, _, teil) = &netz.schalen[i];
            let xyz_m =
                std::array::from_fn(|j| q.iter().map(|&k| netz.punkte[k][j]).sum::<f64>() / 3.);
            Probe {
                value: 0.,
                xyz_m,
                id: teil.clone(),
                index: i,
                element: "Schale",
                x_m: None,
                side: "",
                axes: netz.basis(i, teil).copied(),
                vector: v.to_vec(),
                weights: vec![],
                samples: vec![],
            }
        };
        let werte = |[nx, ny, nxy, mx, my, mxy, qx, qy]: [f64; 8]| {
            [
                nx,
                ny,
                nxy,
                mx,
                my,
                mxy,
                qx,
                qy,
                0.5 * (mx + my).abs() + (0.5 * (mx - my)).hypot(mxy),
                qx.hypot(qy),
            ]
        };
        if f.mitte.len() != self.teile.len() || g.mitte.len() != b.schalen.len() {
            return Err("Kontrollnetz · Schalenwerte unvollständig.".into());
        }
        let fein = (0..b.schalen.len())
            .map(|i| fem::Verlauf::neu(b, g, i))
            .collect::<R<Vec<_>>>()?;
        let alt = (0..m.schalen.len())
            .map(|i| fem::Verlauf::neu(m, f, i))
            .collect::<R<Vec<_>>>()?;
        let mut felder = BTreeMap::<&str, (Schubfeld, wegfeld::Wegfeld)>::new();
        let mut karten = vec![[0_f64; 4]; m.schalen.len()];
        let mut flaeche = vec![0.; m.schalen.len()];
        let wege = self
            .punkte
            .iter()
            .map(|t| [interpolieren(m, f, t.alt), interpolieren(b, g, t.neu)])
            .collect::<Vec<_>>();
        for z in &self.zellen {
            let teil = m.schalen[z.i].2.as_str();
            if id.is_empty() || id == teil {
                let (q, w) = felder.entry(teil).or_default();
                let integral = q.integrieren(z, &alt[z.i], &fein[z.j]);
                let r = &mut karten[z.i];
                for j in 0..3 {
                    r[j] += integral[j];
                }
                let maximum = w.integrieren(z.ps, z.orte.map(|j| wege[j]), z.area, [z.i, z.j]);
                r[3] = r[3].max(maximum);
                flaeche[z.i] += z.area;
            }
        }
        if id.is_empty() && !karten.is_empty() {
            for (r, area) in karten.iter_mut().zip(flaeche) {
                for v in &mut r[..3] {
                    *v = (*v / area).sqrt()
                }
                if r.iter().any(|x| !x.is_finite()) {
                    return Err("Schalenkarte · Ungültige Differenz.".into());
                }
            }
            fall.face_comparison = Some(Arc::new(karten));
        }
        for (teil, (mut q, mut w)) in felder {
            q.auswerten(teil, &fall.case, fall.family, ziel, id.is_empty())?;
            fall.shear_fields.insert(teil.to_owned(), q);
            w.auswerten(teil, &fall.case, fall.family, ziel, id.is_empty())?;
            fall.displacement_fields.insert(teil.to_owned(), w);
        }
        // Differenz zweier affiner FE-Verschiebungen ist auf jeder
        // Schnittzelle affin. Ihre Komponentenextrema liegen an den Ecken.
        // Erfasst auch Kreuzungen zweier Elementkanten ohne gemeinsamen Knoten.
        for (t, [x, y]) in self.punkte.iter().zip(wege) {
            let teil = &m.schalen[t.alt.0].2;
            if !id.is_empty() && teil != id {
                continue;
            }
            let weg = |i: usize, u: Punkt| Probe {
                index: i,
                value: 0.,
                element: "Schalenfeld",
                id: teil.clone(),
                side: "",
                x_m: None,
                xyz_m: t.p,
                axes: None,
                vector: u.into(),
                weights: vec![],
                samples: vec![],
            };
            for (j, h) in ["|u|", "ux", "uy", "uz"].into_iter().enumerate() {
                let (a, c) = (fem::biegelinie::wert(x, j), fem::biegelinie::wert(y, j));
                fall.zeile(h, "mm")
                    .paar(a, c, || (weg(t.alt.0, x), weg(t.neu.0, y)));
                if id.is_empty() {
                    ziel.paar(
                        teil,
                        "Schalenweg",
                        "mm",
                        &fall.case,
                        fall.family,
                        h,
                        "Feld",
                        a,
                        c,
                        || t.p,
                    );
                }
            }
        }
        let mut spitzen = BTreeMap::<&str, ([f64; 2], [Punkt; 2])>::new();
        for (i, &v) in f.mitte.iter().enumerate() {
            if !id.is_empty() && m.schalen[i].2 != id {
                continue;
            }
            let anteile = &self.teile[i];
            let mut w = [0.; 8];
            for &(j, gewicht, p) in anteile {
                for (x, y) in w.iter_mut().zip(fein[j].bei(p)) {
                    *x += gewicht * y;
                }
            }
            let a = werte(v);
            let d = werte(w);
            if id.is_empty() {
                let ort = || {
                    std::array::from_fn(|k| {
                        m.schalen[i].0.iter().map(|&u| m.punkte[u][k]).sum::<f64>() / 3.
                    })
                };
                let teil = m.schalen[i].2.as_str();
                let z = spitzen.entry(teil).or_default();
                if a[9] > z.0[0] {
                    z.0[0] = a[9];
                    z.1[0] = ort();
                }
                for j in 0..10 {
                    let art = match j {
                        0..=2 => "Schale N",
                        3..=5 | 8 => "Schale M",
                        _ => "Schale Q",
                    };
                    ziel.paar(
                        teil,
                        art,
                        einheit(j),
                        &fall.case,
                        fall.family,
                        name[j],
                        "identische Fläche",
                        a[j],
                        d[j],
                        ort,
                    );
                }
            }
            for (j, &n) in name.iter().enumerate() {
                let z = fall.zeile(n, einheit(j));
                z.spitze(false, a[j], || probe(m, i, v));
                let integriert = || {
                    let mut mittel = probe(m, i, w);
                    mittel.element = "Flächenmittel";
                    mittel.weights = anteile.iter().map(|&(e, k, _)| (e, k)).collect();
                    mittel.samples = anteile
                        .iter()
                        .map(|&(e, _, p)| (e, p, fein[e].bei(p)))
                        .collect();
                    mittel
                };
                if z.reference.as_ref().is_some_and(|p| p.index == i) {
                    z.at_reference_peak = Some(integriert().wert(d[j]));
                }
                z.paar(a[j], d[j], || (probe(m, i, v), integriert()));
            }
        }
        for (i, &v) in g.mitte.iter().enumerate() {
            if !id.is_empty() && b.schalen[i].2 != id {
                continue;
            }
            if id.is_empty() {
                let z = spitzen
                    .get_mut(b.schalen[i].2.as_str())
                    .ok_or("Kontrollnetz · Zugehörige Schale fehlt.")?;
                let q = v[6].hypot(v[7]);
                if q > z.0[1] {
                    z.0[1] = q;
                    z.1[1] = fein[i].ursprung;
                }
            }
            for (j, x) in werte(v).into_iter().enumerate() {
                fall.zeile(name[j], einheit(j))
                    .spitze(true, x, || probe(b, i, v));
            }
        }
        for (teil, (v, p)) in spitzen {
            ziel.paar(
                teil,
                "Schale |Q| Spitze",
                "kN/m",
                &fall.case,
                fall.family,
                "|Q|",
                "Elementmitten, ggf. Ortswechsel",
                v[0],
                v[1],
                || p[0],
            );
        }
        Ok(())
    }
}
fn einheit(i: usize) -> &'static str {
    if matches!(i, 3..=5 | 8) {
        "kNm/m"
    } else {
        "kN/m"
    }
}

#[test]
fn nur_tatsaechlich_verfeinerte_bauteile_zaehlen() {
    let m = |geteilt: bool| {
        let mut m = Netz::default();
        m.punkte = vec![
            [0., 0., 0.],
            [2., 0., 0.],
            [2., 2., 0.],
            [0., 2., 0.],
            [2., 1., 0.],
            [4., 0., 0.],
            [5., 0., 0.],
            [4., 1., 0.],
        ];
        let t = if geteilt {
            vec![[0, 1, 4], [0, 4, 2], [0, 2, 3]]
        } else {
            vec![[0, 1, 2], [0, 2, 3]]
        };
        for q in t {
            m.schalen.push((q.to_vec(), 0.3, "Teilfläche".into()))
        }
        m.schalen.push((vec![5, 6, 7], 0.3, "Andere Platte".into()));
        for id in ["Teilfläche", "Andere Platte"] {
            m.rahmen
                .insert(id.into(), [[1., 0., 0.], [0., 1., 0.], [0., 0., 1.]]);
        }
        m
    };
    let mut ziel = ziel::Pruefung {
        limits: Some(schnitte::Grenzen {
            relativ_prozent: 1.,
            ..Default::default()
        }),
        ..Default::default()
    };
    Flächen::abbilden(&m(false), &m(true), &AtomicBool::new(false), &mut ziel).unwrap();
    for id in ["Teilfläche", "Andere Platte"] {
        ziel.paar(
            id,
            "Schale Q",
            "kN/m",
            "Last",
            "BASIS",
            "Qx",
            "",
            1.,
            1.,
            || [0.; 3],
        )
    }
    ziel.abschliessen();
    assert_eq!(ziel.coverage["Teilfläche"].share_by_measure, 0.5);
    assert_eq!(ziel.coverage["Andere Platte"].share_by_measure, 0.);
    assert_eq!(ziel.exceeded, 0);
    assert!(ziel.offen_fuer("Teilfläche") && ziel.offen_fuer("Andere Platte"));
    assert_eq!(ziel.families["BASIS"]["Schale Q"].comparisons, 2);
    assert_eq!(
        ziel.member_families["Teilfläche"]["BASIS"]["Schale Q"].comparisons,
        1
    );
    let mut h = Schubfeld {
        reference_max: 40.,
        refined_max: 40.,
        max_difference: 2.,
        integral: [400., 400., 0.01],
        area_m2: 1.,
        cells: 1,
        ..Default::default()
    };
    h.auswerten("Teilfläche", "Last", "BASIS", &mut ziel, true)
        .unwrap();
    assert!(h.max_exceeded && !h.exceeded);
    assert_eq!(
        ziel.member_families["Teilfläche"]["BASIS"]["Schubfeld Maximum"].exceeded,
        1
    );
}

#[test]
fn gegenueberliegende_schubspuren_am_gerundeten_kantenmittelpunkt() {
    // Platte E.03. Die Ecke des vierten Teilnetzes liegt durch die
    // Rundung um einen halben Nanometer neben der alten Kantenmitte.
    let mut m = Netz::default();
    let a = [15.5, 2.3, -0.22];
    let b = [14.857142857, 2., -0.22];
    let c = [15.428571429, 2., -0.22];
    let d = [15., 2.6, -0.22];
    let e = [15.178571429, 2.15, -0.22];
    let f = [14.928571429, 2.3, -0.22];
    m.punkte = vec![a, b, c, d, e, f];
    m.rahmen
        .insert("P".into(), [[0., -1., 0.], [1., 0., 0.], [0., 0., 1.]]);
    for ids in [[0, 1, 2], [0, 3, 1], [4, 5, 1]] {
        m.schalen.push((ids.to_vec(), 0.22, "P".into()));
    }
    let links = Zelle::neu(&m, 0).unwrap();
    let rechts = Zelle::neu(&m, 1).unwrap();
    let kind = Zelle::neu(&m, 2).unwrap();
    for (x, y) in [(&links, &kind), (&kind, &links)] {
        assert!(x.anteil(y, |_, _| panic!("Fremdes Ufer")).is_none());
    }
    for (x, y) in [(&rechts, &kind), (&kind, &rechts)] {
        let mut n = 0;
        let (f, _) = x.anteil(y, |_, _| n += 1).unwrap();
        assert_eq!(n, 1);
        assert_eq!(f, kind.area);
    }
    // Eine echte Kreuzung muss erhalten bleiben, auch wenn sie in der
    // Gesamtbilanz der Platte kaum zum Flächenmittel beiträgt.
    m.punkte[4][0] += 1e-6;
    let links = Zelle::neu(&m, 0).unwrap();
    let kind = Zelle::neu(&m, 2).unwrap();
    let (a, _) = links.anteil(&kind, |_, _| {}).unwrap();
    let (b, _) = kind.anteil(&links, |_, _| {}).unwrap();
    assert!(a > 1e-8 && (a - b).abs() < 1e-12);
}
