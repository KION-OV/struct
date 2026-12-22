//! Fachlich noch offene Kopie auf ein weiteres, geometrisch gleiches Bauteil.
//! Alle Schnittgrößen und Bestätigungen bleiben beim Original.
use super::*;
use crate::{fem::norm, system::minus};

pub(super) fn passt(a: &Körper, b: &Körper) -> bool {
    if a.id == b.id
        || a.rolle != Rolle::Tragend
        || b.rolle != Rolle::Tragend
        || a.flaeche != b.flaeche
        || a.bogen.is_some()
        || b.bogen.is_some()
        || a.material.is_empty()
        || a.material != b.material
        || a.b != b.b
        || a.h != b.h
        || a.e_gpa != b.e_gpa
        || a.g_gpa != b.g_gpa
        || a.nu != b.nu
        || a.stahlprofil != b.stahlprofil
        || a.kaltprofil != b.kaltprofil
        || a.beton_gurt != b.beton_gurt
        || a.versatz != b.versatz
        || a.gelenke != b.gelenke
        || a.verhalten != b.verhalten
    {
        return false;
    }
    if a.flaeche {
        let ring = |v: &Körper| crate::polygon::ringe(v).ok();
        let Some((x, y)) = ring(a).zip(ring(b)) else {
            return false;
        };
        let Some((u, v)) = x
            .first()
            .and_then(|r| r.first())
            .zip(y.first().and_then(|r| r.first()))
        else {
            return false;
        };
        let d = minus(*u, *v);
        x.len() == y.len()
            && x.iter().zip(&y).all(|(p, q)| {
                p.len() == q.len()
                    && p.iter()
                        .zip(q)
                        .all(|(&u, &v)| norm(minus(minus(u, v), d)) < 1e-7)
            })
    } else {
        let Some(([u, v], [p, q])) = a.punkte.zip(b.punkte) else {
            return false;
        };
        let (x, y) = (minus(v, u), minus(q, p));
        (norm(x) - norm(y)).abs() < 1e-7 && (x[2] - y[2]).abs() < 1e-7
    }
}
pub(super) fn primär(s: &Stand, id: &str) -> BTreeSet<usize> {
    let mut plan = BTreeSet::new();
    for (nr, aktiv) in [
        (5, s.stuetzen.contains_key(id)),
        (
            33,
            s.betontraeger
                .as_ref()
                .is_some_and(|f| f.ids().any(|k| k == id)),
        ),
        (
            19,
            s.betonwand
                .as_ref()
                .is_some_and(|f| f.waende.iter().any(|w| w.id == id)),
        ),
        (
            13,
            s.mauerwerk
                .as_ref()
                .is_some_and(|f| f.waende.iter().any(|w| w.objekt == id && w.fem)),
        ),
        (6, s.stahlbau.contains_key(id)),
        (7, s.holzbau.contains_key(id)),
        (
            27,
            s.holztafel
                .as_ref()
                .is_some_and(|h| h.ids().any(|k| k == id)),
        ),
        (
            31,
            s.brettsperrholz
                .as_ref()
                .is_some_and(|h| h.ids().any(|k| k == id)),
        ),
        (
            14,
            crate::arbeit::verbund_ids(s.verbund.as_ref()).contains(id),
        ),
        (
            17,
            crate::arbeit::aluminium_ids(s.aluminium.as_ref()).contains(id),
        ),
        (
            34,
            s.bewehrung.as_ref().is_some_and(|b| {
                b.daten
                    .bauteile()
                    .iter()
                    .any(|(i, f)| i == id && *f == bewehrung::Bereich::Flaechen)
            }),
        ),
    ] {
        if aktiv {
            plan.insert(nr);
        }
    }
    plan
}
pub(super) fn kopie(s: &mut Stand, von: &str, id: &str, fach: usize, run: &str) -> R<usize> {
    let teil = |id: &str| s.system.teile.iter().find(|t| t.id == id);
    let Some((a, b)) = teil(von).zip(teil(id)) else {
        return Err("Quelle oder Ziel fehlt.".into());
    };
    if !passt(a, b) || !wahl(b).contains(&fach) {
        return Err(
            "Geometrie, Querschnitt und Material der Vorlage stimmen nicht überein.".into(),
        );
    }
    if !primär(s, id).is_empty() || s.ruecklaeufe.contains_key(id) {
        return Err("Für das Ziel liegen bereits Facheingaben vor.".into());
    }
    if !primär(s, von).contains(&fach) {
        return Err("Vorlage fehlt oder gehört zu einem anderen Verfahren.".into());
    }
    let stand = basis(s, run);
    let index = match fach {
        5 => {
            let x = s.stuetzen[von]
                .entwurfskopie()
                .ok_or("Manueller Schnitt kann nicht übertragen werden.")?;
            s.stuetzen.insert(id.into(), x);
            0
        }
        6 => {
            let x = s.stahlbau[von]
                .entwurfskopie()
                .ok_or("Manuelle Stahlwerte dürfen nicht übertragen werden.")?;
            s.stahlbau.insert(id.into(), x);
            0
        }
        7 => {
            s.holzbau.insert(id.into(), s.holzbau[von].entwurfskopie());
            0
        }
        33 => s
            .betontraeger
            .as_mut()
            .ok_or("Trägereingabe fehlt.")?
            .vorlage(von, id)?,
        19 => {
            let v = &mut s.betonwand.as_mut().ok_or("Wandeingabe fehlt.")?.waende;
            let mut x = v
                .iter()
                .find(|w| w.id == von && w.fenster.is_none())
                .ok_or("Eine Gesamtwand als Vorlage wählen.")?
                .clone();
            x.id = id.into();
            x.name = format!("Gesamtwand {id}");
            x.stand.clear();
            x.fachlich = false;
            x.details.clear();
            x.lagerung.clear();
            x.d_beleg.clear();
            v.push(x);
            v.len() - 1
        }
        13 => {
            let v = &mut s
                .mauerwerk
                .as_mut()
                .ok_or("Mauerwerkseingabe fehlt.")?
                .waende;
            let i = v.len();
            let mut kopien = Vec::new();
            for w in v.iter().filter(|w| w.objekt == von && w.fem) {
                let mut x = w.clone();
                x.objekt = id.into();
                x.id = format!("{id} · Abschnitt {}", kopien.len() + 1);
                if v.iter().any(|w| w.id == x.id) {
                    return Err("Abschnitt mit diesem Namen existiert bereits.".into());
                }
                x.stand.clear();
                x.halterung.clear();
                x.material_ok = false;
                x.ausgesteift = false;
                x.schnitte_ok = false;
                x.lagerfrei = false;
                x.lager.clear();
                x.faelle.clear();
                kopien.push(x);
            }
            if kopien.is_empty() {
                return Err("Kein Mauerwerksabschnitt mit FEM-Bezug vorhanden.".into());
            }
            v.extend(kopien);
            i
        }
        _ => return Err("Für diese Fachaufgabe das Ziel einzeln bearbeiten.".into()),
    };
    let v = s.pruefplan.entry(id.into()).or_default();
    v.fach = fach;
    v.bestaetigt.clear();
    v.vorlage = Some(Ursprung {
        von: von.into(),
        stand,
        lauf: run.into(),
        feld: fach,
    });
    Ok(index)
}
