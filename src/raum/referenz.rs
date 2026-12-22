//! Rein zeichnerische PLAN-Objekte ohne eigene Steifigkeit. Die Darstellung
//! legt weder Knoten an noch ergänzt sie Höhen im statischen System.
use super::*;
use crate::plan::Bauteil;

pub(crate) fn kurz(id: &str) -> String {
    if id.chars().count() <= 19 {
        return id.to_owned();
    }
    let ende = id
        .chars()
        .rev()
        .take(7)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect::<String>();
    if id.starts_with('k') && id[1..].bytes().all(|x| x.is_ascii_hexdigit()) {
        format!("…{ende}")
    } else {
        format!("{}…{ende}", id.chars().take(8).collect::<String>())
    }
}

pub(crate) fn bezeichnung(id: &str, art: &str) -> String {
    let code = kurz(id);
    if art.is_empty() || code == id {
        code
    } else {
        format!("{art} · {code}")
    }
}

impl Szene {
    pub(super) fn referenz(&mut self, k: &Raum, d: &Daten, t: &Körper, q: &Bauteil) -> bool {
        if !matches!(
            q.art.as_str(),
            "Maß" | "Linie" | "Kreis" | "Leuchte" | "Luftauslass" | "Bodenaufbau" | "Treppe"
        ) {
            return false;
        }
        let ebene = d.p.geschosse.get(q.geschoss);
        let Some(z) = ebene
            .map(|f| f.ffb)
            .or_else(|| d.system.hoehen.get(&t.geschoss).copied())
        else {
            return false;
        };
        let mut a = [q.a.x, q.a.y, z];
        let mut b = [q.b.x, q.b.y, z];
        let mut r = vec![];
        let typ = q.art.as_str();
        let info = match typ {
            "Leuchte" | "Luftauslass" => {
                // Entspricht der Symbolhöhe in PLAN, keine vermessene Einbauhöhe.
                if let Some(h) = ebene {
                    a[2] += (h.licht - 0.08).max(0.06);
                    "PLAN-Symbol an der Geschossdecke · keine Einbauhöhe"
                } else {
                    "Nur Grundrisslage auf OK FFB · Einbauhöhe offen"
                }
            }
            "Bodenaufbau" => {
                let Some(trag) = q
                    .bezug
                    .as_ref()
                    .and_then(|id| d.p.teile.iter().find(|t| t.token == *id))
                else {
                    return false;
                };
                if trag.fach.kontur.len() < 3 || q.dicke <= 0. {
                    return false;
                }
                for umriss in std::iter::once(&trag.fach.kontur).chain(&trag.fach.aussparungen) {
                    r.push(umriss.iter().map(|p| [p[0], p[1], z]).collect::<Vec<_>>());
                }
                "Oberkante des Aufbaus und Öffnungsränder"
            }
            "Treppe" => {
                if q.hoehe <= 0. || q.dicke <= 0. || norm(minus(a, b)) < 1e-6 {
                    return false;
                }
                let u = mal(einheit(kreuz([0., 0., 1.], minus(b, a))), q.dicke * 0.5);
                b[2] += q.hoehe;
                r.push(vec![minus(a, u), minus(b, u), plus(b, u), plus(a, u)]);
                "Laufumriss von Geschoss zu Geschoss · ohne Stufenteilung"
            }
            "Kreis" => {
                let rad = norm(minus(b, a));
                r.push(
                    (0..96)
                        .map(|i| {
                            let (s, c) = (i as f64 * std::f64::consts::TAU / 96.).sin_cos();
                            plus(a, [rad * c, rad * s, 0.])
                        })
                        .collect(),
                );
                "Zeichnung auf OK FFB"
            }
            _ => "Zeichnung auf OK FFB",
        };
        self.referenzen += 1;
        if !k.referenzen {
            return true;
        }
        let key = self.teil(
            &q.token,
            format!(
                "{} · {} · {}\n{info}\n{} · Referenz ohne eigenes FE-Element",
                q.token,
                typ,
                t.geschoss,
                ort(a)
            ),
            None,
        );
        let farbe = [126, 142, 163];
        if matches!(typ, "Leuchte" | "Luftauslass") {
            self.marke(
                a,
                key,
                None,
                if typ == "Leuchte" {
                    [184, 127, 13]
                } else {
                    [51, 113, 152]
                },
                if typ == "Leuchte" { "Licht" } else { "Luft" },
            );
            self.namen.push((a, q.token.clone()));
        } else {
            for rand in r {
                for (&u, &v) in rand.iter().zip(rand.iter().cycle().skip(1)) {
                    self.linie(u, v, farbe, key, 1.3)
                }
            }
            if matches!(typ, "Linie" | "Maß" | "Treppe") {
                self.linie(a, b, farbe, key, 1.2)
            }
            self.namen.push((mitte(a, b), q.token.clone()));
        }
        true
    }
}
