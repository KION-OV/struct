//! Projektangaben, Schutzaufbau und Ergebnissicht.
use super::*;
use abbrand::ArtSchutz;
use anschluss::{Ebene, Ende, Methode, Mittel};
use eframe::egui::{self, DragValue, Ui};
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

fn grundlage(ui: &mut Ui, v: &mut Eingabe, s: &System) {
    if let Some(n) = &s.norm {
        ui.label(format!(
            "{} · {} · Generation {}",
            n.country, n.region, n.generation
        ));
        if ui.button("Angaben mit dem Tragwerk abgleichen").clicked() {
            v.abgleichen(n)
        }
        ui.label(&v.regelwerk);
        text(ui, "Ausgabe und Geltung im Projekt", &mut v.geltung);
        ui.strong("Gleichartig beflammte Ad-Ereignisse");
        let mut gefunden = false;
        for (id, a) in &n.aktionen {
            if a.art != Art::Ad {
                continue;
            }
            gefunden = true;
            let mut aktiv = v.brand.contains(id);
            let reiner_brand = s.lasten.iter().any(|l| l.fall == *id && l.thermisch);
            let bez = format!(
                "{id} · {} · {}",
                if reiner_brand {
                    "Temperaturbrand"
                } else {
                    "mechanisches Ad"
                },
                match a.unfall {
                    Some(true) => "ψ₁",
                    Some(false) => "ψ₂",
                    None => "offen",
                }
            );
            if ui.checkbox(&mut aktiv, bez).changed() {
                if aktiv {
                    v.brand.insert(id.clone());
                } else {
                    v.brand.remove(id);
                }
            }
            if aktiv {
                if let Some(l) = s.lasten.iter().find(|l| l.fall == *id && l.thermisch) {
                    ui.small(&l.brandbeleg);
                }
            }
        }
        if !gefunden {
            ui.label("Unter Lasten eine außergewöhnliche Einwirkung Ad zuordnen. Ein reiner Temperaturbrand benötigt keinen mechanischen Zusatzlastwert.");
        }
        for (id, a) in &mut v.q {
            auswahl(
                ui,
                id,
                a,
                &[
                    (QArt::Offen, "Offen"),
                    (QArt::Wind, "Wind"),
                    (QArt::Sonstige, "Sonstige Q"),
                ],
            );
        }
        text(
            ui,
            "Brandabschnitt, Einwirkungen und Zwängungen",
            &mut v.brandbeleg,
        );
    } else {
        ui.label("Einwirkungsgrundlage und außergewöhnlichen Brandfall Ad anlegen.");
    }
    zahl(ui, "Geforderte Dauer in min", &mut v.dauer_min, 0.5);
    ui.horizontal_wrapped(|ui| {
        for x in [15., 30., 45., 60., 90., 120., 180.] {
            ui.selectable_value(&mut v.dauer_min, x, format!("R {x:.0}"));
        }
        ui.label("Zeitschritt in s");
        ui.add(DragValue::new(&mut v.schritt_s).range(1..=60));
    });
    auswahl(
        ui,
        "Berechnung",
        &mut v.verfahren,
        &[
            (Verfahren::Querschnitt, "4.2.2 · Reduzierter Querschnitt"),
            (Verfahren::Eigenschaften, "4.2.3 · Reduzierte Eigenschaften"),
        ],
    );
    if let Some(p) = &mut v.at {
        ui.label("Nationale Ergänzungen für Österreich mit Quelle und Verfahrensbeleg");
        auswahl(
            ui,
            "Führende Q",
            &mut p.psi1,
            &[(Some(true), "ψ₁"), (Some(false), "ψ₂")],
        );
        for (name, z) in [
            ("γM,fi Holz", &mut p.gamma_m),
            ("kfi Holz", &mut p.kfi),
            ("βn in mm/min", &mut p.beta_n),
            ("β₀ in mm/min", &mut p.beta_0),
            ("d₀ in mm", &mut p.d0_mm),
            ("kmod,fi Basis", &mut p.kmod_fi),
            ("βc", &mut p.beta_c),
            ("km", &mut p.km),
            ("γM,fi Verbindung", &mut p.gamma_v),
            ("kfi Verbindung", &mut p.kfi_anschluss),
        ] {
            zahl(ui, name, z, 0.01);
        }
        for (name, z) in ["kcr für Vy", "kcr für Vz", "kcr für Torsion"]
            .into_iter()
            .zip(&mut p.kcr)
        {
            zahl(ui, name, z, 0.01)
        }
        auswahl(
            ui,
            "Schubinteraktion",
            &mut p.torsion_linear,
            &[
                (false, "Alle Anteile linear"),
                (true, "Querkräfte quadratisch"),
            ],
        );
        text(ui, "Norm und Beiwerte", &mut p.beleg);
        text(ui, "Grundlage der Begleiteinwirkungen", &mut p.kombination);
        text(
            ui,
            "Anwendung von Abbrand, Stabilität, Schub und Anschlüssen",
            &mut p.verfahren,
        );
    }
}
fn stoff(ui: &mut Ui, v: &mut Eingabe, t: &Körper) {
    let h = &mut v.holz;
    ui.label(format!(
        "Tragwerk · {} · E {} GPa · G {} GPa",
        t.material,
        de(t.e_gpa),
        t.g_gpa.map_or_else(|| "offen".into(), de)
    ));
    ui.horizontal_wrapped(|ui| {
        ui.label("Kennwerte übernehmen");
        if ui.button("C24").clicked() {
            *h = Holz::klasse(false, v.land == "DE")
        }
        if ui.button("GL24h").clicked() {
            *h = Holz::klasse(true, v.land == "DE")
        }
    });
    auswahl(
        ui,
        "Nadelholz",
        &mut h.art,
        &[
            (Bauart::Vollholz, "Vollholz"),
            (Bauart::Brettschichtholz, "Brettschichtholz"),
        ],
    );
    text(ui, "Klasse", &mut h.klasse);
    text(ui, "Materialnachweis", &mut h.beleg);
    text(
        ui,
        "Klebefugen und Keilzinken im Brandfall oder ungeklebt",
        &mut h.klebstoff,
    );
    zahl(ui, "ρk in kg/m³", &mut h.rho, 1.);
    for (name, x) in ["fm,y,k", "fm,z,k"].into_iter().zip(&mut h.fm) {
        zahl(ui, &format!("{name} in N/mm²"), x, 0.1)
    }
    for (name, x) in [
        ("fc,0,k", &mut h.fc),
        ("ft,0,k", &mut h.ft),
        ("fv,k", &mut h.fv),
        ("Emean", &mut h.e),
        ("E₀₅", &mut h.e05),
        ("Gmean", &mut h.g),
        ("G₀₅", &mut h.g05),
    ] {
        zahl(ui, &format!("{name} in N/mm²"), x, 0.1)
    }
}
fn schicht(ui: &mut Ui, s: &mut Schicht, anschluss: bool) {
    use ArtSchutz::*;
    let alle = [GipsAH, GipsF, Holz, Sperrholz, Steinwolle, Versuch].map(|x| (x, x.text()));
    let vorher = s.art;
    auswahl(
        ui,
        "Schutzsystem",
        &mut s.art,
        if anschluss { &alle[..4] } else { &alle },
    );
    if s.art != vorher {
        *s = Schicht {
            art: s.art,
            ..Default::default()
        }
    }
    if s.art == Offen {
        return;
    }
    zahl(ui, "Dicke außen in mm", &mut s.aussen_mm, 0.5);
    if s.art.gips() {
        zahl(
            ui,
            "Innere Lage in mm · 0 bei einer Lage",
            &mut s.innen_mm,
            0.5,
        );
        if s.innen_mm > 0. {
            zahl(ui, "Stoßversatz in mm", &mut s.versatz_mm, 1.);
            zahl(
                ui,
                "Befestigungsraster innen in mm",
                &mut s.raster_innen_mm,
                1.,
            );
            zahl(ui, "Befestigungslänge innen in mm", &mut s.lf_innen_mm, 0.5)
        }
    }
    zahl(ui, "Offene Fuge in mm", &mut s.fuge_mm, 0.1);
    if s.art.holz() || s.art == Steinwolle {
        zahl(ui, "Rohdichte in kg/m³", &mut s.rho, 1.)
    }
    if s.art == Steinwolle {
        zahl(ui, "Schmelzpunkt in °C", &mut s.schmelze_c, 1.)
    }
    if s.art == Versuch {
        zahl(ui, "Geprüfter Start tch in min", &mut s.tch_min, 0.5);
        zahl(ui, "Geprüfter Faktor k₂", &mut s.k2, 0.01)
    }
    if matches!(s.art, GipsF | Versuch | Steinwolle) {
        zahl(ui, "Versagen tf laut Prüfung in min", &mut s.tf_min, 0.5)
    }
    zahl(ui, "Befestigungslänge außen in mm", &mut s.lf_mm, 0.5);
    zahl(ui, "Befestigungsraster außen in mm", &mut s.raster_mm, 1.);
    zahl(ui, "Zusatz für Eckabbrand in mm", &mut s.ecke_mm, 0.1);
    if anschluss || s.art.holz() {
        zahl(ui, "Randabstand der Schrauben in mm", &mut s.rand_mm, 0.5);
        zahl(ui, "Schraubendurchmesser in mm", &mut s.d_mm, 0.1);
    }
    text(ui, "Produkt, Versagenszeit und Prüfzeugnis", &mut s.beleg);
    text(ui, "Montage, Stöße, Verankerung und Ecken", &mut s.montage);
}
fn seiten(ui: &mut Ui, v: &mut Eingabe) {
    ui.label("Oberflächen im lokalen Stabquerschnitt. Breite entlang y, Höhe entlang z.");
    for (name, typ) in [
        ("Vier Seiten direkt", 4),
        ("Drei Seiten direkt, +z abgewandt", 3),
        ("Nur −z direkt", 1),
    ] {
        if ui.button(name).clicked() {
            for (i, u) in v.seiten.iter_mut().enumerate() {
                u.art = if typ == 4 || typ == 3 && i != 3 || typ == 1 && i == 2 {
                    Beflammung::Direkt
                } else {
                    Beflammung::Abgewandt
                };
            }
        }
    }
    for (i, name) in SEITEN.into_iter().enumerate() {
        ui.push_id(i, |ui| {
            let u = &mut v.seiten[i];
            auswahl(
                ui,
                name,
                &mut u.art,
                &[
                    (Beflammung::Direkt, "Direkt"),
                    (Beflammung::Abgewandt, "Abgewandt"),
                    (Beflammung::Geschuetzt, "Bekleidet"),
                ],
            );
            if u.art == Beflammung::Abgewandt {
                text(ui, "Abschirmung begründen", &mut u.begruendung)
            }
            if u.art == Beflammung::Geschuetzt {
                schicht(ui, &mut u.schicht, false);
                if ui.button("Auf alle beflammten Seiten übertragen").clicked() {
                    let quelle = u.clone();
                    for z in &mut v.seiten {
                        if z.art != Beflammung::Abgewandt {
                            *z = quelle.clone();
                        }
                    }
                }
            }
        });
    }
}
fn haltung(ui: &mut Ui, h: &mut Haltung, anfang: bool) {
    for (name, x) in ["Knicklänge um y in m", "Knicklänge um z in m"]
        .into_iter()
        .zip(&mut h.knicken_m)
    {
        zahl(ui, name, x, 0.05)
    }
    if anfang {
        ui.checkbox(
            &mut h.gehalten,
            "Druckrand durchgehend gehalten und Verdrehung gesichert",
        );
    }
    if !h.gehalten {
        zahl(
            ui,
            "Wirksame Kipplänge inklusive Lastangriff in m",
            &mut h.kippen_m,
            0.05,
        )
    }
}
fn stabil(ui: &mut Ui, v: &mut Eingabe) {
    let x = &mut v.stabil;
    haltung(ui, &mut x.anfang, true);
    optional(ui, "Ausfall der Aussteifung ab Minute", &mut x.ausfall_min);
    if x.ausfall_min.is_some() {
        ui.strong("Nach dem Ausfall");
        haltung(ui, &mut x.danach, false)
    }
    text(ui, "Haltewirkung, Längen und Feuerwiderstand", &mut x.beleg);
}

