//! Eingaben im Bauteil und auf der Fachseite. Die gespeicherte Bestätigung gilt
//! nur für den bezeichneten Rechenstand und ist keine Freigabe.
use super::*;
use eframe::egui::{self, pos2, vec2, Align2, Color32, DragValue, FontId, Sense, Stroke, Ui};
mod eingabe;
mod ergebnis;
mod grafik;
fn fmt(x: f64) -> String {
    let y = if x.abs() < 0.0000005 { 0. } else { x };
    let text = if y != 0. && y.abs() < 0.01 {
        format!("{y:.6}")
    } else {
        format!("{y:.3}")
    };
    text.replace('.', ",")
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(
            DragValue::new(x)
                .speed(schritt)
                .max_decimals(8)
                .custom_parser(|s| {
                    s.trim()
                        .replace(',', ".")
                        .replace('−', "-")
                        .parse::<f64>()
                        .ok()
                        .filter(|x| x.is_finite())
                }),
        );
    });
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(x)
            .desired_width(f32::INFINITY)
            .char_limit(950),
    );
}
fn hinweis(ui: &mut Ui, msg: impl Into<String>) {
    ui.colored_label(ui.visuals().warn_fg_color, msg.into());
}
pub fn profil_ui(ui: &mut Ui, t: &mut Körper) {
    let mut aktiv = t.kaltprofil.is_some();
    if ui
        .checkbox(&mut aktiv, "Stahlkaltprofil · U oder C mit Lippen")
        .changed()
    {
        t.kaltprofil = aktiv.then(Profil::default);
    }
    let Some(p) = t.kaltprofil.as_mut() else {
        return;
    };
    ui.push_id("kaltprofil-geometrie",|ui|{
        ui.horizontal_wrapped(|ui|{
            if ui.button("U 150 × 50 × 2,5").on_hover_text("Ersetzt Maße und Blechdaten durch ein Beispiel ohne Lippen.").clicked(){
                *p=Profil{t_nom_mm:2.5,radius_mm:2.5,..Default::default()};(t.b,t.h)=(0.05,0.15);
            }
            if ui.button("C 200 × 70 × 20 × 2").on_hover_text("Ersetzt Maße und Blechdaten durch ein Beispiel mit zwei Lippen.").clicked(){
                *p=Profil{lippe_mm:20.,..Default::default()};(t.b,t.h)=(0.07,0.2);
            }
        });
        if ui.button("E = 210 GPa, ν = 0,30 und γ = 78,5 kN/m³ einsetzen").on_hover_text("Überschreibt Steifigkeiten und Wichte mit isotropen Rechenwerten. Materialbezeichnung und Werkstoffbeleg ergänzen.").clicked(){
            t.e_gpa=210.;t.nu=Some(NU);t.g_gpa=None;t.wichte=Some(78.5);
        }
        ui.label("Außenmaße von Breite und Höhe am Bauteil. Eine Lippe von 0 mm ergibt ein U-Profil.");
        zahl(ui,"Lippe c außen [mm]",&mut p.lippe_mm,0.25);
        zahl(ui,"Innenradius [mm]",&mut p.radius_mm,0.05);
        zahl(ui,"Nenndicke [mm]",&mut p.t_nom_mm,0.01);
        zahl(ui,"Metallischer Überzug gesamt [mm]",&mut p.beschichtung_mm,0.001);
        zahl(ui,"Untere Dickentoleranz als Betrag [%]",&mut p.toleranz_prozent,0.05);
        ui.checkbox(&mut p.gespiegelt,"Öffnung nach −y");
        text(ui,"Profilblatt, Bezeichnung und Ausgabe",&mut p.quelle);
        match p.geometrie(t.b,t.h){
            Ok(g)=>grafik::profil(ui,&g,None),
            Err(x)=>hinweis(ui,x),
        }
    });
}

