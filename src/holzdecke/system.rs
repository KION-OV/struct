//! Lastbilanz und vertikale Nachgiebigkeit der realen FEM. Die statisch
//! kondensierten übrigen Freiheitsgrade bleiben elastisch gekoppelt.
use super::*;

pub(super) fn staebe(
    v: &Decke,
    holz: &holzbau::Liste,
    s: &System,
    run: &str,
    m: &Netz,
    l: &Lauf,
) -> R<Vec<Balken>> {
    if m.faelle.len() != l.faelle.len()
        || m.design.is_empty()
        || m.iteration.is_some()
        || l.faelle.iter().any(|f| !f.schritte.is_empty())
    {
        return Err("Für die Deckenrechnung ist ein vollständiger linearer FEM-Lauf mit klassifizierten Lastfällen erforderlich.".into());
    }
    m.pruefen()?;
    let n = s.norm.as_ref().ok_or("Lastklassifizierung fehlt.")?;
    let mut liste = Vec::new();
    for id in &v.staebe {
        let t = s.teile.iter().find(|t| t.id == *id).ok_or("Stab fehlt.")?;
        let h = decke::gebrauch(&holz[id], t, s, run, m, l).map_err(|e| format!("{id} · {e}"))?;
        let eintraege = s
            .lasten
            .iter()
            .filter(|x| x.id == *id && (x.eigengewicht || x.manuelles_gewicht))
            .collect::<Vec<_>>();
        let [gewicht] = eintraege.as_slice() else {
            return Err(format!("{id} · Eigengewicht genau einmal automatisch oder als manuelles Gewicht kennzeichnen."));
        };
        if !n
            .aktionen
            .get(&gewicht.fall)
            .is_some_and(|x| x.art == Art::G)
            || gewicht.punkt.is_some()
        {
            return Err(format!(
                "{id} · Eigengewicht muss als ständige Linienlast vorliegen."
            ));
        }
        let [e, _] = *m.material.get(id).ok_or("Stabmaterial fehlt im Netz.")?;
        let [area, iy, _, _, g] = *m
            .querschnitte
            .get(id)
            .ok_or("Rechteckquerschnitt und Schubmodul fehlen im Netz.")?;
        if !gleich(e * iy * 1000., h.bezug.ei_nm2)
            || !gleich(g * area * 1000. * 5. / 6., h.bezug.kga_n)
        {
            return Err(format!(
                "{id} · Modellsteifigkeit weicht vom bestätigten Holzquerschnitt ab."
            ));
        }
        let mut knoten = Vec::new();
        let mut staendig = BTreeMap::new();
        let mut summe = 0.;
        let mut laenge = 0.;
        for (i, (a, b, _, _, name)) in m.staebe.iter().enumerate().filter(|(_, r)| r.4 == *id) {
            if knoten.is_empty() {
                knoten.push(*a)
            }
            if knoten.last() != Some(a) {
                return Err(format!("{name} · Unterbrochene Stabachse."));
            }
            knoten.push(*b);
            let d = minus(m.punkte[*b], m.punkte[*a]);
            let dx = fem::norm(d);
            if d[2].abs() > EPS || !pos(dx) {
                return Err(format!(
                    "{name} · Eine horizontale Stabachse ist erforderlich."
                ));
            }
            laenge += dx;
            let mut anteil = 0.;
            if let Some(q) = m.segmentlast.get(&i).or_else(|| m.linien.get(id)) {
                for (fall, a) in n.aktionen.iter().filter(|(_, x)| x.art == Art::G) {
                    let j = m
                        .faelle
                        .iter()
                        .position(|k| k == fall)
                        .ok_or("Ständiger Lastfall fehlt im Netz.")?;
                    let f = q.get(j).ok_or("Grundlast fehlt auf dem Stabelement.")?;
                    if f[2] > EPS || f[0].abs() + f[1].abs() > EPS || a.art != Art::G {
                        return Err(format!(
                            "{id} · {fall} enthält nicht gravitative ständige Anteile."
                        ));
                    }
                    anteil -= f[2] * 1000.;
                    *staendig.entry(fall.clone()).or_insert(0.) -= f[2] * dx * 1000.;
                }
            }
            if v.modell != Modell::System && laenge > dx && !gleich(anteil, summe / (laenge - dx)) {
                return Err(format!(
                    "{id} · Veränderliche Massen entlang der Achse im Gesamtmodell prüfen."
                ));
            }
            summe += anteil * dx;
        }
        if knoten.len() < 3 || !gleich(laenge, h.bezug.laenge_m) {
            return Err(format!(
                "{id} · Stabachse vollständig und mit inneren FEM-Knoten vernetzen."
            ));
        }
        for f in staendig.values_mut() {
            *f /= laenge;
        }
        if staendig.get(&gewicht.fall).is_none_or(|x| !pos(*x)) {
            return Err(format!(
                "{id} · Kein wirksames Eigengewicht im zugeordneten G-Fall."
            ));
        }
        if t.wichte
            .is_some_and(|gamma| summe / laenge + EPS < gamma * area * 1000.)
        {
            return Err(format!(
                "{id} · Ständige Last ist kleiner als das Eigengewicht aus der Modellwichte."
            ));
        }
        let anfang = m.punkte[knoten[0]];
        let ende = m.punkte[*knoten.last().ok_or("Stabende fehlt.")?];
        liste.push(Balken {
            holz: h,
            knoten,
            anfang,
            ende,
            qg_n_m: summe / laenge,
            eigengewicht_n_m: t
                .wichte
                .filter(|gamma| pos(*gamma))
                .map(|gamma| gamma * area * 1000.),
            staendig,
            gewicht: gewicht.fall.clone(),
        });
    }
    let achse = crate::stabschnitt::achsen(minus(liste[0].ende, liste[0].anfang));
    let null = liste[0].anfang;
    for a in &mut liste {
        if (a.anfang[2] - null[2]).abs() > EPS {
            return Err(
                "Die ausgewählten Deckenträger müssen in einer horizontalen Ebene liegen.".into(),
            );
        }
        if skalar(minus(a.ende, a.anfang), achse[0]) < 0. {
            std::mem::swap(&mut a.anfang, &mut a.ende);
            a.knoten.reverse();
        }
    }
    liste.sort_by(|a, b| skalar(a.anfang, achse[1]).total_cmp(&skalar(b.anfang, achse[1])));
    Ok(liste)
}
#[derive(Debug, Serialize)]
pub(super) struct Massen {
    pub quelle_kn: BTreeMap<String, f64>,
    pub global_kg: f64,
    pub gekoppelt_kg: f64,
    pub gehalten_kg: f64,
    pub knoten_kg: BTreeMap<usize, f64>,
    pub ausgeschlossene_faelle: Vec<String>,
    pub max_abweichung_kn: f64,
}
fn verbunden(m: &Netz, staebe: &[Balken]) -> Vec<bool> {
    let mut aktiv = vec![false; m.punkte.len()];
    let mut nachbarn = vec![Vec::<usize>::new(); aktiv.len()];
    let mut verbinde = |i: usize, j: usize| {
        nachbarn[i].push(j);
        nachbarn[j].push(i)
    };
    for &(i, j, ..) in &m.staebe {
        verbinde(i, j)
    }
    for (q, ..) in &m.schalen {
        for paar in q.windows(2) {
            verbinde(paar[0], paar[1])
        }
    }
    for a in &m.arme {
        verbinde(a.bezug, a.ende)
    }
    let mut stapel = staebe
        .iter()
        .flat_map(|b| b.knoten.iter())
        .copied()
        .collect::<Vec<_>>();
    while let Some(i) = stapel.pop() {
        if !aktiv[i] {
            aktiv[i] = true;
            stapel.extend(&nachbarn[i])
        }
    }
    aktiv
}
pub(super) fn gewichte(s: &System, m: &Netz, l: &Lauf, staebe: &[Balken]) -> R<Massen> {
    let n = s.norm.as_ref().ok_or("Lastklassifizierung fehlt.")?;
    let aktiv = verbunden(m, staebe);
    let mut alle = vec![0.; m.punkte.len()];
    let mut quellen = BTreeMap::new();
    let mut ausgeschlossen = vec![];
    let mut abweichung = 0_f64;
    for (name, a) in &n.aktionen {
        if a.art != Art::G {
            ausgeschlossen.push(name.clone());
            continue;
        }
        let j = m
            .faelle
            .iter()
            .position(|k| k == name)
            .ok_or("Ständiger Basisfall fehlt im FEM-Lauf.")?;
        let mut anteil = vec![0.; alle.len()];
        for &(i, d, f, k) in &m.lasten {
            if k != j {
                continue;
            }
            if d != 2 || f > EPS || !f.is_finite() {
                return Err(format!("{name} · Ständige Knotenlasten müssen reine, abwärts gerichtete Gewichtskräfte sein."));
            }
            anteil[i] -= f;
        }
        for (i, (a, b, _, _, id)) in m.staebe.iter().enumerate() {
            if let Some(q) = m.segmentlast.get(&i).or_else(|| m.linien.get(id)) {
                let f = q.get(j).ok_or("Linienlast ohne Basisfall.")?;
                if !f.iter().all(|x| x.is_finite()) || f[2] > EPS || f[0].abs() + f[1].abs() > EPS {
                    return Err(format!("{name} · {id} braucht reine Gewichtslasten."));
                }
                let p = -0.5 * f[2] * fem::norm(minus(m.punkte[*a], m.punkte[*b]));
                anteil[*a] += p;
                anteil[*b] += p;
            }
        }
        let summe = anteil.iter().sum::<f64>();
        let differenz = (summe + l.faelle[j].last[2]).abs();
        if !pos(summe) || !differenz.is_finite() || differenz > 1e-6 * (1. + summe) {
            return Err(format!(
                "{name} · Ständige Lastsumme und FEM-Rechnung widersprechen sich."
            ));
        }
        abweichung = abweichung.max(differenz);
        quellen.insert(name.clone(), summe);
        for (x, p) in alle.iter_mut().zip(anteil) {
            *x += p * 1000. / G
        }
    }
    if quellen.is_empty() {
        return Err("Ständige Lasten fehlen.".into());
    }
    let global_kg = alle.iter().sum::<f64>();
    let knoten_kg = alle
        .into_iter()
        .enumerate()
        .filter(|(i, w)| aktiv[*i] && *w > 1e-10)
        .collect::<BTreeMap<_, _>>();
    let gekoppelt_kg = knoten_kg.values().sum::<f64>();
    let gehalten_kg = knoten_kg
        .iter()
        .filter(|(i, _)| m.fix.get(i).is_some_and(|f| f[2]))
        .map(|(_, x)| x)
        .sum();
    Ok(Massen {
        quelle_kn: quellen,
        global_kg,
        gekoppelt_kg,
        gehalten_kg,
        knoten_kg,
        ausgeschlossene_faelle: ausgeschlossen,
        max_abweichung_kn: abweichung,
    })
}