fn verbindung(ui: &mut Ui, a: &mut Anschluss) {
    auswahl(
        ui,
        "Stabende",
        &mut a.ende,
        &[(Ende::A, "A"), (Ende::B, "B")],
    );
    auswahl(
        ui,
        "Scherung im lokalen",
        &mut a.ebene,
        &[(Ebene::XZ, "xz-Querschnitt"), (Ebene::XY, "xy-Querschnitt")],
    );
    auswahl(
        ui,
        "Methode",
        &mut a.methode,
        &[
            (Methode::Dauer, "6.2.1 · Zeit und Geometrie"),
            (Methode::Widerstand, "6.2.2 · Widerstand"),
        ],
    );
    auswahl(
        ui,
        "Mittel",
        &mut a.art,
        &[
            (Mittel::Nagel, "Nägel"),
            (Mittel::Schraube, "Schrauben"),
            (Mittel::Bolzen, "Bolzen"),
            (Mittel::Stabduebel, "Stabdübel"),
        ],
    );
    anzahl(ui, "Anzahl", &mut a.anzahl);
    zahl(ui, "d in mm", &mut a.d_mm, 0.1);
    zahl(ui, "Seitendicke t₁ in mm", &mut a.seite_mm, 0.5);
    zahl(ui, "Überstand in mm", &mut a.ueberstand_mm, 0.1);
    optional(ui, "Verschiebungsmodul Ku in N/mm", &mut a.ku_n_mm);
    if a.methode == Methode::Dauer {
        a.mittelblech = false;
        let mut sch = a.schutz.is_some();
        if ui
            .checkbox(&mut sch, "Zusatzbekleidung über der ganzen Gruppe")
            .changed()
        {
            a.schutz = sch.then(Schicht::default)
        }
        if let Some(s) = &mut a.schutz {
            schicht(ui, s, true)
        } else {
            ui.label("Erhöhungen gegenüber der Mindestgeometrie des Kaltanschlusses in mm");
            for (name, y) in ["Seitendicke", "Seitenbreite", "Endabstand", "Randabstand"]
                .into_iter()
                .zip(&mut a.zusatz_mm)
            {
                zahl(ui, name, y, 0.5)
            }
        }
    } else {
        a.schutz = None;
        zahl(
            ui,
            "Charakteristisches Rk der Gruppe in kN",
            &mut a.rk_kn,
            0.1,
        );
        if a.art == Mittel::Stabduebel {
            anzahl(ui, "Zusätzliche Bolzen", &mut a.bolzen);
            zahl(ui, "Bolzendurchmesser in mm", &mut a.d_bolzen_mm, 0.1);
            zahl(ui, "Rk der Bolzen allein in kN", &mut a.rk_bolzen_kn, 0.1)
        }
        ui.checkbox(
            &mut a.mittelblech,
            "Innen liegendes Stahlblech ohne Überstand",
        );
        if a.mittelblech {
            zahl(ui, "Dicke des Blechs in mm", &mut a.blechdicke_mm, 0.1);
            zahl(ui, "Breite des Blechs in mm", &mut a.blechbreite_mm, 1.);
            ui.checkbox(
                &mut a.bis_zwei_raender,
                "Höchstens zwei ungeschützte Ränder",
            );
        }
    }
    text(
        ui,
        "Nachweis nach EC5-1-1 Abschnitt 8, Mindestmaße und Richtungsbereich",
        &mut a.beleg,
    );
    ui.checkbox(&mut a.voraussetzungen,"Symmetrisch, zweischnittig, zentrisch und für jede Kraftrichtung unter Normaltemperatur geprüft. Seitenhölzer wie der Stab.");
}
fn anschluesse(ui: &mut Ui, v: &mut Eingabe) {
    text(
        ui,
        "Auflager, Anschlüsse und separate Nachweise",
        &mut v.anschlussbeleg,
    );
    let mut loeschen = None;
    for (i, a) in v.anschluesse.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Anschluss {}", i + 1));
                if ui.small_button("Entfernen").clicked() {
                    loeschen = Some(i)
                }
            });
            verbindung(ui, a)
        });
    }
    if let Some(i) = loeschen {
        v.anschluesse.remove(i);
    }
    if v.anschluesse.len() < 2 && ui.button("Endanschluss ergänzen").clicked() {
        let ende = if v.anschluesse.first().is_some_and(|x| x.ende == Ende::A) {
            Ende::B
        } else {
            Ende::A
        };
        v.anschluesse.push(Anschluss {
            ende,
            ..Default::default()
        })
    }
}

