//! Eingaben, Zeichnung und prüfbare Einzelwerte der Anschlussgruppe.
use super::*;
use eframe::egui::{self, DragValue, Ui};
use nachweis::Fallwert;

fn de(v: f64) -> String {
    format!("{:.3}", if v.abs() < 0.0005 { 0. } else { v }).replace('.', ",")
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(v)
            .char_limit(360)
            .desired_width(ui.available_width()),
    );
}
fn zahl(ui: &mut Ui, name: &str, v: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(v).speed(schritt).max_decimals(7));
    });
}
fn anzahl(ui: &mut Ui, name: &str, v: &mut usize) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(v).speed(0.1));
    });
}
fn optional(ui: &mut Ui, name: &str, x: &mut Option<f64>) {
    let mut aktiv = x.is_some();
    if ui.checkbox(&mut aktiv, name).changed() {
        *x = aktiv.then_some(0.);
    }
    if let Some(y) = x {
        ui.add(DragValue::new(y).speed(0.2).max_decimals(6));
    }
}
fn auswahl<T: Copy + PartialEq>(ui: &mut Ui, name: &str, v: &mut T, optionen: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        let text = optionen
            .iter()
            .find(|(k, _)| *k == *v)
            .map_or("Offen", |(_, t)| *t);
        egui::ComboBox::from_id_salt(ui.next_auto_id())
            .selected_text(text)
            .show_ui(ui, |ui| {
                for &(k, t) in optionen {
                    ui.selectable_value(v, k, t);
                }
            });
    });
}
const DAUER: [Zeit; 6] = [
    Zeit::Staendig,
    Zeit::Lang,
    Zeit::Mittel,
    Zeit::Kurz,
    Zeit::Wind,
    Zeit::SehrKurz,
];
fn zeit(ui: &mut Ui, v: &mut Zeit) {
    auswahl(ui, "Lasteinwirkungsdauer", v, &DAUER.map(|x| (x, x.text())))
}
fn grundlage(ui: &mut Ui, v: &mut Eingabe, s: &System) {
    if let Some(n) = &s.norm {
        ui.label(format!(
            "Einwirkungen · {} · {} · Generation {}",
            n.country, n.region, n.generation
        ));
        if (v.land != n.country || v.region != n.region)
            && ui
                .button("Ort übernehmen und Dauerklassen neu zuordnen")
                .clicked()
        {
            v.setze_land(&n.country, &n.region);
            v.abgleichen(&n.aktionen)
        }
    } else {
        ui.label("Ohne Einwirkungsgrundlage ist nur die manuelle Bemessung verfügbar.");
        ui.horizontal_wrapped(|ui| {
            for land in ["DE", "AT"] {
                if ui.selectable_label(v.land == land, land).clicked() && v.land != land {
                    v.setze_land(land, "")
                }
            }
        });
        text(ui, "Bundesland", &mut v.region);
    }
    ui.label(&v.regelwerk);
    text(ui, "Geltung im Projekt und Ausgabestand", &mut v.geltung);
    if let Some(p) = &mut v.at {
        ui.label("Österreich · Projektparameter aus den zutreffenden Fundstellen. Die Grundanforderungen der EN bleiben wirksam.");
        zahl(ui, "γM für Verbindungen", &mut p.gamma_v, 0.01);
        zahl(ui, "γM für das Holz", &mut p.gamma_h, 0.01);
        zahl(
            ui,
            "Seilwirkung höchstens als Anteil am Johansen-Wert",
            &mut p.max_seil,
            0.01,
        );
        zahl(
            ui,
            "Zusätzlicher Reihenfaktor bis 1",
            &mut p.reihenfaktor,
            0.01,
        );
        anzahl(ui, "Mindestzahl der Stifte", &mut p.min_stifte);
        anzahl(ui, "Mindestzahl der Scherflächen", &mut p.min_fugen);
        text(ui, "Fundstellen der Beiwerte und Anzahlen", &mut p.beleg);
        ui.label("Zusätzliche Mindestabstände in mm · 0 setzt nur die EN-Grenze an.");
        for (z, w) in ["a₁", "a₂", "a₃,t", "a₃,c", "a₄,t", "a₄,c"]
            .into_iter()
            .zip(&mut p.abstand_mm)
        {
            zahl(ui, z, w, 0.5)
        }
        text(ui, "Abstände und Lochspiel belegen", &mut p.abstandsbeleg);
        text(
            ui,
            "Anwendbarkeit der Verfahren nach Abschnitten 8 und 10 belegen",
            &mut p.nachweisverfahren,
        );
    } else if v.de() {
        ui.label("γM = 1,3 für Verbindungen und Holz. DIN-NA · NCI zu 8 und Einbaubedingungen berücksichtigen.");
    }
}
fn holz(ui: &mut Ui, h: &mut Holz, deutsch: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Kennwerte aus Klasse");
        if ui.button("C24").clicked() {
            h.beladen(false)
        }
        if ui.button("GL24h").clicked() {
            h.beladen(true)
        }
    });
    text(ui, "Nadelholz · Klasse", &mut h.klasse);
    text(ui, "Produkt und Kennwertbeleg", &mut h.beleg);
    zahl(ui, "ρk in kg/m³", &mut h.rho, 1.);
    for (name, k) in [
        ("ft,0,k", &mut h.ft0),
        ("ft,90,k", &mut h.ft90),
        ("fc,90,k", &mut h.fc90),
        ("fv,k", &mut h.fv),
    ] {
        zahl(ui, &format!("{name} in N/mm²"), k, 0.01)
    }
    auswahl(
        ui,
        "Nutzungsklasse",
        &mut h.nk,
        &[(1, "1"), (2, "2"), (3, "3")],
    );
    if !deutsch {
        ui.label("Österreich · kmod für diese Nutzungsklasse");
        for (z, k) in DAUER.into_iter().zip(&mut h.kmod_at) {
            zahl(ui, z.text(), k, 0.01)
        }
        optional(ui, "Belegtes F90,Rd je Holzteil in kN", &mut h.quer_at_kn);
    } else if h.nk > 0 {
        ui.label(format!(
            "kmod · ständig bis sehr kurz, einschließlich Wind · {}",
            DAUER.map(|z| de(h.kmod(z, true))).join(" / ")
        ));
    }
    ui.label("Querzug wird mit den Stiftkräften je Holzteil geprüft. Bei größeren Schnittkräften den höchsten Betrag beider Seiten ergänzen.");
    zahl(
        ui,
        "Größere Seitenquerkraft in kN",
        &mut h.seitenkraft_kn,
        0.1,
    );
    optional(
        ui,
        "Nachbaranschluss mit lichtem Abstand in mm",
        &mut h.nachbar_mm,
    );
    if h.nachbar_mm.is_some() && deutsch {
        ui.checkbox(
            &mut h.mehrere_nachbarn,
            "Mehr als zwei benachbarte Gruppen im Bereich von 2 h",
        );
    }
    text(
        ui,
        "Krafteinleitung, Nachbargruppen und Querzug belegen",
        &mut h.querbeleg,
    );
}
fn aufbau(ui: &mut Ui, v: &mut Eingabe) {
    let deutsch = v.de();
    auswahl(
        ui,
        "Verbindung",
        &mut v.aufbau,
        &[
            Aufbau::HolzEin,
            Aufbau::HolzZwei,
            Aufbau::BlechEin,
            Aufbau::BlechAussen,
            Aufbau::BlechInnen,
        ]
        .map(|x| (x, x.text())),
    );
    zahl(
        ui,
        "Dicke einer Lasche oder eines Blechs in mm",
        &mut v.lasche.t_mm,
        0.5,
    );
    text(
        ui,
        "Material und Geometrie der Gegenseite",
        &mut v.lasche.beleg,
    );
    if v.aufbau == Aufbau::BlechInnen {
        zahl(
            ui,
            "Mittige Schlitzbreite in mm",
            &mut v.lasche.schlitz_mm,
            0.1,
        )
    }
    if v.aufbau.holz() {
        zahl(
            ui,
            "Faserrichtung ab +u nach +v in Grad",
            &mut v.lasche.winkel_grad,
            1.,
        );
        auswahl(
            ui,
            "Lastweiterleitung in der Lasche",
            &mut v.lasche.ableitung,
            &[(Ende::A, "Zum Anfang (−u′)"), (Ende::B, "Zum Ende (+u′)")],
        );
        ui.label("Abstand von der äußersten Stiftachse bis zum jeweiligen Rand in Laschenkoordinaten, in mm.");
        for (name, x) in [
            "Längs am Anfang",
            "Längs am Ende",
            "Quer unten",
            "Quer oben",
        ]
        .into_iter()
        .zip(&mut v.lasche.rand_mm)
        {
            zahl(ui, name, x, 1.)
        }
        ui.separator();
        holz(ui, &mut v.lasche.holz, deutsch);
    }
}
fn mittel(ui: &mut Ui, v: &mut Eingabe) {
    let deutsch = v.de();
    let c = &mut v.stift;
    let alt = c.art;
    auswahl(
        ui,
        "Verbindungsmittel",
        &mut c.art,
        &[
            Mittel::Bolzen,
            Mittel::Passbolzen,
            Mittel::Stabduebel,
            Mittel::Schraube,
        ]
        .map(|x| (x, x.text())),
    );
    if alt != c.art {
        c.seil = false;
        c.bolzen_geeignet = false;
        c.quelle.clear();
        c.schraube.zug = false
    }
    text(ui, "Produkt, Zulassung und Fundstelle", &mut c.quelle);
    zahl(ui, "Nenndurchmesser in mm", &mut c.d, 0.1);
    if !v.aufbau.holz() {
        zahl(ui, "Bohrung im Stahl in mm", &mut c.loch_stahl_mm, 0.1)
    }
    if c.art == Mittel::Bolzen || c.art == Mittel::Schraube {
        ui.checkbox(
            &mut c.seil,
            "Seilwirkung bei Scherung ohne äußeren Zug ansetzen",
        );
    }
    if c.art == Mittel::Schraube {
        let z = &mut c.schraube;
        zahl(ui, "Kerndurchmesser in mm", &mut z.kern_mm, 0.1);
        zahl(ui, "Eindringtiefe in mm", &mut z.eindringung_mm, 1.);
        zahl(
            ui,
            "Wirksames Gewinde im Hauptholz in mm",
            &mut z.gewinde_mm,
            1.,
        );
        zahl(
            ui,
            "Glatter Schaft im Hauptholz in mm",
            &mut z.glatter_anteil_mm,
            1.,
        );
        ui.checkbox(
            &mut z.gleich_d,
            "Glatter Schaft und Gewindeaußendurchmesser sind gleich",
        );
        ui.checkbox(
            &mut z.vorgebohrt,
            "Schraube nach Herstellerangabe vorgebohrt",
        );
        ui.checkbox(&mut z.selbstbohrend, "Selbstbohrende Schraube");
        zahl(
            ui,
            "Führungsloch im Gewindebereich in mm",
            &mut z.fuehrung_mm,
            0.1,
        );
        ui.label("EC5 10.4.5 · Schaftloch passend zum glatten Schaft. Führungsloch im Gewinde etwa 0,7 d. Bei ρ über 500 kg/m³ Prüfung belegen.");
        text(ui, "Bohrgeometrie und Montagebeleg", &mut z.bohrbeleg);
        if deutsch && v.aufbau == Aufbau::BlechEin {
            optional(
                ui,
                "Produktnachweis F90,Rd in kN bei mehreren Spalten",
                &mut z.quer_blech_rd_kn,
            );
        }
        zahl(ui, "My,Rk in Nmm laut Produktbeleg", &mut z.my_rk_nmm, 10.);
        zahl(ui, "Kopfdurchmesser in mm", &mut z.kopf_mm, 0.1);
        ui.checkbox(&mut z.zug, "Zentrischen Schraubenzug in +w nachweisen");
        if c.seil || z.zug {
            if v.aufbau.holz() {
                zahl(ui, "fhead,k in N/mm²", &mut z.fhead, 0.1);
                zahl(ui, "Bezugsrohdichte in kg/m³", &mut z.rho_a, 1.);
            } else {
                zahl(ui, "Kopfabriss Rk in kN", &mut z.kopfabriss_rk_kn, 0.1)
            }
        }
        if z.zug {
            zahl(
                ui,
                "Bemessungswiderstand des Stahls in kN",
                &mut z.stahl_rd_kn,
                0.1,
            );
            if !v.aufbau.holz() {
                optional(
                    ui,
                    "Axiales Blockscheren der Gruppe · Rd in kN",
                    &mut z.block_axial_rd_kn,
                );
                text(
                    ui,
                    "Nachweis für alle Lastsätze und Interaktion",
                    &mut z.blockbeleg,
                );
            }
        }
    } else {
        zahl(ui, "fu,k in N/mm²", &mut c.fu, 1.);
        zahl(ui, "Bohrung im Holz in mm", &mut c.loch_holz_mm, 0.1);
        if c.art.scheibe() {
            zahl(ui, "Scheibendurchmesser in mm", &mut c.scheibe_mm, 0.1);
            zahl(ui, "Scheibenloch in mm", &mut c.scheibenloch_mm, 0.1);
            zahl(ui, "Scheibendicke in mm", &mut c.scheibendicke_mm, 0.1);
        }
        if c.art == Mittel::Bolzen && deutsch {
            ui.checkbox(
                &mut c.bolzen_geeignet,
                "Zulässigkeit für Steifigkeit und Formbeständigkeit geprüft",
            );
        }
    }
    if c.seil || c.schraube.zug {
        zahl(
            ui,
            "Zugwiderstand Rk des Schafts in kN",
            &mut c.zug_rk_kn,
            0.1,
        )
    }
}

