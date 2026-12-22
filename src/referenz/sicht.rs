use super::*;
use crate::{
    bauwerkslauf::{Spitze, Sprung},
    design::{TEAL, WARNUNG},
    raum::Modus,
};
use eframe::egui::{self, Ui};
mod zeile;
use zeile::*;
#[derive(Default)]
pub(crate) struct Sicht {
    serie: usize,
    wahl: usize,
    filter: String,
    ungeklaert: bool,
    nachricht: String,
    grund: String,
    cache: Option<(String, Tabelle)>,
    vorschau: Option<(String, Option<usize>, Serie)>,
    vorher: Option<(String, Vec<Serie>)>,
}
fn textfeld(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(v)
            .desired_width(f32::INFINITY)
            .char_limit(4096),
    );
}
fn kopf(ui: &mut Ui, q: &mut Serie) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Quelle");
        egui::ComboBox::from_id_salt("referenzart")
            .selected_text(format!("{:?}", q.art))
            .show_ui(ui, |ui| {
                for art in [
                    Art::Offen,
                    Art::Fremdrechnung,
                    Art::Messung,
                    Art::Handrechnung,
                    Art::Rechenprobe,
                ] {
                    ui.selectable_value(&mut q.art, art, format!("{art:?}"));
                }
            });
    });
    textfeld(ui, "Name der Serie", &mut q.name);
    textfeld(ui, "Verfasser oder Prüfstelle", &mut q.urheber);
    textfeld(ui, "Dokument, Stand und Fundstelle", &mut q.dokument);
    textfeld(ui, "Berechnungs- oder Messverfahren", &mut q.verfahren);
    textfeld(
        ui,
        "Gleiche Einwirkungen, Achsen und Annahmen · Unterschiede",
        &mut q.abgrenzung,
    );
    textfeld(ui, "Herkunft der Vergleichsgrenzen", &mut q.grundlage);
    ui.small("Nur Werte aus demselben Lastzustand zuordnen. Die Benennung als Fremdrechnung belegt keine Unabhängigkeit.");
    for w in &q.wechsel {
        ui.small(format!(
            "Übertragen von {} · {} · {}",
            w.vorher.revision, w.vorher.lauf, w.grund
        ));
    }
}
fn datei(ext: &str) -> rfd::FileDialog {
    rfd::FileDialog::new().add_filter("Vergleich", &[ext])
}
fn schreiben(ui: &mut Ui, q: &Serie, msg: &mut String) {
    ui.horizontal_wrapped(|ui| {
        for (titel, ext, leer) in [
            ("CSV-Vorlage", "csv", true),
            ("JSON-Vorlage", "json", true),
            ("Serie sichern", "json", false),
        ] {
            if ui.button(titel).clicked() {
                if let Some(p) = datei(ext)
                    .set_file_name(if leer {
                        format!("Vergleich-Vorlage.{ext}")
                    } else {
                        "Vergleich.json".into()
                    })
                    .save_file()
                {
                    let mut kopie = q.clone();
                    if leer {
                        kopie.zuordnung.clear();
                        for v in &mut kopie.punkte {
                            v.wert = None;
                            v.ziel = None;
                        }
                    }
                    let data = if ext == "csv" {
                        datei::tabelle(&kopie)
                    } else {
                        serde_json::to_string_pretty(&kopie).map_err(|e| e.to_string())
                    };
                    *msg = match data.and_then(|t| datei::anlegen(&p, &t, ext)) {
                        Ok(()) => format!("Gesichert · {}", p.display()),
                        Err(e) => e,
                    }
                }
            }
        }
    });
}
fn sprung(stand: &str, p: &Punktwert, t: &Antwort) -> Sprung {
    let modus = match p.ort {
        Ort::Weg => Modus::U(t.j + 1),
        Ort::Drehung => Modus::Drehung(t.j),
        Ort::Stab => Modus::Stab(t.j),
        Ort::Schalenmitte => Modus::Schale(t.j),
        Ort::Auflager | Ort::Gesamtreaktion | Ort::Lagersumme => Modus::Reaktion,
        Ort::Gesamtlast => Modus::Last,
        _ => Modus::Netz,
    };
    let ort = crate::bauwerkslauf::Ort {
        bauteil: t.member.clone().unwrap_or_default(),
        fall: t.fall,
        name: p.fall.clone(),
        art: p.ort.titel(),
        index: t.index,
        punkt_m: t.point_m,
        x_m: p.station_m,
        seite: p.seite.map_or("", Seite::wert),
        u_mm: (p.ort == Ort::Weg).then(|| [t.components[0], t.components[1], t.components[2]]),
        gleichzeitig: t.components.clone(),
        achsen: t.axes,
    };
    Sprung {
        key: stand.into(),
        wert: Spitze { wert: t.value, ort },
        modus,
        j: t.j,
        bez: p.komponente.clone(),
        text: format!(
            "{} · {} = {:.6} {}",
            p.zeichen, p.komponente, t.value, p.einheit
        ),
        info: format!("{} · {} · {}", p.fall, t.location, p.fundstelle),
    }
}
fn zahl(x: Option<f64>) -> String {
    x.map_or("offen".into(), |x| format!("{x:.6}"))
}
fn wert(ui: &mut Ui, b: &Bindung, p: &Punktwert, r: &Zeile) -> Option<Sprung> {
    let mut raus = None;
    ui.horizontal_wrapped(|ui| {
        if let Some(t) = &r.sample {
            ui.label(format!("STRUCT {:.6} {}", t.value, p.einheit));
            if ui.link("Ort im Modell").clicked() {
                raus = Some(sprung(&b.lauf, p, t))
            }
        }
        ui.label(format!(
            "Bezug {} {} · Δ {}",
            zahl(p.wert),
            p.einheit,
            zahl(r.difference)
        ));
        if let Some(w) = r.deviation_percent {
            ui.label(format!("{w:.3} %"));
        }
        match (r.within, r.tolerance) {
            (Some(ok), Some(gr)) => {
                ui.colored_label(
                    if ok { TEAL } else { WARNUNG },
                    format!(
                        "{} · ±{gr:.6} {}",
                        if ok { "Innerhalb" } else { "Überschritten" },
                        p.einheit
                    ),
                );
            }
            _ => {
                ui.small("Ohne Auswertung einer Grenze");
            }
        }
    });
    for w in &r.open {
        ui.colored_label(WARNUNG, w);
    }
    raus
}
fn ueberblick(ui: &mut Ui, a: &Tabelle) {
    for w in &a.open {
        ui.colored_label(WARNUNG, w);
    }
    ui.colored_label(
        if a.exceeded > 0 || !a.reviewed_mapping || a.without_limit > 0 {
            WARNUNG
        } else {
            TEAL
        },
        format!(
            "{} verglichen · {} über dem Ziel · {} ohne Grenze · Zuordnung {}",
            a.compared,
            a.exceeded,
            a.without_limit,
            if a.reviewed_mapping {
                "bestätigt"
            } else {
                "offen"
            }
        ),
    );
}
impl Sicht {
    pub(crate) fn zeigen(
        &mut self,
        ui: &mut Ui,
        b: &Bindung,
        s: &System,
        e: &Ergebnis,
        v: &mut Vec<Serie>,
        fall: usize,
        id: Option<&str>,
    ) -> (bool, Option<Sprung>) {
        let mut ziel = None;
        let mut neu = false;
        ui.push_id("referenz",|ui|{
        ui.collapsing("Vergleich mit Berechnung oder Messung",|ui|{
            let alt=hash(v);
            let mut verwerfen=false;
            ui.small("Nur der bestätigte Gesamtlauf. Abweichung = STRUCT − Bezug. Grenze = absolut + Prozent vom Betrag des Bezugs.");
            ui.horizontal_wrapped(|ui|{
                if ui.add_enabled(v.len()<64,egui::Button::new("Neue Serie")).clicked(){
                    self.serie=v.len();v.push(Serie::neu(b));self.wahl=0;self.nachricht.clear();
                }
                if ui.button("JSON einlesen …").clicked(){
                    if let Some(path)=datei("json").pick_file(){
                        match datei::import(&path,b){
                            Ok(q)=>{self.vorschau=Some((alt.clone(),None,q));self.nachricht.clear();}
                            Err(w)=>{self.nachricht=w;self.vorschau=None;}
                        }
                    }
                }
                if self.vorher.as_ref().is_some_and(|(k,_)|k==&alt)&&ui.button("Letzte Übernahme zurücknehmen").clicked(){
                    *v=self.vorher.take().unwrap().1;
                    self.nachricht.clear();self.vorschau=None;self.cache=None;
                }
            });
            if !self.nachricht.is_empty(){ui.label(&self.nachricht);}
            let mut anwenden=false;
            if let Some((key,index,q))=&self.vorschau{
                let ok=key==&alt&&&q.stand==b;
                let a=q.auswerten(b,&mut messstelle::Werte::neu(s,e));
                ui.strong(format!("Vorschau · {} · {} Werte",q.name,q.punkte.len()));
                ui.label(format!("{} · {}",q.urheber,q.dokument));
                ueberblick(ui,&a);
                ui.collapsing("Übernommene Werte vorab prüfen",|ui|{
                    egui::ScrollArea::vertical().max_height(280.).show_rows(ui,20.,q.punkte.len(),|ui,bereich|{
                        for j in bereich{
                            let x=&q.punkte[j];ui.monospace(format!("{} · {} · {} · {} {} {}",x.zeichen,x.fall,x.name,x.komponente,zahl(x.wert),x.einheit));
                        }
                    });
                });
                if !ok{ui.colored_label(WARNUNG,"Stand geändert. Datei erneut einlesen.");}
                ui.horizontal_wrapped(|ui|{
                    anwenden=ui.add_enabled(ok,egui::Button::new(if index.is_some(){"Bezugswerte und Grenzen übernehmen"}else{"Als neue Serie übernehmen"})).clicked();
                    verwerfen=ui.button("Abbrechen").clicked()||ui.input(|i|i.key_pressed(egui::Key::Escape));
                });
            }
            if verwerfen{self.vorschau=None}
            if anwenden{
                let (_,index,q)=self.vorschau.take().unwrap();
                let mut n=v.clone();
                let j=index.unwrap_or(n.len());
                if j==n.len(){n.push(q)}else{n[j]=q}
                if let Err(w)=umfang(&n){self.nachricht=w}else{
                    self.vorher=Some((hash(&n),std::mem::replace(v,n)));
                    self.serie=j;self.wahl=0;self.cache=None;
                }
            }
            self.serie=self.serie.min(v.len().saturating_sub(1));
            if !v.is_empty(){
                if !eindeutig(v){ui.colored_label(WARNUNG,"Jede Serie eindeutig benennen.");}
                ui.horizontal_wrapped(|ui|{
                    egui::ComboBox::from_id_salt("serie").selected_text(format!("{} · {}",self.serie+1,v[self.serie].name)).show_ui(ui,|ui|{
                        for (i,q) in v.iter().enumerate(){if ui.selectable_value(&mut self.serie,i,format!("{} · {}",i+1,q.name)).clicked(){self.wahl=0;self.grund.clear()}}
                    });
                    ui.menu_button("Serie entfernen …",|ui|{
                        if ui.button("Diese Serie entfernen").clicked(){
                            let vorher=v.clone();v.remove(self.serie);
                            self.vorher=Some((hash(v),vorher));self.cache=None;ui.close_menu();
                        }
                    });
                });
            }
            let anzahl=v.iter().map(|q|q.punkte.len()).sum::<usize>();
            if let Some(q)=v.get_mut(self.serie){
                let vorher=q.schluessel();
                ui.push_id(self.serie,|ui|{
                    if &q.stand!=b{
                        ui.colored_label(WARNUNG,format!("Vergleich veraltet · {} · {}",q.stand.system_revision,q.stand.revision));
                        textfeld(ui,"Was wurde erneut abgeglichen?",&mut self.grund);
                        if ui.button("Messstellen für den aktuellen Lauf neu prüfen").clicked(){
                            match q.auf(b,&self.grund){Ok(())=>self.grund.clear(),Err(w)=>self.nachricht=w}
                        }
                        return
                    }
                    egui::CollapsingHeader::new("Herkunft und Annahmen").default_open(q.name.is_empty()).show(ui,|ui|kopf(ui,q));
                    ui.horizontal_wrapped(|ui|{
                        if ui.add_enabled(anzahl<MAX,egui::Button::new("Messstelle hinzufügen")).clicked(){
                            self.wahl=q.punkte.len();
                            q.punkte.push(neuer_wert(q,s,e,fall,id));
                        }
                        if !q.punkte.is_empty()&&ui.button("CSV-Werte einlesen …").clicked(){
                            if let Some(path)=datei("csv").pick_file(){
                                match datei::lesen(&path).and_then(|t|datei::ergaenzen(q,&t)){
                                    Ok(z)=>{self.vorschau=Some((alt.clone(),Some(self.serie),z));self.nachricht.clear();}
                                    Err(w)=>{self.nachricht=w;self.vorschau=None;}
                                }
                            }
                        }
                    });
                    if !q.punkte.is_empty(){
                        self.wahl=self.wahl.min(q.punkte.len()-1);
                        let mut kopie=None;
                        let mut entfernen=false;
                        ui.horizontal_wrapped(|ui|{
                            ui.add(egui::DragValue::new(&mut self.wahl).range(0..=q.punkte.len()-1).prefix("Index "));
                            if ui.add_enabled(anzahl<MAX,egui::Button::new("Kopieren")).clicked(){kopie=Some(q.punkte[self.wahl].clone())}
                            ui.menu_button("Entfernen …",|ui|{if ui.button("Messstelle entfernen").clicked(){entfernen=true;ui.close_menu();}});
                        });
                        if let Some(mut z)=kopie{z.zeichen=frei(q);z.wert=None;self.wahl=q.punkte.len();q.punkte.push(z);}
                        if entfernen{q.punkte.remove(self.wahl);}
                        if let Some(z)=q.punkte.get_mut(self.wahl){
                            ui.push_id(self.wahl,|ui|bearbeiten(ui,z,s,e,fall,id));
                        }
                    }
                    let key=q.schluessel();
                    if vorher!=key{q.zuordnung.clear();}
                    if self.cache.as_ref().is_none_or(|(k,_)|k!=&key){
                        self.cache=Some((key.clone(),q.auswerten(b,&mut messstelle::Werte::neu(s,e))));
                    }
                    let a=&self.cache.as_ref().unwrap().1;
                    if let Some(r)=a.rows.get(self.wahl){
                        let p=&q.punkte[self.wahl];
                        ziel=wert(ui,b,p,r);
                        if let Some(t)=&r.sample{ui.small(format!("{} · P {:.6?} m · gleichzeitig {:.6?}",t.location,t.point_m,t.components));}
                    }
                    ueberblick(ui,a);
                    if !a.reviewed_mapping&&a.open.is_empty()&&ui.button("Zuordnung zur Quelle bestätigen").clicked(){q.zuordnung=key;self.cache=None;return}
                    ui.small("Die Bestätigung betrifft nur die Zuordnung. Überschreitungen bleiben sichtbar.");
                    schreiben(ui,q,&mut self.nachricht);
                    if a.rows.is_empty(){return}
                    ui.horizontal_wrapped(|ui|{
                        ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Fall, Bauteil, Größe …"));
                        ui.checkbox(&mut self.ungeklaert,"Nur offen oder überschritten");
                    });
                    let such=self.filter.to_lowercase();
                    let treffer=a.rows.iter().filter(|x|{
                        let p=&q.punkte[x.index];(!self.ungeklaert||x.within!=Some(true))&&
                            (such.is_empty()||[&p.zeichen,&p.name,&p.fall,&p.komponente].iter().any(|t|t.to_lowercase().contains(&such)))
                    }).collect::<Vec<_>>();
                    egui::ScrollArea::both().max_height(310.).show_rows(ui,24.,treffer.len(),|ui,bereich|{
                        for i in bereich{
                            let r=treffer[i];let p=&q.punkte[r.index];
                            let signal=match r.within{Some(true)=>"innerhalb",Some(false)=>"überschritten",_=>"offen"};
                            let name=format!("{} · {} · {} · {} · Δ {} {} · {signal}",p.zeichen,p.fall,p.name,p.komponente,zahl(r.difference),p.einheit);
                            let name=egui::RichText::new(name);
                            if ui.selectable_label(r.index==self.wahl,if r.within==Some(true){name}else{name.color(WARNUNG)}).clicked(){self.wahl=r.index;}
                        }
                    });
                });
            }
            neu=hash(v)!=alt;
        });
        });
        (neu, ziel)
    }
}