fn spitze(ui: &mut Ui, z: &tragwerk::Spitze) {
    ui.strong(format!(
        "η {} · {} · x {} m ({})",
        de(z.eta),
        z.regel,
        de(z.station_m),
        z.ufer
    ));
    ui.label(format!(
        "N / Vy / Vz in kN · {}",
        z.fem[..3]
            .iter()
            .map(|&x| de(x))
            .collect::<Vec<_>>()
            .join(" / ")
    ));
    for (name, f) in [("Ursprungsachse", z.fem), ("Restschwerpunkt", z.bezogen)] {
        ui.label(format!(
            "{name} · Mt / My / Mz in kNm · {} / {} / {}",
            de(f[3]),
            de(f[4]),
            de(f[5])
        ));
    }
    ui.label(format!(
        "σN / σmy / σmz / τT in N/mm² · {} / {} / {} / {}",
        de(z.normal_mpa),
        de(z.biegung_mpa[0]),
        de(z.biegung_mpa[1]),
        de(z.torsion_mpa)
    ));
}
fn auswertung(ui: &mut Ui, e: &Ergebnis, index: &mut usize) {
    ui.separator();
    ui.heading("Brandverlauf");
    for err in &e.gesperrt {
        ui.colored_label(ui.visuals().error_fg_color, format!("Gesperrt · {err}"));
    }
    for err in &e.ueberschritten {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Grenze überschritten · {err}"),
        );
    }
    if let Some(t) = e.querschnittsverlust_min {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!("Kein wirksamer Restquerschnitt mehr ab {} min", de(t)),
        );
    }
    if let Some(t) = e.erste_ueberschreitung_min {
        ui.colored_label(
            ui.visuals().error_fg_color,
            format!(
                "Erste festgestellte Überschreitung am Stab bei {} min",
                de(t)
            ),
        );
    }
    if let Some(i) = e.spitze {
        let a = &e.zeitreihe[i];
        if let Some(sp) = &a.spitze {
            if ui
                .button(format!(
                    "Größtes Stab-η {} bei {} min anzeigen",
                    de(sp.eta),
                    de(a.profil.zeit_min)
                ))
                .clicked()
            {
                *index = i
            }
        }
    }
    for x in &e.offen {
        ui.colored_label(ui.visuals().warn_fg_color, x);
    }
    ui.label("Ausnutzung des Stabs je Zeitschritt · im Diagramm einen Zeitpunkt wählen");
    zeichnung::zeitachse(ui, e, index);
    ui.horizontal_wrapped(|ui| {
        if ui.button("Start").clicked() {
            *index = 0
        }
        if ui.button("←").clicked() {
            *index = (*index).saturating_sub(1)
        }
        if ui.button("→").clicked() {
            *index = (*index + 1).min(e.zeitreihe.len() - 1)
        }
        if ui.button("Zielzeit").clicked() {
            *index = e.zeitreihe.len() - 1
        }
    });
    let r = &e.zeitreihe[*index];
    let q = &r.profil;
    ui.strong(format!(
        "{} min · Brandgas {:.1} °C · {} Zeitpunkte",
        de(q.zeit_min),
        q.gas_c,
        e.zeitreihe.len()
    ));
    zeichnung::profil(ui, q);
    ui.label(format!(
        "Nach Abbrand {} × {} mm · wirksam {} × {} mm",
        de(q.rest_mm[0]),
        de(q.rest_mm[1]),
        de(q.wirksam_mm[0]),
        de(q.wirksam_mm[1])
    ));
    ui.label(format!(
        "A {} mm² · Schwerpunkt Δy / Δz · {} / {} mm",
        de(q.flaeche_mm2),
        de(q.mitte_mm[0]),
        de(q.mitte_mm[1])
    ));
    if let Some(x) = &r.hinweis {
        ui.colored_label(ui.visuals().error_fg_color, x);
    }
    if let (Some(z), Some(n)) = (&r.spitze, r.fall) {
        ui.label(&e.ziel[n].formel);
        spitze(ui, z)
    }
    ui.collapsing("Abbrand und Befestigung", |ui| {
        let p = &e.parameter;
        ui.label(format!(
            "β₀ / βn · {} / {} mm/min · d₀ {} mm",
            de(p.beta_0),
            de(p.beta_n),
            de(p.d0_mm)
        ));
        for (i, u) in q.seiten.iter().enumerate() {
            let x = e.seiten[i];
            ui.strong(format!("{} · {}", SEITEN[i], u.phase));
            ui.label(format!(
                "dchar,0 / dchar,n {} / {} mm · k₀ {}",
                de(u.dchar_0_mm),
                de(u.dchar_n_mm),
                de(u.k0)
            ));
            if x.art == Beflammung::Geschuetzt {
                ui.label(format!(
                    "{} · tch / tf / ta in min · {} / {} / {} · k₂ {}",
                    x.schutz.text(),
                    de(x.tch_min),
                    de(x.tf_min),
                    de(x.ta_min),
                    de(x.k2)
                ));
                ui.label(format!(
                    "Befestigung außen ≥ {} mm · innen ≥ {} mm",
                    de(x.lf_min_mm),
                    de(x.lf_innen_min_mm)
                ));
            }
        }
    });
    if let Some(c) = &r.werte {
        ui.collapsing("Festigkeiten und Stabilität", |ui| {
            ui.label(format!(
                "kfi {} · γM,fi {} · kmod,fi für m / c / t und E · {} / {} / {}",
                de(e.parameter.kfi),
                de(e.parameter.gamma_m),
                de(c.kmod_m),
                de(c.kmod_c),
                de(c.kmod_t_e)
            ));
            ui.label(format!(
                "fm,y / fm,z / fc / ft in N/mm² · {} / {} / {} / {}",
                de(c.fm_mpa[0]),
                de(c.fm_mpa[1]),
                de(c.fc_mpa),
                de(c.ft_mpa)
            ));
            ui.label(format!(
                "Ed,fi {} N/mm² · Wy / Wz {} / {} mm³",
                de(c.e_mpa),
                de(c.w_mm3[0]),
                de(c.w_mm3[1])
            ));
            for (i, name) in ["y", "z"].into_iter().enumerate() {
                ui.label(format!(
                    "Um {name} · Knicklänge {} m · λrel {} · kc {}",
                    de(c.lagerung.knicken_m[i]),
                    de(c.lambda_rel[i]),
                    de(c.kc[i])
                ));
            }
            if let Some(k) = c.lambda_rel_m {
                ui.label(format!(
                    "Kipplänge {} m · λrel,m {} · kcrit {}",
                    de(c.lagerung.kippen_m),
                    de(k),
                    de(c.kcrit)
                ));
            } else {
                ui.label("Druckrand durchgehend gehalten.");
            }
        });
    }
    ui.collapsing("Alle Brandkombinationen zur Zielzeit", |ui| {
        for a in &e.ziel {
            ui.collapsing(&a.formel, |ui| {
                if let Some(n) = &a.nachweis {
                    for z in n.vergleiche.values() {
                        spitze(ui, z)
                    }
                } else {
                    ui.label("Kein auswertbarer Restquerschnitt.");
                }
            });
        }
    });
    if !e.anschluesse.is_empty() {
        ui.collapsing("Endanschlüsse zur Zielzeit", |ui| {
            for w in &e.anschluesse {
                ui.strong(format!("{:?} · {} · {} kN", w.ende, w.fall, de(w.kraft_kn)));
                ui.label(format!(
                    "Zeitgrenze {} min · Mindestzugabe {} mm",
                    de(w.grenze_min),
                    de(w.zusatz_mm)
                ));
                if let Some(x) = w.grunddauer_min {
                    ui.label(format!("Grunddauer {} min", de(x)));
                }
                if let (Some(x), Some(y)) = (w.rd_kn, w.eta) {
                    ui.label(format!("Rd,fi {} kN · η {}", de(x), de(y)));
                }
                if let Some(x) = w.kfi_n_mm {
                    ui.label(format!("Kfi {} N/mm", de(x)));
                }
                for x in w.verletzungen.iter().chain(&w.sperren) {
                    ui.colored_label(ui.visuals().error_fg_color, x);
                }
            }
        });
    }
}