fn raster(ui: &mut Ui, v: &mut Eingabe) {
    ui.label("u ab Hirnholz in den Stab, v ab Unterkante. Für einen Versatz u jeder Reihe einzeln setzen.");
    let mut loeschen = None;
    for (i, r) in v.reihen.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Reihe {}", i + 1));
                if ui.small_button("Entfernen").clicked() {
                    loeschen = Some(i)
                }
            });
            zahl(ui, "Beginn u in mm", &mut r.u_mm, 1.);
            zahl(ui, "Höhe v in mm", &mut r.v_mm, 1.);
            anzahl(ui, "Stiftzahl", &mut r.anzahl);
            if r.anzahl > 1 {
                zahl(ui, "Teilung a₁ in mm", &mut r.a1_mm, 1.)
            }
        });
    }
    if let Some(i) = loeschen {
        v.reihen.remove(i);
    }
    if v.reihen.len() < 64 && ui.button("Reihe hinzufügen").clicked() {
        let mut r = v.reihen.last().cloned().unwrap_or(Reihe {
            anzahl: 1,
            ..Default::default()
        });
        r.v_mm = 0.;
        v.reihen.push(r);
    }
}
fn lasten(ui: &mut Ui, v: &mut Eingabe, s: &System) {
    auswahl(
        ui,
        "Lasten",
        &mut v.manuell,
        &[
            (false, "FEM am Stabende"),
            (true, "Manuelle Bemessungswerte"),
        ],
    );
    if v.manuell {
        ui.label("Je Satz gleichzeitig wirkende, bereits gewichtete STR-Werte am Schwerpunkt der Gruppe. Zug in Stiftachse ist nur für Schrauben möglich.");
        let mut loeschen = None;
        for (i, f) in v.saetze.iter_mut().enumerate() {
            ui.push_id(i, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(format!("Satz {}", i + 1));
                    if ui.small_button("Entfernen").clicked() {
                        loeschen = Some(i)
                    }
                });
                text(ui, "Bezeichnung", &mut f.name);
                zeit(ui, &mut f.kled);
                zahl(ui, "Fu in kN", &mut f.fu_kn, 0.1);
                zahl(ui, "Fv in kN", &mut f.fv_kn, 0.1);
                zahl(ui, "Mw in kNm", &mut f.m_knm, 0.01);
                zahl(ui, "Zug in +w in kN", &mut f.zug_kn, 0.1);
                text(ui, "Berechnung, Einwirkungen und KLED", &mut f.beleg);
            });
        }
        if let Some(i) = loeschen {
            v.saetze.remove(i);
        }
        if v.saetze.len() < 512 && ui.button("Bemessungssatz ergänzen").clicked() {
            v.saetze.push(Hand::default())
        }
    } else if let Some(n) = &s.norm {
        ui.label("Automatisch aus den gleichzeitigen Endkräften je STR-Kombination. Die kürzeste aktive Einwirkungsdauer entscheidet.");
        if ui.button("Grundlasten neu abgleichen").clicked() {
            v.abgleichen(&n.aktionen)
        }
        for (name, d) in &mut v.dauer {
            ui.push_id(name, |ui| {
                ui.strong(name);
                if n.aktionen.get(name).is_some_and(|x| x.art == Art::G) {
                    ui.label(&d.quelle);
                } else {
                    zeit(ui, &mut d.kled);
                    text(ui, "KLED begründen", &mut d.quelle);
                }
            });
        }
    } else {
        ui.label("Zuerst unter Lasten die Einwirkungskombinationen einrichten.");
    }
}

