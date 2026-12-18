use super::*;
use eframe::egui::{self, Ui};
#[derive(Clone, Default)]
struct Editor {
    filter: String,
    w: Wahl,
}
fn feld(ui: &mut Ui, name: &str, s: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(s).desired_width(ui.available_width()));
}
fn zahlen(ui: &mut Ui, paare: &mut [(&str, &mut String)]) {
    ui.horizontal_wrapped(|ui| {
        for (k, v) in paare {
            ui.label(*k);
            ui.add(egui::TextEdit::singleline(*v).desired_width(68.));
        }
    });
}
fn beleg(ui: &mut Ui, w: &mut Wahl, de: bool, z: &Zeile) {
    ui.strong("Geltung und Quellen");
    feld(ui, "Stichtag · JJJJ-MM-TT", &mut w.datum);
    feld(ui, "Landesvorschrift, Ausgabe und Geltung", &mut w.regel);
    feld(
        ui,
        if de {
            "Lastwert · Ausgabe, Abschnitt und Lastmodell"
        } else {
            "Lastwert · ÖNORM, Ausgabe, Abschnitt und Lastmodell"
        },
        &mut w.beleg,
    );
    if w.eigen(de) {
        feld(ui, "Projektklasse und Nutzung", &mut w.klasse);
        if !de {
            ui.label(format!("Faktoren mit {AT} und Abschnitt belegen."));
        }
        feld(
            ui,
            "Nationale Faktorquelle, Ausgabe und Abschnitt",
            &mut w.abschnitt,
        );
        feld(
            ui,
            "Begründung, Klasseneinfluss und ggf. Reduktion",
            &mut w.hinweis,
        );
    } else if z.klasse.is_empty() && z.code != "G" {
        ui.horizontal_wrapped(|ui| {
            ui.label("ψ nach Gebäudenutzung");
            for k in ["A", "B", "C", "D", "E", "F", "G"] {
                ui.selectable_value(&mut w.klasse, k.into(), k);
            }
        });
    }
}
fn werte(ui: &mut Ui, w: &mut Wahl, z: &Zeile, de: bool) {
    let g = z.code == "G";
    if de && z.code != "Q" {
        if ui
            .checkbox(&mut w.sonder, "Belegte eigene Faktoren statt DE-Ansatz")
            .changed()
        {
            w.klasse.clear();
            w.hinweis.clear();
            w.abschnitt.clear();
            w.reduktion = 0;
            w.gamma = Default::default();
            w.psi = Default::default();
            w.equ = Default::default();
            w.alpha.clear();
        }
    }
    if !w.eigen(de) {
        ui.label("Ständige Bemessungssituation · STR 6.10 · EQU Regelfall ohne Verankerungswiderstand. KFI nur auf ungünstige STR-Anteile.");
        if !w.punkt && (w.wohnen() || matches!(z.code, "E1.1" | "Z")) {
            ui.horizontal_wrapped(|ui| {
                ui.label("Reduktion");
                ui.selectable_value(&mut w.reduktion, 0, "keine");
                ui.selectable_value(&mut w.reduktion, 1, "αA");
                if z.code != "E1.1" {
                    ui.selectable_value(&mut w.reduktion, 2, "αn");
                }
            });
            if w.reduktion == 1 {
                feld(
                    ui,
                    "Sekundäres Tragglied · Einzugsfläche in m²",
                    &mut w.bezug,
                )
            }
            if w.reduktion == 2 {
                feld(
                    ui,
                    "Stütze oder Wand · Geschosse gleicher Nutzung oberhalb",
                    &mut w.bezug,
                )
            }
            if w.reduktion != 0 {
                ui.label("Dieser Faktor wirkt auf den ganzen Basisfall. Nur bei gleicher Berechtigung aller betroffenen Bauteile verwenden. Sonst getrennt untersuchen.");
            }
        }
        return;
    }
    ui.label("Projektwerte einschließlich Klasseneinfluss. EQU leer lassen, wenn kein EQU-Nachweis geführt wird.");
    for (k, v) in [("STR", &mut w.gamma), ("EQU", &mut w.equ)] {
        ui.label(k);
        let [lo, hi] = v;
        if g {
            zahlen(ui, &mut [("γ günstig", lo), ("γ ungünstig", hi)])
        } else {
            zahlen(ui, &mut [("γ ungünstig", hi)]);
            ui.label("Günstige Q entfallen.");
        }
    }
    if g && !de {
        feld(ui, "ξ nur bei 6.10b", &mut w.xi)
    }
    if !g {
        let [x, y, z] = &mut w.psi;
        zahlen(
            ui,
            &mut [("ψ0", x), ("ψ1", y), ("ψ2", z), ("α", &mut w.alpha)],
        );
        ui.label("α = 1 ohne Reduktion. Nur auf die unverminderte Leiteinwirkung.");
    }
}
fn last(ui: &mut Ui, w: &mut Wahl, z: &Zeile, de: bool) {
    ui.label(z.hinweis);
    if let Some(q) = z.q {
        ui.strong(format!("qk {q} kN/m²"));
    }
    if let Some(q) = z.punkt {
        ui.strong(format!(
            "{} {q} kN",
            if z.code.starts_with('F') {
                "Achse"
            } else {
                "Qk"
            }
        ));
    }
    if z.q.is_some() && z.punkt.is_some() || !de && !matches!(z.code, "G" | "W" | "S" | "T" | "Q") {
        if ui
            .checkbox(
                &mut w.punkt,
                if de && z.code.starts_with('F') {
                    "Achse statt Flächenlast"
                } else {
                    "Einzellast statt Flächenlast"
                },
            )
            .changed()
        {
            w.wert.clear();
            w.wand.clear();
            w.reduktion = 0;
            w.bezug.clear();
            w.flaeche.clear();
        }
        ui.label("Örtliche Lastbilder als eigenen Basisfall behandeln. Ausschluss mit der zugehörigen Flächenlast setzen.");
    }
    if matches!(z.code, "G" | "Q") {
        ui.horizontal_wrapped(|ui| {
            for k in ["kN/m³", "kN/m²", "kN/m", "kN"] {
                ui.selectable_value(&mut w.bezug, k.into(), k);
            }
        });
    }
    if de {
        match z.code {
            "A1" => feld(ui, "Lichte Höhe m", &mut w.hoehe),
            "D1" => feld(ui, "Verkaufsraum m²", &mut w.flaeche),
            "F1" if !w.punkt => feld(
                ui,
                "Optional · eindeutig ermittelte Einflussfläche m²",
                &mut w.flaeche,
            ),
            "S" => feld(
                ui,
                "Standorthöhe m über NN · Schwelle 1 000 m",
                &mut w.hoehe,
            ),
            _ => {}
        }
    }
    feld(
        ui,
        if z.q.is_some() || z.punkt.is_some() {
            "Optional höherer Ansatz in derselben Einheit"
        } else if z.code == "T" {
            "Charakteristische Temperaturänderung K"
        } else if matches!(z.code, "G" | "Q") {
            "Charakteristischer Wert"
        } else if w.punkt {
            "Charakteristischer Wert kN"
        } else {
            "Charakteristischer Wert kN/m²"
        },
        &mut w.wert,
    );
    if de && w.wohnen() && !w.punkt {
        feld(
            ui,
            "Optional · leichte unbelastete Trennwand mit Putz kN/m",
            &mut w.wand,
        );
        if !w.wand.is_empty() {
            ui.label("Keine parallelen Wände zu Balken ohne ausreichende Querverteilung. Doppelerfassung ausschließen.");
        }
    }
}
fn vorschau(ui: &mut Ui, p: &Vorschau) {
    let a = &p.aktion;
    ui.strong(format!("{} · {:.3} {}", a.kategorie, p.k, p.einheit));
    ui.label(&p.weg);
    ui.label(format!("γSTR {:.3} / {:.3}", a.gamma[0], a.gamma[1]));
    if a.equ[1] > 0. {
        ui.label(format!("γEQU {:.3} / {:.3}", a.equ[0], a.equ[1]));
    } else {
        ui.label("EQU offen · bei aktivem EQU gesperrt");
    }
    if let Some([x, y, z]) = a.psi {
        ui.label(format!("ψ0 {x} · ψ1 {y} · ψ2 {z} · α {:.4}", a.alpha));
    }
    if a.xi > 0. {
        ui.label(format!("ξ {}", a.xi));
    }
    ui.collapsing("Rechenwerte je Situation",|ui|{
 for (titel,x) in &p.werte{ui.label(format!("{titel} · {:.4} × {:.3} = {:.4} {}",x/p.k,p.k,x,p.einheit));}
 ui.label("Einzelanteile. Im Gleichungspaar wirkt 6.10a mit den begleitenden und 6.10b mit den führenden Q-Werten. Die vollständigen Kombinationen entstehen aus den zugeordneten Lastfällen.");
 });
}

