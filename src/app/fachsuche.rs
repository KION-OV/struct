//! Die Suche springt vom Fachobjekt zum Werkzeug und zu seiner Lage im
//! Gesamtmodell. Indizes werden im selben UI-Durchlauf aufgelöst.
use super::*;
use crate::module::{BEWEHRUNG, WERK};
use holzwerk::Auswahl;

#[derive(Clone)]
pub(super) struct Fund {
    pub name: String,
    seite: usize,
    index: usize,
    quelle: String,
    werk: Option<Auswahl>,
    genau: bool,
}
fn normal(s: &str) -> String {
    s.to_lowercase()
        .replace('ä', "ae")
        .replace('ö', "oe")
        .replace('ü', "ue")
        .replace('ß', "ss")
}
impl App {
    pub(super) fn fachsuchen(&self, q: &str) -> Vec<Fund> {
        let mut v = vec![];
        if self.plan.bezug.beispiel || q.trim().is_empty() {
            return v;
        }
        let q = normal(q.trim());
        let begriffe: Vec<_> = q.split_whitespace().collect();
        let s = &self.stand;
        let mut add = |name: String,
                       kennung: &str,
                       seite: usize,
                       index: usize,
                       quelle: &str,
                       werk: Option<Auswahl>| {
            let genau = normal(kennung) == q;
            if !genau {
                if v.len() >= 12 {
                    return;
                }
                let name = normal(&name);
                if !begriffe.iter().all(|t| name.contains(t)) {
                    return;
                }
            } else if v.len() >= 24 {
                return;
            }
            v.push(Fund {
                name,
                seite,
                index,
                quelle: quelle.into(),
                werk,
                genau,
            })
        };
        if let Some(b) = &s.system.raumlasten {
            for (i, r) in b.raeume.iter().enumerate() {
                add(
                    format!(
                        "Raum · {} · {} · {} · {}",
                        r.titel(),
                        r.nutzung,
                        r.klasse,
                        r.aufbau
                    ),
                    &r.nummer,
                    2,
                    i,
                    r.traeger.first().map_or("", String::as_str),
                    None,
                );
            }
        }
        if let Some(h) = &s.holzwerk {
            for (i, g) in h.daten.werk.projekt.gruppen.iter().enumerate() {
                add(format!("Baugruppe · {}", g.id), &g.id, WERK, i, "", None);
                for (j, t) in g.teile.iter().enumerate() {
                    let id = t.objekt().unwrap_or_default();
                    let teil = format!("{} · {}", g.id, t.id);
                    add(
                        format!("Werkteil · {teil} · {}", t.material),
                        &t.id,
                        WERK,
                        i,
                        id,
                        Some(Auswahl::Teil(j)),
                    );
                    for (n, b) in t.bohrungen.iter().enumerate() {
                        add(
                            format!("Bohrung · {} · {teil} · Ø {} mm", b.id, b.achse.durchmesser),
                            &b.id,
                            WERK,
                            i,
                            id,
                            Some(Auswahl::Bohrung(j, n)),
                        );
                    }
                    for (n, a) in t.form.abtrag.iter().enumerate() {
                        let art = if a.schlitz { "Schlitz" } else { "Ausklinkung" };
                        add(
                            format!("{art} · {} · {teil}", a.id),
                            &a.id,
                            WERK,
                            i,
                            id,
                            Some(Auswahl::Abtrag(j, n)),
                        );
                    }
                }
                for (j, st) in g.stifte.iter().enumerate() {
                    add(
                        format!("Stift · {} · {} · {}", st.id, st.typ, g.id),
                        &st.id,
                        WERK,
                        i,
                        "",
                        Some(Auswahl::Stift(j)),
                    );
                }
            }
        }
        if let Some(b) = &s.bewehrung {
            for (id, art) in b.daten.bauteile() {
                let Some(i) = bewehrung::Bereich::ALLE.iter().position(|v| *v == art) else {
                    continue;
                };
                add(
                    format!("Bewehrung · {} · {id}", art.titel()),
                    &id,
                    BEWEHRUNG,
                    i,
                    &id,
                    None,
                )
            }
        }
        for (i, (name, a)) in s.stahlanschluss.iter().enumerate() {
            add(
                format!("Stahlanschluss · {name} · {}", a.bauteil),
                name,
                16,
                i,
                &a.bauteil,
                None,
            )
        }
        for (i, (name, a)) in s.holzanschluss.iter().enumerate() {
            add(
                format!("Holzanschluss · {name} · {}", a.stabkennung()),
                name,
                11,
                i,
                a.stabkennung(),
                None,
            )
        }
        if let Some(q) = &s.holzdetails {
            for id in q.kennungen() {
                add(
                    format!("Holzdetail · Kerben und Öffnungen · {id}"),
                    id,
                    20,
                    0,
                    id,
                    None,
                )
            }
        }
        if let Some(q) = &s.stuetzenfuss {
            for (i, id) in q.stuetzen.keys().enumerate() {
                add(format!("Stützenfuß · {id}"), id, 26, i, id, None)
            }
        }
        if let Some(g) = &s.gruendung {
            for (i, f) in g.fundamente.iter().enumerate() {
                add(format!("Fundament · {}", f.id), &f.id, 9, i, "", None)
            }
        }
        if let Some(g) = &s.baugrund {
            for (i, f) in g.schichten.iter().enumerate() {
                add(
                    format!("Baugrund · Schicht {} · {}", i + 1, f.name),
                    &f.name,
                    24,
                    i,
                    "",
                    None,
                )
            }
            for (j, w) in g.wasser.iter().enumerate() {
                let art = match (w.upl, w.hyd) {
                    (true, true) => "UPL und HYD",
                    (true, false) => "UPL",
                    (false, true) => "HYD",
                    _ => "Art offen",
                };
                add(
                    format!("Grundwasser · {} · {art}", w.name),
                    &w.name,
                    24,
                    g.schichten.len() + j,
                    "",
                    None,
                )
            }
        }
        if let Some(g) = &s.pfahlgruppe {
            for (i, (von, f)) in g.ziele().enumerate() {
                add(format!("Pfahlgruppe · {}", f.id), &f.id, 28, i, "", None);
                for (j, p) in f.pfaehle.iter().enumerate() {
                    add(
                        format!("Pfahl · {} · {} · {}", p.id, p.typ, f.id),
                        &p.id,
                        28,
                        von + j,
                        "",
                        None,
                    )
                }
            }
        }
        if let Some(g) = &s.system.stuetzwand {
            let (wand, sohle) = g.kennungen();
            add(
                format!("Stützwand · {wand} · Sohle {sohle}"),
                wand,
                32,
                0,
                wand,
                None,
            );
            for (i, fall) in g.faelle().iter().enumerate() {
                if !fall.is_empty() {
                    add(
                        format!("Stützwand · {wand} · Lastverteilung {fall}"),
                        fall,
                        32,
                        i + 1,
                        wand,
                        None,
                    )
                }
            }
        }
        v.sort_by_key(|t| !t.genau);
        v.truncate(10);
        v
    }
    pub(super) fn fund_oeffnen(&mut self, f: &Fund) {
        if self.raum.entwurf.aktiv() {
            self.melden("3D-Eingabe zuerst übernehmen oder mit Esc abbrechen.", true);
            return;
        }
        let referenz = self.stand.system.teile.iter().find(|t| t.id == f.quelle);
        self.wahl = referenz.map(|t| t.id.clone());
        if let Some(i) = self.plan.index(&f.quelle) {
            self.wahl = Some(f.quelle.clone());
            self.plan.aktiv = self.plan.teile[i].geschoss;
        }
        self.detailsprung(f.seite, f.index);
        if f.seite == WERK {
            self.module.werkziel = f.werk;
        }
        if f.seite == BEWEHRUNG {
            self.module.stabziel = Some((f.quelle.clone(), None));
        }
        self.raum
            .fach_finden(f.seite, f.index, f.werk, &f.quelle, &self.stand);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{baugrund, pfahlgruppe};

    #[test]
    fn wasser_und_pfaehle_werden_im_aktuellen_entwurf_aufgeloest() {
        let (p, mut s) = crate::module::tests::werk();
        let mut a = App::neu(&eframe::egui::Context::default(), p, false, None);
        let pfahl = |id: &str| pfahlgruppe::Pfahl {
            id: id.into(),
            ..Default::default()
        };
        let gruppe = |id: &str, pfaehle| pfahlgruppe::Gruppe {
            id: id.into(),
            pfaehle,
            ..Default::default()
        };
        s.pfahlgruppe = Some(pfahlgruppe::Eingabe {
            gruppen: vec![
                gruppe("Ost", vec![pfahl("P0")]),
                gruppe("Leer", vec![]),
                gruppe("West", vec![pfahl("P1"), pfahl("P2")]),
            ],
            ..Default::default()
        });
        s.baugrund = Some(baugrund::Eingabe {
            schichten: vec![Default::default(), Default::default()],
            wasser: vec![
                Default::default(),
                baugrund::Wasser {
                    name: "Hochwasser".into(),
                    hyd: true,
                    ..Default::default()
                },
            ],
            ..Default::default()
        });
        a.wiederherstellen(s);
        let w = a.fachsuchen("grundwasser hoch HYD");
        assert_eq!(w.len(), 1);
        assert_eq!((w[0].seite, w[0].index), (24, 3));
        a.fund_oeffnen(&w[0]);
        assert_eq!(a.platz.seite(), 24);
        let v = a.fachsuchen("West P2");
        assert_eq!(v.len(), 1);
        let p = a.stand.pfahlgruppe.as_ref().unwrap();
        assert_eq!(p.ziel(v[0].index), Some((2, Some(1))));
        assert_eq!(p.ziel(2), Some((2, None)));
        assert_eq!(p.ziel(6), None);
        a.fund_oeffnen(&v[0]);
        assert_eq!(a.platz.seite(), 28);
    }
}