fn zahlen(ui: &mut Ui, e: &Auswertung, a: &Fallwert, stiftnr: &mut usize) {
    let x = &a.last;
    ui.label(format!(
        "{} · kmod {} · {}",
        x.kled.text(),
        de(a.kmod),
        x.beleg
    ));
    if let Some(z) = x.endwerte {
        ui.label(format!(
            "Stabschnitt N, Vy, Vz in kN · {} / {} / {} · Mt, My, Mz in kNm · {} / {} / {}",
            de(z[0]),
            de(z[1]),
            de(z[2]),
            de(z[3]),
            de(z[4]),
            de(z[5])
        ));
        ui.label(format!("Mw am Achspunkt {} kNm", de(x.m_ursprung_knm)));
    }
    ui.label(format!(
        "Im Gruppenschwerpunkt · Fu {} kN · Fv {} kN · Mw {} kNm · Zug {} kN",
        de(x.fu_kn),
        de(x.fv_kn),
        de(x.m_knm),
        de(x.zug_kn)
    ));
    for z in &a.sperren {
        ui.colored_label(ui.visuals().error_fg_color, z);
    }
    if let Some(max) = a.maximal {
        if max > 1. {
            ui.colored_label(ui.visuals().error_fg_color, "Grenze überschritten");
        }
        ui.strong(format!("η {} · {}", de(max), a.massgebend));
    }
    let st = &e.stift;
    ui.collapsing("Fließmoment, Scherfugen und Seilwirkung", |ui| {
        ui.label(format!(
            "d effektiv {} mm · My,Rk {} Nmm · {} Scherfugen je Stift",
            de(st.d_eff_mm),
            de(st.my_rk_nmm),
            e.bild.fugen
        ));
        ui.label(format!(
            "Holzdicke in der Rechnung {} mm · Faktor bei Einzelstift {}",
            de(st.t_haupt_mm),
            de(st.einzel_faktor)
        ));
        if let Some(g) = st.blechanteil {
            ui.label(format!("Anteil dickes Blech {}", de(g)));
        }
        for (k, y) in &st.axiale_grenzen_kn {
            ui.label(format!("{k} · Rk {} kN", de(*y)));
        }
        ui.label(format!(
            "Axialfaktor {} · Fax,Rk je Stift {} kN · Seilanteil höchstens {}",
            de(st.axialfaktor),
            de(st.fax_rk_kn),
            de(st.seil_max)
        ));
        if a.zug_rd_kn > 0. {
            ui.label(format!("Schraubenzug · Gruppe Rd {} kN", de(a.zug_rd_kn)));
        }
    });
    for k in &a.anordnung {
        ui.collapsing(format!("{} · Abstände und Reihen", k.seite), |ui| {
            for d in k.engste.values() {
                let name = format!(
                    "{} · {}{} · {} / {} mm vorhanden / erforderlich",
                    d.art,
                    d.stift,
                    d.nachbar.map_or_else(String::new, |j| format!("–{j}")),
                    de(d.vorhanden_mm),
                    de(d.erforderlich_mm)
                );
                if d.knapp() {
                    ui.colored_label(ui.visuals().error_fg_color, name);
                } else {
                    ui.label(name);
                }
            }
            if a.sperren.is_empty() {
                for (i, r) in k.reihen.iter().enumerate() {
                    ui.label(format!(
                        "Reihe {} · Stifte {:?} · n effektiv ∥ {} · F∥ {} kN · Rd {} kN · η∥ {}",
                        i + 1,
                        r.stifte,
                        de(r.nef_parallel),
                        de(r.parallel_kn),
                        de(r.widerstand_kn),
                        de(r.eta)
                    ));
                }
            }
        });
    }
    for z in &a.netto {
        ui.collapsing(format!("{} · Nettozug nach 5.2 und 6.1.2", z.seite), |ui| {
            ui.label(format!(
                "Stifte {:?} · a₁,min {} mm · Nettofläche {} mm² · ft,0,d {} N/mm²",
                z.stifte,
                de(z.a1_mm),
                de(z.flaeche_mm2),
                de(z.ft0d_mpa)
            ));
            ui.label(format!(
                "Faktor für Zusatzmoment {} · je Holzteil {} / {} kN · η {}",
                de(z.faktor),
                de(z.kraft_kn),
                de(z.rd_kn),
                de(z.eta)
            ));
        });
    }
    for q in &a.quer {
        ui.collapsing(
            format!("{} · Querzug {} · {}", q.seite, q.rand, q.verfahren),
            |ui| {
                ui.label(format!(
                    "F90,Ed {} kN · he {} mm · ar {} mm · tef {} mm",
                    de(q.kraft_kn),
                    de(q.he_mm),
                    de(q.ar_mm),
                    de(q.tef_mm)
                ));
                if let (Some(r), Some(eta)) = (q.rd_kn, q.eta) {
                    ui.label(format!(
                        "ks {} · kr {} · kg {} · Rd {} kN · η {}",
                        de(q.ks),
                        de(q.kr),
                        de(q.kg),
                        de(r),
                        de(eta)
                    ));
                }
            },
        );
    }
    if let Some(q) = &a.block {
        ui.collapsing("Ausbruch am Hirnholz · Anhang A", |ui| {
            ui.label(format!(
                "Modus {} · Lnet,t {} mm · Lnet,v {} mm · Anet,t {} mm² · Anet,v {} mm²",
                q.modus,
                de(q.l_t_mm),
                de(q.l_v_mm),
                de(q.netto_t_mm2),
                de(q.netto_v_mm2)
            ));
            ui.label(format!(
                "Je Holzteil · {} / {} kN · η {}",
                de(q.kraft_kn),
                de(q.rd_kn),
                de(q.eta)
            ));
        });
    }
    if a.stifte.is_empty() {
        return;
    }
    *stiftnr = (*stiftnr).min(a.stifte.len() - 1);
    let stift = |i: usize| format!("Stift {} · η {}", i + 1, de(a.stifte[i].eta));
    egui::ComboBox::from_id_salt("ec5-stift")
        .selected_text(stift(*stiftnr))
        .show_ui(ui, |ui| {
            for i in 0..a.stifte.len() {
                ui.selectable_value(stiftnr, i, stift(i));
            }
        });
    let y = &a.stifte[*stiftnr];
    ui.label(format!(
        "Fu / Fv · {} / {} kN · Reihenfaktor {} · Rd je Stift {} kN",
        de(y.kraft_kn[0]),
        de(y.kraft_kn[1]),
        de(y.reihenfaktor),
        de(y.rd_kn)
    ));
    ui.label(format!(
        "η Scherung {} · η Zug {} · η Nachweis {}",
        de(y.eta_quer),
        de(y.eta_zug),
        de(y.eta)
    ));
    for (i, name) in ["Hauptholz", "Lasche"].into_iter().enumerate() {
        if let (Some(g), Some(fh)) = (y.fuge.winkel_grad[i], y.fuge.fh_mpa[i]) {
            ui.label(format!(
                "{name} · Kraftwinkel {}° · fh,k {} N/mm²",
                de(g),
                de(fh)
            ));
        }
    }
    ui.strong(format!(
        "Je Fuge · Rk {} kN · {}",
        de(y.fuge.rk_kn),
        y.fuge.massgebend.join(" / ")
    ));
    for w in &y.fuge.modi {
        ui.label(format!(
            "{} · Johansen {} + Seil {} = {} kN",
            w.gl,
            de(w.johansen_kn),
            de(w.seil_kn),
            de(w.rk_kn)
        ));
    }
}