pub(crate) fn zeigen(ui: &mut Ui, id: &str, land: &str, region: &str, basis: &str, v: &mut Aktion) {
    ui.push_id(("ew1",id),|ui|{
 if let Err(x)=pruefen(id,land,region,basis,v){ui.colored_label(ui.visuals().warn_fg_color,x);}
 egui::CollapsingHeader::new(format!("Einwirkungskatalog · {land} · {id}")).id_salt("katalog").show(ui,|ui|{
 let de=match kontext(land,region,basis){Ok(d)=>d,Err(x)=>{ui.label(x);return}};
 let key=ui.make_persistent_id((land,region,basis,hash(v)));
 let mut ed=ui.data(|d|d.get_temp::<Editor>(key)).unwrap_or_else(||{
 let mut w=lesen(v).filter(|_|pruefen(id,land,region,basis,v).is_ok()).unwrap_or_default();
 w.pruefung=false;Editor{filter:String::new(),w}
 });
 ui.label(format!("{region} · Hochbau · Generation 1"));
 if de{
 ui.hyperlink_to("DE · EN 1990/NA, EN 1991-1-1/NA · Amtsblatt 2012","https://www.niedersachsen.de/download/80784/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37a.pdf#page=122");
 ui.hyperlink_to("Parkflächen · Änderung A1:2015-05","https://www.niedersachsen.de/download/140002/Nds._MBl._Nr._3_2019_vom_24.01.2019_Anlagenband_1-Teil_1.pdf#page=17");
 }else{
 ui.strong("AT · Projektwerte erforderlich. Keine deutschen Tabellenwerte.");
 ui.hyperlink_to(AT,"https://www.austrian-standards.at/de/shop/onorm-b-1990-1-2013-01-01~p1981479");
 ui.hyperlink_to("ÖNORM B 1991-1-1:2020-12-01","https://www.austrian-standards.at/de/shop/onorm-b-1991-1-1-2020-12-01~p2557479");
 }
 let zeilen=liste(de);
 feld(ui,"Suche nach Klasse oder Nutzung",&mut ed.filter);
 let such=ed.filter.to_lowercase();
 let w=&mut ed.w;
 let alt=w.clone();
 egui::ScrollArea::vertical().id_salt("klassen").max_height(155.).show(ui,|ui|{
 let mut treffer=false;
 for z in &zeilen{
 let name=format!("{} · {}",z.code,z.name);
 if !such.split_whitespace().all(|q|format!("{name} {}",z.hinweis).to_lowercase().contains(q)){continue}
 treffer=true;
 if ui.selectable_label(w.code==z.code,name).clicked()&&w.code!=z.code{
 *w=Wahl{code:z.code.into(),datum:w.datum.clone(),regel:w.regel.clone(),rc:w.rc,punkt:de&&z.code=="H",..Default::default()};
 }
 }
 if !treffer{ui.label("Keine passende Klasse");}
 });
 let mut fertig=false;
 if let Some(z)=zeilen.iter().find(|x|x.code==w.code){
 ui.strong(format!("{} · {}",z.code,z.name));
 ui.label(z.quelle);
 last(ui,w,z,de);
 ui.horizontal_wrapped(|ui|{
 ui.label("Zuverlässigkeit");
 for rc in 1..=3{ui.selectable_value(&mut w.rc,rc,format!("RC{rc}"));}
 });
 werte(ui,w,z,de);
 beleg(ui,w,de,z);
 if *w!=alt{w.pruefung=false;}
 ui.separator();
 ui.strong("Vorschau");
 let ansatz=w.ansatz(de,z,v);match &ansatz{Ok(p)=>vorschau(ui,p),Err(x)=>{ui.label(x.as_str());}}
 ui.label("Übernahme ersetzt Art, Kategorie, Faktoren und Quelle. Gruppen und Ausschlüsse bleiben erhalten. Lastwert im Lastmodell getrennt eingeben und abgleichen.");
 if let Ok(p)=ansatz{
 ui.collapsing("Bisherige Werte vergleichen",|ui|{ui.label(format!("{:?} · {} · γ {:?} → {:?} · ψ {:?} → {:?}",v.art,v.kategorie,v.gamma,p.aktion.gamma,v.psi,p.aktion.psi));ui.label(v.quelle.split(MARK).next().unwrap_or_default());});
 }
 ui.checkbox(&mut w.pruefung,"Anwendungsbereich, Lastwert, Stellungen, Quellen und Landesgeltung geprüft");
 match w.vorbereiten(id,land,region,basis,v){
 Ok(p)=>{if ui.button("In diesen Basisfall übernehmen").clicked(){*v=p.aktion;fertig=true;}},
 Err(x)=>{ui.label(x);}
 }
 }
 if ui.button("Vorschau verwerfen").clicked(){fertig=true}
 ui.data_mut(|d|{if fertig{d.remove::<Editor>(key)}else{d.insert_temp(key,ed)}});
 });
 });
}
