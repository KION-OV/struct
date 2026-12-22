//! Vorschlag für die Umlenkung der Grundbewehrung an rechteckigen Öffnungen.
//! Die Stäbe werden in den tatsächlich freien Gassen zwischen den Achsen
//! angeordnet. Maßgebend bleibt die vollständige geometrische Nachrechnung.
use super::*;

pub(super) fn anordnen(v: &Eingabe, f: &Feld, p: &geometrie::Verlegung) -> R<Eingabe> {
    if !v.gruppen.is_empty() {
        return Err("Die belegten Zusatzpositionen bleiben erhalten. Für einen neuen Vorschlag zuerst diese Positionen prüfen und entfernen.".into());
    }
    let ringe = f.grundriss();
    if ringe.len() < 2 {
        return Err("Die Fläche hat keine Öffnungen.".into());
    }
    let lagen = ec2::lagen(&f.eingabe, f.dicke_mm)?;
    let mut neu = v.clone();
    neu.stand.clear();
    let mut ohne = f.clone();
    ohne.ringe_mm.truncate(1);
    let gerade = geometrie::verlegen(&ohne, lagen)?;
    let mut achsen = [const { Vec::new() }; 4];
    for st in &gerade.staebe {
        achsen[st.lage].push(st.a[1 - st.lage % 2]);
    }
    for l in &mut achsen {
        l.sort_by(f64::total_cmp);
        l.dedup_by(|a, b| (*a - *b).abs() < EPS);
    }
    for (ring, r) in ringe.iter().enumerate().skip(1) {
        if r.len() != 4 || paar(r).any(|(a, b)| (a[0] - b[0]).abs().min((a[1] - b[1]).abs()) > EPS)
        {
            return Err(format!("Öffnung {ring} · Vorschlag nur für Rechtecke entlang der Bewehrungsachsen. Freie Geometrie über die Einzelpositionen bearbeiten."));
        }
        let [lo, hi] = geometrie::grenzen(r);
        for nr in 0..4 {
            let k = basis(&ringe, ring, nr)?;
            let j = usize::from(k.t[0].abs() < 0.5);
            let u = 1 - j;
            for lage in [j, j + 2] {
                let [d, _, a] = lagen[lage];
                let ziel = (f.eingabe.rand_mm + d * 0.5).max(d * 0.5);
                let mut unterbrochen = gerade
                    .staebe
                    .iter()
                    .filter(|s| {
                        s.lage == lage
                            && s.a[u] > lo[u] - ziel + EPS
                            && s.a[u] < hi[u] + ziel - EPS
                            && s.a[j].min(s.b[j]) < hi[j] + ziel
                            && s.a[j].max(s.b[j]) > lo[j] - ziel
                    })
                    .map(|s| s.a[u])
                    .collect::<Vec<_>>();
                unterbrochen.sort_by(f64::total_cmp);
                unterbrochen.dedup_by(|a, b| (*a - *b).abs() < EPS);
                let anzahl = unterbrochen.len().div_ceil(2);
                if anzahl == 0 {
                    continue;
                }
                let lb = anker(v, d).ceil();
                let frei = d + f.eingabe.min_licht_fuer_mm(d);
                let mut gassen = Vec::new();
                for paar in achsen[lage].windows(2) {
                    let mitte = 0.5 * (paar[0] + paar[1]);
                    let versatz = (mitte - k.a[u]) * k.n[u];
                    if versatz + EPS >= ziel
                        && versatz <= v.streifen + EPS
                        && 0.5 * (paar[1] - paar[0]) + EPS >= frei
                    {
                        gassen.push(versatz);
                    }
                }
                gassen.sort_by(f64::total_cmp);
                if gassen.len() < anzahl {
                    return Err(format!("Öffnung {ring} · Kante {} · {} · {} freie Gassen für {anzahl} benötigte Stäbe. Ersatzstreifen, Lagen und Verankerung prüfen.",nr+1,f.lagnamen()[lage],gassen.len()));
                }
                let mut n = 0;
                while n < anzahl {
                    let start = n;
                    let raster = if n + 1 < anzahl {
                        gassen[n + 1] - gassen[n]
                    } else {
                        0.
                    };
                    n += 1;
                    while n < anzahl
                        && ((gassen[n] - gassen[start]) - (n - start) as f64 * raster).abs() < EPS
                    {
                        n += 1;
                    }
                    neu.gruppen.push(Gruppe {
                        form: L.into(),
                        ring,
                        nr,
                        d,
                        versatz: gassen[start],
                        von: -lb,
                        bis: k.len + lb,
                        unten: if lage < 2 { a } else { f.dicke_mm - a },
                        anzahl: n - start,
                        raster,
                        ..Default::default()
                    });
                }
            }
        }
    }
    if neu.gruppen.is_empty() {
        return Err("Die Öffnungen unterbrechen keine Grundachse.".into());
    }
    let e = berechnen(&neu, f, p)?;
    if let Some(msg) = e.fehler.first() {
        return Err(format!("Noch keine verlegbare Lösung. {msg}"));
    }
    Ok(neu)
}
