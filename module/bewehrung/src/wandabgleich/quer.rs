//! Positionskontrolle für die Querabstützung. Ein S-Haken liefert einen
//! verbindenden Schenkel. Form und Fertigung werden separat belegt.
use super::*;
#[derive(Default, Debug, Serialize)]
pub(super) struct Abstuetzung {
    pub belegung: Belegung,
    pub flaeche_m2: f64,
    pub vert_max: f64,
    pub grenze: Option<f64>,
    pub geschlossen: bool,
    pub entfall: bool,
    pub aussen: bool,
    pub mindestdichte: Option<f64>,
    pub erforderlich: Option<usize>,
    pub vorhanden: usize,
    pub bereiche: Vec<Verteilung>,
    pub punkte: Vec<Punktlage>,
    pub mindest_buegel_mm: Option<f64>,
    pub max_abstand_mm: Option<f64>,
    pub eng_mm: Option<f64>,
    pub eng_hoehe_mm: Option<f64>,
}
#[derive(Debug, Serialize)]
pub(super) struct Verteilung {
    pub abschnitt: String,
    pub flaeche_m2: f64,
    pub wirksam: f64,
    pub dichte: f64,
}
#[derive(Debug, Serialize)]
pub(super) struct Punktlage {
    pub koordinaten_mm: P,
    pub modell_m: Punkt,
    pub positionen: [Option<usize>; 2],
    pub anrechenbar: bool,
}
fn treffen(s: &verlegung::Achse, p: P) -> bool {
    let j = s.richtung();
    (s.ort() - p[1 - j]).abs() < TOL && s.trifft(p[j])
}
fn einbetten(ringe: &[Vec<P>], p: P, rand: f64) -> bool {
    let innen = verlegung::bereiche(ringe, 0, p[0], true)
        .iter()
        .any(|q| q[0] < p[1] && q[1] > p[1]);
    innen
        && ringe
            .iter()
            .flat_map(|r| verlegung::kanten(r))
            .all(|(a, b)| {
                let d = [b[0] - a[0], b[1] - a[1]];
                let t = (((p[0] - a[0]) * d[0] + (p[1] - a[1]) * d[1])
                    / (d[0] * d[0] + d[1] * d[1]))
                    .clamp(0., 1.);
                (p[0] - a[0] - t * d[0]).hypot(p[1] - a[1] - t * d[1]) + TOL >= rand
            })
}
/// Vorschlag mit tatsächlichen Stabkreuzungen. Keine freie Neupositionierung
/// neben Öffnungen und keine automatische Bestätigung der Herstellung.
pub(super) fn anordnen(
    ringe: &[Vec<P>],
    achsen: &[verlegung::Achse],
    aussen: [bool; 2],
    dichte: f64,
    rand: f64,
) -> R<Vec<P>> {
    pruefe(
        zwischen(dichte, 0.1, 100.) && !ringe.is_empty(),
        "Belegten Bedarf an Querschenkeln angeben.",
    )?;
    let [l, r, u, o] = netz::grenze(&ringe[0]);
    let schritt = (1e6 / dichte).sqrt();
    let mut xyz = vec![];
    let mut zeilen = BTreeMap::<(i64, i64), Vec<P>>::new();
    let feld = |p: P| {
        (
            ((p[0] - l) / schritt).floor() as i64,
            ((p[1] - u) / schritt).floor() as i64,
        )
    };
    let oben: Vec<_> = achsen
        .iter()
        .filter(|s| s.lage == 2 + usize::from(aussen[1]))
        .collect();
    let horizontal: Vec<_> = achsen.iter().filter(|s| s.lage == 0).collect();
    let vertikal: Vec<_> = achsen.iter().filter(|s| s.lage == 1).collect();
    let aufwand = horizontal
        .len()
        .saturating_mul(vertikal.len())
        .saturating_mul(oben.len() + ringe.iter().map(Vec::len).sum::<usize>());
    pruefe(
        aufwand <= 10_000_000,
        "Zu große Anzahl möglicher Querverbindungen für die automatische Anordnung.",
    )?;
    for a in horizontal {
        for b in &vertikal {
            let p = [b.ort(), a.ort()];
            if a.trifft(p[0])
                && b.trifft(p[1])
                && oben.iter().any(|s| treffen(s, p))
                && einbetten(ringe, p, rand)
            {
                zeilen.entry(feld(p)).or_default().push(p);
            }
        }
    }
    for ((i, j), punkte) in zeilen {
        let x = (l + (i as f64 + 0.5) * schritt).min(r);
        let y = (u + (j as f64 + 0.5) * schritt).min(o);
        let dist = |p: P| (p[0] - x).hypot(p[1] - y);
        if let Some(&v) = punkte.iter().min_by(|p, q| dist(**p).total_cmp(&dist(**q))) {
            xyz.push(v);
        }
    }
    pruefe(
        !xyz.is_empty() && xyz.len() <= 5000,
        "Keine gemeinsamen Achspositionen für die Querabstützung oder mehr als 5000 Anschlüsse.",
    )?;
    Ok(xyz)
}
/// Flächenanteile am selben Schnittort, einschließlich paralleler gerader
/// Zusatzpositionen. U-Schenkel und Diagonalen sind keine Längsbewehrung.
#[derive(Debug, Default, Serialize)]
pub(super) struct Belegung {
    pub anteile: [f64; 4],
    pub vert_beide: f64,
    pub vert_stelle_mm: Option<[f64; 3]>,
    pub zusatz: [usize; 4],
    pub durchmesser: [f64; 4],
}
pub(super) fn dichten(k: &Ausfuehrung<'_>, b: &Bezug<'_>, e: &mut Ergebnis) -> R<Belegung> {
    let [x, y] = b.versatz();
    let mut zusatz = vec![];
    for st in k
        .zusatz
        .iter()
        .filter(|s| s.form == "Gerade" && s.lokal.len() == 2)
    {
        let [a, c] = [st.lokal[0], st.lokal[1]];
        if (a[2] - c[2]).abs() > TOL || a[2].abs() < TOL {
            continue;
        }
        let j = if (a[1] - c[1]).abs() < TOL {
            0
        } else if (a[0] - c[0]).abs() < TOL {
            1
        } else {
            continue;
        };
        let lage = 2 * usize::from(a[2] > 0.) + j;
        let [p, q] = if a[j] < c[j] { [a, c] } else { [c, a] };
        zusatz.push(verlegung::Achse {
            lage,
            pos: st.pos,
            d: st.d,
            a: [p[0] - x, p[1] - y],
            b: [q[0] - x, q[1] - y],
            rand: 0.,
        });
    }
    let mut gesamt = Belegung::default();
    let mut ziel = vec![(netz::grenze(&e.ringe_mm[0]), &mut gesamt)];
    ziel.extend(
        e.abschnitte
            .iter_mut()
            .filter(|s| s.elemente > 0)
            .map(|s| (s.bereich_mm, &mut s.belegung)),
    );
    let mut rest = 15_000_000_usize;
    for j in 0..2 {
        let quer = j ^ 1;
        let mut stationen = e
            .ringe_mm
            .iter()
            .flatten()
            .map(|p| p[j])
            .collect::<Vec<_>>();
        let v = e
            .achsen
            .iter()
            .chain(&zusatz)
            .filter(|s| s.richtung() == j)
            .collect::<Vec<_>>();
        for s in &v {
            stationen.extend([s.von(), s.bis()]);
        }
        for (f, z) in &mut ziel {
            stationen.extend([f[2 * j], f[2 * j + 1]]);
            for s in &v {
                if s.bis() <= f[2 * j] + TOL
                    || s.von() >= f[2 * j + 1] - TOL
                    || s.ort() < f[2 * quer] - TOL
                    || s.ort() > f[2 * quer + 1] + TOL
                {
                    continue;
                }
                z.durchmesser[s.lage] = z.durchmesser[s.lage].max(s.d);
            }
            for s in zusatz.iter().filter(|s| s.richtung() == j) {
                if s.bis() > f[2 * j] + TOL
                    && s.von() < f[2 * j + 1] - TOL
                    && s.ort() >= f[2 * quer] - TOL
                    && s.ort() <= f[2 * quer + 1] + TOL
                {
                    z.zusatz[s.lage] += 1;
                }
            }
        }
        stationen.sort_by(f64::total_cmp);
        stationen.dedup_by(|a, b| (*a - *b).abs() < TOL);
        for z in stationen.windows(2) {
            for t in [1e-5, 0.5, 1. - 1e-5] {
                let ort = z[0] + (z[1] - z[0]) * t;
                let beton = verlegung::bereiche(&e.ringe_mm, j, ort, true);
                rest = rest
                    .checked_sub(beton.len().saturating_mul(v.len() + ziel.len()))
                    .ok_or("Zu viele Stabschnitte für die Höchstbewehrung.")?;
                for [l, r] in beton {
                    let mut a = [0.; 4];
                    for s in v
                        .iter()
                        .filter(|s| s.von() < ort && s.bis() > ort && s.ort() > l && s.ort() < r)
                    {
                        a[s.lage] += as_mm2(s.d);
                    }
                    let roh = a.map(|as_| as_ / ((r - l) * k.h));
                    for (f, q) in &mut ziel {
                        if ort <= f[2 * j]
                            || ort >= f[2 * j + 1]
                            || l >= f[2 * quer + 1] - TOL
                            || r <= f[2 * quer] + TOL
                        {
                            continue;
                        }
                        for i in [j, j + 2] {
                            q.anteile[i] = q.anteile[i].max(roh[i]);
                        }
                        if j == 1 && roh[1] + roh[3] > q.vert_beide {
                            q.vert_beide = roh[1] + roh[3];
                            q.vert_stelle_mm = Some([ort, l, r]);
                        }
                    }
                }
            }
        }
    }
    Ok(gesamt)
}
pub(super) fn pruefen(
    k: &Ausfuehrung<'_>,
    b: &Bezug<'_>,
    e: &mut Ergebnis,
    belegung: Belegung,
) -> R<Abstuetzung> {
    let de = b.land == "DE";
    let d = &e.detail;
    let aussen = d.aussen_haupt || k.aussen_v.iter().any(|v| *v);
    let flaeche = nicht_abgedeckt(&e.ringe_mm, &[])?;
    let vert_max = belegung.vert_beide;
    let mut q = Abstuetzung {
        belegung,
        flaeche_m2: flaeche,
        vert_max,
        aussen,
        ..Default::default()
    };
    if !belegt(&d.querbeleg) {
        hinweis(
            &mut e.offen,
            "Außenliegende Hauptbewehrung und Sicherung gegen Ausknicken belegen.",
        );
    }
    if de {
        pruefe(
            d.at.is_none(),
            "Österreichische Abstützungswerte im deutschen Ansatz entfernen.",
        )?;
        q.grenze = Some(0.02);
        q.entfall = (0..4).all(|i| {
            let [phi, _, a] = k.lagen[i];
            phi <= 16.
                && a - phi / 2. + TOL >= 2. * phi
                && e.achsen
                    .iter()
                    .filter(|s| s.lage == i)
                    .all(|s| s.rand + TOL >= 2. * phi)
        });
        q.entfall &= k.zusatz.iter().filter(|s| s.form == "Gerade").all(|s| {
            s.d <= 16.
                && k.rand_mm + TOL >= 2. * s.d
                && s.lokal
                    .iter()
                    .all(|p| k.h / 2. - p[2].abs() - s.d / 2. + TOL >= 2. * s.d)
        });
        if aussen && !q.entfall {
            q.mindestdichte = Some(4.);
        }
    } else {
        let at =
            d.at.as_ref()
                .ok_or("Österreichische Projektregeln für die Wandabstützung fehlen.")?;
        if belegt(&at.quelle)
            && at.quelle.contains("ÖNORM B 1992-1-1:2018-01-01")
            && zwischen(at.grenze_buegel, 0.001, 0.08)
            && zwischen(at.grenze_rand, 0.0001, 0.08)
            && zwischen(at.querdichte, 0.1, 100.)
        {
            q.grenze = Some(at.grenze_buegel);
            q.entfall = at.entfall;
            if aussen && !q.entfall {
                q.mindestdichte = Some(at.querdichte);
            }
        } else {
            hinweis(&mut e.offen,"Österreichische Projektwerte für Abstützung, Grenzbewehrungsgrad und freie Ränder einschließlich Fundstelle ergänzen.");
        }
    }
    q.geschlossen = q.grenze.is_some_and(|g| vert_max + 1e-10 >= g);
    if q.geschlossen {
        q.entfall = false;
        q.mindestdichte = None;
        hinweis(&mut e.offen,"Hoher vertikaler Bewehrungsgehalt · geschlossene Bügel, Eckstäbe, Stoßbereiche und engere Abstände an den Decken nach 9.5.3 und 9.6.4 nachweisen. S-Haken alleine reichen nicht.");
        if de {
            let a = k.lagen[1][0];
            let b = k.lagen[3][0];
            let maximal = q.belegung.durchmesser[1]
                .max(q.belegung.durchmesser[3])
                .max(a.max(b));
            q.mindest_buegel_mm = Some((maximal / 4.).max(if maximal > 32. { 12. } else { 6. }));
            let klein = k
                .zusatz
                .iter()
                .filter(|s| {
                    s.form == "Gerade"
                        && s.lokal.len() == 2
                        && (s.lokal[0][0] - s.lokal[1][0]).abs() < TOL
                })
                .map(|s| s.d)
                .fold(a.min(b), f64::min);
            let s = (12. * klein).min(k.h).min(300.);
            q.max_abstand_mm = Some(s);
            q.eng_mm = Some(0.6 * s);
            q.eng_hoehe_mm = Some(4. * k.h);
        }
    }
    if let Some(v) = &d.haken {
        pruefe(
            zwischen(v.d, 5., 32.) && v.orte.len() <= 5000,
            "Durchmesser und Anzahl der Querhaken prüfen.",
        )?;
        pruefe(
            v.orte
                .len()
                .saturating_mul(e.achsen.len() + e.ringe_mm.iter().map(Vec::len).sum::<usize>())
                <= 12_000_000,
            "Zu viele Haken-Stab-Kombinationen.",
        )?;
        if !belegt(&v.beleg) {
            e.offen
                .push("Biegeform, Hakenenden und Montage der Querabstützung belegen.".into());
        }
        let mut gesehen = BTreeMap::<[i64; 2], Vec<P>>::new();
        let real = k.anschluss.filter(|a| a.haken_orte.len() == v.orte.len());
        let orte = real.map_or(v.orte.as_slice(), |a| a.haken_orte.as_slice());
        for (i, &p) in orte.iter().enumerate() {
            pruefe(
                p.iter().all(|x| zwischen(*x, -1e7, 1e7)),
                "Ungültige Stützpunktkoordinate.",
            )?;
            let positionen = std::array::from_fn(|j| {
                e.achsen
                    .iter()
                    .find(|s| s.lage == 2 * j + usize::from(k.aussen_v[j]) && treffen(s, p))
                    .map(|s| s.pos)
            });
            let [x, y] = p.map(|x| (x / v.d).floor() as i64);
            let eigen = (x - 1..=x + 1).all(|a| {
                (y - 1..=y + 1).all(|b| {
                    gesehen.get(&[a, b]).is_none_or(|z| {
                        z.iter()
                            .all(|q| (q[0] - p[0]).hypot(q[1] - p[1]) + TOL >= v.d)
                    })
                })
            });
            let passt = eigen
                && positionen.iter().all(Option::is_some)
                && einbetten(&e.ringe_mm, p, k.rand_mm + v.d / 2.);
            if passt {
                gesehen.entry([x, y]).or_default().push(p);
                q.vorhanden += 1;
            } else {
                e.fehler.push(format!(
                    "Haken {} · Doppelte Lage, fehlendes Stabpaar oder zu geringe Randdeckung.",
                    i + 1
                ));
            }
            let modell_m = std::array::from_fn(|j| {
                e.ursprung_m[j] + (p[0] * b.achsen[0][j] + p[1] * b.achsen[1][j]) / 1000.
            });
            q.punkte.push(Punktlage {
                koordinaten_mm: p,
                modell_m,
                positionen,
                anrechenbar: passt,
            });
        }
        if !real.is_some_and(|a| a.haken_geprueft) {
            hinweis(&mut e.offen,"Haken sind Verbindungspositionen. Biegeradien, Umfassung, Abstände und räumliche Schließung separat nachweisen. Kein automatischer Fertigungsauftrag.");
        }
    }
    if let Some(dichte) = q.mindestdichte {
        let soll = (dichte * flaeche - 1e-8).ceil().max(0.) as usize;
        q.erforderlich = Some(soll);
        if q.vorhanden < soll {
            e.fehler.push(format!(
                "Querabstützung · {} von {soll} erforderlichen Schenkeln zugeordnet.",
                q.vorhanden
            ));
        }
        for a in &e.abschnitte {
            if a.flaeche_m2 <= 1e-8 {
                continue;
            }
            let [l, r, u, o] = a.bereich_mm;
            let anzahl = q
                .punkte
                .iter()
                .filter(|q| q.anrechenbar)
                .map(|s| {
                    let [x, y] = s.koordinaten_mm;
                    if x < l - TOL || x > r + TOL || y < u - TOL || y > o + TOL {
                        0.
                    } else {
                        let faktor = |d: f64| if d < TOL { 0.5 } else { 1. };
                        faktor((x - l).min(r - x)) * faktor((y - u).min(o - y))
                    }
                })
                .sum::<f64>();
            let ist = anzahl / a.flaeche_m2;
            if ist + TOL < dichte {
                hinweis(
                    &mut e.offen,
                    format!("{} · Lokale Dichte der Querabstützung prüfen.", a.name),
                );
            }
            q.bereiche.push(Verteilung {
                abschnitt: a.name.clone(),
                flaeche_m2: a.flaeche_m2,
                wirksam: anzahl,
                dichte: ist,
            });
        }
    }
    Ok(q)
}