/// Die gemeinsame Jacobi-Lösung liefert normierte Spalten als Zeilen. Der
/// Eigenrest und die paarweise Orthogonalität werden unabhängig kontrolliert.
pub(super) fn eigenwerte(a: Matrix) -> R<(Vec<(f64, Vec<f64>, f64)>, f64, f64)> {
    let skala = a
        .iter()
        .enumerate()
        .map(|(i, z)| z[i].abs())
        .fold(0., f64::max);
    if !pos(skala) || a.iter().flatten().any(|x| !x.is_finite()) {
        return Err("Ungültige Eigenwertmatrix.".into());
    }
    let paare = crate::erdbeben::modal::jacobi(a.clone())?;
    let mut v = Vec::<(f64, Vec<f64>, f64)>::new();
    let mut rest = 0_f64;
    let mut orth = 0_f64;
    for (wert, mut u) in paare {
        let norm = dot(&u, &u).sqrt();
        if !pos(norm) || !pos(wert) {
            return Err("Ungültige Modennorm oder Eigenfrequenz.".into());
        }
        for z in &mut u {
            *z /= norm
        }
        let fehler = a
            .iter()
            .zip(&u)
            .map(|(row, x)| (dot(row, &u) - wert * x).powi(2))
            .sum::<f64>()
            .sqrt()
            / skala;
        rest = rest.max(fehler);
        for (_, alt, _) in &v {
            orth = orth.max(dot(alt, &u).abs())
        }
        orth = orth.max((dot(&u, &u) - 1.).abs());
        v.push((wert, u, fehler));
    }
    let spur = a.iter().enumerate().map(|(i, x)| x[i]).sum::<f64>();
    if v.is_empty()
        || rest > 1e-7
        || orth > 1e-7
        || (spur - v.iter().map(|x| x.0).sum::<f64>()).abs() > 1e-7 * spur.abs()
    {
        return Err(
            "Eigenrest, Massenorthogonalität oder Spur der Eigenwertlösung außerhalb der Toleranz."
                .into(),
        );
    }
    Ok((v, rest, orth))
}
pub(super) fn dynamik(m: &Netz, l: &Lauf, staebe: &[Balken], massen: &Massen) -> R<Dynamik> {
    let stopp = AtomicBool::new(false);
    let mut k = fem::knickbasis(m, 0, l.faelle.first().ok_or("Bezugsfall fehlt.")?, &stopp)?;
    let auswahl = staebe
        .iter()
        .flat_map(|x| x.knoten.iter().copied())
        .collect::<BTreeSet<_>>();
    let frei = |i: usize| !k.abbildung[6 * i + 2].is_empty();
    let knoten = massen
        .knoten_kg
        .keys()
        .copied()
        .filter(|&i| frei(i))
        .collect::<Vec<_>>();
    if knoten.is_empty() || !knoten.iter().any(|i| auswahl.contains(i)) {
        return Err(
            "Keine schwingungsfähigen vertikalen Massen im betrachteten Deckenfeld.".into(),
        );
    }
    if let Some(i) = auswahl
        .iter()
        .find(|&&i| frei(i) && !massen.knoten_kg.contains_key(&i))
    {
        return Err(format!("Knoten {i} · Beweglicher Balkenknoten ohne ständige Masse. Die Erfassung der Eigengewichte prüfen."));
    }
    if knoten.len() > 256 || knoten.len().saturating_mul(k.links.len()) > 10_000_000 {
        return Err("Die dichte vertikale Kondensation überschreitet 256 Massepunkte oder den Speicherrahmen. Ein belegtes reduziertes Modell ist erforderlich.".into());
    }
    fem::profilfaktor(&mut k.elastisch, &k.links, &stopp)?;
    // Energieform der Nachgiebigkeit C = (L^-1 B)ᵀ(L^-1 B).
    let mut y = Vec::new();
    for &i in &knoten {
        let mut u = vec![0.; k.links.len()];
        for &(j, z) in &k.abbildung[6 * i + 2] {
            u[j] += z
        }
        for (j, r) in k.elastisch.iter().enumerate() {
            let l = k.links[j];
            u[j] = (u[j] - dot(&r[..j - l], &u[l..j])) / r[j - l];
        }
        y.push(u)
    }
    let massen = knoten
        .iter()
        .map(|i| massen.knoten_kg[i])
        .collect::<Vec<_>>();
    let mut c = vec![vec![0.; knoten.len()]; knoten.len()];
    let mut nachgiebigkeiten_mm_kn = BTreeMap::new();
    let mut w = None::<(usize, f64)>;
    for (i, &id) in knoten.iter().enumerate() {
        for j in 0..=i {
            let wert = dot(&y[i], &y[j]);
            if i == j && auswahl.contains(&id) {
                if !pos(wert) {
                    return Err(format!(
                        "Knoten {id} · Beweglicher Balkenknoten ohne positive Nachgiebigkeit."
                    ));
                }
                nachgiebigkeiten_mm_kn.insert(id, 1000. * wert);
                if w.is_none_or(|(_, a)| wert > a) {
                    w = Some((id, wert))
                }
            }
            // K in kN/m, M in kg. Die Eigenwerte sind 1/ω² in Sekunden².
            c[i][j] = (massen[i] * massen[j]).sqrt() * wert * 0.001;
            c[j][i] = c[i][j];
        }
    }
    drop(y);
    let (werte, rest, orth) = eigenwerte(c)?;
    let mut moden = vec![];
    let mut antwort = vec![0.; knoten.len()];
    let mut anzahl = 0;
    let mut effektiv = 0.;
    let vollstaendig = werte.len() == knoten.len();
    for (lambda, u, residuum) in werte {
        let hz = 1. / (2. * PI * lambda.sqrt());
        let phi = u
            .iter()
            .zip(&massen)
            .map(|(x, m)| x / m.sqrt())
            .collect::<Vec<_>>();
        let maximal = phi.iter().map(|x| x.abs()).fold(0., f64::max);
        if !pos(maximal) || !gleich(phi.iter().zip(&massen).map(|(x, m)| x * x * m).sum(), 1.) {
            return Err("Eigenform ist nicht massennormiert.".into());
        }
        effektiv += dot(&phi, &massen).powi(2);
        if !knoten
            .iter()
            .zip(&phi)
            .any(|(i, x)| auswahl.contains(i) && x.abs() > 1e-10 * maximal)
        {
            continue;
        }
        if hz <= 40. + 1e-9 {
            anzahl += 1;
            for (a, x) in antwort.iter_mut().zip(&phi) {
                *a += x * x
            }
        }
        if hz <= 40. + 1e-9 || moden.is_empty() {
            moden.push(Modus {
                hz,
                residuum,
                maximale_ordinate: maximal,
                effektive_masse_kg: dot(&phi, &massen).powi(2),
                knoten: phi,
            })
        }
    }
    let beweglich = massen.iter().sum::<f64>();
    if !effektiv.is_finite()
        || effektiv > beweglich * (1. + EPS)
        || vollstaendig && !gleich(effektiv, beweglich)
    {
        return Err(
            "Die wirksamen Modalmassen sind mit der Summe der beweglichen Knotenmasse unvereinbar."
                .into(),
        );
    }
    let (id, wert) = w.ok_or("Punktlastort fehlt.")?;
    let i = (0..knoten.len())
        .filter(|&i| auswahl.contains(&knoten[i]))
        .max_by(|&a, &b| antwort[a].total_cmp(&antwort[b]))
        .ok_or("Impulsort fehlt.")?;
    Ok(Dynamik {
        verfahren:
            "Gesamtmodell · vertikal massenkondensiert, Knotenlast 1 kN und Einheitsimpuls 1 Ns"
                .into(),
        frequenz_hz: moden
            .first()
            .ok_or("Keine vertikal wirksame Eigenform gefunden.")?
            .hz,
        anzahl_bis_40: anzahl,
        punktlast_mm_kn: Punktwert {
            wert: 1000. * wert,
            ort: m.punkte[id],
            bezug: format!("Knoten {id}"),
        },
        impuls_m_ns2: Punktwert {
            wert: antwort[i],
            ort: m.punkte[knoten[i]],
            bezug: format!("Knoten {}", knoten[i]),
        },
        moden,
        ortsliste: knoten.iter().map(|&i| m.punkte[i]).collect(),
        knoten_ids: knoten,
        nachgiebigkeiten_mm_kn,
        punkte_je_balken: 0,
        gleichgewicht: rest,
        orthogonalitaet: orth,
    })
}