fn stabauswahl(ui: &mut Ui, bez: &str, stab: &mut String, ids: &[&str]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(bez);
        egui::ComboBox::from_id_salt(ui.next_auto_id())
            .selected_text(stab.as_str())
            .show_ui(ui, |ui| {
                for &id in ids {
                    ui.selectable_value(stab, id.into(), id);
                }
            });
    });
}

#[derive(Default)]
pub struct Sicht {
    id: String,
    neu: String,
    stab: String,
    letzte_wahl: Option<String>,
    fall: usize,
    wahl: usize,
    cache: Option<(String, R<Auswertung>)>,
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        liste: &mut Liste,
        wahl: Option<&str>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Holzanschlüsse");
        ui.label("EC5 · Stiftgruppen an den Enden gerader Holzstäbe");
        let ids = s
            .teile
            .iter()
            .filter(|t| {
                !t.flaeche
                    && t.rolle == Rolle::Tragend
                    && t.bogen.is_none()
                    && t.stahlprofil.is_none()
                    && t.kaltprofil.is_none()
                    && t.beton_gurt.is_none()
            })
            .map(|t| t.id.as_str())
            .collect::<Vec<_>>();
        if wahl != self.letzte_wahl.as_deref() {
            self.letzte_wahl = wahl.map(str::to_string);
            if let Some(neu) = wahl.filter(|id| ids.contains(id)) {
                self.stab = neu.into();
                if let Some((id, _)) = liste.iter().find(|(_, v)| v.bauteil == neu) {
                    self.id = id.clone();
                }
            }
        }
        if !ids.contains(&self.stab.as_str()) {
            self.stab = ids.first().copied().unwrap_or_default().into();
        }
        if !liste.contains_key(&self.id) {
            self.id = liste.keys().next().cloned().unwrap_or_default()
        }
        if !liste.is_empty() {
            egui::ComboBox::from_id_salt("ec5-anschluss-id")
                .selected_text(&self.id)
                .show_ui(ui, |ui| {
                    for (id, v) in liste.iter() {
                        ui.selectable_value(
                            &mut self.id,
                            id.clone(),
                            format!("{id} · {} · {:?}", v.bauteil, v.ende),
                        );
                    }
                });
        }
        if ids.is_empty() {
            ui.label("Zuerst einen tragenden Holzstab anlegen.");
        } else {
            egui::CollapsingHeader::new("Anschluss anlegen oder kopieren")
                .default_open(liste.is_empty())
                .show(ui, |ui| {
                    stabauswahl(ui, "Stab", &mut self.stab, &ids);
                    text(ui, "Eindeutige Bezeichnung", &mut self.neu);
                    let name = self.neu.trim().to_owned();
                    if name.is_empty() {
                        return;
                    }
                    if liste.contains_key(&name) {
                        ui.label("Diese Bezeichnung ist bereits vergeben.");
                        return;
                    }
                    let eintrag = if ui.button("Neu anlegen").clicked() {
                        Some(Eingabe::neu(s, &self.stab))
                    } else if !liste.is_empty()
                        && ui.button("Auswahl ohne Bestätigung kopieren").clicked()
                    {
                        liste.get(&self.id).cloned().map(|mut v| {
                            v.bauteil = self.stab.clone();
                            v.bestaetigt.clear();
                            v.randbedingungen = false;
                            v
                        })
                    } else {
                        None
                    };
                    if let Some(v) = eintrag {
                        liste.insert(name.clone(), v);
                        self.id = name;
                        self.neu.clear();
                    }
                });
        }
        if liste.is_empty() {
            return;
        }
        if ui.small_button("Diesen Anschluss entfernen").clicked() {
            liste.remove(&self.id);
            self.cache = None;
            return;
        }
        if liste.get(&self.id).is_some_and(|wahl| {
            liste
                .iter()
                .any(|(id, v)| *id != self.id && wahl.bauteil == v.bauteil && wahl.ende == v.ende)
        }) {
            ui.colored_label(ui.visuals().warn_fg_color,"Mehrere Anschlüsse am selben Stabende. Jeder automatische Nachweis setzt die gesamte Endlast an. Bei gemeinsamem Lastabtrag die Kräfte aufteilen und Nachbargruppen berücksichtigen.");
        }
        let Some(v) = liste.get_mut(&self.id) else {
            return;
        };
        ui.push_id(("anschluss",&self.id),|ui|{
            stabauswahl(ui,"Zugeordneter Stab",&mut v.bauteil,&ids);
            if let Some(t)=s.teile.iter().find(|t|t.id==v.bauteil){
                ui.label(format!("{} · {} · b × h = {:.1} × {:.1} mm",t.geschoss,t.material,1000.*t.b,1000.*t.h));
            }
            auswahl(ui,"Stabende",&mut v.ende,&[(Ende::A,"A · Anfang"),(Ende::B,"B · Ende")]);
            auswahl(ui,"Lokale Ebene",&mut v.ebene,&[(Ebene::XZ,"xz · v = +z"),(Ebene::XY,"xy · v = +y")]);
            zahl(ui,"Holzüberstand bis Achspunkt in mm",&mut v.ueberstand_mm,1.);
            ui.collapsing("Norm und Projekt",|ui|grundlage(ui,v,s));
            let deutsch=v.de();
            ui.collapsing("Hauptholz",|ui|holz(ui,&mut v.haupt,deutsch));
            ui.collapsing(format!("Aufbau · {}",v.aufbau.text()),|ui|aufbau(ui,v));
            ui.collapsing(format!("Verbindungsmittel · {}",v.stift.art.text()),|ui|mittel(ui,v));
            ui.collapsing(format!("Anordnung · {} Reihen",v.reihen.len()),|ui|raster(ui,v));
            ui.collapsing(if v.manuell{"Manuelle Lasten"}else{"FEM und Dauerklassen"},|ui|lasten(ui,v,s));
            text(ui,"Lastpfad und Montagebeleg",&mut v.lastpfad);
            ui.checkbox(&mut v.randbedingungen,"Nadelholz, Lastpfad, Achsen, Montage, Randbedingungen und gleich steife Scherfugen geprüft");
        });
        let Some(t) = s.teile.iter().find(|t| t.id == v.bauteil) else {
            ui.colored_label(ui.visuals().error_fg_color, "Der zugeordnete Stab fehlt.");
            return;
        };
        let key = v.schluessel(run, &self.id);
        let mut bereit = key == v.bestaetigt;
        if !bereit {
            self.cache = None;
            v.bestaetigt.clear();
            if let Err(e) = v.pruefen(t, s) {
                ui.colored_label(ui.visuals().warn_fg_color, e);
            } else if run.is_empty() || (!v.manuell && s.bestaetigt != run) {
                ui.label("Zuerst den Systemstand in Netz und Lauf bestätigen.");
            } else if ui
                .button("Anschlussdaten für diesen Systemstand bestätigen")
                .clicked()
            {
                v.bestaetigt = key.clone();
                bereit = true
            }
        }
        ui.small(UMFANG);
        if !bereit || !v.manuell && (fem.is_none() || s.bestaetigt != run) {
            self.cache = None;
            if bereit {
                ui.label("Aktuellen Systemstand bestätigen und den linearen Gebäudelauf rechnen.");
            }
            if let Ok(b) = Bild::aus(v, t) {
                zeichnung::zeichnen(ui, v, &b, None, &mut self.wahl)
            }
            return;
        }
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let r = rechnen(&self.id, v, t, run, s, fem);
            self.fall = r
                .as_ref()
                .ok()
                .and_then(|e| {
                    e.massgebend
                        .or_else(|| e.faelle.iter().position(|f| !f.sperren.is_empty()))
                })
                .unwrap_or_default();
            self.wahl = 0;
            self.cache = Some((key, r));
        }
        match &self.cache.as_ref().unwrap().1 {
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Ok(e) => {
                ui.separator();
                ui.heading("Rechenwerte");
                if !e.gesperrt.is_empty() {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!(
                            "Kein Gesamtergebnis · {} von {} Fällen gesperrt.",
                            e.gesperrt.len(),
                            e.faelle.len()
                        ),
                    );
                }
                if !e.ueberschritten.is_empty() {
                    ui.colored_label(
                        ui.visuals().error_fg_color,
                        format!("Überschreitungen in {} Fällen.", e.ueberschritten.len()),
                    );
                }
                if let Some(i) = e.massgebend {
                    let a = &e.faelle[i];
                    ui.strong(format!(
                        "Größtes η {} · {} · {}",
                        de(a.maximal.unwrap_or_default()),
                        a.last.fall,
                        a.massgebend
                    ));
                }
                for x in &e.offen {
                    ui.colored_label(ui.visuals().warn_fg_color, x);
                }
                let beschr = |f: &Fallwert| {
                    format!(
                        "{} · {}",
                        f.last.fall,
                        f.maximal
                            .map_or_else(|| "gesperrt".into(), |x| format!("η {}", de(x)))
                    )
                };
                egui::ComboBox::from_id_salt("ec5-anschluss-fall")
                    .selected_text(beschr(&e.faelle[self.fall]))
                    .show_ui(ui, |ui| {
                        for (i, f) in e.faelle.iter().enumerate() {
                            ui.selectable_value(&mut self.fall, i, beschr(f));
                        }
                    });
                let a = &e.faelle[self.fall];
                zeichnung::zeichnen(ui, v, &e.bild, Some(a), &mut self.wahl);
                zahlen(ui, e, a, &mut self.wahl);
            }
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, id: &str) {
        self.id = id.into();
        self.fall = 0;
        self.wahl = 0
    }
}