#[derive(Default)]
pub struct Sicht {
    id: String,
    seite: usize,
    letzter: Option<(String, R<modell::Ergebnis>)>,
    gzt: usize,
    gzg: usize,
    kurve: usize,
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.strong(TITEL);
        ui.small(UMFANG);
        let land = s.norm.as_ref().map_or("", |n| n.country.as_str());
        if v.is_none() {
            if ui
                .button("Kaltprofile für dieses Modell einrichten")
                .clicked()
            {
                *v = Some(Eingabe {
                    national: National::land(land),
                    ..Default::default()
                })
            } else {
                ui.label("Am Bauteil zuerst ein Stahlkaltprofil anlegen. Lasten und Bemessungskombinationen im Gesamtmodell erfassen.");
                return;
            }
        }
        if ui
            .button("Facheingaben entfernen")
            .on_hover_text(
                "Entfernt nur die Nachweise. Die Profile im Gebäudemodell bleiben erhalten.",
            )
            .clicked()
        {
            *v = None;
            *self = Self::default();
            return;
        }
        let e = v.as_mut().unwrap();
        let vorher = e.national.clone();
        egui::CollapsingHeader::new("Land und Bemessungsgrundlage")
            .default_open(
                e.national
                    .pruefen(land, s.norm.as_ref().is_some_and(|n| n.probe))
                    .is_err(),
            )
            .show(ui, |ui| eingabe::national(ui, &mut e.national, land));
        if vorher != e.national {
            for d in e.staebe.values_mut() {
                d.bestaetigt.clear()
            }
            self.letzter = None;
        }
        let ids = modell::ids(e, s);
        if ids.is_empty() {
            hinweis(ui,"Noch kein tragender Stab mit U- oder C-Kaltprofil. Profil am Bauteil anlegen und neu rechnen.");
            return;
        }
        if !ids.contains(&self.id) {
            self.id = ids.first().unwrap().clone()
        }
        let vorher = self.id.clone();
        egui::ComboBox::from_id_salt("kaltstab")
            .selected_text(&self.id)
            .width(ui.available_width().max(80.))
            .show_ui(ui, |ui| {
                for id in &ids {
                    let status = match e.staebe.get(id) {
                        None => "ohne Eingabe",
                        Some(v) if v.bestaetigt.is_empty() => "offen",
                        Some(_) => "Eingabe vorhanden",
                    };
                    ui.selectable_value(&mut self.id, id.clone(), format!("{id} · {status}"));
                }
            });
        if vorher != self.id {
            self.letzter = None;
            self.seite = 0;
        }
        let id = self.id.clone();
        if e.staebe.contains_key(&id)
            && ui
                .small_button("Zuordnung dieses Stabs entfernen")
                .clicked()
        {
            e.staebe.remove(&id);
            self.letzter = None;
            return;
        }
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            hinweis(ui, "Dieser Stab fehlt im Modell. Alte Zuordnung prüfen.");
            return;
        };
        let Some(p) = t.kaltprofil.as_ref() else {
            hinweis(
                ui,
                "Dieser Stab hat kein Kaltprofil mehr. Alte Zuordnung prüfen.",
            );
            return;
        };
        ui.strong(format!(
            "{} · {} × {} × {} mm · {}",
            if p.lippe_mm > 0. { "C" } else { "U" },
            fmt(t.h * 1000.),
            fmt(t.b * 1000.),
            fmt(p.t_nom_mm),
            t.material
        ));
        let g = match p.geometrie(t.b, t.h) {
            Ok(g) => g,
            Err(x) => {
                hinweis(ui, x);
                return;
            }
        };
        ui.collapsing("Querschnitt und Achsen", |ui| {
            grafik::profil(ui, &g, None);
            ui.small(ACHSEN);
        });
        if !e.staebe.contains_key(&id) {
            if ui.button("Eingabe für diesen Stab anlegen").clicked() {
                e.staebe.insert(id.clone(), Stab::default());
            } else {
                return;
            }
        }
        let d = e.staebe.get_mut(&id).unwrap();
        let alt = d.clone();
        ui.push_id(&id, |ui| {
            eingabe::stab(ui, d, t, fem);
        });
        if *d != alt {
            d.bestaetigt.clear();
            self.letzter = None;
        }
        let Some((m, l)) = fem else {
            hinweis(
                ui,
                "Das Gesamtmodell mit klassifizierten Lastfällen rechnen.",
            );
            return;
        };
        let b = match modell::pruefen(e, t, &e.staebe[&id], s, run, m, l) {
            Ok(b) => b,
            Err(x) => {
                self.letzter = None;
                hinweis(ui, x);
                return;
            }
        };
        ui.separator();
        ui.label(format!(
            "{} · {} · {} m · {} Elemente · {} GZT und {} GZG",
            b.land,
            b.region,
            fmt(b.laenge_m),
            b.elemente.len(),
            b.gzt,
            b.gzg
        ));
        if b.probe {
            hinweis(ui, "Synthetische Rechenkontrolle ohne Projektgeltung.")
        }
        let key = e.staebe[&id].stand(&e.national, &b);
        if e.staebe[&id].bestaetigt != key {
            if !e.staebe[&id].bestaetigt.is_empty() {
                hinweis(
                    ui,
                    "Geänderter Stand. Zuordnung, Kräfte und Eingaben erneut prüfen.",
                )
            }
            if ui
                .button("Zuordnung und Einwirkungen bestätigen und rechnen")
                .clicked()
            {
                e.staebe.get_mut(&id).unwrap().bestaetigt = key.clone();
                self.letzter = None;
            } else {
                return;
            }
        } else if ui.small_button("Bestätigung zurücknehmen").clicked() {
            e.staebe.get_mut(&id).unwrap().bestaetigt.clear();
            self.letzter = None;
            return;
        }
        if self.letzter.as_ref().is_none_or(|(k, _)| k != &key) {
            let global = gebrauch::system(e, s, m, l);
            let ergebnis = modell::rechnen(e, t, &e.staebe[&id], b, m, l, &global);
            if let Ok(ref d) = ergebnis {
                self.gzt = d.gzt_index;
                self.gzg = d.gzg_index.unwrap_or(0);
            }
            self.letzter = Some((key, ergebnis));
        }
        match &self.letzter.as_ref().unwrap().1 {
            Ok(d) => ergebnis::zeigen(
                ui,
                d,
                &mut self.seite,
                &mut self.gzt,
                &mut self.gzg,
                &mut self.kurve,
            ),
            Err(x) => hinweis(ui, x.clone()),
        }
    }
}
