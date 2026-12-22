//! Auswahl geometrischer Bereiche aus den Differenzen aller Fälle.
//! Dies ist eine Markierungsregel, keine a-posteriori Fehlerschranke.
use super::*;
use crate::{polygon::dot, system::kreuz};
use feld::Fund;
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Markierung {
    pub peaks: Vec<Spitze>,
    pub energy: f64,
    pub marked_share: Option<f64>,
    pub areas: Vec<Ort>,
    pub rooms: Vec<String>,
    pub trials: Vec<String>,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Ort {
    pub member: String,
    pub centre_m: Punkt,
    pub radius_m: f64,
    pub level: u8,
    pub case: String,
    pub component: &'static str,
    pub indicator: f64,
}
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Spitze {
    pub member: String,
    pub component: &'static str,
    pub unit: &'static str,
    pub case: String,
    pub point: feld::Ort,
    pub uncertain: bool,
    pub vertices_m: [Punkt; 3],
    pub diameter_m: f64,
    pub features: BTreeSet<String>,
    pub previous_ratio: Option<f64>,
    pub separation_m: Option<f64>,
    pub increasing: bool,
    pub warning: Option<&'static str>,
}

fn geometrie(m: &Netz, j: usize) -> ([Punkt; 3], f64) {
    let p: [Punkt; 3] = std::array::from_fn(|r| m.punkte[m.schalen[j].0[r]]);
    let h = (0..3)
        .map(|k| norm(minus(p[k], p[(k + 1) % 3])))
        .fold(0., f64::max);
    (p, h)
}
fn abstand(p: Punkt, a: Punkt, b: Punkt) -> f64 {
    let d = minus(b, a);
    let rel = minus(p, a);
    if dot(d, d) == 0. {
        return norm(rel);
    }
    let t = (dot(d, rel) / dot(d, d)).clamp(0., 1.);
    norm(minus(rel, d.map(|v| t * v)))
}
impl Markierung {
    pub(super) fn diagnose(&mut self, marks: &[Fund], m: &Netz, s: &System, vor: Option<&Schritt>) {
        self.energy = marks.iter().map(|f| f.gewicht).sum();
        let mut reihe = marks.iter().filter(|v| v.score > 0.).collect::<Vec<_>>();
        reihe.sort_by(|x, y| {
            y.score
                .total_cmp(&x.score)
                .then_with(|| x.ort.faces.cmp(&y.ort.faces))
        });
        for f in reihe {
            if self.peaks.len() >= 16 {
                break;
            }
            let point = f.ort;
            let xyz = point.xyz_m;
            let j = point.faces[1];
            let (q, _, id) = &m.schalen[j];
            if self
                .peaks
                .iter()
                .any(|u| u.member == *id && norm(minus(u.point.xyz_m, xyz)) <= u.diameter_m)
            {
                continue;
            }
            let (vertices_m, h) = geometrie(m, j);
            let mut features = BTreeSet::<String>::new();
            for knoten in q {
                let p = m.punkte[*knoten];
                for l in &s.lager {
                    if norm(minus(l.ort, p)) < 1e-7 {
                        features.insert(format!("Punktlager K{knoten}"));
                    }
                }
                for l in &s.lasten {
                    if l.punkt.is_some_and(|x| norm(minus(x, p)) < 1e-7) {
                        features.insert(format!("Einzellast {} · K{knoten}", l.fall));
                    }
                }
                for (a, b, .., stab) in &m.staebe {
                    if a == knoten || b == knoten {
                        features.insert(format!("Stab {stab}"));
                    }
                }
                for (k, _, teil) in &m.schalen {
                    if id != teil && k.contains(knoten) {
                        features.insert(format!("Naht zu {teil}"));
                    }
                }
            }
            if let Some(t) = s.teile.iter().find(|t| t.id == *id) {
                let r = t.versatz.unwrap_or_default();
                if t.kontur.iter().any(|&p| norm(minus(plus(p, r), xyz)) <= h) {
                    features.insert("Konturecke".into());
                }
                for ring in &t.aussparungen {
                    if (0..ring.len()).any(|i| {
                        abstand(xyz, plus(r, ring[i]), plus(r, ring[(i + 1) % ring.len()])) <= h
                    }) {
                        features.insert("Öffnungsrand".into());
                    }
                }
            }
            let component = feld::NAMEN[f.komponente];
            let case = m.faelle[f.fall].clone();
            let dist = |v: &Spitze| norm(minus(v.point.xyz_m, xyz));
            // Ein wachsender Spitzenwert allein bedeutet keine
            // mathematisch nachgewiesene Singularität.
            let alt = vor.and_then(|v| {
                v.marked
                    .peaks
                    .iter()
                    .filter(|v| {
                        v.member == *id
                            && v.component == component
                            && v.case == case
                            && dist(v) <= v.diameter_m
                            && v.diameter_m > h * (1. + 1e-7)
                    })
                    .min_by(|u, w| dist(u).total_cmp(&dist(w)))
            });
            let increasing = alt.is_some_and(|v| {
                v.point.ratio > 1.
                    && point.ratio > 1.
                    && point.refined.abs() > v.point.refined.abs()
                    && point.ratio >= v.point.ratio
            });
            let warning = if increasing && !features.is_empty() {
                Some("Singularitätsverdacht. Wachsende Abweichung im selben Bereich trotz kleinerer Elemente. Lasteinleitung, Lagerbreite und endliche Schnitte prüfen.")
            } else if increasing {
                Some("Lokale Spitze steigt und die Abweichung liegt weiter über dem Ziel. Modell und Elementform prüfen.")
            } else if point.ratio > 1. && !features.is_empty() {
                Some("Lokale Einleitung oder Geometriewechsel nahe der Überschreitung. Weiteren Netzschritt und integrierte Kräfte prüfen.")
            } else {
                None
            };
            self.peaks.push(Spitze {
                member: id.clone(),
                component,
                unit: feld::einheit(f.komponente),
                case,
                point,
                uncertain: f.unsicher,
                vertices_m,
                diameter_m: h,
                features,
                previous_ratio: alt.map(|w| w.point.ratio),
                separation_m: alt.map(dist),
                increasing,
                warning,
            });
        }
    }
}

fn ueberdeckt(b: &Bereich, s: &System, id: &str, xyz: Punkt) -> R<bool> {
    if let Some(r) = b.raum(s.schnitte.as_ref())? {
        return Ok(r.innen(xyz));
    }
    if let Some(k) = &b.kreis {
        return Ok((k.raeumlich || id == b.id)
            && abstand(xyz, k.mitte, k.ende.unwrap_or(k.mitte)) <= k.radius_m + 1e-8);
    }
    Ok(id == b.id)
}

fn raeume(s: &System, v: &Schritt, nur_rand: bool) -> R<System> {
    let mut neu = s.clone();
    let vorgaben = s.schnitte.as_ref().ok_or("Kontrollräume fehlen.")?;
    for name in v.joints.rooms.keys() {
        let ebene = vorgaben
            .ebenen
            .iter()
            .find(|e| e.name == *name)
            .ok_or("Kontrollraum fehlt.")?;
        let raum = ebene.raum()?;
        let mut stufe = 0;
        for b in &s.verdichtung {
            if let Some(q) = b.raum(s.schnitte.as_ref())? {
                if b.id == *name || q.innen(raum.mitte) {
                    stufe = stufe.max(b.stufen);
                }
            } else if let Some(k) = &b.kreis {
                if k.raeumlich
                    && abstand(raum.mitte, k.mitte, k.ende.unwrap_or(k.mitte)) <= k.radius_m + 1e-8
                {
                    stufe = stufe.max(b.stufen);
                }
            }
        }
        let stufen = (stufe + 1).min(4);
        if let Some(k) = neu
            .verdichtung
            .iter_mut()
            .find(|b| b.id == *name && b.raumzugabe_m.is_some())
        {
            if nur_rand && k.nur_rand_ab.is_none() && k.stufen < stufen {
                k.nur_rand_ab = Some(k.stufen + 1);
            }
            k.stufen = stufen;
        } else {
            let mut b = Bereich::fuer_raum(name, false);
            b.stufen = stufen;
            b.nur_rand_ab = nur_rand.then_some(1);
            neu.verdichtung.push(b);
        }
    }
    Ok(neu)
}
fn einheitlich(s: &System, m: &Netz, a: &Auftrag) -> R<System> {
    let n = 4 * m.schalen.len() + 2 * m.staebe.len();
    if s.teilung > 12 || n > a.max_elemente {
        return Err(format!("Gleichmäßige Folgestufe würde bis zu {n} Elemente bei Teilung {} benötigen. Grenze {} Elemente und Teilung 24. Eingabe und offene Stellen prüfen.",s.teilung*2,a.max_elemente));
    }
    let mut neu = s.clone();
    neu.teilung *= 2;
    Ok(neu)
}

impl Auftrag {
    fn finden(&self, s: &System, m: &Netz, marks: &mut [Fund], anteil: f64) -> R<Vec<Ort>> {
        let mut aus = vec![];
        marks.sort_by(|x, y| {
            y.gewicht
                .total_cmp(&x.gewicht)
                .then_with(|| x.ort.faces.cmp(&y.ort.faces))
        });
        let energie = marks.iter().map(|x| x.gewicht).sum::<f64>();
        if !energie.is_finite() {
            return Err("Ungültige Gewichtung der Verfeinerungsbereiche.".into());
        }
        let mut rest = anteil * energie;
        let mut belegt = vec![false; marks.len()];
        for (i, w) in marks.iter().enumerate() {
            if aus.len() >= self.bereiche || rest <= 0. || w.gewicht == 0. {
                break;
            }
            if belegt[i] || (!w.unsicher && w.ort.ratio <= 1.) {
                continue;
            }
            let j = w.ort.faces[1];
            let id = &m.schalen[j].2;
            if m.segmentbasis.contains_key(&j) {
                continue;
            }
            let (p, h) = geometrie(m, j);
            let z = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
            let Some(b) = m.basis(j, id) else { continue };
            if norm(kreuz(b[2], z)) > 1e-6 * norm(z) {
                continue;
            }
            let mut stufen = 0;
            let xyz = w.ort.xyz_m;
            for k in &s.verdichtung {
                if ueberdeckt(k, s, id, xyz)? {
                    stufen = stufen.max(k.stufen);
                }
            }
            if stufen >= 4 {
                continue;
            }
            let radius = self.radius_m.unwrap_or((1.5 * h).clamp(0.001, 500.));
            for (f, b) in marks.iter().zip(belegt.iter_mut()) {
                if !*b && norm(minus(f.ort.xyz_m, xyz)) <= radius {
                    rest -= f.gewicht;
                    *b = true;
                }
            }
            aus.push(Ort {
                member: id.clone(),
                centre_m: xyz,
                radius_m: radius,
                level: stufen + 1,
                case: m.faelle[w.fall].clone(),
                component: feld::NAMEN[w.komponente],
                indicator: w.score,
            });
        }
        Ok(aus)
    }
    fn bauen(
        &self,
        s: System,
        p: &Plan,
        vor: Sichtlauf<'_>,
        stop: &AtomicBool,
    ) -> R<(System, Netz)> {
        abbrechen(stop)?;
        let m = s.netz(p)?;
        self.groesse(&m)?;
        gleiches_system(vor.m, &m)?;
        Ok((s, m))
    }
    pub(super) fn planen(
        &self,
        s: &System,
        p: &Plan,
        vor: Sichtlauf<'_>,
        v: &mut Schritt,
        marks: &mut [Fund],
        stop: &AtomicBool,
    ) -> R<(System, Netz)> {
        abbrechen(stop)?;
        if self.anschlussraeume {
            let neu = raeume(s, v, false)?;
            let voll = Raster::aus(&neu);
            if voll != Raster::aus(s) {
                match self.bauen(neu, p, vor, stop) {
                    Ok(w) => {
                        v.next = format!(
                            "Alle {} Anschlussräume im gekoppelten Gebäude weiter unterteilen",
                            v.joints.rooms.len()
                        );
                        v.marked.rooms = v.joints.rooms.keys().cloned().collect();
                        return Ok(w);
                    }
                    Err(e) => v.marked.trials.push(e),
                }
                // Alle Fälle und Schnitte bleiben aktiv. Dieselben Ränder
                // mit kürzeren Kanten prüfen, wenn die Volumenstufe zu groß ist.
                abbrechen(stop)?;
                let rand = raeume(s, v, true)?;
                if Raster::aus(&rand) != voll {
                    match self.bauen(rand, p, vor, stop) {
                        Ok(w) => {
                            v.next=format!("An den Schnittflächen aller {} Anschlussräume weiter unterteilen. Frühere Stufen samt Zugabe bleiben erhalten.",v.joints.rooms.len());
                            v.marked.rooms = v.joints.rooms.keys().cloned().collect();
                            return Ok(w);
                        }
                        Err(e) => v.marked.trials.push(format!("Schnittflächen · {e}")),
                    }
                }
            } else {
                v.marked.trials.push(
                    "Alle gewählten Räume an der Grenze von vier örtlichen Halbierungen.".into(),
                );
            }
        } else if v.fields.exceeded + v.fields.uncertain > 0 {
            let mut bereiche = self.finden(s, vor.m, marks, self.anteil_prozent / 100.)?;
            while !bereiche.is_empty() {
                abbrechen(stop)?;
                let mut neu = s.clone();
                for b in &bereiche {
                    let ort = Kreis {
                        mitte: b.centre_m,
                        radius_m: b.radius_m,
                        ende: None,
                        raeumlich: true,
                    };
                    if let Some(k) = neu
                        .verdichtung
                        .iter_mut()
                        .find(|q| q.id == b.member && q.kreis.as_ref() == Some(&ort))
                    {
                        k.stufen = b.level;
                    } else {
                        neu.verdichtung.push(Bereich {
                            id: b.member.clone(),
                            kreis: Some(ort),
                            raumzugabe_m: None,
                            nur_rand_ab: None,
                            stufen: b.level,
                            zusaetzlich: 0,
                        });
                    }
                }
                match self.bauen(neu, p, vor, stop) {
                    Ok(w) => {
                        let sum = marks
                            .iter()
                            .filter(|x| {
                                bereiche
                                    .iter()
                                    .any(|b| norm(minus(x.ort.xyz_m, b.centre_m)) <= b.radius_m)
                            })
                            .map(|w| w.gewicht)
                            .sum::<f64>();
                        let anteil = (sum / v.marked.energy).clamp(0., 1.);
                        v.next=format!("{} örtliche Bereiche · {:.2} % des flächengewichteten Markierungsmaßes",bereiche.len(),anteil*100.);
                        v.marked.areas = bereiche;
                        v.marked.marked_share = Some(anteil);
                        return Ok(w);
                    }
                    Err(e) => v
                        .marked
                        .trials
                        .push(format!("{} Bereiche · {e}", bereiche.len())),
                }
                bereiche.truncate(bereiche.len() / 2);
            }
        }
        // Unveränderte Feldwerte außerhalb einer lokalen Verfeinerung
        // sind kein Beleg für das gesamte Gebäude. Daher auch für reine
        // Stabtragwerke oder isoliert auffällige Lager die unabhängige
        // gleichmäßige Verfeinerung versuchen.
        let w = einheitlich(s, vor.m, self)
            .and_then(|u| self.bauen(u, p, vor, stop))
            .map_err(|e| {
                if let Some(h) = v.marked.trials.last() {
                    format!("Örtliche Verfeinerung offen · {h} Gleichmäßige Folge · {e}")
                } else {
                    e
                }
            })?;
        v.next = "Gesamtes Raster halbieren und den Einfluss auf alle Geschosse prüfen".into();
        Ok(w)
    }
}
