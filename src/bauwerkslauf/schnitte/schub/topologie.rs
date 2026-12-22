//! Je ebenem Bauteil eine orientierte Kantenstruktur. Die lokalen
//! Dreiecksecken werden intern gegen den Uhrzeigersinn geordnet. Die
//! Ausgabereihenfolge bleibt die ursprüngliche globale FE-Reihenfolge.
use super::*;

pub(super) fn kante(a: usize, b: usize) -> [usize; 2] {
    [a.min(b), a.max(b)]
}

pub(super) struct Dreieck {
    pub i: usize,
    pub folge: [usize; 3],
    pub knoten: [usize; 3],
    pub flaeche: f64,
    pub laenge: Punkt,
    pub normal: [XY; 3],
    /// Lastindex, Gewichte der drei Knoten, Kraft in Bauteilachsen.
    pub lasten: Vec<(usize, Punkt, Punkt)>,
}
pub(super) struct Winkel {
    pub t: usize,
    pub k: usize,
    pub ein: f64,
    pub aus: f64,
    pub anteil: f64,
    pub last_ein: Vec<(usize, Punkt)>,
    pub last_aus: Vec<(usize, Punkt)>,
    /// Anteil der restlichen Knotenwirkung je lokaler Kraftrichtung
    /// und Momentenachse. Null an einer unbelasteten freien Kante.
    pub ein6: Kraft,
    pub aus6: Kraft,
}
pub(super) struct Stern {
    pub index: usize,
    pub offen: bool,
    pub innenlast: bool,
    pub ecke: bool,
    pub ring: Vec<Winkel>,
}
pub(super) struct Gebiet<'a> {
    pub name: &'a str,
    pub basis: [Punkt; 3],
    pub bettung: Option<&'a crate::bettung::Bettung>,
    pub flaechenlasten: Vec<usize>,
    pub randlasten: Vec<usize>,
    pub freie_linien: Vec<usize>,
    pub alle_lasten: [Vec<usize>; 3],
    pub dreiecke: Vec<Dreieck>,
    pub sterne: Vec<Stern>,
}

