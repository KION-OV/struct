//! Laststeuerung mit aktiver Menge und aktualisierter geometrischer Steifigkeit.
use super::*;
use crate::system::{Iteration, Verhalten};
#[derive(Clone, Default)]
pub(super) struct Zustand {
    pub axial: BTreeMap<usize, bool>,
    pub normal: BTreeMap<usize, f64>,
    kontakt: BTreeMap<(usize, usize), bool>,
}
#[derive(Clone, serde::Serialize)]
pub struct Schritt {
    pub faktor: f64,
    pub anzahl: usize,
    pub gleichungen: usize,
    pub rest: f64,
    pub aenderung: f64,
    pub maximum_mm: f64,
    pub status: Vec<String>,
}
pub(super) fn iterieren(m: &Netz, it: Iteration, stop: &AtomicBool) -> Ergebnis<Lauf> {
    let mut lauf = Lauf {
        faelle: vec![],
        anzahl: 0,
    };
    for (fall, name) in m.faelle.iter().enumerate() {
        let mut z = Zustand::default();
        for (&i, art) in &m.verhalten {
            if *art == Verhalten::ZweiteOrdnung {
                z.normal.insert(i, 0.);
            } else {
                z.axial.insert(i, true);
            }
        }
        for &k in m.kontakt.keys() {
            z.kontakt.insert(k, true);
        }
        let mut protokoll = vec![];
        for stufe in 1..=it.schritte {
            let faktor = stufe as f64 / it.schritte as f64;
            let mut q = m.clone();
            q.faelle = vec![name.clone()];
            q.lasten.retain(|l| l.3 == fall);
            for l in &mut q.lasten {
                l.2 *= faktor;
                l.3 = 0;
            }
            for v in q.linien.values_mut().chain(q.segmentlast.values_mut()) {
                *v = vec![v[fall].map(|x| x * faktor)];
            }
            let mut vorher: Option<Vec<Punkt>> = None;
            for nr in 1..=it.limit {
                if stop.load(Ordering::Relaxed) {
                    return Err("Rechnung abgebrochen".into());
                }
                for (&(i, j), &aktiv) in &z.kontakt {
                    q.fix.get_mut(&i).unwrap()[j] = aktiv && m.fix[&i][j];
                    q.federn.get_mut(&i).unwrap()[j] = if aktiv { m.federn[&i][j] } else { 0. };
                }
                let ort = format!("{name} · Schritt {stufe}/{} · Iteration {nr}", it.schritte);
                let mut l = linear(&q, false, stop, &z).map_err(|e| format!("{ort} · {e}"))?;
                let mut f = l.faelle.pop().unwrap();
                let mut wechsel = false;
                let mut status = vec![];
                let mut diff = 0.0_f64;
                if let Some(alt) = &vorher {
                    for (&a, &b) in alt.iter().zip(&f.u) {
                        diff = diff.max(norm(abzug(a, b)) / norm(b).max(1.));
                    }
                }
                let lager: BTreeMap<_, _> = m.lager.iter().zip(&f.lager).collect();
                for (&(i, j), aktiv) in &mut z.kontakt {
                    let d = m.kontakt[&(i, j)] as f64;
                    let r = lager[&i][j];
                    let weg = f.u[i][j];
                    if (*aktiv && r * d < -1e-8) || (!*aktiv && weg * d < -1e-8) {
                        *aktiv = !*aktiv;
                        wechsel = true;
                    }
                    status.push(format!(
                        "K{i} {} · {} · {r:.6} kN · {weg:.6} mm",
                        ["X", "Y", "Z"][j],
                        if *aktiv { "Kontakt" } else { "offen" }
                    ));
                }
                for (&i, aktiv) in &mut z.axial {
                    let (a, b, w, h, id) = &m.staebe[i];
                    let d = abzug(m.punkte[*b], m.punkte[*a]);
                    let v = abzug(f.u[*b], f.u[*a]);
                    let ea = m
                        .querschnitte
                        .get(id)
                        .map_or_else(|| m.material[id][0] * w * h, |q| m.material[id][0] * q[0]);
                    let probe = crate::polygon::dot(d, v) * ea / (1000. * norm(d).powi(2));
                    let wert = if m.verhalten[&i] == Verhalten::NurZug {
                        probe
                    } else {
                        -probe
                    };
                    if (*aktiv && wert < -1e-8) || (!*aktiv && wert > 1e-8) {
                        *aktiv = !*aktiv;
                        wechsel = true;
                    }
                    status.push(format!(
                        "{id} · {} · N {:+.6} kN",
                        if *aktiv { "aktiv" } else { "ausgefallen" },
                        f.enden[i][6]
                    ));
                }
                for (&i, n) in &mut z.normal {
                    let (a, b, _, _, id) = &m.staebe[i];
                    let neu = (f.enden[i][6] - f.enden[i][0]) / 2.;
                    diff = diff.max((neu - *n).abs() / neu.abs().max(1.));
                    *n = neu;
                    let d = abzug(m.punkte[*b], m.punkte[*a]);
                    let delta = abzug(f.u[*b], f.u[*a]);
                    if norm(delta) > 100. * norm(d)
                        || norm(f.drehung[*a]).max(norm(f.drehung[*b])) > 0.1
                    {
                        return Err(format!("{ort} · {id} · Grenze kleiner Drehungen oder relativer Verschiebungen überschritten"));
                    }
                    status.push(format!("{id} · Element {i} · II. Ordnung · N {neu:+.6} kN"));
                }
                let mut rest_flaechen = 0.;
                for feld in q.polster.iter_mut().filter(|v| v.einseitig) {
                    let (rest, neu) = feld.aktualisieren(&f.u, &mut status)?;
                    rest_flaechen += rest;
                    wechsel |= neu;
                }
                // Das Stellungsmaß allein könnte bei steifen Auflagern
                // kleine Wege mit erheblichen Restkräften akzeptieren.
                wechsel |= rest_flaechen > 1e-7;
                f.fehler = f.fehler.max(rest_flaechen);
                if !wechsel && diff <= it.toleranz && vorher.is_some() {
                    protokoll.push(Schritt {
                        faktor,
                        anzahl: nr,
                        gleichungen: l.anzahl,
                        rest: f.fehler,
                        aenderung: diff,
                        maximum_mm: f.spitze().1,
                        status,
                    });
                    if stufe == it.schritte {
                        f.schritte = std::mem::take(&mut protokoll);
                        lauf.anzahl = lauf.anzahl.max(l.anzahl);
                        lauf.faelle.push(f);
                    }
                    break;
                }
                if nr == it.limit {
                    return Err(format!("{ort} · keine Konvergenz · Zustandswechsel {wechsel} · Änderung {diff:.3e}"));
                }
                vorher = Some(f.u);
            }
        }
    }
    Ok(lauf)
}
