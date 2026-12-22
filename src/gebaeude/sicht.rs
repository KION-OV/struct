use super::*;
use eframe::egui::{ComboBox, DragValue, TextEdit, Ui};
#[derive(Default)]
pub struct Sicht {
    serien: serien::Sicht,
    ziel: String,
    ebenen: bool,
    gruppe: bool,
    alt: bool,
    trennen: bool,
    probe: Option<(String, Vorschau)>,
    text: String,
}
fn fall(ui: &mut Ui, name: &str, id: &mut String, wert: Option<&mut f64>) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(TextEdit::singleline(id).desired_width(102.).char_limit(128));
        if let Some(q) = wert {
            ui.add(DragValue::new(q).speed(0.05).suffix(" kN/m²"));
        }
    });
}
fn beschreibung(p: &Plan, t: &Bauteil) -> String {
    let mass = if t.dicke > 0. {
        format!(" · {:.0} mm", 1000. * t.dicke)
    } else {
        String::new()
    };
    let len = if matches!(t.art.as_str(), "Wand" | "Treppe" | "Fenster" | "Tür") {
        format!(" · {:.2} m", t.laenge())
    } else {
        String::new()
    };
    let von = t.token.char_indices().rev().nth(7).map_or(0, |(i, _)| i);
    format!(
        "{} · {}{}{} · …{}",
        p.ebenen[t.geschoss],
        t.art,
        mass,
        len,
        &t.token[von..]
    )
}
pub(super) fn felder(ui: &mut Ui, t: &Bauteil, a: &mut Ansatz) {
    let vor = a.art;
    ComboBox::from_id_salt("Aufgabe des Bauteils")
        .selected_text(a.art.name())
        .width(ui.available_width().min(300.))
        .show_ui(ui, |ui| {
            for k in [
                Art::Einzel,
                Art::Schale,
                Art::Stab,
                Art::Fest,
                Art::Aufbau,
                Art::Treppe,
                Art::Fuellung,
                Art::Ohne,
            ] {
                if k.passt(t) {
                    ui.selectable_value(&mut a.art, k, k.name());
                }
            }
        });
    if a.art != vor {
        *a = Ansatz {
            art: a.art,
            ..Default::default()
        };
    }
    if a.art == Art::Einzel {
        ui.small("Dieser Eintrag bleibt in der Einzelbearbeitung. Eine vorherige Zuordnung wird erst nach Vorschau und Übernahme zurückgesetzt.");
        return;
    }
    if a.art == Art::Stab {
        let b = a.stab.get_or_insert_with(|| serien::stab(t));
        ui.label(format!(
            "Rechteck · PLAN-Breite {:.3} m · Höhe lokal z",
            t.dicke
        ));
        ui.add(DragValue::new(&mut b.hoehe_m).speed(0.005).suffix(" m"));
        crate::arbeit::punkt(ui, "Achsversatz [m]", &mut b.versatz);
        ui.horizontal_wrapped(|ui| {
            ui.label("Biegegelenk");
            ui.checkbox(&mut b.gelenke[0], "A");
            ui.checkbox(&mut b.gelenke[1], "B");
        });
        ui.small("Achsversatz verschiebt die Geometrie. Falls nötig starre Versatzarme zum Nachbarn eintragen.");
    }
    if matches!(a.art, Art::Schale | Art::Stab) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Material");
            ui.add(
                TextEdit::singleline(&mut a.material)
                    .desired_width(168.)
                    .char_limit(255),
            );
            ui.label("E");
            ui.add(DragValue::new(&mut a.e_gpa).speed(0.1).suffix(" GPa"));
            ui.label("ν");
            ui.add(DragValue::new(&mut a.nu).speed(0.01));
        });
        if t.art == "Wand" {
            ui.small("Gemeinsame Knoten auf den Plattenmitten. Eigengewicht nur auf der tatsächlichen Wandhöhe ab Fertigfußboden. Öffnungen werden abgezogen.");
        } else if a.art == Art::Schale {
            ui.small("Nettofläche der Rohplatte. Gesonderte Bodenaufbauten und zusätzliche Auflasten nur einmal ansetzen.");
        }
    }
    if matches!(a.art, Art::Schale | Art::Fest | Art::Stab) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Wichte");
            ui.add(DragValue::new(&mut a.wichte).speed(0.1).suffix(" kN/m³"));
        });
    }
    match a.art {
        Art::Fest => {
            ui.small("Nur fest eingebaute Wände. Abschnittsweise Linienlasten auf der Rohplatte, Öffnungen abgezogen. Versetzbare Trennwände getrennt als Nutzlast berücksichtigen.");
        }
        Art::Treppe => {
            ui.small("Gerader Einfeldlauf. Last je m² waagerechter Projektion. Jede Auflagerlinie erhält die Hälfte. Podeste und Deckenausschnitte prüfen.");
        }
        Art::Fuellung => {
            ui.small("Je m² Öffnung. Vertikal auf die Unterkante der Öffnung oder auf die Rohplatte bei einer festen Trennwand. Tatsächliche Befestigung abgleichen.");
        }
        Art::Ohne => {
            ui.small("Nichttragend und ohne eigene Last. Den Entfall oder den bereits enthaltenen Ansatz nachvollziehbar begründen.");
        }
        _ => {}
    }
    if a.art != Art::Ohne {
        let vorgabe = matches!(a.art, Art::Treppe | Art::Aufbau | Art::Fuellung);
        let plus = a.art == Art::Schale && t.art != "Wand";
        fall(
            ui,
            if plus {
                "G · zuzüglich"
            } else if vorgabe {
                "G · Last"
            } else {
                "G · Eigengewicht"
            },
            &mut a.fall_g,
            (vorgabe || plus).then_some(&mut a.g),
        );
        if plus || a.art == Art::Treppe {
            fall(ui, "Q · veränderlich", &mut a.fall_q, Some(&mut a.q));
        }
    }
    ui.label("Quelle, Geltung und Annahmen");
    ui.add(
        TextEdit::multiline(&mut a.beleg)
            .desired_rows(2)
            .desired_width(f32::INFINITY)
            .char_limit(1800),
    );
}
impl Sicht {
    pub(crate) fn ansicht<'a>(
        &'a self,
        p: &Plan,
        s: &System,
        blatt: &Option<Eingabe>,
    ) -> Option<(&'a System, Option<&'a crate::fem::Netz>)> {
        let b = blatt.as_ref()?;
        if b.digest != p.bezug.digest {
            return None;
        }
        self.serien.ansicht(p, s, b)
    }
    pub(crate) fn abbrechen(&mut self) {
        self.serien.verwerfen();
    }
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &mut System,
        blatt: &mut Option<Eingabe>,
        wahl: &mut Option<String>,
        vor: &str,
    ) {
        if p.geschosse.is_empty() {
            return;
        }
        let count = blatt.as_ref().map_or(0, |v| v.ansaetze.len());
        let anzahl = p.teile.len();
        let kopf = if count == 0 {
            "PLAN-Gebäude gemeinsam zuordnen".to_string()
        } else {
            format!("PLAN-Gebäude · {count} von {anzahl} im Arbeitsblatt")
        };
        ui.push_id("PLAN-Gebäude",|ui|{
            let erkennen=ui.button("Tragwerk aus PLAN erkennen").on_hover_text("Lokale Regeln für alle Ebenen. Die ursprüngliche PLAN-Datei bleibt unverändert.").clicked();
            if erkennen{
                let e=blatt.get_or_insert_with(||Eingabe::neu(p));
                self.serien.erkennen(p,s,e);
            }
            if self.ansicht(p,s,blatt).is_some(){
                ui.small("3D-Vorschau aktiv · Esc verwirft die Vorschau. Die Eingaben bleiben im Arbeitsblatt.");
                if ui.button("Vorschau schließen").clicked(){self.abbrechen()}
            }
            eframe::egui::CollapsingHeader::new(kopf).id_salt("Zuordnungen").open(erkennen.then_some(true)).show(ui,|ui|{
                ui.small("Gruppiere tragende Bauteile und Lasten nach Art, Dicke und Geschoss. Das Arbeitsblatt bleibt beim Speichern erhalten. Änderungen wirken erst nach der Übernahme auf das Tragwerk.");
                if blatt.is_none(){
                    if ui.button("Arbeitsblatt anlegen").clicked(){
                        *blatt=Some(Eingabe::neu(p));
                        *self=Self::default();
                    }
                    return;
                }
                let mut weg=false;
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Arbeitsblatt lösen …").clicked(){self.trennen=true}
                    if self.trennen{
                        ui.label("Körper und Lasten bleiben erhalten und werden einzeln weiterbearbeitet.");
                        weg=ui.button("Lösen bestätigen").clicked();
                        if ui.button("Zurück").clicked(){self.trennen=false;}
                    }
                });
                if weg{*blatt=None;*self=Self::default();return}
                let e=blatt.as_mut().unwrap();
                if e.digest!=p.bezug.digest{
                    ui.label("Der PLAN-Stand hat sich geändert. Entwurf und Einzeländerungen prüfen, danach das alte Arbeitsblatt lösen.");
                    return;
                }
                self.serien.zeigen(ui,p,e,s,wahl);
                let mut reihe=p.teile.iter().collect::<Vec<_>>();
                reihe.sort_by(|x,y|x.geschoss.cmp(&y.geschoss).then_with(||x.art.cmp(&y.art)).then_with(||x.dicke.total_cmp(&y.dicke)));
                if !reihe.iter().any(|t|t.token==self.ziel){
                    self.ziel=wahl.as_ref().filter(|id|p.index(id).is_some()).cloned().or_else(||reihe.first().map(|t|t.token.clone())).unwrap_or_default();
                }
                let Some(i)=reihe.iter().position(|t|t.token==self.ziel)else{return};
                let mut neu=i;
                ComboBox::from_id_salt("Quelle").selected_text(beschreibung(p,reihe[i])).width(ui.available_width().min(495.)).show_ui(ui,|ui|{
                    for(j,t)in reihe.iter().enumerate(){
                        let m=if e.ansaetze.contains_key(&t.token){"✓ "}else{""};
                        ui.selectable_value(&mut neu,j,format!("{m}{}",beschreibung(p,t))).on_hover_text(&t.token);
                    }
                });
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Vorige").clicked(){neu=i.saturating_sub(1)}
                    if ui.button("Nächste").clicked(){neu=(i+1).min(reihe.len()-1)}
                    if ui.button("Nächste ohne Zuordnung").clicked(){
                        if let Some(j)=(1..=reihe.len()).map(|x|(i+x)%reihe.len()).find(|&j|!e.ansaetze.contains_key(&reihe[j].token)){neu=j;}
                    }
                    if let Some(id)=wahl.as_ref().filter(|id|**id!=self.ziel){
                        if ui.button("Aus Modellwahl").clicked(){neu=reihe.iter().position(|t|t.token==*id).unwrap_or(i);}
                    }
                });
                let t=reihe[neu];
                if neu!=i{
                    self.ziel=t.token.clone();
                    *wahl=Some(self.ziel.clone());
                    self.alt=false;
                }
                ui.small(format!("{} · A ({:.2}, {:.2}) · B ({:.2}, {:.2}) m",t.token,t.a.x,t.a.y,t.b.x,t.b.y));
                let alt=e.ansaetze.get(&t.token).cloned().unwrap_or_default();
                let mut a=alt.clone();
                ui.push_id(&t.token,|ui|felder(ui,t,&mut a));
                if a!=alt{
                    if a.art==Art::Einzel{e.ansaetze.remove(&t.token);}
                    else{e.ansaetze.insert(t.token.clone(),a.clone());}
                    self.alt=false;
                    self.text.clear();
                }
                ui.horizontal_wrapped(|ui|{
                    ui.checkbox(&mut self.gruppe,"Gleiche Art und Dicke");
                    if self.gruppe{
                        ui.checkbox(&mut self.ebenen,"Über alle Geschosse");
                        ui.checkbox(&mut self.alt,"Vorhandene Einträge ersetzen");
                    }
                });
                if self.gruppe{
                    let ziele=reihe.iter().filter(|q|{
                        q.art==t.art&&(q.dicke-t.dicke).abs()<1e-8&&(self.ebenen||q.geschoss==t.geschoss)&&q.token!=t.token&&a.art.passt(q)
                        &&(self.alt||!e.ansaetze.contains_key(&q.token))
                    }).map(|q|q.token.clone()).collect::<Vec<_>>();
                    if ui.add_enabled(!ziele.is_empty()&&(a.art!=Art::Einzel||self.alt),eframe::egui::Button::new(format!("Auf {} weitere Einträge kopieren",ziele.len()))).clicked(){
                        for id in ziele{
                            if a.art==Art::Einzel{e.ansaetze.remove(&id);}else{e.ansaetze.insert(id,a.clone());}
                        }
                        self.alt=false;
                        self.text="Gruppe im Arbeitsblatt aktualisiert.".into();
                    }
                }
                ui.separator();
                let key=hash(&(vor,&e));
                if self.probe.as_ref().is_some_and(|(k,_)|k!=&key){self.probe=None;}
                if e.bindung.ansatz!=hash(&e.ansaetze)&&(!e.ansaetze.is_empty()||!e.bindung.teile.is_empty()){
                    ui.label("Das Arbeitsblatt enthält noch nicht übernommene Änderungen.");
                }
                if ui.button("Vorschau berechnen").clicked(){
                    self.probe=None;
                    match e.vorbereiten(p,s){
                        Ok(q)=>{
                            self.text=if q.frei==0{
                                match q.system.netz(p){
                                    Ok(m)=>format!("{} Knoten und {} Schalenelemente. Netz erstellt, Statik noch zu rechnen.",m.punkte.len(),m.schalen.len()),
                                    Err(x)=>format!("Netz noch offen · {x}"),
                                }
                            }else{format!("{} Einzelzuordnungen im System noch offen.",q.frei)};
                            self.probe=Some((key,q));
                        }
                        Err(x)=>self.text=x,
                    }
                }
                if !self.text.is_empty(){ui.label(&self.text);}
                if let Some((_,q))=&self.probe{
                    ui.strong(format!("{} Bauteile · {} Lastzeilen",q.bindung.teile.len(),q.lastzahl));
                    for((fall,art),kraft)in &q.summe{
                        crate::anzeige::textzeile(ui,&format!("{fall} · {art}"),&format!("{} kN ↓",crate::anzeige::zahl(*kraft,2)));
                    }
                    ui.small("Nur vertikale Lasten dieses Arbeitsblatts vor Kombination. Bestehende Lasten und Lager bleiben erhalten. Netz, Lastabtrag, Einwirkungen und nationale Parameter anschließend prüfen.");
                    if ui.button("Bauteile und Lasten übernehmen").clicked(){
                        let (_,q)=self.probe.take().unwrap();
                        e.bindung=q.bindung;
                        *s=q.system;
                        self.text="In das Tragwerk übernommen. Den Gesamtlauf und die Fachnachweise erneuern.".into();
                    }
                }
            });
        });
    }
}
