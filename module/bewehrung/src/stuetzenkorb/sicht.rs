use super::*;
use crate::design::{INK, RED, TEAL, WARNUNG};
use eframe::egui::{self, Ui};
#[derive(Default)]
pub struct Sicht {
    index: usize,
    pub(super) seite: usize,
    fall: usize,
    datei: String,
    ziel: String,
    info: String,
    vorschau: Option<Eingabe>,
    zurueck: Option<Option<Eingabe>>,
    projekt: Option<Bezug>,
    entfernen: bool,
    punkt: bool,
}
fn text(ui: &mut Ui, label: &str, x: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(label);
        ui.add(
            egui::TextEdit::singleline(x)
                .desired_width(230.)
                .hint_text("offen")
                .char_limit(1024),
        );
    });
}
fn zahl(ui: &mut Ui, l: &str, x: &mut f64) {
    ui.horizontal(|ui| {
        ui.label(l);
        ui.add(egui::DragValue::new(x).speed(0.1).max_decimals(7));
    });
}
macro_rules! zahlen{($ui:expr,$v:ident,$($k:ident:$l:literal),+)=>{$(zahl($ui,$l,&mut $v.$k);)+}}
fn daten(ui: &mut Ui, d: &mut Bemessung, gebunden: bool) {
    if gebunden {
        ui.strong(format!("PLAN · {}", d.id));
    } else {
        text(ui, "Kennung", &mut d.id);
    }
    let m = &mut d.modell;
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut m.land, "DE".into(), "Deutschland");
        ui.selectable_value(&mut m.land, "AT".into(), "Österreich");
    });
    text(ui, "Bundesland", &mut m.region);
    text(ui, "EC2 Generation 1 mit Ausgabe und NA", &mut m.regel);
    text(ui, "Fundstellen und Geltung", &mut m.quelle);
    text(ui, "Modell, Lagerung und Annahmen", &mut m.annahmen);
    ui.checkbox(&mut m.braced, "Ausgesteifte Rechteckstütze");
    zahl(ui, "b in y [mm]", &mut d.b);
    zahl(ui, "h in z [mm]", &mut d.h);
    zahl(ui, "Länge [mm]", &mut d.l);
    if m.land == "DE"
        && ui
            .button("DE · Ortbeton B500 · Profil nach 9.5 einsetzen")
            .clicked()
    {
        m.grenzen = Grenzen::de();
        m.fyk = 500.;
        m.gamma_c = 1.5;
        m.gamma_s = 1.15;
        m.alpha = 0.85;
    }
    zahlen!(ui,m,fck:"fck [MPa]",fyk:"fyk [MPa]",gamma_c:"γc",gamma_s:"γs",alpha:"αcc");
    for (i, a) in ["y", "z"].into_iter().enumerate() {
        zahl(ui, &format!("l₀ {a} [m]"), &mut m.l0[i]);
        zahl(ui, &format!("Kriechzahl {a}"), &mut m.phi[i]);
        zahl(
            ui,
            &format!("Zusatzexzentrizität {a} [mm]"),
            &mut m.imperfektion[i],
        );
    }
    ui.collapsing("Grenzen nach 9.5",|ui|{
let g=&mut m.grenzen;
zahlen!(ui,g,seite:"Mindestseite [mm]",d_min:"Mindest-Ø [mm]",as_n:"Faktor N/fyd",as_ac:"Mindestanteil Ac",rho_max:"Höchstanteil inkl. Stöße",stab_max:"Stababstand max. [mm]",s_faktor:"Bügelabstand / Ø",s_max:"Bügelabstand max. [mm]",buegel_min:"Mindestbügel [mm]");
});
}
fn verlegung(ui: &mut Ui, s: &mut Stuetze) {
    let m = &mut s.daten.modell;
    let k = &mut m.korb;
    let t = &mut s.detail;
    text(ui, "Stahl und Duktilität", &mut t.stahl);
    text(ui, "Exposition", &mut t.exposition);
    text(ui, "Deckungsbeleg", &mut t.beleg);
    zahlen!(ui,t,deckung:"cmin inkl. Dauerhaftigkeit [mm]",vorhalt:"Vorhalt [mm]",korn:"Größtkorn [mm]");
    if m.land == "AT" {
        zahlen!(ui,t,k2:"Zuschlag Korn k₂ [mm]",rueckhalt:"Max. Abstand zu Rückhalt [mm]");
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Je Seite inkl. Ecken · y");
        ui.add(egui::DragValue::new(&mut k.ny));
        ui.label("z");
        ui.add(egui::DragValue::new(&mut k.nz));
    });
    zahlen!(ui,k,d:"Ø längs [mm]",c:"Deckung außen [mm]",abstand_min:"Projektlichtmaß [mm]",buegel:"Ø quer [mm]",s:"Feldraster [mm]",s_ende:"Verdichtetes Raster [mm]");
    text(
        ui,
        "Biegedetail und Verankerung der Bügelschlösser",
        &mut t.detail,
    );
    zahlen!(ui,t,rolle:"Biegerollen-Ø innen [mm]",haken:"Gerades Hakenende [mm]",spalt:"Schlossöffnung [mm]",innen:"Einrückung beider Achsen [mm]");
    zahl(ui, "Schlossstäbe Ø [mm], 0 ohne", &mut t.schloss);
    let delta = ((t.rolle - k.d) / 2.).max(0.) * (1. - 1. / 2f64.sqrt());
    if ui
        .button(format!(
            "Bogenkontakt mit {:.3} mm Einrückung herstellen",
            delta
        ))
        .clicked()
    {
        t.innen = delta;
    }
    ui.label("Eine geänderte Stablage erfordert eine neue N–M-Bemessung.");
    ui.checkbox(
        &mut t.zwischen,
        "Gegenüberliegende Zwischenstäbe mit 180°-Rückhängern halten",
    );
    zahlen!(ui,t,anfang:"Erste Querachse ab Fuß [mm]",ende:"Letzte Querachse bis Kopf [mm]",zone_a:"Verdichtung Fuß [mm]",zone_b:"Verdichtung Kopf [mm]");
}
fn anschluss(ui: &mut Ui, t: &mut Ende) {
    ui.horizontal_wrapped(|ui| {
        for a in [DIREKT, STOSS] {
            if ui.selectable_value(&mut t.art, a.into(), a).changed() && a == DIREKT {
                t.stoss = 0.;
            }
        }
    });
    text(ui, "Beleg für Verbund, σsd und Anschluss", &mut t.quelle);
    zahlen!(ui,t,sigma:"Maßgebende |σsd| [MPa]",fbd:"Bemessungswert fbd [MPa]",min_l:"Projektminimum [mm]",ueberstand:"Einbindung in Anschluss [mm]",raum:"Verfügbarer Anschlussraum [mm]");
    if t.art == STOSS {
        ui.label("Alle Stäbe · gesonderte Anschlussposition nach innen versetzt");
        zahlen!(ui,t,stoss:"Übergreifung [mm]",versatz:"Achsabstand Stoßpaar [mm]",alpha6:"α6 für 100 %");
    }
}
fn last(ui: &mut Ui, s: &mut Stuetze, index: &mut usize) {
    let d = &mut s.daten;
    let t = &mut s.detail;
    ui.strong("GZT · STR am lokalen Schnitt · Druck positiv");
    text(ui, "Herkunft", &mut d.lastquelle);
    if !d.faelle.is_empty() {
        *index = (*index).min(d.faelle.len() - 1);
        ui.horizontal_wrapped(|ui| {
            if ui.button("‹").clicked() {
                *index = index.saturating_sub(1);
            }
            ui.add(egui::DragValue::new(index).range(0..=d.faelle.len() - 1));
            ui.label(format!("von {} · ab 0", d.faelle.len() - 1));
            if ui.button("›").clicked() {
                *index = (*index + 1).min(d.faelle.len() - 1);
            }
        });
        let l = &mut d.faelle[*index];
        text(ui, "Kombination", &mut l.name);
        text(ui, "Seite und Element", &mut l.seite);
        zahlen!(ui,l,x:"Station [mm]",n:"N [kN]",vy:"Vy [kN]",vz:"Vz [kN]",mt:"Mt [kNm]",my:"My [kNm]",mz:"Mz [kNm]");
        if ui.button("Schnitt entfernen").clicked() {
            d.faelle.remove(*index);
        }
    }
    if ui.button("Manuellen Schnitt ergänzen").clicked() {
        *index = d.faelle.len();
        d.faelle.push(Last::default());
    }
    ui.strong("6.2.3 · senkrechte Bügel · 45°");
    text(
        ui,
        "Schubmodell und Grenzen mit Fundstelle",
        &mut t.schubquelle,
    );
    zahlen!(ui,t,zy:"Hebelarm zu Vy [mm]",zz:"Hebelarm zu Vz [mm]",schub_s:"Max. Abstand längs [mm]",schub_t:"Max. Abstand quer [mm]");
    if d.modell.land == "AT" {
        zahlen!(ui,t,nu:"ν1",cw:"αcw",rho:"ρw,min");
    }
}
fn skizze(ui: &mut Ui, s: &Stuetze, e: Option<&korb::Ergebnis>) {
    let d = &s.daten;
    let Ok(achsen) = d.achsen(s.detail.innen) else {
        return;
    };
    let (r, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().max(40.), 235.),
        egui::Sense::hover(),
    );
    let p = ui.painter_at(r);
    let z = (r.width() * 0.55 / d.b as f32).min(210. / d.h as f32);
    let pos = |y: f64, h: f64| r.left_top() + egui::vec2(4. + y as f32 * z, 8. + h as f32 * z);
    let kontur = |pts: Vec<egui::Pos2>| {
        p.add(egui::Shape::line(pts, (1., INK)));
    };
    kontur(vec![
        pos(0., 0.),
        pos(d.b, 0.),
        pos(d.b, d.h),
        pos(0., d.h),
        pos(0., 0.),
    ]);
    for [y, h] in achsen {
        p.circle_filled(pos(y, h), (d.modell.korb.d as f32 * z / 2.).max(1.5), INK);
    }
    if let Some(e) = e {
        let [a, b] = ausgabe::grenzen(d, e);
        let v = (r.width() * 0.32 / d.b as f32).min(217. / (b - a) as f32);
        let ort = |y: f64, x: f64| {
            egui::pos2(
                r.left() + r.width() * 0.69 + y as f32 * v,
                r.top() + 8. + (b - x) as f32 * v,
            )
        };
        kontur(vec![
            ort(0., 0.),
            ort(d.b, 0.),
            ort(d.b, d.l),
            ort(0., d.l),
            ort(0., 0.),
        ]);
        for q in &e.pos {
            let farbe = if q.nr.starts_with('B') { TEAL } else { WARNUNG };
            if !q.plan.is_empty() {
                p.add(egui::Shape::line(
                    q.plan.iter().map(|pt| pos(pt[0], pt[1])).collect(),
                    ((q.d as f32 * z).max(1.), farbe),
                ));
                let [u, w] = ausgabe::breite(q);
                for &x in &q.x {
                    p.line_segment([ort(u, x), ort(w, x)], (1., farbe));
                }
            }
            for &[y, h] in &q.stab {
                if q.nr != "L1" {
                    p.circle_filled(pos(y, h), (q.d as f32 * z / 2.).max(1.5), farbe);
                }
                p.line_segment([ort(y, q.von), ort(y, q.bis)], (1., INK));
            }
        }
    }
    ui.label("Schnitt y → z ↓ · Ansicht ab Fuß ↑ · getrennte Maßstäbe");
}
impl Sicht {
    pub(crate) fn wahl(&mut self, p: &Plan, v: Option<&Eingabe>, id: &str) {
        if let Some(i) = v.and_then(|e| e.liste.iter().position(|f| f.daten.id == id)) {
            self.projekt = Some(p.bezug.clone());
            self.index = i;
            self.fall = 0;
            self.entfernen = false;
        }
    }
    pub(crate) fn aktiv<'a>(&self, v: Option<&'a Eingabe>) -> Option<&'a str> {
        Some(v?.liste.get(self.index)?.daten.id.as_str())
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, v: &mut Option<Eingabe>) {
        if self.projekt.as_ref().is_some_and(|q| q != &p.bezug) {
            *self = Self::default();
        }
        self.projekt = Some(p.bezug.clone());
        ui.heading("Stützenbewehrung");
        ui.label("EC2 · Generation 1 · Ausgesteifte Rechteckstützen · Entwurf ohne Freigabe");
        if self.vorschau.as_ref().is_some_and(|x| !x.passt(p)) {
            self.vorschau = None;
        }
        if self
            .zurueck
            .as_ref()
            .and_then(|v| v.as_ref())
            .is_some_and(|x| !x.passt(p))
        {
            self.zurueck = None;
        }
        if v.as_ref().is_some_and(|x| !x.passt(p)) {
            ui.colored_label(RED, "Fremde Revision oder beschädigte Referenz.");
            return;
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("Manuelle Stütze").clicked() {
                let e = v.get_or_insert_with(|| Eingabe::neu(p));
                if e.liste.len() < 128 {
                    self.index = e.liste.len();
                    e.liste.push(Stuetze::default());
                    self.seite = 0;
                }
            }
            #[cfg(windows)]
            if !p.eigen() && !p.bezug.beispiel && ui.button("STRUCT-Bericht auswählen").clicked() {
                if let Some(file) = rfd::FileDialog::new()
                    .add_filter("JSON", &["json"])
                    .pick_file()
                {
                    self.datei = file.display().to_string();
                    self.vorschau = None;
                }
            }
        });
        if !p.eigen() && !p.bezug.beispiel {
            let alt = self.datei.clone();
            text(ui, "Bericht.json", &mut self.datei);
            if self.datei != alt {
                self.vorschau = None;
            }
            if ui.button("Zuordnung prüfen").clicked() {
                self.vorschau = None;
                let lesen = || -> R<Eingabe> {
                    let path = Path::new(self.datei.trim());
                    let meta = path.metadata().map_err(|e| e.to_string())?;
                    ok(
                        meta.is_file() && meta.len() <= 64 * 1024 * 1024,
                        "Nur STRUCT-Berichte bis 64 MiB.",
                    )?;
                    eingang::lesen(p, &std::fs::read(path).map_err(|e| e.to_string())?)
                };
                match lesen() {
                    Ok(v) => {
                        self.punkt = false;
                        self.vorschau = Some(v);
                        self.info.clear()
                    }
                    Err(m) => self.info = m,
                }
            }
        }
        if let Some(q) = &self.vorschau {
            let mut bezug = false;
            for s in &q.liste {
                if let Some(a) = s.referenz.as_ref().and_then(|r| r.anker.as_ref()) {
                    bezug = true;
                    ui.colored_label(WARNUNG,format!("{} · PLAN liefert nur {} {} ({:.4}, {:.4}) m. Höhe und Profil nach STRUCT · {}",s.daten.id,a.kind,a.point,a.xy[0],a.xy[1],a.assumption));
                }
                let d = &s.daten;
                ui.label(format!(
                    "{} Stäbe Ø{} · Raster {} / {} mm · Einrückung {} mm",
                    2 * (d.modell.korb.ny + d.modell.korb.nz - 2),
                    d.modell.korb.d,
                    d.modell.korb.s,
                    d.modell.korb.s_ende,
                    crate::schnittkraft::dez(s.detail.innen)
                ));
                ui.label(format!(
                    "{} · {} · {} × {} × {} mm · {} Schnitte",
                    d.id,
                    d.modell.region,
                    d.b,
                    d.h,
                    d.l,
                    d.faelle.len()
                ));
            }
            if bezug {
                ui.checkbox(
                    &mut self.punkt,
                    "Punktbezüge, Aufstellung, Höhe und Profil aus STRUCT geprüft",
                );
            }
            let vergleich = v.as_ref().map(|alt| eingang::abgleich(p, alt, q));
            let mut erneuern = false;
            match &vergleich {
                Some(Ok(_)) => {
                    ui.label("Die verlegten Stabachsen stimmen überein. Alle Details bleiben erhalten. Prüfvermerke und Bestätigungen der aktualisierten Stützen entfallen.");
                    erneuern = ui
                        .add_enabled(
                            !bezug || self.punkt,
                            egui::Button::new("Neue Bemessung übernehmen und Details behalten"),
                        )
                        .clicked();
                }
                Some(Err(m)) => {
                    ui.colored_label(WARNUNG, format!("Detailübernahme gesperrt · {m}"));
                }
                None => {}
            }
            let mut ersetzen = false;
            let mut dazu = false;
            let mut abbruch = false;
            ui.horizontal_wrapped(|ui| {
                ersetzen = ui
                    .add_enabled(
                        !bezug || self.punkt,
                        egui::Button::new("Gesamten Bestand ersetzen und Details verwerfen"),
                    )
                    .clicked();
                dazu = ui
                    .add_enabled(
                        !bezug || self.punkt,
                        egui::Button::new("Als neue Stützen ergänzen"),
                    )
                    .clicked();
                abbruch = ui.button("Abbrechen").clicked();
            });
            if abbruch {
                self.vorschau = None
            } else if ersetzen || dazu || erneuern {
                let neu = if erneuern {
                    let Some(Ok(ziel)) = vergleich else { return };
                    ziel
                } else {
                    let mut neu = if dazu {
                        v.clone().unwrap_or_else(|| Eingabe::neu(p))
                    } else {
                        Eingabe::neu(p)
                    };
                    neu.liste.extend(q.liste.clone());
                    neu
                };
                match eingang::aktuell(p).and_then(|_| neu.pruefen(p)) {
                    Ok(()) => {
                        self.zurueck = Some(v.replace(neu));
                        self.vorschau = None;
                        self.index = 0;
                        self.info = if erneuern {
                            "Bemessung aktualisiert. Details erneut prüfen und bestätigen."
                        } else {
                            "Prüfentwurf übernommen."
                        }
                        .into();
                    }
                    Err(m) => self.info = m,
                }
            }
        }
        if self.zurueck.is_some() && ui.button("Vorherigen Bestand wiederherstellen").clicked() {
            if let Some(alt) = &mut self.zurueck {
                std::mem::swap(v, alt);
                self.entfernen = false;
            }
        }
        if !self.info.is_empty() {
            ui.label(&self.info);
        }
        let Some(e) = v.as_mut() else { return };
        if e.liste.is_empty() {
            return;
        }
        self.index = self.index.min(e.liste.len() - 1);
        ui.horizontal_wrapped(|ui| {
            for (i, q) in e.liste.iter().enumerate() {
                if ui
                    .selectable_value(&mut self.index, i, format!("{} · {}", i + 1, q.daten.id))
                    .changed()
                {
                    self.fall = 0;
                    self.entfernen = false;
                }
            }
            if ui.button("Entfernen …").clicked() {
                self.entfernen = true;
            }
        });
        if self.entfernen {
            if ui.button("Gewählte Stütze entfernen").clicked() {
                self.zurueck = Some(Some(e.clone()));
                e.liste.remove(self.index);
                self.entfernen = false;
                if e.liste.is_empty() {
                    *v = None;
                }
                return;
            }
            if ui.button("Behalten").clicked() {
                self.entfernen = false;
            }
        }
        let s = &mut e.liste[self.index];
        ui.horizontal_wrapped(|ui| {
            for (i, name) in ["Stütze", "Korb", "Anschlüsse", "Einwirkungen", "Nachweise"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.seite, i, *name);
            }
        });
        ui.push_id((self.index, self.seite), |ui| {
            if let Some(r) = &s.referenz {
                ui.label(format!("STRUCT · {} · {}", r.daten.id, r.run));
                if let Some(a)=&r.anker{ui.colored_label(WARNUNG,format!("PLAN · nur Punkt {} {} · {}",a.kind,a.point,a.assumption));}
                korbquer::hinweis(ui,r);
                ui.collapsing("Ursprüngliche Referenz · keine Freigabe",|ui|{
                    for q in &r.hinweise{ui.label(q);}
                    if let Some(faelle)=r.ergebnis["faelle"].as_array(){for f in faelle{
                        let o=&f["massgebend"];
                        let wert=|x:&Value|x.as_f64().map(crate::schnittkraft::dez).unwrap_or_else(||"offen".into());
                        ui.label(format!("{} · x {} m · N {} kN · My/Mz {}/{} kNm · η {} · obere Schranke {}",f["fall"].as_str().unwrap_or("offen"),wert(&o["station_m"]),wert(&f["n_ed_kn"]),wert(&o["my_knm"]),wert(&o["mz_knm"]),wert(&o["interaktion"]),wert(&f["obere_grenze"])));
                    }}
                });
                if s.daten != r.daten
                    && ui
                        .button("Bemessungsdaten aus Referenz wiederherstellen")
                        .clicked()
                {
                    s.daten = r.daten.clone();
                }
                ui.label(format!("Einrückung · STRUCT {} mm · verlegt {} mm",crate::schnittkraft::dez(r.daten.modell.korb.einzug()),crate::schnittkraft::dez(s.detail.innen)));
                if !s.deckungsgleich(r){
                    ui.colored_label(WARNUNG, "N–M-Referenz nicht übertragbar.");
                }
            }
            match self.seite {
                0 => daten(ui, &mut s.daten, s.referenz.is_some()),
                1 => {verlegung(ui, s);korbquer::eingabe(ui,s)},
                2 => {
                    ui.strong("Fuß");
                    anschluss(ui, &mut s.detail.unten);
                    ui.strong("Kopf");
                    anschluss(ui, &mut s.detail.oben);
                }
                3 => last(ui, s, &mut self.fall),
                _ => {}
            }
            let er = s.rechnen(p);
            skizze(ui, s, er.as_ref().ok());
            match er {
                Err(m) => {
                    ui.colored_label(WARNUNG, m);
                }
                Ok(r) => {
                    ui.strong(format!("{} Positionen · {:.2} kg", r.pos.len(), r.kg));
                    for t in &r.fehler {
                        ui.colored_label(RED, t);
                    }
                    for t in &r.offen {
                        ui.colored_label(WARNUNG, t);
                    }
                    if self.seite == 4 {
                        for q in &r.pos {
                            ui.label(format!(
                                "{} · {} · {} × Ø{} · L {:.1} · {:.3} kg · {}",
                                q.nr,
                                q.form,
                                q.zahl(),
                                q.d,
                                q.l,
                                q.kg,
                                q.masse
                            ));
                        }
                        ui.collapsing("Nachweis und Schnittwerte", |ui| {
                            for t in &r.vergleich {
                                ui.label(t);
                            }
                        });
                        text(
                            ui,
                            "Prüfvermerk zu Eingaben und offenen Punkten",
                            &mut s.pruefung,
                        );
                        let key = s.schluessel(p);
                        if s.stand != key {
                            if ui
                                .add_enabled(
                                    da(&s.pruefung) && r.fehler.is_empty(),
                                    egui::Button::new("Eingabestand bestätigen"),
                                )
                                .clicked()
                            {
                                s.stand = key;
                            }
                        } else if ui.button("Bestätigung zurücknehmen").clicked() {
                            s.stand.clear();
                        }
                    }
                }
            }
        });
        if self.seite == 4 {
            text(ui, "Neue Datei · HTML, JSON, CSV oder DXF", &mut self.ziel);
            ui.horizontal_wrapped(|ui| {
                #[cfg(windows)]
                for ext in ["html", "json", "csv", "dxf"] {
                    if ui.button(format!("Ziel .{ext}")).clicked() {
                        if let Some(path) = rfd::FileDialog::new()
                            .add_filter(ext, &[ext])
                            .set_file_name(format!("Stuetzen.{ext}"))
                            .save_file()
                        {
                            self.ziel = path.display().to_string();
                        }
                    }
                }
                if ui.button("Alle Stützen als Entwurf ausgeben").clicked() {
                    self.info = match ausgeben(Path::new(self.ziel.trim()), p, e) {
                        Ok(()) => format!("Gespeichert · {}", self.ziel),
                        Err(m) => m,
                    };
                }
            });
        }
    }
}

impl Sicht {
    pub(crate) fn gesamtlauf(
        &mut self,
        p: &Plan,
        bytes: &[u8],
        _wahl: Option<&str>,
    ) -> Result<(), String> {
        self.vorschau = None;
        let neu = eingang::lesen(p, bytes)?;
        self.info.clear();
        self.projekt = Some(p.bezug.clone());
        self.punkt = false;
        self.vorschau = Some(neu);
        Ok(())
    }
}
