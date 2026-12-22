use super::*;
use crate::design::{INK, RED, SUB, TEAL, WARNUNG};
use egui::{RichText, Ui};
use std::fmt::Write;

fn status(e: &Ergebnis) -> String {
    if e.fehler.is_empty() && e.offen.is_empty() {
        "Hinterlegte Deckungs- und Betongrenzen eingehalten".into()
    } else {
        format!(
            "{}{} Abweichungen · {} offene Punkte",
            if e.offen.is_empty() {
                ""
            } else {
                "Vorläufige Werte · "
            },
            e.fehler.len(),
            e.offen.len()
        )
    }
}
fn grundlagen(e: &Ergebnis) -> Vec<String> {
    let v = &e.eingabe;
    let mut z=vec![
        format!("{} · {} · {} · {}",v.bauteil,v.land,v.region,v.norm()),
        format!("{} · {} Jahre · Größtkorn {} mm · w/z {} · Zement {} kg/m³ · Luft {} %.",beton::klasse(v.fck,v.leicht),v.jahre,mm(v.dg_mm),wert(v.wz),wert(v.zement),wert(v.luft)),
        format!("Luftporenansatz {}. {}",if v.luftporen{"aktiv"}else{"inaktiv"},v.beton),
        format!("Projektgrundlage · {}",v.normen),
        format!("Prüfvermerk · {} · {} · {}",v.pruefer,v.datum,if e.hash==v.bestaetigung{"Eingabestand bestätigt"}else{"offen"}),
        "4.4.1 · cmin = max(cmin,b, cmin,dur + Δcdur,γ − Δcdur,st − Δcdur,add, 10 mm) mit den ausgewiesenen Zusätzen.".into(),
        "Für cnom werden Verbund und Dauerhaftigkeit jeweils mit ihrem Vorhaltemaß geprüft. Am Außenstahl zählt die größte Anforderung abzüglich des jeweiligen Rücksprungs.".into(),
        "cv enthält vereinbarte Zusatzvorgaben und das gewählte Aufrunden. Alle Maße in mm. Die Bewertung nutzt ungerundete Werte.".into(),
    ];
    if v.de() {
        if v.din_f {
            z.push(format!("{DIN_F} · Normalbeton ohne Anrechnung von Zusatzstoffen. Auswahl für dieses Projekt."));
        }
        z.push(format!("E.1DE · XF4-Ansatz {}, r = {}. Für XM und weitere Betonanforderungen gilt die dokumentierte Betonspezifikation.",v.xf4.text(),wert(v.r)));
    } else {
        z.push(format!("Betonsorte {}. Nationale Zahlenwerte sind Projektangaben aus den angegebenen Fundstellen. Die Katalogquellen belegen die Ausgaben.",if v.at_sorte.trim().is_empty(){"ohne Kurzbezeichnung"}else{v.at_sorte.trim()}));
    }
    z.push("Die Klassenprüfung umfasst Mindestfestigkeit und eingetragene Mischungsgrenzen. Weitere Anforderungen an Beton, Ausführung, Sonderfugen und Brandschutz fachlich prüfen. Keine Ausführungsfreigabe.".into());
    z
}
fn quellen(e: &Ergebnis) -> Vec<(&'static str, &'static str)> {
    if e.eingabe.de() {
        let mut q = QUELLEN_DE.to_vec();
        if e.eingabe.din_f {
            q.push((DIN_F, DIN_F_LINK));
        }
        return q;
    }
    let mut q = QUELLEN_AT.to_vec();
    if e.eingabe.seiten.values().any(|d| d.ooe != Ooe::Aus) {
        q.push((OOE, OOE_LINK));
    }
    if e.eingabe
        .seiten
        .values()
        .any(|d| d.tirol != Tirol::Aus || d.zone != Zone::Aus)
    {
        q.push((TIROL, TIROL_LINK));
    }
    q
}
pub fn anzeigen(ui: &mut Ui, e: &Ergebnis) {
    ui.push_id(("Deckungsbericht", &e.eingabe.bauteil), |ui| {
        ui.label(
            RichText::new("Betondeckung nach Bauteilseite")
                .color(INK)
                .strong(),
        );
        ui.colored_label(
            if !e.fehler.is_empty() {
                RED
            } else if !e.offen.is_empty() {
                WARNUNG
            } else {
                TEAL
            },
            status(e),
        );
        for x in &e.fehler {
            ui.colored_label(RED, x);
        }
        for x in &e.offen {
            ui.colored_label(WARNUNG, x);
        }
        for (seite, w) in &e.seiten {
            ui.push_id(seite, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.strong(seite);
                    ui.label(format!(
                        "Geplant {} mm · cv ≥ {} mm",
                        mm(w.ist_mm),
                        mm(w.cv_mm)
                    ));
                });
                ui.colored_label(
                    SUB,
                    format!(
                        "cmin {} mm · cnom {} mm · {} · {}",
                        mm(w.c_min_mm),
                        mm(w.c_nom_mm),
                        w.massgebend,
                        if w.fck_min > 0.0 {
                            format!("fck ≥ {} MPa", mm(w.fck_min))
                        } else {
                            "Mindestfestigkeit offen".into()
                        }
                    ),
                );
                ui.collapsing("Berechnungsweg", |ui| {
                    for x in &w.protokoll {
                        ui.label(x);
                    }
                });
            });
        }
        ui.collapsing("Projekt und Nachweise", |ui| {
            for x in grundlagen(e) {
                ui.label(x);
            }
            for (name, url) in quellen(e) {
                ui.hyperlink_to(name, url);
            }
            ui.small(format!("{} · {}", e.stand, e.hash));
        });
    });
}

fn esc(x: &str) -> String {
    x.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
}
pub fn bericht(e: &Ergebnis) -> String {
    let mut h = String::from("<section><h3>Dauerhaftigkeit und Betondeckung</h3>");
    let _ = write!(h, "<p><strong>{}</strong></p>", esc(&status(e)));
    for (name, liste) in [("Abweichung", &e.fehler), ("Offen", &e.offen)] {
        for x in liste {
            let _ = write!(h, "<p><strong>{name}</strong> · {}</p>", esc(x));
        }
    }
    for z in grundlagen(e) {
        let _ = write!(h, "<p>{}</p>", esc(&z));
    }
    h.push_str("<table><thead><tr><th>Seite</th><th>fck,min [MPa]</th><th>cmin</th><th>cnom</th><th>cv,min</th><th>Plan</th><th>Maßgebend</th></tr></thead><tbody>");
    for (s, w) in &e.seiten {
        let _=write!(h,"<tr><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td><td>{}</td></tr>",
            esc(s),if w.fck_min>0.0{mm(w.fck_min)}else{"offen".into()},mm(w.c_min_mm),mm(w.c_nom_mm),mm(w.cv_mm),mm(w.ist_mm),esc(&w.massgebend));
    }
    h.push_str("</tbody></table>");
    for (s, w) in &e.seiten {
        let _ = write!(h, "<h4>{}</h4><ul>", esc(s));
        for z in &w.protokoll {
            let _ = write!(h, "<li>{}</li>", esc(z));
        }
        h.push_str("</ul>");
    }
    h.push_str("<h4>Quellen</h4><ul>");
    for (name, url) in quellen(e) {
        let _ = write!(h, "<li><a href=\"{}\">{}</a></li>", esc(url), esc(name));
    }
    let _ = write!(
        h,
        "</ul><p>{} · Eingabestand {}</p></section>",
        esc(&e.stand),
        esc(&e.hash)
    );
    h
}
