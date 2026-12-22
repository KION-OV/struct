use super::*;
use crate::design::{INK, RED, SUB, TEAL, WARNUNG};
use egui::{RichText, Ui};

fn text(ui: &mut Ui, label: &str, x: &mut String) {
    let bez = ui.label(label);
    ui.add(
        egui::TextEdit::singleline(x)
            .hint_text("Noch offen")
            .char_limit(4096)
            .desired_width(ui.available_width()),
    )
    .labelled_by(bez.id);
}
fn feld(ui: &mut Ui, x: &mut f64, schritt: f64) -> egui::Response {
    ui.add_sized(
        [85.0, 23.0],
        egui::DragValue::new(x)
            .speed(schritt)
            .max_decimals(7)
            .custom_formatter(|n, _| {
                format!("{n:.7}")
                    .trim_end_matches('0')
                    .trim_end_matches('.')
                    .replace('.', ",")
            })
            .custom_parser(|s| {
                s.trim()
                    .replace(',', ".")
                    .parse::<f64>()
                    .ok()
                    .filter(|x| x.is_finite())
            }),
    )
}
fn zahl(ui: &mut Ui, label: &str, x: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        let bez = ui.label(label);
        feld(ui, x, schritt).labelled_by(bez.id);
    });
}
fn vorgabe(ui: &mut Ui, label: &str, x: &mut Option<f64>, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        let mut aktiv = x.is_some();
        let bez = ui.checkbox(&mut aktiv, label);
        if bez.changed() {
            *x = aktiv.then_some(0.0)
        }
        if let Some(n) = x {
            feld(ui, n, schritt).labelled_by(bez.id);
        }
    });
}
macro_rules! wahl {
    ($ui:expr,$name:literal,$art:ident,$v:expr) => {
        $ui.horizontal_wrapped(|ui| {
            ui.label($name);
            egui::ComboBox::from_id_salt($name)
                .selected_text($v.text())
                .show_ui(ui, |ui| {
                    for &typ in $art::ALLE {
                        ui.selectable_value(&mut $v, typ, typ.text());
                    }
                });
        });
    };
}

fn material(ui: &mut Ui, v: &mut Eingabe) {
    ui.horizontal_wrapped(|ui| {
        ui.strong("Nutzungsdauer");
        ui.add(egui::DragValue::new(&mut v.jahre).suffix(" Jahre"));
    });
    let de = v.de();
    ui.checkbox(&mut v.leicht, "Leichtbeton mit geschlossenem Gefüge");
    ui.horizontal_wrapped(|ui| {
        ui.label("Beton");
        egui::ComboBox::from_id_salt("Druckfestigkeit")
            .selected_text(if v.fck == 0.0 {
                "Klasse wählen".into()
            } else {
                beton::klasse(v.fck, v.leicht)
            })
            .show_ui(ui, |ui| {
                for &(f, _) in beton::festigkeiten(v.leicht) {
                    ui.selectable_value(
                        &mut v.fck,
                        f64::from(f),
                        beton::klasse(f64::from(f), v.leicht),
                    );
                }
            });
    });
    zahl(ui, "Größtkorn in mm", &mut v.dg_mm, 0.5);
    vorgabe(ui, "w/z-Wert", &mut v.wz, 0.002);
    vorgabe(ui, "Zement in kg/m³", &mut v.zement, 1.0);
    ui.checkbox(
        &mut v.luftporen,
        "Luftporenbildner und Mindestluftgehalt belegt",
    );
    vorgabe(ui, "Luftgehalt vor dem Einbau in %", &mut v.luft, 0.05);
    if !de {
        text(
            ui,
            "Österreichische Kurzbezeichnung der Betonsorte",
            &mut v.at_sorte,
        );
    }
    if de {
        ui.checkbox(
            &mut v.din_f,
            "DIN 1045-2:2008-08 im Projekt vereinbart, Anhang F anwenden",
        );
        if v.din_f {
            ui.small("Nur Normalbeton ohne Anrechnung von Zusatzstoffen. Strengere Projektgrenzen bleiben wirksam. Anwendbarkeit der Ausgabe im Projekt belegen.");
        }
        if v.abzug_dg63 || v.din_f && v.dg_mm == 63.0 {
            ui.checkbox(
                &mut v.abzug_dg63,
                "30 kg/m³ weniger Mindestzement bei 63 mm Größtkorn",
            );
        }
        if v.luft_einzel.is_some() || v.din_f && v.luftporen {
            vorgabe(
                ui,
                "Ungünstigster LP-Einzelwert in %",
                &mut v.luft_einzel,
                0.05,
            );
        }
        ui.checkbox(
            &mut v.langsam,
            "Langsame oder sehr langsame Erhärtung mit 28-Tage-Prüfung",
        );
        if v.langsam || v.r.is_some() {
            vorgabe(ui, "Festigkeitsverhältnis r", &mut v.r, 0.001)
        }
        if v.seiten.values().any(|d| d.x.contains_key("XF4")) || v.xf4 != Frost::Regel {
            wahl!(ui, "XF4 · Beton nach E.1DE", Frost, v.xf4);
        }
    }
    text(
        ui,
        "Betonspezifikation mit Sorte, Mischung, Gesteinskörnung und Nachbehandlung",
        &mut v.beton,
    );
    text(
        ui,
        "Normausgaben, regionale Einführung und Fundstelle der Projektregeln",
        &mut v.normen,
    );
}