impl<'a> Gebiet<'a> {
    pub fn neu(
        name: &'a str,
        indices: &[usize],
        s: &'a System,
        m: &Netz,
        kanten: &BTreeMap<[usize; 2], usize>,
        lager: &BTreeMap<[usize; 2], [bool; 6]>,
        stop: &AtomicBool,
    ) -> R<Self> {
        let basis = *m.basis(indices[0], name).ok_or("Schalenbezug fehlt.")?;
        let [x, y, z] = basis;
        let t = s
            .teile
            .iter()
            .find(|t| t.id == name)
            .ok_or("Zuordnung zur Tragfläche fehlt.")?;
        if t.bogen.is_some() || indices.iter().any(|i| m.segmentbasis.contains_key(i)) {
            return Err(
                "Gekrümmte oder segmentierte Mittelfläche. Ebenen einzeln kontrollieren.".into(),
            );
        }
        let mut flaechenlasten = vec![];
        let mut alle_lasten = [vec![], vec![], vec![]];
        let bezug = |l: &crate::system::Last| {
            if l.lokal {
                l.v
            } else {
                basis.map(|r| dot(r, l.v))
            }
        };
        let mut druck = vec![];
        for (i, l) in s.lasten.iter().enumerate().filter(|(_, l)| l.id == name) {
            // Strecken auf FE-Kanten werden separat ausgewertet.
            if l.thermisch || l.punkt.is_some() || l.linie.is_some() {
                continue;
            }
            let w = if l.eigengewicht {
                let g = -t.b * t.wichte.ok_or("Wichte fehlt.")?;
                basis.map(|r| g * r[2])
            } else {
                bezug(l)
            };
            flaechenlasten.push(i);
            alle_lasten[0].push(i);
            druck.push((i, w, lastgrenze::Druck::neu(l, t)?));
        }
        let mut dreiecke = Vec::with_capacity(indices.len());
        let mut ecken = BTreeMap::<usize, Vec<(usize, usize)>>::new();
        let mut frei = BTreeMap::<[usize; 2], (usize, usize)>::new();
        let mut nachbar = vec![[None; 3]; indices.len()];
        for (j, &i) in indices.iter().enumerate() {
            if j % 1024 == 0 {
                abbrechen(stop)?;
            }
            let &[a, b, c] = m.schalen[i].0.as_slice() else {
                return Err("Dreieck erwartet.".into());
            };
            let mut ids = [a, b, c];
            let mut folge = [0, 1, 2];
            let p = ids.map(|h| m.punkte[h]);
            let delta = kreuz(minus(p[1], p[0]), minus(p[2], p[0]));
            let d = dot(delta, z);
            if !d.is_finite() || d.abs() < 1e-14 || norm(kreuz(delta, z)) > 1e-6 * d.abs() {
                return Err(format!("E{i} · Fläche oder Normalenbezug uneindeutig."));
            }
            if d < 0. {
                ids.swap(1, 2);
                folge.swap(1, 2);
            }
            let p = ids.map(|h| m.punkte[h]);
            let tangenten: [Punkt; 3] = std::array::from_fn(|r| minus(p[(r + 1) % 3], p[r]));
            let laenge = tangenten.map(norm);
            let normal = std::array::from_fn(|r| {
                [
                    dot(tangenten[r], y) / laenge[r],
                    -dot(tangenten[r], x) / laenge[r],
                ]
            });
            for k in 0..3 {
                let a = ids[k];
                let b = ids[(k + 1) % 3];
                ecken.entry(a).or_default().push((j, k));
                if let Some((u, r)) = frei.remove(&[b, a]) {
                    nachbar[j][k] = Some((u, r));
                    nachbar[u][r] = Some((j, k));
                } else if frei.insert([a, b], (j, k)).is_some() {
                    return Err(format!("Doppelte Elementkante K{a}–K{b}."));
                }
            }
            let mut lasten = vec![];
            for &(ix, w, ref g) in &druck {
                if w == [0.; 3] {
                    continue;
                }
                let f = g.gesamt(p);
                if f != [0.; 3] {
                    lasten.push((ix, f, w));
                }
            }
            dreiecke.push(Dreieck {
                i,
                folge,
                knoten: ids,
                flaeche: 0.5 * d.abs(),
                normal,
                laenge,
                lasten,
            });
        }
        let mut linien = BTreeMap::<(usize, usize), Vec<(usize, Punkt)>>::new();
        let mut randlasten = vec![];
        let mut freie_linien = vec![];
        for (ix, l) in s.lasten.iter().enumerate().filter(|(_, l)| l.id == name) {
            let Some(v) = &l.linie else { continue };
            let q = bezug(l);
            if q == [0.; 3] {
                continue;
            }
            match linienanteile(m, name, &dreiecke, v)? {
                Some(anteile) => {
                    alle_lasten[1].push(ix);
                    if q[2] != 0. {
                        randlasten.push(ix);
                    }
                    for (key, w) in anteile {
                        linien.entry(key).or_default().push((ix, mal(q, w)));
                    }
                }
                None => {
                    alle_lasten[2].push(ix);
                    if q[2] != 0. {
                        freie_linien.push(ix);
                    }
                }
            }
        }
        let mut sterne = Vec::with_capacity(ecken.len());
        for (index, umlauf) in ecken {
            let rand = umlauf
                .iter()
                .find(|&&(j, k)| nachbar[j][(k + 2) % 3].is_none());
            let start = rand.copied().unwrap_or(umlauf[0]);
            let (mut t, mut k) = start;
            let mut summe = 0.;
            let mut laenge = 0.;
            let mut richtung: Option<XY> = None;
            let mut ecke = false;
            let mut ring = Vec::with_capacity(umlauf.len());
            loop {
                if ring.len() >= umlauf.len() {
                    return Err(format!("K{index} · mehrfach belegter Knotenstern."));
                }
                let d = &dreiecke[t];
                summe += d.flaeche;
                let mut spur = |h: usize| {
                    let a = d.knoten[h];
                    let b = d.knoten[(h + 1) % 3];
                    if nachbar[t][h].is_some() && kanten[&kante(a, b)] == 2 {
                        return 0.;
                    }
                    let [u, v] = d.normal[h];
                    if let Some([q, r]) = richtung {
                        ecke |= f64::abs(u * r - v * q) > 1e-6;
                    }
                    richtung = Some([u, v]);
                    laenge += d.laenge[h];
                    d.laenge[h]
                };
                let ein = if ring.is_empty() && rand.is_some() {
                    spur((k + 2) % 3)
                } else {
                    0.
                };
                let aus = spur(k);
                let last_ein = if ring.is_empty() && rand.is_some() {
                    linien
                        .remove(&(index, d.knoten[(k + 2) % 3]))
                        .unwrap_or_default()
                } else {
                    vec![]
                };
                let last_aus = linien
                    .remove(&(index, d.knoten[(k + 1) % 3]))
                    .unwrap_or_default();
                ring.push(Winkel {
                    t,
                    k,
                    ein,
                    aus,
                    anteil: d.flaeche,
                    last_ein,
                    last_aus,
                    ein6: [0.; 6],
                    aus6: [0.; 6],
                });
                let Some((j, p)) = nachbar[t][k] else {
                    break;
                };
                (t, k) = (j, (p + 1) % 3);
                if (t, k) == start {
                    break;
                }
            }
            if ring.len() != umlauf.len() || ring.iter().any(|w| dreiecke[w.t].knoten[w.k] != index)
            {
                return Err(format!("K{index} · Getrennte Teilflächen mit nur einem gemeinsamen Punkt. Anschluss aufteilen."));
            }
            // Je Richtung getrennt zuordnen. Eine Lagerlinie kann auch
            // mitten in einem zusammenhängenden Dreiecksnetz liegen.
            for h in 0..6 {
                let mut gebunden = 0.;
                for w in &mut ring {
                    let t = &dreiecke[w.t];
                    let gewicht = |slot: usize, rand: f64| {
                        let e = kante(t.knoten[slot], t.knoten[(slot + 1) % 3]);
                        let lagerung = lager.get(&e).is_some_and(|v| {
                            (0..3).any(|j| v[3 * (h / 3) + j] && basis[h % 3][j].abs() > 1e-10)
                        });
                        if lagerung || (rand > 0. && kanten[&e] > 1) {
                            t.laenge[slot]
                        } else {
                            0.
                        }
                    };
                    if w.ein > 0. {
                        w.ein6[h] = gewicht((w.k + 2) % 3, w.ein);
                    }
                    w.aus6[h] = gewicht(w.k, w.aus);
                    gebunden += w.ein6[h] + w.aus6[h];
                }
                for w in &mut ring {
                    if gebunden > 0. {
                        w.ein6[h] /= gebunden;
                        w.aus6[h] /= gebunden;
                    } else if laenge > 0. {
                        w.ein6[h] = w.ein / laenge;
                        w.aus6[h] = w.aus / laenge;
                    }
                }
            }
            // Am Übergang von einer Naht oder Lagerlinie zum freien Rand
            // kann die freie Kante keine zusätzliche Linienreaktion tragen.
            // Bekannte Streckenlasten bleiben unabhängig von der Verteilung
            // der Restaktion auf ihrer geometrisch zugeordneten Kante.
            for w in &mut ring {
                w.anteil /= summe;
                w.ein = w.ein6[2];
                w.aus = w.aus6[2];
            }
            sterne.push(Stern {
                index,
                offen: rand.is_some(),
                innenlast: ring.iter().all(|w| w.ein + w.aus == 0.),
                ecke,
                ring,
            });
        }
        if !linien.is_empty() {
            return Err("Nicht alle Kantenlasten haben einen Knotenstern.".into());
        }
        Ok(Self {
            name,
            basis,
            bettung: t.bettung.as_ref(),
            flaechenlasten,
            randlasten,
            freie_linien,
            alle_lasten,
            dreiecke,
            sterne,
        })
    }
}

