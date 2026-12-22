use super::*;
use egui::{DragValue, Ui};
use std::sync::{atomic::AtomicBool, mpsc::Receiver};
#[derive(Default)]
pub(crate) struct Sicht {
    wahl: usize,
    zeigen: bool,
    lauf: Option<(String, Receiver<R<Projekt>>)>,
    ergebnis: Option<(String, Projekt)>,
    meldung: String,
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64) {
    ui.label(name);
    let tempo = if x.abs() > 5. { 1. } else { 0.01 };
    ui.add(DragValue::new(x).speed(tempo).max_decimals(6));
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn feldwahl(ui: &mut Ui, titel: &str, felder: &[Feld], wand: bool, id: &mut String) {
    egui::ComboBox::from_id_salt(titel)
        .selected_text(if id.is_empty() { titel } else { id.as_str() })
        .width(ui.available_width().min(470.))
        .show_ui(ui, |ui| {
            for f in felder
                .iter()
                .filter(|f| f.herkunft.is_some() && f.eingabe.wand == wand)
            {
                let t = format!(
                    "{} · {} mm · Z {} m",
                    f.id,
                    z(f.dicke_mm),
                    z(f.nullpunkt_m[2])
                );
                ui.selectable_value(id, f.id.clone(), t);
            }
        });
}
fn national(ui: &mut Ui, n: &mut National) {
    text(
        ui,
        "ÖNORM B mit Ausgabe, Abschnitt und Geltung",
        &mut n.beleg,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Reibung μ", &mut n.mu);
        zahl(ui, "ν", &mut n.nu);
        zahl(ui, "fbd Platte MPa", &mut n.fbd_h);
        zahl(ui, "fbd Wand MPa", &mut n.fbd_v);
        zahl(ui, "α5", &mut n.alpha5);
        zahl(ui, "α6", &mut n.alpha6);
        zahl(ui, "D / Ø Winkel", &mut n.d_winkel);
        zahl(ui, "D / Ø U", &mut n.d_u);
        zahl(ui, "Unterer Feldanteil", &mut n.anteil_feld);
        zahl(ui, "Momentenanteil oben", &mut n.teilspannung);
        zahl(ui, "Anteil Endfeldlänge", &mut n.reichweite);
        zahl(ui, "Max. Teilung mm", &mut n.teilung_mm);
    });
}
fn dialog(ui: &mut Ui, felder: &[Feld], q: &mut Eingabe) {
    text(ui, "Kennung des Anschlusses", &mut q.name);
    ui.label("Platte");
    feldwahl(ui, "Platte wählen", felder, false, &mut q.platte);
    ui.label("Wand");
    feldwahl(ui, "Wand wählen", felder, true, &mut q.wand);
    if let Ok(p) = feld(felder, &q.platte) {
        if p.land != q.land || p.region != q.region {
            q.land = p.land.clone();
            q.region = p.region.clone();
            q.norm = if q.land == "AT" { AT } else { DE }.into();
            q.national = (q.land == "AT").then(National::default);
            q.beleg.clear();
        }
    }
    if let Err(m) = q.paar(felder) {
        ui.label(m);
        return;
    }
    ui.label(format!("{} · {}", q.norm, q.region));
    if let Some(q) = &mut q.national {
        ui.collapsing("Österreichische Projektregeln", |ui| national(ui, q));
    } else {
        ui.checkbox(&mut q.querzug, "Spaltgefährdender Querzug · α5 = 1,5");
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Richtung zum Platteninneren");
        ui.selectable_value(&mut q.seite, -1, "−n Wand");
        ui.selectable_value(&mut q.seite, 1, "+n Wand");
        zahl(ui, "Von mm", &mut q.von_mm);
        zahl(ui, "Bis mm", &mut q.bis_mm);
    });
    ui.small("Station ab dem Wandanfang in lokaler X-Richtung. Abschnitte an Öffnungen und Ausklinkungen teilen.");
    match q.basis(felder) {
        Ok(b) => {
            ui.label(format!("{} · Wandlänge {} mm · tatsächliche Fuge {} mm · y = {} bis {} mm, gemessen ab Wandmitte.",if b.unten{"Wandfuß"}else{"Wandkopf"},z(b.lauf_mm),z(b.breite()),z(b.von_y),z(b.bis_y)));
        }
        Err(m) => {
            ui.colored_label(ui.visuals().warn_fg_color, m);
        }
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Fuge");
        ui.selectable_value(&mut q.arbeitsfuge, "rau".into(), "rau");
        ui.selectable_value(&mut q.arbeitsfuge, "glatt".into(), "glatt");
        zahl(ui, "Deckung mm", &mut q.deckung_mm);
        zahl(ui, "Lieferlänge mm", &mut q.lieferung_mm);
        zahl(ui, "Endfeld mm", &mut q.spannweite_mm);
        zahl(ui, "Rechnerische Auflagerlinie y in mm", &mut q.auflager_mm);
    });
    ui.collapsing("Winkelstäbe der Wand in mm",|ui|{
        let p=&mut q.winkel;
        ui.small("y ab Wandmitte ins Platteninnere. Die Tiefe wird ab der Arbeitsfuge in die Platte gemessen. Der gerade Plattenschenkel beginnt am Tangentenpunkt.");
        ui.horizontal_wrapped(|ui|{
            zahl(ui,"Ø",&mut p.d);zahl(ui,"Rolle D",&mut p.rolle);zahl(ui,"y 1",&mut p.einstand[0]);zahl(ui,"y 2",&mut p.einstand[1]);
            zahl(ui,"Tiefe 1",&mut p.tiefe[0]);zahl(ui,"Tiefe 2",&mut p.tiefe[1]);zahl(ui,"Länge ab Fuge in Wand",&mut p.wand_mm);zahl(ui,"Gerade in Platte",&mut p.platte_mm);
            zahl(ui,"Teilung höchstens",&mut p.raster_mm);zahl(ui,"Verschiebung ±",&mut p.verschieben_mm);
        });
    });
    ui.collapsing("Steckbügel und Randlängsstäbe in mm", |ui| {
        ui.horizontal_wrapped(|ui| {
            let p = &mut q.steck;
            zahl(ui, "U Ø", &mut p.d);
            zahl(ui, "Rolle D", &mut p.rolle);
            zahl(ui, "Stegachse ab Stirn", &mut q.stirn_mm);
            zahl(ui, "Achse ab Ober- und Unterseite", &mut p.achse_mm);
            zahl(ui, "Gerader Schenkel", &mut p.schenkel_mm);
            zahl(ui, "Teilung höchstens", &mut p.raster_mm);
            zahl(ui, "Verschiebung ±", &mut p.verschieben_mm);
        });
        ui.horizontal_wrapped(|ui| {
            let r = &mut q.rand;
            zahl(ui, "Längsstab Ø", &mut r.d);
            zahl(ui, "Abstand ab Stirn", &mut r.abstand_mm);
            zahl(ui, "Achse ab Oberfläche", &mut r.tiefe_mm);
            zahl(ui, "Zug je Stab kN", &mut r.zug_kn);
            zahl(ui, "Endüberstand", &mut r.ueberstand_mm);
            zahl(ui, "Bedarf je Seite mm²", &mut r.as_mm2);
        });
    });
    ui.collapsing("Zusätzliche Schnittvorgaben",|ui|{
        ui.small("Jeder Satz ergänzt die Hülle aus den Schalenkräften. N positiv für Zug, M der Wand als erste Kraftmomente um die Wandmitte mit y ins Feld, M der Platte positiv für Zug unten. Kräfte kN/m und Momente kNm/m.");
        if ui.button("Alle STR-Kombinationen anlegen").clicked(){
            if let Ok((f,_))=q.paar(felder){
                for fall in f.lasten.iter().filter(|l|l.art=="ULS_STR").map(|l|l.fall.clone()).collect::<BTreeSet<_>>(){
                    if !q.schnitte.iter().any(|q|q.fall==fall){q.schnitte.push(Vorgabe{fall,..Default::default()})}
                }
            }
        }
        let mut loeschen=None;
        for (i,p) in q.schnitte.iter_mut().enumerate(){
            text(ui,"Quelle und Lage des Kontrollschnitts",&mut p.beleg);
            ui.horizontal_wrapped(|ui|{
                ui.strong(&p.fall);zahl(ui,"Wand N",&mut p.n_kn_m);zahl(ui,"M",&mut p.m_knm_m);zahl(ui,"T längs",&mut p.t_kn_m);zahl(ui,"Q quer",&mut p.q_kn_m);zahl(ui,"Platte N",&mut p.platte_n);zahl(ui,"M",&mut p.platte_m);zahl(ui,"Q",&mut p.platte_q);
                if ui.button("Entfernen").clicked(){loeschen=Some(i);}
            });
        }
        if let Some(i)=loeschen{q.schnitte.remove(i);}
    });
    text(ui, "Normanwendung und Baustoffe", &mut q.beleg);
    text(
        ui,
        "Tatsächliche Auflagerbreite, Stirnflächen und Kanten",
        &mut q.geometrie,
    );
    text(
        ui,
        "Betonage, Verbund und Oberflächenvorbereitung",
        &mut q.betonage,
    );
    text(ui, "Montagefolge und Toleranzen", &mut q.montage);
    text(
        ui,
        "Bemessungsschnitte, Querkräfte und Eckzug",
        &mut q.kraftquelle,
    );
    let stand = q.stand(felder);
    if q.bestaetigt == stand {
        ui.label("Anschluss mit zugehöriger Verlegung bestätigt.");
    } else if ui
        .button("Angaben und zugehörigen Verlegestand bestätigen")
        .clicked()
    {
        q.bestaetigt = stand;
    }
}
fn ergebnis(ui: &mut Ui, e: &Ergebnis, v: &Eingabe) {
    ui.strong(format!(
        "{} · {} Stäbe · {} kg · {} Überschreitungen · {} offen",
        e.name,
        e.eisen.len(),
        z(e.kg),
        e.fehler.len(),
        e.offen.len()
    ));
    let mut einmal = BTreeSet::new();
    let b = &e.basis;
    let ymin = b.rand.min(-b.wand_mm / 2.);
    let ymax = e
        .eisen
        .iter()
        .flat_map(|s| &s.lokal_mm)
        .map(|p| p[1])
        .fold(500., f64::max);
    let h = v.winkel.wand_mm + 55.;
    let z0 = if b.unten { h } else { -b.platte_mm };
    let (a, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width().min(790.), 290.),
        egui::Sense::hover(),
    );
    if ui.is_rect_visible(a) {
        let mal = ui.painter_at(a);
        let k = ((a.width() as f64 - 20.).max(1.) / (ymax - ymin)).min(265. / (h + b.platte_mm));
        let pt = |p: Ort| {
            let [x, y] = ausgabe::projektion(p, ymin, z0, k, b.unten);
            a.min + egui::vec2(x as f32 - 29., y as f32 - 29.)
        };
        for r in [
            [b.rand, ymax, -b.platte_mm, 0.],
            [-b.wand_mm / 2., b.wand_mm / 2., 0., h],
        ] {
            mal.rect_filled(
                egui::Rect::from_two_pos(pt([0., r[0], r[2]]), pt([0., r[1], r[3]])),
                0.,
                ui.visuals().faint_bg_color,
            );
        }
        for s in &e.eisen {
            if s.form != "Randstab" && !einmal.insert(s.pos) {
                continue;
            }
            let farbe = match s.form.as_str() {
                "Winkelstab" => egui::Color32::from_rgb(0, 116, 112),
                "Steckbügel" => egui::Color32::from_rgb(192, 91, 36),
                _ => egui::Color32::from_rgb(60, 106, 200),
            };
            let breite = (s.d * k) as f32;
            if s.form == "Randstab" {
                mal.circle_filled(pt(s.lokal_mm[0]), breite * 0.5, farbe);
            } else {
                mal.add(egui::Shape::line(
                    s.lokal_mm.iter().copied().map(pt).collect(),
                    egui::Stroke::new(breite.max(1.0), farbe),
                ));
            }
        }
    }
    ui.small("Schnittprojektion der Zulagen · Winkelstäbe grün · U-Bügel orange · Randstäbe blau");
    for (i, t) in [
        "Wand zur Stirn",
        "Wand zum Feld",
        "Platte unten",
        "Platte oben",
    ]
    .iter()
    .enumerate()
    {
        ui.label(format!(
            "{t} · {} / {} mm²/m verlegt / erforderlich",
            z(e.as_verlegt[i]),
            z(e.as_erforderlich[i])
        ));
    }
    for m in &e.fehler {
        ui.colored_label(ui.visuals().error_fg_color, m);
    }
    ui.collapsing("Offene Prüfungen", |ui| {
        for m in &e.offen {
            ui.label(m);
        }
    });
    ui.collapsing("Biegeliste", |ui| {
        for x in &e.liste {
            ui.label(format!(
                "Pos. {} · {} × {} Ø {} · {} mm · {} kg",
                x.nr,
                x.anzahl,
                x.form,
                z(x.d),
                z(x.laenge_mm),
                z(x.kg)
            ));
        }
    });
    ui.collapsing("Einzelstäbe", |ui| {
        for s in &e.orte {
            ui.label(format!(
                "Pos. {} · bei {} mm · Grundstab {} · Zug {} kN · Übergreifung {} / {} mm",
                s.pos,
                z(s.x),
                s.stab,
                z(s.zug_kn),
                z(s.l0_ist_mm),
                z(s.l0_soll_mm)
            ));
        }
    });
}
impl Sicht {
    pub(crate) fn oeffnen(&mut self, i: usize) {
        self.wahl = i;
        self.zeigen = true;
    }
    pub(crate) fn zeigen(&mut self, ui: &mut Ui, p: &Plan, felder: &[Feld], v: &mut Vec<Eingabe>) {
        let sprung = std::mem::take(&mut self.zeigen);
        let antwort=egui::CollapsingHeader::new("Anschlüsse von Decken und Bodenplatten an Wände").open(sprung.then_some(true)).show(ui,|ui|{
            ui.label("Beide Verlegungen vor der Zuordnung bestätigen. Alle bestätigten Flächen desselben Laufs werden auf Kollisionen geprüft.");
            if ui.button("Anschluss ergänzen").clicked(){self.wahl=v.len();v.push(Eingabe{seite:-1,..Default::default()});}
            if v.is_empty(){return}
            self.wahl=self.wahl.min(v.len()-1);
            ui.horizontal_wrapped(|ui|{for (i,q) in v.iter().enumerate(){ui.selectable_value(&mut self.wahl,i,format!("{} · {}",i+1,q.name));}});
            ui.push_id(self.wahl,|ui|dialog(ui,felder,&mut v[self.wahl]));
            if ui.button("Diesen Anschluss entfernen").clicked(){v.remove(self.wahl);return}
            let id=hash(&(&p.bezug,v.as_slice(),felder.iter().map(|q|(q.stand(),&q.bestaetigt)).collect::<Vec<_>>()));
            if let Some((lauf,rx))=&self.lauf{
                match rx.try_recv(){
                    Ok(Ok(e))=>{if *lauf==id{self.ergebnis=Some((id.clone(),e));self.meldung.clear();}else{self.meldung="Eingaben geändert. Bitte erneut rechnen.".into();}self.lauf=None;}
                    Ok(Err(m))=>{self.meldung=m;self.lauf=None;}
                    Err(std::sync::mpsc::TryRecvError::Disconnected)=>{self.meldung="Rechnung abgebrochen.".into();self.lauf=None;}
                    _=>{ui.spinner();}
                }
            }
            if self.lauf.is_none()&&ui.button("Anschlüsse und Kollisionen rechnen").clicked(){
                if p.pfad.is_some() || p.intern() {
                    let quelle=p.clone();let fl=felder.to_vec();let daten=v.clone();
                    let (tx,rx)=std::sync::mpsc::channel();let ctx=ui.ctx().clone();self.lauf=Some((id.clone(),rx));self.ergebnis=None;self.meldung.clear();
                    std::thread::spawn(move||{
                        let r=if let Some(pfad)=&quelle.pfad{
                            Plan::oeffnen(pfad,&AtomicBool::new(false)).and_then(|p|{gilt(p.bezug==quelle.bezug,"PLAN-Bezug veraltet.")?;rechnen(&p,&fl,&daten)})
                        }else{rechnen(&quelle,&fl,&daten)};
                        let _=tx.send(r);ctx.request_repaint();
                    });
                }else{self.meldung="Zuerst die Flächen mit dem Tragwerk verbinden.".into();}
            }
            if !self.meldung.is_empty(){ui.label(&self.meldung);}
            if let Some((_,e))=self.ergebnis.as_ref().filter(|(k,_)|*k==id){
                for m in &e.fehlstellen{ui.colored_label(ui.visuals().error_fg_color,m);}
                ergebnis(ui,&e.ergebnisse[self.wahl],&v[self.wahl]);
                ui.horizontal_wrapped(|ui|{for typ in ["html","json","dxf","csv"]{
                    if ui.button(typ.to_uppercase()).clicked(){
                        if let Some(path)=rfd::FileDialog::new().set_file_name(format!("Anschlussplan.{typ}")).save_file(){
                            self.meldung=match ausgabe::speichern(&path,p,v,e){Ok(())=>format!("Gespeichert · {}",path.display()),Err(m)=>m};
                        }
                    }
                }});
            }
        });
        if sprung {
            antwort.header_response.scroll_to_me(Some(egui::Align::TOP))
        }
    }
}