#[derive(Clone, Copy)]
struct Profil {
    de: bool,
    din_f: bool,
    lp: bool,
    leicht: bool,
    jahre: u16,
}

fn klasse(ui: &mut Ui, p: Profil, x: &str, a: &mut Anforderung) {
    let korrosion = beton::korrosion(x);
    let quelle = belegt(&a.quelle);
    egui::CollapsingHeader::new(RichText::new(format!("{x} · {}",if quelle{"Anforderungen"}else{"Fundstelle fehlt"})).color(if quelle{INK}else{WARNUNG}))
        .id_salt(("Exposition",x)).default_open(!p.de||!quelle).show(ui,|ui|{
            if !p.de && korrosion{
                ui.small("Maßgebende ÖNORM-Werte über alle verwendeten Stahlsorten. Nullwerte ausdrücklich setzen.");
                vorgabe(ui,"cmin,dur in mm",&mut a.dur,0.5);
                vorgabe(ui,"Δcdur,γ in mm",&mut a.gamma,0.5);
                vorgabe(ui,"Δcdev,dur in mm",&mut a.dev,0.5);
            }
            if p.de{
                if (korrosion && !matches!(x,"XC1"|"X0") && !p.leicht)||a.abzug{
                    ui.checkbox(&mut a.abzug,"5 mm nach 4.3DE abziehen. Zuordnung von Festigkeit und w/z-Wert belegen.");
                }
                if beton::erlaubt_lp(x)||beton::erlaubt_r(x,p.lp)||a.niedrigere_klasse||p.din_f&&x.starts_with("XM"){
                    ui.checkbox(&mut a.niedrigere_klasse,if x.starts_with("XM"){"Eine Festigkeitsklasse gemäß F.2.2, Fußnote d, abziehen"}else{"Eine Festigkeitsklasse gemäß E.1DE, Fußnote a oder c, abziehen"});
                }
                if p.din_f&&x=="XM2"||a.xm2_behandlung{
                    ui.checkbox(&mut a.xm2_behandlung,"XM2 mit nachgewiesener Oberflächenbehandlung");
                }
            }
            vorgabe(ui,if p.de&&!x.starts_with("XM")&&!p.leicht{"Zusätzliche Mindestfestigkeit in MPa"}else{"Mindestfestigkeit in MPa"},&mut a.fck,1.0);
            vorgabe(ui,"Höchster w/z-Wert",&mut a.wz_max,0.002);
            vorgabe(ui,"Mindestzement in kg/m³",&mut a.zement_min,1.0);
            vorgabe(ui,"Mindestluftgehalt in %",&mut a.luft_min,0.05);
            if !p.din_f&&(a.wz_max.is_none()||a.zement_min.is_none()||a.abweichend){
                ui.checkbox(&mut a.abweichend,"Fehlende Mischungsgrenzen durch gesonderten Nachweis beurteilt");
            }
            text(ui,"Betonregeln und Erfüllung je Klasse mit Ausgabe, Abschnitt und Nachweis",&mut a.quelle);
        });
}
fn exposition(ui: &mut Ui, p: Profil, d: &mut Detail) {
    ui.label("Alle gleichzeitig wirkenden Klassen auswählen.");
    ui.horizontal_wrapped(|ui| {
        for &(x, name) in beton::KLASSEN {
            let mut an = d.x.contains_key(x);
            if ui.toggle_value(&mut an, x).on_hover_text(name).changed() {
                if an {
                    d.x.insert(x.into(), Anforderung::default());
                } else {
                    d.x.remove(x);
                }
            }
        }
    });
    if !p.de {
        let id = ui.make_persistent_id("Weitere Klasse");
        let mut code = ui.data(|d| d.get_temp::<String>(id)).unwrap_or_default();
        ui.horizontal_wrapped(|ui| {
            ui.add(
                egui::TextEdit::singleline(&mut code)
                    .hint_text("XAL1, XAT2 …")
                    .desired_width(104.0)
                    .char_limit(18),
            );
            let x = code.trim().to_ascii_uppercase();
            if ui
                .add_enabled(
                    x.len() > 2
                        && x.starts_with('X')
                        && !d.x.contains_key(&x)
                        && x.bytes()
                            .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_'),
                    egui::Button::new("Betonangriff ergänzen"),
                )
                .clicked()
            {
                d.x.insert(x, Anforderung::default());
                code.clear();
            }
        });
        ui.data_mut(|d| d.insert_temp(id, code));
    } else {
        ui.horizontal_wrapped(|ui| {
            ui.label("Feuchte nach NA.7");
            for x in ["WO", "WF", "WA"] {
                ui.selectable_value(&mut d.feuchte, x.into(), x);
            }
        });
    }
    if d.x.contains_key("X0") || d.rh.is_some() {
        vorgabe(ui, "Relative Feuchte in %", &mut d.rh, 0.1)
    }
    text(ui, "Umgebung und Einstufung der Seite", &mut d.eingestuft);
    ui.checkbox(&mut d.befahren, "Dach- oder Verkehrsfläche");
    if d.befahren || d.x.contains_key("XA3") || !d.schutz.is_empty() {
        text(ui, "Schutz, Inspektion und Instandhaltung", &mut d.schutz)
    }
    let mut loeschen = None;
    for (x, a) in &mut d.x {
        ui.push_id(x, |ui| {
            klasse(ui, p, x, a);
            if !beton::KLASSEN.iter().any(|(s, _)| s == x)
                && ui.small_button(format!("{x} entfernen")).clicked()
            {
                loeschen = Some(x.clone());
            }
        });
    }
    if let Some(x) = loeschen {
        d.x.remove(&x);
    }
}