#[derive(Default)]
pub struct Sicht {
    id: String,
    wahl: Option<String>,
    index: usize,
    cache: Option<(String, R<Ergebnis>)>,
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
        ui.heading("Holzbrand");
        ui.label(UMFANG);
        let mut ids = s
            .teile
            .iter()
            .filter(|t| {
                !t.flaeche
                    && t.rolle == Rolle::Tragend
                    && t.stahlprofil.is_none()
                    && t.kaltprofil.is_none()
                    && t.beton_gurt.is_none()
                    && t.bogen.is_none()
            })
            .map(|t| t.id.as_str())
            .collect::<BTreeSet<_>>();
        ids.extend(liste.keys().map(String::as_str));
        if ids.is_empty() {
            ui.label("Zuerst einen tragenden Holzstab anlegen.");
            return;
        }
        if wahl != self.wahl.as_deref() {
            self.wahl = wahl.map(str::to_string);
            if let Some(id) = wahl.filter(|id| ids.contains(*id)) {
                self.id = id.into()
            }
        }
        if !ids.contains(self.id.as_str()) {
            self.id = liste
                .keys()
                .next()
                .cloned()
                .unwrap_or_else(|| ids.first().unwrap().to_string());
        }
        egui::ComboBox::from_id_salt("ec5-brand-stab")
            .selected_text(&self.id)
            .show_ui(ui, |ui| {
                for id in ids {
                    ui.selectable_value(&mut self.id, id.into(), id);
                }
            });
        if liste.contains_key(&self.id)
            && ui
                .small_button("Brandbemessung am Stab entfernen")
                .clicked()
        {
            liste.remove(&self.id);
            self.cache = None;
            return;
        }
        let Some(t) = s.teile.iter().find(|t| t.id == self.id) else {
            ui.label("Stab im aktuellen System nicht mehr vorhanden.");
            return;
        };
        ui.label(format!(
            "{} · {} · {:.0} × {:.0} mm · {:.2} m",
            t.geschoss,
            t.material,
            1000. * t.b,
            1000. * t.h,
            laenge(t)
        ));
        if !liste.contains_key(&self.id) {
            if s.norm.is_none() {
                ui.label("Unter Lasten die Einwirkungskombinationen einrichten.");
                return;
            }
            if ui.button("Brandbemessung anlegen").clicked() {
                liste.insert(self.id.clone(), Eingabe::neu(s));
                return;
            }
            let mut kopie = None;
            for (id, v) in liste.iter() {
                if ui.button(format!("Angaben von {id} übernehmen")).clicked() {
                    let mut neu = v.clone();
                    neu.anschluesse.clear();
                    neu.anschlussbeleg.clear();
                    neu.grundlage = false;
                    neu.bestaetigt.clear();
                    kopie = Some(neu);
                }
            }
            if let Some(neu) = kopie {
                liste.insert(self.id.clone(), neu);
            }
            return;
        }
        let Some(v) = liste.get_mut(&self.id) else {
            return;
        };
        ui.push_id(("holzbrand",&self.id),|ui|{
            ui.collapsing("Norm, Brandereignis und Zielzeit",|ui|grundlage(ui,v,s));
            ui.collapsing("Holz und Materialbeleg",|ui|stoff(ui,v,t));
            ui.collapsing("Beflammung und Bekleidung",|ui|seiten(ui,v));
            ui.collapsing("Stabilität und Ausfall der Halterung",|ui|stabil(ui,v));
            ui.collapsing("Anschlüsse und Lager",|ui|anschluesse(ui,v));
            ui.checkbox(&mut v.grundlage,"Normbrand, konstante Lagerbedingungen, Einwirkungszuordnung und Anwendbarkeit der Bauteilberechnung geprüft");
        });
        let key = v.schluessel(run, &self.id);
        if key != v.bestaetigt {
            self.cache = None;
            v.bestaetigt.clear();
            if let (Ok(p), true) = (v.parameter(), gueltig(v.dauer_min, 0.1, 240.)) {
                let z = v
                    .seiten
                    .iter()
                    .map(|u| Verlauf::aus(u, &p, v.dauer_min))
                    .collect::<R<Vec<_>>>();
                if let Ok(z) = z {
                    if let Ok(seiten) = <[Verlauf; 4]>::try_from(z) {
                        ui.small("Geometrische Vorschau zur Zielzeit");
                        zeichnung::profil(ui, &Querschnitt::bei(t, v, &p, &seiten, v.dauer_min));
                    }
                }
            }
            if let Err(e) = v.pruefen(t, s) {
                ui.colored_label(ui.visuals().warn_fg_color, e);
                return;
            }
            if s.bestaetigt != run || run.is_empty() {
                ui.label("Zuerst den Systemstand in Netz und Lauf bestätigen.");
                return;
            }
            if ui
                .button("Angaben für diesen Brandfall und Systemstand bestätigen")
                .clicked()
            {
                v.bestaetigt = key.clone()
            } else {
                return;
            }
        }
        let Some((m, l)) = fem.filter(|_| s.bestaetigt == run) else {
            self.cache = None;
            ui.label("Unter Netz und Lauf das gesamte Modell linear rechnen.");
            return;
        };
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let e = rechnen(v, t, run, s, m, l);
            self.index = e.as_ref().map_or(0, |x| x.zeitreihe.len() - 1);
            self.cache = Some((key, e))
        }
        match &self.cache.as_ref().unwrap().1 {
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
            }
            Ok(e) => {
                ui.push_id(("holzbrand-wert", &self.id), |ui| {
                    auswertung(ui, e, &mut self.index)
                });
            }
        }
    }
}
