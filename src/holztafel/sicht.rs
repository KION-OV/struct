//! Eingaben, Bestätigung und fallbezogene Prüfung der Holztafeln.
use super::*;
use eframe::egui::{self, DragValue, Ui};
fn zahl(ui: &mut Ui, name: &str, v: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(v).speed(schritt).max_decimals(6));
    });
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(v)
            .char_limit(540)
            .desired_width(ui.available_width()),
    );
}
fn werte(ui: &mut Ui, werte: &mut [(&str, &mut f64, f64)]) {
    for (name, v, s) in werte {
        zahl(ui, name, v, *s)
    }
}
fn auswahl<T: Copy + PartialEq>(ui: &mut Ui, label: &str, v: &mut T, optionen: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        let text = optionen
            .iter()
            .find(|(q, _)| q == v)
            .map_or("Offen", |(_, t)| *t);
        egui::ComboBox::from_id_salt(ui.next_auto_id())
            .selected_text(text)
            .show_ui(ui, |ui| {
                for &(q, t) in optionen {
                    ui.selectable_value(v, q, t);
                }
            });
    });
}
fn reihe<const N: usize>(ui: &mut Ui, namen: [&str; N], v: &mut [f64; N], schritt: f64) {
    for (a, t) in v.iter_mut().zip(namen) {
        zahl(ui, t, a, schritt)
    }
}
fn feuchte(ui: &mut Ui, v: &mut Feuchte) {
    reihe(
        ui,
        [
            "kmod ständig",
            "kmod lang",
            "kmod mittel",
            "kmod kurz",
            "kmod sehr kurz",
        ],
        &mut v.kmod,
        0.01,
    );
    zahl(ui, "kdef", &mut v.kdef, 0.01);
}
fn regeln(ui: &mut Ui, s: &System, e: &mut Eingabe) {
    let Some(n) = &s.norm else {
        ui.label("Einwirkungen im Gesamtmodell klassifizieren.");
        return;
    };
    ui.label(format!("{} · {} · {}", e.land, e.region, e.norm));
    if n.country != e.land || n.region != e.region || n.probe != e.probe {
        if ui
            .button("Länderzuordnung erneuern und nationale Werte zurücksetzen")
            .clicked()
        {
            let mut neu = Eingabe::neu(s);
            neu.waende = std::mem::take(&mut e.waende);
            for w in &mut neu.waende {
                w.stand.clear();
                w.at = (neu.land == "AT").then(National::default);
                for p in w
                    .tafeln
                    .iter_mut()
                    .flat_map(|t| t.seiten.iter_mut().flatten())
                {
                    p.at = (neu.land == "AT").then(Feuchte::default);
                }
            }
            *e = neu;
        }
    }
    text(
        ui,
        "Bauaufsichtliche Geltung, Normenstand und Verwendung",
        &mut e.geltung,
    );
    ui.collapsing("Lastfälle und Einwirkungsdauern", |ui| {
        if ui
            .button("Lastfallliste mit dem Tragwerk abgleichen")
            .clicked()
        {
            let mut v = Eingabe::neu(s);
            for (k, q) in &mut v.dauer {
                if let Some(alt) = e.dauer.get(k) {
                    *q = alt.clone()
                }
            }
            e.dauer = v.dauer;
        }
        for (k, d) in &mut e.dauer {
            ui.push_id(k, |ui| {
                ui.strong(k);
                if let Some(a) = n.aktionen.get(k) {
                    ui.small(format!("{:?} · {}", a.art, a.kategorie));
                }
                let mut optionen = vec![
                    (Dauer::Offen, "Offen"),
                    (Dauer::Staendig, "Ständig"),
                    (Dauer::Lang, "Lang"),
                    (Dauer::Mittel, "Mittel"),
                    (Dauer::Kurz, "Kurz"),
                    (Dauer::SehrKurz, "Sehr kurz"),
                ];
                if e.land == "DE" {
                    optionen.push((Dauer::Wind, "Wind · DIN-Mittel"))
                }
                auswahl(ui, "Dauer", &mut d.klasse, &optionen);
                text(ui, "Fundstelle und Nutzung", &mut d.beleg);
            });
        }
    });
}
fn national(ui: &mut Ui, q: &mut National) {
    ui.label("Österreich · Die Werte der geltenden nationalen Ausgabe für das Projekt belegen.");
    ui.checkbox(
        &mut q.verfahren_a,
        "Anwendbarkeit von Verfahren A bestätigt",
    );
    text(
        ui,
        "ÖNORM B 1995-1-1:2023-08-15 und Abschnitte zu 9.2.4, Platten, Verbindungen und Material",
        &mut q.quelle,
    );
    ui.strong("Rahmenholz");
    feuchte(ui, &mut q.holz);
    werte(
        ui,
        &mut [
            ("γM Holz", &mut q.gamma_h, 0.01),
            ("γM Platte", &mut q.gamma_p, 0.01),
            ("γM Verbindung", &mut q.gamma_v, 0.01),
            ("kcr des Rahmenholzes", &mut q.kcr, 0.01),
            ("Schiefstellung 1/n · n", &mut q.schiefstellung_n, 1.),
            ("Horizontale GZT-Grenze h/n · n", &mut q.grenze_n, 1.),
            ("Beulen · Faktor vor t/bnet", &mut q.beulgrenze, 0.1),
        ],
    );
    reihe(
        ui,
        ["Schubfaktor einseitig", "Schubfaktor beidseitig"],
        &mut q.scherfaktor,
        0.01,
    );
    ui.small("IHBV, Aussteifungssysteme, S. 13 behandelt 1/70 und h/100 für die Ausgabe 2019. Anwendbarkeit für den Projektstand gesondert beurteilen.");
}
fn holz(ui: &mut Ui, h: &mut Holz) {
    if ui.button("Nadelvollholz C24 einsetzen").clicked() {
        *h = Holz::c24()
    }
    text(ui, "Holzart und Klasse", &mut h.klasse);
    ui.checkbox(&mut h.bsh, "Brettschichtholz aus Nadelholz");
    ui.checkbox(&mut h.douglasie, "Douglasie");
    werte(
        ui,
        &mut [
            ("ρk [kg/m³]", &mut h.rho_k, 1.),
            ("ρmean [kg/m³]", &mut h.rho_m, 1.),
            ("E0,mean [N/mm²]", &mut h.e, 10.),
            ("E0,05 [N/mm²]", &mut h.e05, 10.),
            ("E90,mean [N/mm²]", &mut h.e90, 1.),
            ("Gmean [N/mm²]", &mut h.g, 1.),
            ("fm,k [N/mm²]", &mut h.fm, 0.1),
            ("ft,0,k [N/mm²]", &mut h.ft, 0.1),
            ("fc,0,k [N/mm²]", &mut h.fc, 0.1),
            ("fc,90,k [N/mm²]", &mut h.fc90, 0.05),
            ("fv,k [N/mm²]", &mut h.fv, 0.05),
        ],
    );
    text(ui, "Materialquelle", &mut h.quelle);
}
fn seite(ui: &mut Ui, p: &mut Seite) {
    auswahl(
        ui,
        "Plattenwerkstoff",
        &mut p.art,
        &[
            (Platte::Offen, "Offen"),
            (Platte::Osb2, "OSB/2"),
            (Platte::Osb3, "OSB/3"),
            (Platte::Osb4, "OSB/4"),
            (Platte::Sperrholz, "Sperrholz EN 636"),
        ],
    );
    text(ui, "Produkt, Richtung und Verwendung", &mut p.bezeichnung);
    werte(
        ui,
        &mut [
            ("Dicke t [mm]", &mut p.dicke_mm, 0.1),
            ("ρk [kg/m³]", &mut p.rho_k, 1.),
            ("ρmean [kg/m³]", &mut p.rho_m, 1.),
            ("Scheibenschubmodul [N/mm²]", &mut p.g, 1.),
            ("Scheibenschubfestigkeit fv,k [N/mm²]", &mut p.fv, 0.05),
            ("Geringste Zugfestigkeit ft,k [N/mm²]", &mut p.ft_min, 0.05),
        ],
    );
    if let Some(a) = &mut p.at {
        feuchte(ui, a)
    }
    text(
        ui,
        "Produktbeleg und Feuchteeignung, in AT auch kmod und kdef",
        &mut p.quelle,
    );
    ui.separator();
    auswahl(
        ui,
        "Befestigung",
        &mut p.vbm,
        &[
            (ArtV::Offen, "Offen"),
            (ArtV::Drahtnagel, "Runder glatter Drahtnagel"),
            (ArtV::Profilnagel, "Profilnagel"),
            (ArtV::Schraube, "Schraube mit Produktwert"),
        ],
    );
    text(ui, "Hersteller und Typ", &mut p.produkt);
    werte(
        ui,
        &mut [
            ("Durchmesser d [mm]", &mut p.d, 0.05),
            ("Kopfdurchmesser [mm]", &mut p.kopf, 0.05),
            ("Länge [mm]", &mut p.laenge, 0.5),
            ("Drahtnagel · fu [N/mm²]", &mut p.fu, 1.),
            ("Profilnagel · My,Rk [Nmm]", &mut p.my_rk, 1.),
        ],
    );
    ui.checkbox(&mut p.vorbohren, "Holz vorgebohrt");
    if p.vorbohren || p.bohrer_mm != 0. {
        zahl(ui, "Vorbohrdurchmesser [mm]", &mut p.bohrer_mm, 0.05)
    }
    ui.checkbox(&mut p.buendig, "Befestigerköpfe bündig mit der Oberfläche");
    ui.small("Nur den Kennwert des gewählten Nageltyps belegen. Bei Schrauben beide Nagelwerte auf null setzen.");
    werte(
        ui,
        &mut [
            ("Fv,Rk des Produkts [kN]", &mut p.f_rk_kn, 0.005),
            ("Kser des Produkts [N/mm]", &mut p.kser_n_mm, 1.),
            ("Konstanter Abstand am Rand [mm]", &mut p.s_mm, 0.5),
            ("Abstand auf Zwischenständern [mm]", &mut p.s_mitte_mm, 0.5),
            (
                "Mindestabstand der Randachse ab Plattenkante [mm]",
                &mut p.kante_mm,
                0.5,
            ),
        ],
    );
    ui.small("Bei Nägeln bedeutet null für Fv,Rk und Kser die Bestimmung nach EC5. Schrauben erfordern ETA-Werte je Fuge einschließlich der Reihenwirkung.");
    reihe(
        ui,
        [
            "Mindestabstand s [mm]",
            "Mindestabstand Holzende [mm]",
            "Mindestabstand Holzrand [mm]",
            "Mindestabstand Plattenrand [mm]",
        ],
        &mut p.zusatz,
        0.1,
    );
    text(
        ui,
        "ETA, Reihenwirkung, Randabstände und Ausführung",
        &mut p.v_beleg,
    );
}
fn anker(ui: &mut Ui, z: &mut Ende) {
    ui.checkbox(
        &mut z.direkt,
        "Randständer unmittelbar steif im Unterbau verankert",
    );
    werte(
        ui,
        &mut [
            ("Zugwiderstand [kN]", &mut z.zug_rd_kn, 0.1),
            ("Druckwiderstand [kN]", &mut z.druck_rd_kn, 0.1),
            ("Zugsteifigkeit [kN/mm]", &mut z.k_kn_mm, 0.1),
            ("Kriechbeiwert", &mut z.kdef, 0.01),
        ],
    );
    text(
        ui,
        "Anker, Befestigung, Untergrund, Kriechen und Grenzfälle",
        &mut z.beleg,
    );
}
fn tafel(ui: &mut Ui, t: &mut Tafel, at: bool) {
    text(ui, "Name der Tafel", &mut t.name);
    werte(
        ui,
        &mut [
            ("Linke Kante x [m]", &mut t.von_m, 0.005),
            ("Rechte Kante x [m]", &mut t.bis_m, 0.005),
            ("Breite Randständer [mm]", &mut t.rand_mm, 0.5),
            ("Breite Zwischenständer [mm]", &mut t.innen_mm, 0.5),
            ("Wirksamer Nettoanteil Ständer", &mut t.netto_pfosten, 0.005),
        ],
    );
    reihe(
        ui,
        [
            "Knicklänge Rand in der Wand [mm]",
            "Knicklänge Rand aus der Wand [mm]",
        ],
        &mut t.knick_rand_mm,
        1.,
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Zwischenständer hinzufügen").clicked() {
            t.mitte_mm.push(0.)
        }
        if ui.button("Gleichmäßig verteilen").clicked() {
            let n = t.mitte_mm.len();
            for (i, p) in t.mitte_mm.iter_mut().enumerate() {
                *p = 0.5 * t.rand_mm
                    + ((t.bis_m - t.von_m) * 1000. - t.rand_mm) * (i + 1) as f64 / (n + 1) as f64
            }
        }
    });
    let mut weg = None;
    for (i, x) in t.mitte_mm.iter_mut().enumerate() {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, &format!("Achse {} ab Tafelanfang [mm]", i + 1), x, 0.5);
            if ui.button("Entfernen").clicked() {
                weg = Some(i)
            }
        });
    }
    if let Some(i) = weg {
        t.mitte_mm.remove(i);
    }
    if !t.mitte_mm.is_empty() {
        let mut zug = t.innen_zug_rd_kn.is_some();
        if ui
            .checkbox(&mut zug, "Zwischenständer einzeln direkt verankert")
            .changed()
        {
            t.innen_zug_rd_kn = zug.then_some(0.)
        }
        if let Some(rd) = &mut t.innen_zug_rd_kn {
            zahl(
                ui,
                "Belegter Zugwiderstand je Zwischenständer [kN]",
                rd,
                0.1,
            )
        }
        reihe(
            ui,
            [
                "Knicklänge innen in der Wand [mm]",
                "Knicklänge innen aus der Wand [mm]",
            ],
            &mut t.knick_innen_mm,
            1.,
        )
    } else if t.innen_zug_rd_kn.is_some()
        && ui.button("Unbenutzte Zwischenanker entfernen").clicked()
    {
        t.innen_zug_rd_kn = None;
    }
    ui.checkbox(
        &mut t.durchgehend,
        "Eine Platte je Seite über volle Höhe, umlaufend schubsteif befestigt, ohne Stöße",
    );
    for i in 0..2 {
        ui.push_id(("platte", i), |ui| {
            let mut aktiv = t.seiten[i].is_some();
            if ui
                .checkbox(&mut aktiv, ["Beplankung −n", "Beplankung +n"][i])
                .changed()
            {
                t.seiten[i] = aktiv.then(|| Seite {
                    at: at.then(Feuchte::default),
                    ..Default::default()
                })
            }
            if t.seiten[1 - i].is_some()
                && ui
                    .button("Gegenüberliegende Beplankung übernehmen")
                    .clicked()
            {
                t.seiten[i] = t.seiten[1 - i].clone()
            }
            if let Some(p) = &mut t.seiten[i] {
                ui.collapsing(
                    [
                        "Werkstoff und Befestigung −n",
                        "Werkstoff und Befestigung +n",
                    ][i],
                    |ui| seite(ui, p),
                );
            }
        });
    }
    if t.seiten.iter().all(Option::is_some) {
        ui.checkbox(
            &mut t.aehnlich,
            "Ähnliche Verschiebungsmoduln belegt · 75 % der schwächeren abweichenden Seite",
        );
    }
    for i in 0..2 {
        ui.collapsing(["Abtrag links", "Abtrag rechts"][i], |ui| {
            anker(ui, &mut t.enden[i])
        });
    }
    ui.horizontal_wrapped(|ui| {
        if ui
            .button("Linken Anschluss nach rechts übernehmen")
            .clicked()
        {
            t.enden[1] = t.enden[0].clone()
        }
        if ui
            .button("Rechten Anschluss nach links übernehmen")
            .clicked()
        {
            t.enden[0] = t.enden[1].clone()
        }
    });
    ui.collapsing("Schubwinkel und Kopfübergang", |ui| {
        zahl(
            ui,
            "Horizontale Tragfähigkeit oben [kN]",
            &mut t.kopf_rd_kn,
            0.1,
        );
        let a = &mut t.winkel;
        ui.horizontal_wrapped(|ui| {
            ui.label("Zahl gleicher Winkel");
            ui.add(DragValue::new(&mut a.anzahl));
        });
        reihe(
            ui,
            ["Rd je Winkel bei H > 0 [kN]", "Rd je Winkel bei H < 0 [kN]"],
            &mut a.rd_kn,
            0.1,
        );
        zahl(ui, "Kser je Winkel [kN/mm]", &mut a.k_kn_mm, 0.05);
        zahl(ui, "Kriechbeiwert", &mut a.kdef, 0.01);
        text(
            ui,
            "Kopfübergang, Winkelgruppe, Kriechen und getrennte Kraftwege",
            &mut a.beleg,
        );
    });
    text(
        ui,
        "Ständer, Knicklängen, Nettoanteile, Wandränder und Vergleich der Beplankung",
        &mut t.beleg,
    );
}
fn aufbau(ui: &mut Ui, w: &mut Wand, g: Option<&Geometrie>) {
    text(ui, "Wandname", &mut w.name);
    auswahl(
        ui,
        "Nutzungsklasse",
        &mut w.nk,
        &[(0, "Offen"), (1, "1"), (2, "2")],
    );
    if let Some(q) = &mut w.at {
        ui.collapsing("Österreichische Bemessungsgrundlage", |ui| national(ui, q));
    }
    ui.collapsing("Rahmenholz", |ui| holz(ui, &mut w.holz));
    ui.collapsing("Rähm, Schwelle und Lastübergänge", |ui| {
        zahl(ui, "Durchgehende Rippentiefe [mm]", &mut w.tiefe_mm, 0.5);
        reihe(
            ui,
            ["Höhe Rähm [mm]", "Höhe Schwelle [mm]"],
            &mut w.rahmen_mm,
            0.5,
        );
        zahl(
            ui,
            "Kleinster wirksamer Nettoanteil A, I und W",
            &mut w.netto_rahmen,
            0.005,
        );
        reihe(
            ui,
            [
                "Knicklänge Gurte in der Wand [mm]",
                "Knicklänge Gurte aus der Wand [mm]",
            ],
            &mut w.halt_rahmen_mm,
            1.,
        );
        werte(
            ui,
            &mut [
                ("Sammler und Stöße Rd [kN]", &mut w.sammler_rd_kn, 0.1),
                (
                    "Horizontale Lasteinleitung je Knoten Rd [kN]",
                    &mut w.kopf_rd_kn,
                    0.1,
                ),
                (
                    "Wirksame Kontaktlänge je vertikaler Kopflast [mm]",
                    &mut w.kontakt_kopf_mm,
                    1.,
                ),
                (
                    "Unterbau lokaler Druckwiderstand [N/mm²]",
                    &mut w.boden_rd_mpa,
                    0.05,
                ),
            ],
        );
        ui.checkbox(
            &mut w.ohne_auftriebsgutschrift,
            "Entlastende Auflast beim Zugankernachweis weglassen",
        );
        ui.checkbox(
            &mut w.steifer_kopf,
            "Steifer und durchgehender Sammler, vertikaler Lastabtrag über Ständer",
        );
        ui.checkbox(
            &mut w.steifer_fuss,
            "Steifer Unterbau und vollflächig unterstützte Schwelle",
        );
        ui.checkbox(&mut w.gehalten, "Gurte seitlich und gegen Kippen gehalten");
        text(
            ui,
            "Lagerung, Sammler, Lastpfade und Aufstandsflächen",
            &mut w.lastpfad,
        );
        text(
            ui,
            "Verbindung über Fugen, Unterbau und Verankerung",
            &mut w.anschluss,
        );
        text(
            ui,
            "Ausführung, Holzfeuchte, ungeschwächte Bereiche und Knicklängen",
            &mut w.ausfuehrung,
        );
    });
    ui.collapsing("Gebrauchstauglichkeit und Ersatzschale", |ui| {
        werte(
            ui,
            &mut [
                ("Anfangsverschiebung h/n · n", &mut w.verformung_n, 1.),
                ("Endverschiebung h/n · n", &mut w.endwert_n, 1.),
                ("Lotverformung des Rähms L/n · n", &mut w.lot_n, 1.),
                (
                    "Toleranz Ersatzschale und Kopfverteilung [%]",
                    &mut w.toleranz_prozent,
                    0.1,
                ),
            ],
        );
        text(
            ui,
            "Wirksame Steifigkeit, Netz, Vergleich und Grenzwerte",
            &mut w.ersatz,
        );
    });
    ui.collapsing("Weitere Aussparungen",|ui|{
        ui.label("Öffnungen aus PLAN werden automatisch ausgespart. Hier nur zusätzliche gesperrte Bereiche angeben.");
        let mut weg=None;
        for(i,p)in w.aussparungen.iter_mut().enumerate(){
            reihe(ui,["Von x [m]","Bis x [m]","Unterkante z [m]","Oberkante z [m]"],p,0.005);
            if ui.button(format!("Aussparung {} entfernen",i+1)).clicked(){weg=Some(i)}
        }
        if let Some(i)=weg{w.aussparungen.remove(i);}
        if ui.button("Aussparung ergänzen").clicked(){w.aussparungen.push([0.;4])}
    });
    let mut neu = None;
    if let Some(g) = g {
        match netz::frei(g, &w.aussparungen) {
            Err(e) => {
                ui.colored_label(ui.visuals().warn_fg_color, e);
            }
            Ok(frei) => {
                ui.label("Geschlossene Intervalle ohne Öffnung");
                for [x, y] in frei {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{x:.3} bis {y:.3} m"));
                        if ui.button("Als Tafel anlegen").clicked() {
                            neu = Some([x, y])
                        }
                    });
                }
            }
        }
    }
    if ui.button("Freie Tafel anlegen").clicked() {
        neu = Some([0.; 2])
    }
    if let Some([von_m, bis_m]) = neu {
        w.tafeln.push(Tafel {
            name: format!("T{}", w.tafeln.len() + 1),
            von_m,
            bis_m,
            ..Default::default()
        });
    }
    if ui.button("Tafeln nach x sortieren").clicked() {
        w.tafeln.sort_by(|a, b| a.von_m.total_cmp(&b.von_m))
    }
    let mut weg = None;
    let mut kopie = None;
    let at = w.at.is_some();
    for (i, t) in w.tafeln.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("{} · {:.3} bis {:.3} m", t.name, t.von_m, t.bis_m))
            .id_salt(("tafel", i))
            .show(ui, |ui| {
                tafel(ui, t, at);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Tafel mit allen Werten kopieren").clicked() {
                        kopie = Some(t.clone())
                    }
                    if ui.button("Tafel entfernen").clicked() {
                        weg = Some(i)
                    }
                });
            });
    }
    if let Some(i) = weg {
        w.tafeln.remove(i);
    }
    if let Some(mut t) = kopie {
        t.name.push_str(" · Kopie");
        t.bis_m += t.bis_m - t.von_m;
        t.von_m = (t.bis_m + t.von_m) * 0.5;
        w.tafeln.push(t)
    }
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn ben(v: &Value) -> &str {
    v.as_str().unwrap_or("–")
}
fn liste(v: &Value) -> &[Value] {
    v.as_array().map_or(&[], Vec::as_slice)
}
fn ergebnis(
    ui: &mut Ui,
    v: &Value,
    fall: &mut usize,
    variante: &mut usize,
    wand: &Wand,
    g: &Geometrie,
    seite: usize,
) {
    let cases = liste(&v["cases"]);
    if cases.is_empty() {
        return;
    }
    ui.separator();
    ui.heading("Auswertung");
    ui.label(format!(
        "{} · {} Kombinationen",
        ben(&v["sourceId"]),
        cases.len()
    ));
    let eta = f(&v["eta"]);
    let farbe = if eta > 1. {
        ui.visuals().error_fg_color
    } else {
        ui.visuals().text_color()
    };
    ui.colored_label(
        farbe,
        format!("Maximal η = {eta:.3} · {}", ben(&v["governing"])),
    );
    for z in liste(&v["open"]) {
        ui.colored_label(ui.visuals().warn_fg_color, ben(z));
    }
    if !liste(&v["exceeded"]).is_empty() {
        ui.collapsing(
            format!("{} überschrittene Teilprüfungen", v["failedChecks"]),
            |ui| {
                for z in liste(&v["exceeded"]) {
                    ui.colored_label(ui.visuals().error_fg_color, ben(z));
                }
            },
        );
    }
    let name = |q: &Value| {
        format!(
            "{} · H {:+.2} kN",
            ben(&q["combination"]["case"]),
            f(&q["wallActions"]["h_kn"])
        )
    };
    *fall = (*fall).min(cases.len() - 1);
    egui::ComboBox::from_id_salt("h-fall")
        .selected_text(name(&cases[*fall]))
        .show_ui(ui, |ui| {
            for (i, v) in cases.iter().enumerate() {
                if ui.selectable_value(fall, i, name(v)).changed() {
                    *variante = 0
                }
            }
        });
    let r = &cases[*fall];
    let vars = liste(&r["variants"]);
    *variante = (*variante).min(vars.len() - 1);
    egui::ComboBox::from_id_salt("h-zusatz")
        .selected_text(ben(&vars[*variante]["variante"]))
        .show_ui(ui, |ui| {
            for (i, u) in vars.iter().enumerate() {
                ui.selectable_value(variante, i, ben(&u["variante"]));
            }
        });
    let q = &vars[*variante];
    let a = &r["wallActions"];
    ui.label(format!(
        "FEM · H {:+.3} kN · N {:+.3} kN · M {:+.3} kNm",
        f(&a["h_kn"]),
        f(&a["n_kn"]),
        f(&a["m_knm"])
    ));
    ui.small(format!(
        "Gewählt · H {:+.3} kN · K {:.3} kN/mm · u {:+.3} mm · η {:.3}",
        f(&q["h_kn"]),
        f(&q["k_kn_mm"]),
        f(&q["weiterleitung"]["u_mm"]),
        f(&q["eta"])
    ));
    bild::zeichnen(ui, wand, g, Some(q), seite, &v["tafelDaten"]);
    ui.collapsing("Lasten, Ständer und Kräftepaare", |ui| {
        ui.label(format!(
            "Lastfaktoren {} · Dauer {}",
            r["combination"]["factors"],
            ben(&r["dauer"])
        ));
        ui.label(format!(
            "Schiefstellung {:+.3} kN · Wechsel {:+.3} kN",
            f(&q["schiefstellung_kn"]),
            f(&q["wechsel_kn"])
        ));
        ui.small(format!(
            "Rähm · max |M| {:.3} kNm · |V| {:.3} kN · |N| {:.3} kN",
            f(&r["sammler"]["m_knm"]),
            f(&r["sammler"]["v_kn"]),
            f(&q["weiterleitung"]["n_gurt_kn"])
        ));
        for t in liste(&q["tragend"]["tafeln"]) {
            ui.strong(format!(
                "{} · V {:+.3} kN · Rd {:.3} kN",
                ben(&t["name"]),
                f(&t["v_ed_kn"]),
                f(&t["v_rd_kn"])
            ));
            ui.label(format!(
                "Zugseite {} · Kräftepaar {:+.2} kN · tatsächliche Achsen {:+.2} kN",
                ben(&t["zugseite"]),
                f(&t["paar_9_23_kn"]),
                f(&t["paar_achse_kn"])
            ));
            for p in liste(&t["staender"]) {
                ui.small(format!(
                    "x {:.0} mm · N {:+.3} kN · Zug {:.3} kN · Druck {:.3} kN · Nc,Rd {:.3} kN",
                    f(&p["x_mm"]),
                    f(&p["n_ed_kn"]),
                    f(&p["zug_kn"]),
                    f(&p["druck_kn"]),
                    f(&p["knicken"]["n_rd_kn"])
                ));
            }
        }
        ui.small(format!(
            "Bilanzabweichung H, N, M · {}",
            q["weiterleitung"]["bilanz"]
        ));
    });
    ui.collapsing("Befestiger, Beplankungen und Nachgiebigkeit", |ui| {
        for (i, d) in liste(&v["tafelDaten"]).iter().enumerate() {
            ui.strong(format!(
                "{} · b {:.0} mm · ci {:.3}",
                wand.tafeln[i].name,
                f(&d["b_mm"]),
                f(&d["c_i"])
            ));
            for p in liste(&d["seiten"]) {
                ui.label(format!(
                    "{} · {} Stück · {} · Fv,Rk {:.3} kN · Kser {:.1} N/mm",
                    if p["seite"] == 0 { "−n" } else { "+n" },
                    p["anzahl"],
                    ben(&p["modus"]),
                    f(&p["f_rk_kn"]),
                    f(&p["kser_n_mm"])
                ));
                ui.small(format!(
                    "Schubfaktor {:.3} · Beulfaktor {:.3} · s ≤ {:.1} mm",
                    f(&p["k_schub"]),
                    f(&p["beul_faktor"]),
                    f(&p["maximum_rand_mitte_mm"][0])
                ));
                ui.small(format!(
                    "Eckbefestiger ab Plattenkante · x {:.1} mm · z {:.1} mm",
                    f(&p["reihen"][0]["start_mm"]),
                    f(&p["reihen"][1]["start_mm"])
                ));
                if let Some(werte) = p["johansen_a_b_c_d_e_f_kn"].as_array() {
                    ui.small(format!(
                        "8.6 a bis f [kN] · {}",
                        werte
                            .iter()
                            .map(|x| format!("{:.3}", f(x)))
                            .collect::<Vec<_>>()
                            .join(" · ")
                    ));
                }
            }
            let t = &q["tragend"]["tafeln"][i];
            let teile = if t.is_null() {
                &q["gzg"]["u_anteile_mm"][i]
            } else {
                &t["u_anteile_mm"]
            };
            for (k, z) in [
                "Befestiger",
                "Rippen",
                "Zuganker",
                "Schubwinkel",
                "Schwelle",
                "Scheibenschub",
            ]
            .iter()
            .zip(liste(teile))
            {
                ui.small(format!("{k} · {:+.4} mm", f(z)));
            }
        }
        ui.small(format!(
            "Kriechschranke · Wand {:.3} mm · Rähm {:.3} mm",
            f(&v["creepBoundMm"][0]),
            f(&v["creepBoundMm"][1])
        ));
    });
    ui.strong("Prüfwerte der gewählten Variante");
    for q in liste(&q["checks"]) {
        let eta = f(&q["eta"]);
        let farbe = if eta > 1. {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().text_color()
        };
        ui.colored_label(
            farbe,
            format!("{} · {} · η {eta:.3}", ben(&q["ort"]), ben(&q["art"])),
        );
        ui.small(format!(
            "Ist {:.4} · Grenze {:.4} {} · {}",
            f(&q["ist"]),
            f(&q["grenze"]),
            ben(&q["einheit"]),
            ben(&q["regel"])
        ));
    }
}
#[derive(Default)]
pub struct Sicht {
    auswahl: String,
    index: usize,
    seite: usize,
    fall: usize,
    variante: usize,
    cache: Option<(String, R<Value>)>,
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Fem,
    ) {
        ui.heading("Holztafelwände · EC5");
        ui.label(SCOPE);
        ui.small(IHBV);
        if v.is_none() && ui.button("Holztafelbemessung anlegen").clicked() {
            *v = Some(Eingabe::neu(s))
        }
        let Some(e) = v else {
            self.cache = None;
            return;
        };
        regeln(ui, s, e);
        let teile = s
            .teile
            .iter()
            .filter(|t| t.flaeche && t.rolle == Rolle::Tragend && !t.gesperrt && t.bogen.is_none())
            .collect::<Vec<_>>();
        let mut neu = None;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("ht-wahl")
                .selected_text(if self.auswahl.is_empty() {
                    "Tragende Schale"
                } else {
                    self.auswahl.as_str()
                })
                .show_ui(ui, |ui| {
                    for t in teile {
                        ui.selectable_value(
                            &mut self.auswahl,
                            t.id.clone(),
                            format!("{} · {}", t.id, t.geschoss),
                        );
                    }
                });
            if ui
                .add_enabled(
                    !self.auswahl.is_empty(),
                    egui::Button::new("Wand aufrufen oder anlegen"),
                )
                .clicked()
            {
                if let Some(i) = e.waende.iter().position(|w| w.id == self.auswahl) {
                    self.index = i
                } else {
                    neu = Some(Wand::neu(&self.auswahl, e))
                }
            }
        });
        if let Some(w) = neu {
            self.index = e.waende.len();
            e.waende.push(w)
        }
        if e.waende.is_empty() {
            ui.small("Eine aussteifende Wand im Tragwerk als lotrechte Ersatzschale anlegen. Öffnungen aus PLAN fließen über das FEM-Netz ein.");
            if ui.button("Holztafelbemessung entfernen").clicked() {
                *v = None;
                self.cache = None
            }
            return;
        }
        self.index = self.index.min(e.waende.len() - 1);
        let i = self.index;
        egui::ComboBox::from_id_salt("ht-abschnitt")
            .selected_text(&e.waende[i].name)
            .show_ui(ui, |ui| {
                for (i, w) in e.waende.iter().enumerate() {
                    ui.selectable_value(&mut self.index, i, format!("{} · {}", w.name, w.id));
                }
            });
        if self.index != i {
            self.cache = None;
            self.fall = 0;
            self.variante = 0;
            return;
        }
        let w = &mut e.waende[i];
        let projekt = s.teile.iter().find(|t| t.id == w.id);
        let geo = match (fem, projekt) {
            (Some((m, _)), Some(t)) => netz::geometrie(t, m),
            _ => Err("Wand und bestätigte Schalen-FEM im Gesamtmodell erforderlich.".into()),
        };
        if let Ok(g) = &geo {
            ui.label(format!(
                "{} · {:.3} × {:.3} m · {:.3} m² netto",
                w.id, g.grenzen[1], g.grenzen[3], g.flaeche
            ));
        }
        auswahl(ui, "Anzeige", &mut self.seite, &[(0, "−n"), (1, "+n")]);
        ui.push_id(("ht", i), |ui| aufbau(ui, w, geo.as_ref().ok()));
        if ui.button("Wandbemessung aus Liste entfernen").clicked() {
            e.waende.remove(i);
            self.cache = None;
            return;
        }
        let w = &e.waende[i];
        let key = w.key(e, run);
        let valid = w.basis(e, s, run).and_then(|t| {
            let g = geo.as_ref().map_err(Clone::clone)?;
            w.vorbereiten(g, t, &w.national(e.land == "DE")?, e.land == "DE")
                .map(|_| ())
        });
        if let Err(fehler) = valid {
            self.cache = None;
            ui.colored_label(ui.visuals().warn_fg_color, fehler);
            if let Ok(g) = &geo {
                bild::zeichnen(ui, w, g, None, self.seite, &Value::Null)
            }
            return;
        }
        if w.stand != key {
            self.cache = None;
            if let Ok(g) = &geo {
                bild::zeichnen(ui, w, g, None, self.seite, &Value::Null)
            }
            if ui
                .button("Wand und Nachweisgrundlage für diesen Rechenstand bestätigen")
                .clicked()
            {
                e.waende[i].stand = key
            }
            return;
        }
        if self.cache.as_ref().is_none_or(|(q, _)| q != &key) {
            self.cache = Some((key, w.rechnen(e, s, run, fem)));
            self.fall = 0;
            self.variante = 0;
        }
        match (&self.cache, geo.as_ref()) {
            (Some((_, Ok(r))), Ok(g)) => {
                ergebnis(ui, r, &mut self.fall, &mut self.variante, w, g, self.seite)
            }
            (Some((_, Err(e))), _) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            _ => {}
        }
        ui.small("Die Bestätigung bindet die Eingaben an den Rechenstand. Sie erteilt keine Bemessungsfreigabe.");
    }
}