/// Exakter linearer Sprung an vollständigen FE-Kanten. Nur wenn A und B
/// Knoten und sämtliche Teilstücke echte Kanten sind, ist der Verlauf
/// ohne zusätzliche Projektion darstellbar. Beide Endwerte werden gegen
/// die reguläre, geometrische Lastverteilung im Gesamtmodell geprüft.
fn linienanteile(
    m: &Netz,
    id: &str,
    dreiecke: &[Dreieck],
    l: &crate::streckenlast::Linie,
) -> R<Option<BTreeMap<(usize, usize), f64>>> {
    let len = l.laenge();
    let e = mal(minus(l.b, l.a), 1. / len);
    let abstand = |i: usize| {
        let v = minus(m.punkte[i], l.a);
        let s = dot(e, v);
        (s >= -1e-8 && s <= len + 1e-8 && norm(kreuz(e, v)) <= 1e-8).then_some(s.clamp(0., len))
    };
    let mut seg = vec![];
    let mut gesehen = std::collections::BTreeSet::new();
    for t in dreiecke {
        for k in 0..3 {
            let i = t.knoten[k];
            let j = t.knoten[(k + 1) % 3];
            let (Some(a), Some(b)) = (abstand(i), abstand(j)) else {
                continue;
            };
            if gesehen.insert(kante(i, j)) {
                seg.push(if a < b { (a, b, i, j) } else { (b, a, j, i) });
            }
        }
    }
    seg.sort_by(|x, y| x.0.total_cmp(&y.0));
    let mut ende = 0.;
    let mut ziel = BTreeMap::new();
    for (a, b, i, j) in seg {
        if (a - ende).abs() > 1e-8 || b - a < 1e-10 {
            return Ok(None);
        }
        let [u, v] = [a, b].map(|s| 1. + (l.faktor_b - 1.) * s / len);
        ziel.insert((i, j), (b - a) * (2. * u + v) / 6.);
        ziel.insert((j, i), (b - a) * (2. * v + u) / 6.);
        ende = b;
    }
    if (ende - len).abs() > 1e-8 {
        return Ok(None);
    }
    let mut rest = l.anteile(m, id)?;
    for (&(i, _), &p) in &ziel {
        *rest.entry(i).or_default() -= p;
    }
    if rest
        .values()
        .any(|v| v.abs() > 1e-7 * len.max(1.) * l.faktor_b.abs().max(1.))
    {
        return Err("Kantenlast weicht von der Lastverteilung im FEM-Netz ab.".into());
    }
    Ok(Some(ziel))
}
