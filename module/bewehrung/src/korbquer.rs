//! Erweiterte Stützenprüfung, nur für vollwandige Rechtecke.
use super::korb::Ergebnis;
use super::*;
use crate::bogen::{
    Kurve,
    Teil::{Bogen, Linie},
};
#[path = "korbquer/fachwerk.rs"]
mod fachwerk;
#[path = "korbquer/schief.rs"]
mod schief;
#[path = "korbquer/sicht.rs"]
mod sicht;
#[cfg(test)]
#[path = "korbquer/tests.rs"]
mod tests;
pub(super) use schief::{hinweis, lesen};
pub(super) use sicht::eingabe;
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Eingabe {
    profil: String,
    beleg: String,
    laengs: String,
    pub(super) cot: f64,
    cot_max: f64,
    nu_t: f64,
    tef: f64,
    ring: bool,
    naht_kn: f64,
    schluss: String,
    rolle_min: f64,
    haken_min: f64,
    sigma_zug: f64,
    halter_kn: f64,
    enden: [Anschluss; 2],
}
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Anschluss {
    beleg: String,
    breite: f64,
    hoehe: f64,
    versatz: [f64; 2],
    fctd: f64,
    eta1: f64,
    quer: f64,
    stirn: f64,
    querhalt_kn: f64,
}
pub(super) fn ring(s: &Stuetze) -> bool {
    s.quer.as_ref().is_some_and(|q| q.ring)
}
// Naht nach Biegen in der Mitte des geraden Abschnitts, A/B gegenüberliegend.
pub(super) fn geschlossen(d: &Bemessung, t: &Detail, wechsel: bool) -> R<Kurve> {
    let k = &d.modell.korb;
    let a = k.c + k.buegel / 2.;
    let b = d.b - a;
    let h = d.h - a;
    let r = (t.rolle + k.buegel) / 2.;
    ok(
        b - a > 2. * r && h - a > 2. * r && t.schloss == 0.,
        "Ring passt nicht. Rolle, Querschnitt und separate Schlossstäbe prüfen.",
    )?;
    let mut teile = vec![];
    let mut p = [d.b / 2., a];
    let mut gerade = 0.;
    let start = p;
    for (i, zentrum) in [
        [a + r, a + r],
        [a + r, h - r],
        [b - r, h - r],
        [b - r, a + r],
    ]
    .into_iter()
    .enumerate()
    {
        let arc = Bogen {
            zentrum,
            r,
            start: -((i + 1) as f64) * PI / 2.,
            winkel: -PI / 2.,
        };
        let q = arc.pos(0.);
        gerade += dist(p, q);
        teile.push(Linie(p, q));
        p = arc.pos(1.);
        teile.push(arc);
    }
    gerade += dist(p, start);
    teile.push(Linie(p, start));
    if wechsel {
        for part in &mut teile {
            match part {
                Linie(a, b) => {
                    a[1] = d.h - a[1];
                    b[1] = d.h - b[1]
                }
                Bogen {
                    zentrum,
                    start,
                    winkel,
                    ..
                } => {
                    zentrum[1] = d.h - zentrum[1];
                    *start = -*start;
                    *winkel = -*winkel
                }
            }
        }
    }
    Ok(Kurve {
        teile,
        gerade_mm: gerade,
        bogen_mm: 2. * PI * r,
    })
}
fn haltepunkt(zentrum: Punkt, r: f64, start: f64, winkel: f64, p: Punkt, d: f64, db: f64) -> bool {
    let delta = dist(zentrum, p);
    let phi = (p[1] - zentrum[1]).atan2(p[0] - zentrum[0]);
    let a = ((phi - start) * winkel.signum()).rem_euclid(2. * PI);
    let tangente = r - (db + d) / 2.;
    delta <= tangente + 1e-6
        && delta >= tangente - 0.5
        && (delta < 1e-6 || a <= winkel.abs() + 1e-6 || 2. * PI - a <= 1e-6)
}
fn halt(
    s: &Stuetze,
    e: &mut Ergebnis,
    gruppen: &[(Kurve, f64, usize)],
    x: &[f64],
    q: &Eingabe,
) -> R<()> {
    let d = &s.daten;
    let k = &d.modell.korb;
    let t = &s.detail;
    let mut fix = vec![
        vec![];
        e.pos
            .iter()
            .find(|p| p.nr == "L1")
            .ok_or("L1 fehlt")?
            .zahl()
    ];
    let pts = d.achsen(t.innen)?;
    let mut hinweise = vec![];
    let mut fehler = vec![];
    for (i, (kurve, offset, art)) in gruppen.iter().enumerate() {
        let lagen: Vec<_> = x
            .iter()
            .enumerate()
            .filter(|(j, _)| *art == 2 || j % 2 == *art)
            .map(|(_, a)| *a + offset)
            .collect();
        if lagen.is_empty() {
            continue;
        }
        let mut hits = vec![];
        for part in &kurve.teile {
            let Bogen {
                zentrum,
                r,
                start,
                winkel,
            } = *part
            else {
                continue;
            };
            let mut gefasst = vec![];
            for l in e.pos.iter().filter(|p| p.nr == "L1" || p.nr == "L4") {
                for (j, &p) in l.stab.iter().enumerate() {
                    if l.von <= lagen[0] + 1e-6
                        && l.bis + 1e-6 >= *lagen.last().unwrap()
                        && l.d >= k.buegel
                        && haltepunkt(zentrum, r, start, winkel, p, l.d, k.buegel)
                    {
                        gefasst.push(format!("{}.{}", l.nr, j + 1));
                        if l.nr == "L1" {
                            fix[j].extend(&lagen)
                        }
                    }
                }
            }
            if gefasst.len() != 1 {
                fehler.push(format!("B{} · {:.0}° bei y/z {:.1}/{:.1} mm · {} statt eines anliegenden Längsstabs im Bogen",i+1,winkel.abs().to_degrees(),zentrum[0],zentrum[1],gefasst.len()))
            }
            hits.push(format!(
                "{:.0}° → {}",
                winkel.abs().to_degrees(),
                gefasst.join(", ")
            ))
        }
        hinweise.push(format!(
            "8.5 / 9.5.3 · B{} · {} Lagen, x {:.2} … {:.2} mm · {}",
            i + 1,
            lagen.len(),
            lagen[0],
            lagen.last().unwrap(),
            hits.join(" · ")
        ))
    }
    for h in hinweise {
        e.info(h)
    }
    for f in fehler {
        e.check(false, f)
    }
    let g = &d.modell.grenzen;
    let limit = (g.s_faktor * k.d).min(g.s_max).min(d.b).min(d.h);
    let nah = if d.modell.land == "DE" {
        (15. * k.buegel).min(150.)
    } else {
        t.rueckhalt
    };
    for (j, xx) in fix.iter_mut().enumerate() {
        xx.sort_by(f64::total_cmp);
        xx.dedup_by(|a, b| gleich(*a, *b));
        let p = pts[j];
        let rand = p[0].min(d.b - p[0]);
        let tiefe = p[1].min(d.h - p[1]);
        let ecke = gleich(rand, pts[0][0]) && gleich(tiefe, pts[0][1]);
        if xx.is_empty() {
            let weg = pts
                .iter()
                .filter(|pt| {
                    gleich(pt[0].min(d.b - pt[0]), pts[0][0])
                        && gleich(pt[1].min(d.h - pt[1]), pts[0][1])
                })
                .map(|&r| dist(p, r))
                .fold(f64::INFINITY, f64::min);
            e.check(
                !ecke && weg <= nah && q.ring,
                format!(
                    "L1.{} · kein belegter Rückhalt am geschlossenen Umfang",
                    j + 1
                ),
            );
            e.info(format!(
                "L1.{} · indirekt, {:.1} mm bis Eckstab · Grenze {nah:.1} mm",
                j + 1,
                weg
            ));
            continue;
        }
        let mut worst = 0f64;
        for w in xx.windows(2) {
            let ende = w[0] < t.zone_a.max(t.unten.stoss + k.c) - 1e-6
                || w[1] > d.l - t.zone_b.max(t.oben.stoss + k.c) + 1e-6;
            let zul = if ende { 0.6 * limit } else { limit };
            worst = worst.max((w[1] - w[0]) / zul);
        }
        let randab = xx[0].max(d.l - xx.last().unwrap());
        worst = worst.max(randab / (0.6 * limit));
        e.info(format!("9.5.3 · L1.{} y/z {:.1}/{:.1} mm · {} direkte Halterungen, Rand {:.2} mm · η {worst:.3}",j+1,p[0],p[1],xx.len(),randab));
        e.check(
            worst <= 1. + 1e-7,
            format!("L1.{} · Rückhalteabstand überschritten", j + 1),
        )
    }
    if !q.ring {
        e.offen("Bügel mit getrennten Haken · offene Seite nicht für Torsion anrechenbar. Schließdetail fachlich prüfen.")
    }
    Ok(())
}
pub(super) fn pruefen(
    s: &Stuetze,
    e: &mut Ergebnis,
    gruppen: &[(Kurve, f64, usize)],
    x: &[f64],
) -> R<()> {
    schief::pruefen(s, e)?;
    let Some(q) = &s.quer else { return Ok(()) };
    let d = &s.daten;
    let t = &s.detail;
    let de = d.modell.land == "DE";
    ok(
        da(&q.profil)
            && da(&q.beleg)
            && da(&q.schluss)
            && da(&q.laengs)
            && q.profil.contains(if de {
                "DIN EN 1992-1-1"
            } else {
                "ÖNORM B 1992-1-1"
            })
            && !q.profil.contains(if de { "ÖNORM" } else { "DIN EN" })
            && q.profil.chars().filter(char::is_ascii_digit).count() >= 10,
        "Länderprofil mit Ausgabe, Abschnitt, Geltung, Schließform und Spannungsbeleg ergänzen.",
    )?;
    ok(
        inhalt(q.rolle_min, 1., 2000.)
            && inhalt(q.haken_min, 1., 1000.)
            && inhalt(q.halter_kn, 0.001, 10000.)
            && inhalt(q.sigma_zug, 0., d.modell.fyk / d.modell.gamma_s),
        "Mindestmaße, Haltekraft und belegte maximale Grundzugspannung prüfen.",
    )?;
    e.info(format!(
        "{} · {} · {} · Grundzugspannung {:.3} MPa · {}",
        q.profil, q.beleg, q.schluss, q.sigma_zug, q.laengs
    ));
    e.check(
        t.rolle >= q.rolle_min && t.haken >= q.haken_min,
        "8.3/8.5 · projektbezogene Rollen- oder Hakenlänge unterschritten.",
    );
    if q.ring {
        ok(
            inhalt(q.naht_kn, 0.001, 10000.),
            "Bemessungswiderstand der Ringnaht erforderlich.",
        )?;
        e.offen("Geschweißter Sonderring · Eignung des Verfahrens, Nahtnachweis und nationale Zulässigkeit projektbezogen prüfen. Kein Regeldetail nach Bild 8.5.");
    }
    halt(s, e, gruppen, x, q)?;
    fachwerk::vergleich(s, e, x, q)
}