fn stahl(ui: &mut Ui, p: Profil, s: &Seite, d: &mut Detail) {
    ui.label(
        "Die Durchmesser kommen aus dem Bauteil. Ohne Rücksprung gilt jeder Stab als außenliegend.",
    );
    for (j, (&phi, b)) in s.staebe_mm.iter().zip(&mut d.staebe).enumerate() {
        ui.push_id(("Stahl", j), |ui| {
            let label = format!(
                "Stab {} · {} {} mm · Rücksprung {} mm",
                j + 1,
                b.art.text(),
                mm(phi),
                mm(b.innen)
            );
            egui::CollapsingHeader::new(label)
                .id_salt("Zuordnung")
                .default_open(!p.de)
                .show(ui, |ui| {
                    wahl!(ui, "Stahl oder Hüllrohr", Stahl, b.art);
                    if let Some(ist) = b.modell {
                        ui.label(format!(
                            "Rücksprung aus dem Bewehrungsmodell · {} mm",
                            mm(ist)
                        ));
                        if ui.small_button("Rücksprung manuell eingeben").clicked() {
                            b.modell = None
                        }
                    } else {
                        zahl(ui, "Rücksprung der Außenkante in mm", &mut b.innen, 0.5);
                    }
                    if b.art == Stahl::Rechteck || b.zweite.is_some() {
                        vorgabe(ui, "Zweite Hüllrohrabmessung in mm", &mut b.zweite, 0.5)
                    }
                    if b.art == Stahl::Rostfrei || b.st.is_some() {
                        vorgabe(ui, "Zugelassener Abzug Δcdur,st in mm", &mut b.st, 0.5)
                    }
                    if matches!(b.art, Stahl::Stab | Stahl::Rostfrei) || !b.buendel.is_empty() {
                        ui.horizontal_wrapped(|ui| {
                            ui.label(format!("{} Stab/Stäbe im Bündel", 1 + b.buendel.len()));
                            if b.buendel.len() < 3 && ui.small_button("Stab ergänzen").clicked() {
                                b.buendel.push(phi)
                            }
                            if !b.buendel.is_empty()
                                && ui.small_button("Letzten entfernen").clicked()
                            {
                                b.buendel.pop();
                            }
                        });
                        for (n, x) in b.buendel.iter_mut().enumerate() {
                            zahl(ui, &format!("Zusatzstab {} · Ø in mm", n + 1), x, 0.5)
                        }
                        if b.buendel.len() >= 3 {
                            wahl!(ui, "Bündelbereich", Vier, b.vier);
                        }
                    }
                    if !p.de {
                        vorgabe(
                            ui,
                            "ÖNORM cmin,b inkl. Korn und Baustoff in mm",
                            &mut b.at_b,
                            0.5,
                        )
                    }
                    text(
                        ui,
                        "Lageplan, Bündelnachweis, Zulassung oder nationale Fundstelle",
                        &mut b.nachweis,
                    );
                });
        });
    }
    if s.staebe_mm.iter().any(|&p| p > 32.0) || d.dicke.is_some() {
        vorgabe(ui, "Bauteildicke in mm für 8.8", &mut d.dicke, 1.0)
    }
}
fn ausfuehrung(ui: &mut Ui, p: Profil, d: &mut Detail, s: &Seite) {
    ui.strong("Nutzungsdauer und Ausführung");
    vorgabe(ui, "Zusatz für Nutzungsdauer in mm", &mut d.dauer_plus, 0.5);
    if p.jahre > 50 || !p.de || d.dauer_plus.is_some() || !d.lebensdauer.is_empty() {
        text(
            ui,
            "Einstufung und Nachweis der Nutzungsdauer",
            &mut d.lebensdauer,
        );
    }
    if p.de {
        wahl!(ui, "Vorhaltemaß", Guete, d.guete);
        if d.guete != Guete::Normal {
            ui.small(if d.guete == Guete::Werk {
                "Werküberwachung, Messung am fertigen Teil und Aussortieren belegen."
            } else {
                "Kontrolle bei Planung, Entwurf, Herstellung und Ausführung belegen."
            });
        }
    } else {
        vorgabe(ui, "Δcdev,b in mm", &mut d.at_dev_b, 0.5);
    }
    if !p.de || d.guete != Guete::Normal || !d.qualitaet.is_empty() {
        text(ui, "Quelle und Qualitätssicherung", &mut d.qualitaet)
    }
    zahl(ui, "Zusätzliche Toleranz in mm", &mut d.dev_plus, 0.5);
    zahl(
        ui,
        "Zusätzliche Mindestdeckung in mm",
        &mut d.deckung_plus,
        0.5,
    );
    wahl!(ui, "Betonage", Untergrund, d.untergrund);
    if !p.de && (d.untergrund != Untergrund::Glatt || d.at_k.is_some()) {
        vorgabe(ui, "Mindestzuschlag k in mm", &mut d.at_k, 0.5)
    }
    zahl(ui, "Unebenheit des Untergrundes in mm", &mut d.uneben, 0.5);
    ui.checkbox(
        &mut d.rau,
        "Strukturierte Oberfläche, mindestens 5 mm Zuschlag",
    );
    if d.rau || d.rau_plus.is_some() {
        vorgabe(
            ui,
            "Abweichender Strukturzuschlag in mm",
            &mut d.rau_plus,
            0.5,
        )
    }
    if d.x.keys().any(|x| x.starts_with("XM")) || d.at_xm.is_some() || !d.sonderfall.is_empty() {
        wahl!(ui, "Verschleiß", Verschleiss, d.verschleiss);
        if !p.de {
            vorgabe(ui, "Opferbeton in mm", &mut d.at_xm, 0.5)
        }
        text(
            ui,
            "Nachweis für Verschleiß und Gesteinskörnung",
            &mut d.sonderfall,
        );
    }
    if !p.de {
        vorgabe(ui, "Größtkorn ≤ Faktor × Deckung", &mut d.at_faktor, 0.01);
        ui.small("Zusatzbedingungen nur bei ausdrücklicher Vereinbarung für Brücken. Spritzwasserzone bis 6 m seitlich und 3 m über der Fahrbahn.");
        wahl!(ui, "Tirol 2021 · 3.1", Zone, d.zone);
        wahl!(ui, "Tirol 2021 · 3.2 · Größtkorn", Tirol, d.tirol);
        wahl!(ui, "Oberösterreich 2025 · 2.6.1", Ooe, d.ooe);
    }
    vorgabe(
        ui,
        "Planraster zum Aufrunden von cv in mm",
        &mut d.raster,
        0.5,
    );
    ui.strong("Brandachsabstand");
    ui.label(format!(
        "Maßgebende Achse aus dem Bauteil · {} mm",
        wert(s.achsabstand_mm)
    ));
    vorgabe(ui, "Geforderter Achsabstand in mm", &mut d.brand, 0.5);
    if d.brand.is_some() || !d.brandquelle.is_empty() {
        text(
            ui,
            "Nachweis, Bezugsachse, Feuerwiderstand und Fundstelle",
            &mut d.brandquelle,
        )
    }
}

