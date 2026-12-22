use super::*;
fn optionaler_wert(ui: &mut Ui, name: &str, x: &mut Option<f64>) {
    let mut aktiv = x.is_some();
    ui.horizontal_wrapped(|ui| {
        if ui.checkbox(&mut aktiv, name).changed() {
            *x = aktiv.then_some(0.);
        }
        if let Some(q) = x {
            ui.add(egui::DragValue::new(q).speed(0.01).max_decimals(6));
        }
    });
}
fn beschreibung(q: &Bild, i: usize) -> String {
    format!(
        "{} · {} · {}",
        i + 1,
        if matches!(q.last, Ansatz::Wind(_)) {
            "Wind"
        } else {
            "Schnee"
        },
        q.fall
    )
}
impl Sicht {
    pub(super) fn bilder(
        &mut self,
        ui: &mut Ui,
        s: &System,
        wahl: &mut Option<String>,
        b: &mut Buch,
    ) {
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Windstellung").clicked() {
                self.bild = b.bilder.len();
                b.bilder.push(Bild {
                    last: Ansatz::Wind(Wind::default()),
                    ..Default::default()
                });
            }
            if ui.button("+ Schneestellung").clicked() {
                self.bild = b.bilder.len();
                b.bilder.push(Bild {
                    last: Ansatz::Schnee(Schnee::default()),
                    ..Default::default()
                });
            }
        });
        if b.bilder.is_empty() {
            ui.small("Je Windrichtung oder Schneeverteilung eine Stellung anlegen.");
            return;
        }
        self.bild = self.bild.min(b.bilder.len() - 1);
        let mut entfernen = false;
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("Bild")
                .width(ui.available_width().min(250.))
                .selected_text(beschreibung(&b.bilder[self.bild], self.bild))
                .show_ui(ui, |ui| {
                    for (i, q) in b.bilder.iter().enumerate() {
                        ui.selectable_value(&mut self.bild, i, beschreibung(q, i));
                    }
                });
            if ui.button("Kopieren").clicked() {
                let mut z = b.bilder[self.bild].clone();
                z.fall.clear();
                z.beleg.clear();
                z.innen = None;
                self.bild = b.bilder.len();
                b.bilder.push(z);
            }
            entfernen = ui.button("Stellung entfernen").clicked();
        });
        if entfernen {
            b.bilder.remove(self.bild);
            return;
        }
        let mut faelle = s
            .faelle()
            .into_iter()
            .filter(|x| !b.bindung.aktionen.contains_key(x))
            .collect::<Vec<_>>();
        faelle.extend(b.bilder.iter().flat_map(|z| {
            std::iter::once(z.fall.clone()).chain(z.innen.iter().map(|q| q.0.clone()))
        }));
        let z = &mut b.bilder[self.bild];
        feld(ui, "Eindeutiger Basisfall", &mut z.fall);
        feld(ui, "Berechnungsannahmen für diese Stellung", &mut z.beleg);
        let w = matches!(z.last, Ansatz::Wind(_));
        ui.push_id(self.bild,|ui|{
            match &mut z.last{
                Ansatz::Wind(v)=>{
                    ui.small("Der Winkel beschreibt, wohin der Wind strömt. 0° liegt auf +X, 90° auf +Y. Die äußere Normale ist am Empfänger festgelegt.");
                    windmaske(ui,v,None,true);
                    optionaler_wert(ui,"Strömungswinkel [°]",&mut z.winkel);
                    ui.horizontal_wrapped(|ui|{
                        for (d,t) in [(0.,"+X"),(90.,"+Y"),(180.,"−X"),(270.,"−Y")]{
                            if ui.selectable_label(z.winkel==Some(d),t).clicked(){
                                z.winkel=Some(d);v.richtung=format!("Strömung nach {t}");
                            }
                        }
                    });
                    ui.horizontal_wrapped(|ui|{
                        optional(ui,"cpe Luv",&mut z.luv);
                        optional(ui,"cpe Lee",&mut z.lee);
                        optional(ui,"cpe Seite",&mut z.seite);
                    });
                    ui.small("Die Zuordnung Luv, Lee und Seite gilt bei achsparallelem oder exakt quer zur Strömung liegendem Normalenvektor. Bei schrägem Anstrom oder differenzierten Randbereichen den jeweiligen Feldansatz ergänzen.");
                    let mut alt=z.innen.is_some();
                    if ui.checkbox(&mut alt,"Zusätzlicher Innendruck für die gesamte Hülle").changed(){z.innen=alt.then(||(String::new(),0.));}
                    if let Some((id,d))=&mut z.innen{
                        feld(ui,"Basisfall des zweiten Innendrucks",id);
                        zahl(ui,"cpi der zweiten Stellung",d);
                    }
                }
                Ansatz::Schnee(v)=>{
                    schnee(ui,v,b.land=="DE",true);
                    if let Ok(sk)=v.boden(&b.land){ui.label(format!("Bodenschneelast {sk:.4} kN/m²"));}
                    ui.small("Schieflast oder Verwehung als eigene Stellung mit abweichenden Feldwerten und Zonen anlegen. Schub- und Gleitwirkungen zusätzlich prüfen.");
                }
                _=>{ui.colored_label(WARNUNG,"Fehlender Wettertyp. Stellung neu anlegen.");}
            }
            ui.collapsing("Zusätzliche Ausschlüsse",|ui|{
                ui.small("Alle Windstellungen schließen sich gegenseitig aus, ebenso die Schneestellungen. Hier nur weitere Unverträglichkeiten auswählen. Ständige Fälle müssen kombinierbar bleiben.");
                faelle.extend(z.ausschluss.iter().cloned());
                faelle.sort();faelle.dedup();
                for id in faelle.into_iter().filter(|id|!id.is_empty()&&id!=&z.fall&&z.innen.as_ref().is_none_or(|a|&a.0!=id)){
                    let mut an=z.ausschluss.contains(&id);
                    if ui.checkbox(&mut an,&id).changed(){
                        if an{z.ausschluss.insert(id);}else{z.ausschluss.remove(&id);}
                    }
                }
            });
            ui.separator();
            ui.strong("Feldwerte und Teilzonen");
            let mut ids=b.empfaenger.iter().filter(|(_,r)|if w{r.wind}else{r.schnee}).map(|(id,_)|id.clone()).collect::<BTreeSet<_>>();
            ids.extend(z.felder.keys().cloned());
            if ids.is_empty(){ui.label("In der Hülle passende Empfänger auswählen.");return}
            if !ids.contains(&self.korrektur){self.korrektur=ids.first().cloned().unwrap_or_default();}
            if let Some(id)=wahl.as_ref().filter(|id|ids.contains(*id)){
                if ui.link(format!("Aus 3D übernehmen · {id}")).clicked(){self.korrektur=id.clone();}
            }
            egui::ComboBox::from_id_salt("Korrektur").selected_text(&self.korrektur).width(ui.available_width().min(290.)).show_ui(ui,|ui|{
                for id in ids{
                    let t=if z.felder.contains_key(&id){" · abweichend"}else{""};
                    if ui.selectable_value(&mut self.korrektur,id.clone(),format!("{id}{t}")).clicked(){*wahl=Some(id);}
                }
            });
            let id=&self.korrektur;
            let mut individuell=z.felder.contains_key(id);
            if ui.checkbox(&mut individuell,"Abweichung oder Teilzonen für diesen Empfänger").changed(){
                if individuell{z.felder.entry(id.clone()).or_default();}else{z.felder.remove(id);}
            }
            let Some(r)=b.empfaenger.get(id).filter(|r|if w{r.wind}else{r.schnee})else{ui.colored_label(WARNUNG,"Keine Zuordnung mehr. Feldkorrektur abwählen.");return};
            let Some(t)=s.teile.iter().find(|t|t.id==*id)else{return};
            if let Ansatz::Wind(v)=&z.last{
                match z.windbeitraege(r,v,z.felder.get(id).unwrap_or(&Korrektur::default()),t.flaeche){
                    Ok((name,wert))=>{ui.label(format!("{name} · cpe {wert:.4}"));}
                    Err(x)=>{ui.small(x);}
                }
            }
            if let Some(k)=z.felder.get_mut(id){
                feld(ui,"Grundlage und Quelle der Abweichung",&mut k.grund);
                ui.checkbox(&mut k.auslassen,"In dieser Stellung lastfrei");
                if k.auslassen{return}
                optionaler_wert(ui,if w{"cpe ersetzen"}else{"μ ersetzen"},&mut k.wert);
                if w{
                    optionaler_wert(ui,"ze an dieser Fläche [m]",&mut k.ze);
                    optionaler_wert(ui,"qp(ze) je Fläche [kN/m²]",&mut k.qp);
                }
                if let Some(g)=Geometrie::neu(t).ok().filter(|_|t.flaeche){
                    let mut lokal=Modell{land:b.land.clone(),ansatz:z.last.clone(),zonen:std::mem::take(&mut k.zonen),..Default::default()};
                    zonen(ui,&mut lokal,&g);
                    k.zonen=lokal.zonen;
                }
            }
        });
    }
}