fn quelle(ui: &mut Ui, v: &mut Eingabe, k: &Kontext<'_>) {
    ui.strong("Fachliche Quellenprüfung");
    ui.label("Die Bestätigung bezieht sich auf diese Eingaben und die aktuelle Bewehrung. Änderungen erfordern eine erneute Prüfung.");
    text(ui, "Geprüft durch", &mut v.pruefer);
    text(ui, "Prüftag im Format JJJJ-MM-TT", &mut v.datum);
    let e = match rechnen(v, k) {
        Ok(e) => e,
        Err(m) => {
            ui.colored_label(RED, m);
            return;
        }
    };
    if !e.fehler.is_empty() || !e.offen.is_empty() {
        let titel = format!(
            "Eingabe prüfen · {} Abweichungen · {} offene Punkte",
            e.fehler.len(),
            e.offen.len()
        );
        egui::CollapsingHeader::new(RichText::new(titel).color(WARNUNG))
            .id_salt("Deckungshinweise")
            .default_open(true)
            .show(ui, |ui| {
                for m in &e.fehler {
                    ui.colored_label(RED, m);
                }
                for m in &e.offen {
                    ui.colored_label(WARNUNG, m);
                }
            });
    }
    if v.bestaetigung == e.hash {
        ui.colored_label(TEAL, "Quellen für diesen Stand bestätigt.");
        if ui.small_button("Bestätigung zurücknehmen").clicked() {
            v.bestaetigung.clear()
        }
    } else {
        let aktiv = e.offen.len() == 1
            && belegt(&v.normen)
            && belegt(&v.beton)
            && v.pruefer.trim().chars().count() >= 2
            && datum_ok(&v.datum);
        if ui
            .add_enabled(
                aktiv,
                egui::Button::new("Prüfung der Fundstellen und Zuordnung bestätigen"),
            )
            .clicked()
        {
            v.bestaetigung = e.hash;
        }
    }
    ui.small("Die Bestätigung ersetzt weder projektspezifische Nachweise noch eine Freigabe.");
}
fn editor(ui: &mut Ui, v: &mut Eingabe, k: &Kontext<'_>) {
    if !v.passt(k) {
        ui.colored_label(
            WARNUNG,
            "Standort, Bauteil oder Stabliste passt nicht mehr zur gespeicherten Zuordnung.",
        );
        if v.land == k.land && v.region == k.region.trim() && v.bauteil == k.name {
            if ui
                .button("Seiten abgleichen und geänderte Stablisten neu zuordnen")
                .clicked()
            {
                let mut neu = Eingabe::fuer(k);
                for (name, d) in &mut neu.seiten {
                    if let Some(alt) = v.seiten.get(name) {
                        let mut uebernahme = alt.clone();
                        if alt.staebe.len() != d.staebe.len() {
                            uebernahme.staebe = d.staebe.clone()
                        }
                        *d = uebernahme;
                    }
                }
                v.seiten = neu.seiten;
                v.bestaetigung.clear();
            }
        } else if ui
            .button("Alte Deckungsregeln verwerfen und neu zuordnen")
            .clicked()
        {
            *v = Eingabe::fuer(k);
        }
        return;
    }
    ui.label(RichText::new(v.norm()).strong().color(INK));
    if v.de() {
        ui.small("Anforderungsklasse S3 für 50 Jahre. Für längere Nutzungsdauer eine Projektregel hinterlegen. Kein pauschaler Beschichtungsabzug.");
    } else {
        ui.colored_label(WARNUNG,"Österreichische Werte mit ÖNORM-Ausgabe, Abschnitt und Projektbezug je Klasse angeben. Kataloglinks belegen nur die Ausgaben.");
    }
    ui.collapsing("Quellen und Anwendungsbereich",|ui|{
        for &(name,url) in if v.de(){QUELLEN_DE}else{QUELLEN_AT}{ui.hyperlink_to(name,url);}
        if !v.de(){ui.hyperlink_to(TIROL,TIROL_LINK);ui.hyperlink_to(OOE,OOE_LINK);}
        else{ui.hyperlink_to(DIN_F,DIN_F_LINK);}
        ui.label("Prüfung der Deckung und der hinterlegten Grenzwerte. Sonderfugen, Spannglieder ohne Verbund und vollständige Ausführungs- oder Brandschutznachweise separat bearbeiten.");
    });
    egui::CollapsingHeader::new("Baustoff und Projektgrundlage")
        .default_open(true)
        .show(ui, |ui| material(ui, v));
    let p = Profil {
        de: v.de(),
        din_f: v.din_f,
        lp: v.luftporen,
        leicht: v.leicht,
        jahre: v.jahre,
    };
    let mut vorlage = None;
    for (j, s) in k.seiten.iter().enumerate() {
        let Some(d) = v.seiten.get_mut(&s.name) else {
            continue;
        };
        let label = format!(
            "{} · {} mm · {}",
            s.name,
            mm(s.ist_mm),
            if d.x.is_empty() {
                "Exposition fehlt".to_string()
            } else {
                d.x.keys().cloned().collect::<Vec<_>>().join(" + ")
            }
        );
        ui.push_id(("Seite",&s.name),|ui|{
            egui::CollapsingHeader::new(RichText::new(label).strong().color(TEAL)).id_salt("Details").default_open(j==0).show(ui,|ui|{
                exposition(ui,p,d);
                if k.seiten.len()>1 && !d.x.is_empty() && ui.small_button("Auf Seiten ohne Exposition übertragen").on_hover_text("Übernimmt Klassen, Betongrenzen, Feuchte und Ausführungsregeln. Stäbe, Brand und seitenspezifische Nachweise bleiben separat.").clicked(){
                    vorlage=Some(d.clone());
                }
                ui.separator();
                stahl(ui,p,s,d);
                ui.separator();
                ausfuehrung(ui,p,d,s);
            });
        });
    }
    if let Some(q) = vorlage {
        for d in v.seiten.values_mut().filter(|d| d.x.is_empty()) {
            d.x = q.x.clone();
            d.feuchte = q.feuchte.clone();
            d.rh = q.rh;
            d.lebensdauer = q.lebensdauer.clone();
            d.dauer_plus = q.dauer_plus;
            d.at_dev_b = q.at_dev_b;
            d.guete = q.guete;
            d.qualitaet = q.qualitaet.clone();
            d.dev_plus = q.dev_plus;
            d.deckung_plus = q.deckung_plus;
            d.raster = q.raster;
        }
    }
    ui.separator();
    quelle(ui, v, k);
}

pub fn zeigen(ui: &mut Ui, v: &mut Option<Eingabe>, k: &Kontext<'_>) {
    ui.push_id(("Deckung", k.name), |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Dauerhaftigkeit und Betondeckung");
            ui.colored_label(SUB, format!("{} · {} · {}", k.land, k.region, k.name));
        });
        if v.is_none() {
            if ui.button("Deckung für alle Seiten anlegen").clicked() {
                *v = Some(Eingabe::fuer(k));
            }
            return;
        }
        if let Some(eingabe) = v {
            editor(ui, eingabe, k);
        }
        ui.collapsing("Deckung entfernen", |ui| {
            if ui.button("Eingaben aller Seiten löschen").clicked() {
                *v = None;
            }
        });
    });
}
