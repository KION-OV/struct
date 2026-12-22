use crate::{
    anschluss::hash, anzeige::band, assistenz::Assistent, ausgabe::*, design::*, plan::Plan,
    werk::*, zeichnung::Kamera,
};
use eframe::egui::*;
use std::path::{Path, PathBuf};
#[derive(Default)]
pub struct Editor {
    sprung: Option<crate::Auswahl>,
    pub gruppe: usize,
    kamera: Kamera,
    pub assist: Assistent,
    pub(crate) tab: usize,
    pub(crate) abgleich_offen: bool,
    pfad: String,
    sig: String,
    meldung: String,
    import: Option<Projekt>,
    vor_revision: Option<Projekt>,
    auswahl: Option<serde_json::Value>,
    bestaetigt: Option<String>,
    aktuell: usize,
}
fn feld(ui: &mut Ui, t: &str, x: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(t);
        ui.add(TextEdit::singleline(x).desired_width(159.).char_limit(250));
    });
}
fn zahl(ui: &mut Ui, s: &str, x: &mut f64) {
    ui.label(s);
    ui.add(
        DragValue::new(x)
            .range(-1e9..=1e9)
            .speed(0.1)
            .max_decimals(8),
    );
}
fn vektor(ui: &mut Ui, t: &str, a: &mut V) {
    ui.horizontal_wrapped(|ui| {
        ui.label(txt(t));
        for (n, x) in ["X", "Y", "Z"].iter().zip(a) {
            zahl(ui, n, x);
        }
    });
}
fn achse(ui: &mut Ui, a: &mut Achse) {
    vektor(ui, "Start", &mut a.start);
    vektor(ui, "Richtung", &mut a.richtung);
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Länge / Tiefe", &mut a.laenge);
        zahl(ui, "Ø", &mut a.durchmesser);
    });
}
fn wegpunkte(ui: &mut Ui, name: &str, liste: &mut Vec<V>) {
    ui.push_id(name, |ui| {
        let mut del = None;
        for (i, v) in liste.iter_mut().enumerate() {
            vektor(ui, &format!("{name} {}", i + 1), v);
            if ui.button(format!("{name} {} entfernen", i + 1)).clicked() {
                del = Some(i)
            }
        }
        if let Some(i) = del {
            liste.remove(i);
        }
        if ui
            .add_enabled(liste.len() < 64, Button::new(format!("{name} ergänzen")))
            .clicked()
        {
            liste.push([0.; 3]);
        }
    });
}
fn aufspannungen(ui: &mut Ui, t: &mut Teil) {
    let vorher = t.aufspannungen.clone();
    ui.collapsing("Aufspannungen und Maschinenlage",|ui|{
 ui.label(txt("Alle Orte in Maschinen-XYZ (mm). Die Verfahrgrenzen gelten für die Werkzeugspitze. Start und Ende jedes Schritts liegen am Parkpunkt."));
 let mut del=None;
 for (i,s) in t.aufspannungen.iter_mut().enumerate(){
 ui.push_id(i,|ui|{
 let alt=s.clone();
 ui.separator();
 feld(ui,"Aufspannung",&mut s.id);
 feld(ui,"Maschine",&mut s.maschine);
 feld(ui,"Stand des Rüstplans",&mut s.revision);
 feld(ui,"Beleg für Grenzen und Spannplan",&mut s.beleg);
 vektor(ui,"Werkstücknullpunkt",&mut s.nullpunkt);
 vektor(ui,"Werkstückdrehung °",&mut s.drehung);
 vektor(ui,"Verfahrgrenze unten",&mut s.min);
 vektor(ui,"Verfahrgrenze oben",&mut s.max);
 vektor(ui,"Parkpunkt",&mut s.park);
 vektor(ui,"Zustellrichtung",&mut s.zustellung);
 ui.horizontal_wrapped(|ui|{zahl(ui,"Kopf-Ø",&mut s.kopf_d);zahl(ui,"Kopflänge",&mut s.kopf_l);});
 let mut weg=None;
 for(k,z) in s.zonen.iter_mut().enumerate(){
 ui.push_id(("zone",k),|ui|{
 feld(ui,"Spannzone",&mut z.id);
 vektor(ui,"Kleinste Ecke",&mut z.min);
 vektor(ui,"Ausdehnung",&mut z.mass);
 if ui.button("Zone entfernen").clicked(){weg=Some(k);}
 });
 }
 if let Some(k)=weg{s.zonen.remove(k);}
 if ui.add_enabled(s.zonen.len()<128,Button::new("Spannzone ergänzen")).clicked(){s.zonen.push(Default::default());}
 if *s!=alt{s.bestaetigt=false;}
 ui.checkbox(&mut s.bestaetigt,"Maße, Lage und vollständige Spannmittel gegen Beleg geprüft");
 if ui.button("Aufspannung entfernen").clicked(){del=Some(i);}
 });
 }
 if let Some(i)=del{t.aufspannungen.remove(i);}
 if ui.add_enabled(t.aufspannungen.len()<64,Button::new("Aufspannung ergänzen")).clicked(){t.aufspannungen.push(Default::default());}
 });
    if vorher != t.aufspannungen {
        t.bohrbild_vollstaendig = false;
    }
}
fn werkzeug(ui: &mut Ui, w: &mut Option<crate::werkzeug::Werkzeug>, seiten: &[&str]) {
    let mut aktiv = w.is_some();
    if ui
        .checkbox(&mut aktiv, "Werkzeug und Zugang erfassen")
        .changed()
    {
        *w = aktiv.then(Default::default);
    }
    let Some(w) = w else {
        ui.colored_label(WARNUNG, "Werkzeug offen · Werkstatt gesperrt");
        return;
    };
    feld(ui, "Werkzeugkennung", &mut w.kennung);
    let mut aktiv = w.schritt.is_some();
    if ui
        .checkbox(&mut aktiv, "Arbeitsfolge und Rückzug erfassen")
        .changed()
    {
        w.schritt = aktiv.then(Default::default);
    }
    if let Some(a) = &mut w.schritt {
        feld(ui, "Aufspannung am Teil", &mut a.aufspannung);
        ui.horizontal_wrapped(|ui| {
            ui.label("Schritt am Teil");
            ui.add(DragValue::new(&mut a.nummer));
            zahl(ui, "Rückzug ab Oberfläche (mm)", &mut a.rueckzug);
        });
        ui.collapsing("Zwischenpunkte in Maschinen-XYZ", |ui| {
            wegpunkte(ui, "Anfahrpunkt", &mut a.hin);
            wegpunkte(ui, "Rückfahrpunkt", &mut a.zurueck);
        });
    }
    ui.horizontal_wrapped(|ui| {
        ui.label("Fertigung");
        ui.selectable_value(&mut w.vor_montage, Some(true), "Einzelteil vor Montage");
        ui.selectable_value(&mut w.vor_montage, Some(false), "In Einbaulage");
    });
    ui.horizontal_wrapped(|ui| {
        ui.label("Zugang lokal");
        for s in seiten {
            ui.selectable_value(&mut w.zugang, s.to_string(), *s);
        }
    });
    for (name, x) in [
        ("Schneiden-Ø", &mut w.durchmesser),
        ("Ausladung bis Halter", &mut w.ausladung),
        ("Halter-Ø", &mut w.halter_d),
        ("Halterlänge", &mut w.halter_l),
        ("Anfahrweg", &mut w.anfahrt),
        ("Mindestabstand", &mut w.abstand),
    ] {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, name, x);
            ui.label("mm");
            if *x <= 0. || *x > 1e6 {
                ui.colored_label(WARNUNG, "Maß prüfen");
            }
        });
    }
}
pub fn bohrung(ui: &mut Ui, b: &mut Bohrung) {
    ui.checkbox(&mut b.sack, "Sackbohrung");
    feld(ui, "Kennung", &mut b.id);
    feld(ui, "Quelle", &mut b.quelle);
    achse(ui, &mut b.achse);
    werkzeug(
        ui,
        &mut b.werkzeug,
        if b.sack {
            &["Start"]
        } else {
            &["Start", "Ende"]
        },
    );
}
fn form(ui: &mut Ui, t: &mut Teil, abtrag: Option<usize>) {
    let alt = t.form.clone();
    CollapsingHeader::new("Profil, Stirnschnitte und Abträge").open(abtrag.map(|_|true)).show(ui,|ui|{
 ui.label(txt("Profilpunkte in Umlaufrichtung · Y und Z in mm. Ohne Punktliste gilt das Rechteck."));
 let mut del=None;
 for(i,q)in t.form.yz.iter_mut().enumerate(){
 ui.horizontal_wrapped(|ui|{
 ui.label(format!("{}",i+1));zahl(ui,"Y",&mut q[0]);zahl(ui,"Z",&mut q[1]);
 if ui.button("Entfernen").clicked(){del=Some(i)}
 });}
 if let Some(i)=del{t.form.yz.remove(i);}
 ui.horizontal_wrapped(|ui|{
 if t.form.yz.is_empty()&&ui.button("Rechteck als Ausgangsprofil").clicked(){t.form.yz=t.profil();}
 if ui.add_enabled(t.form.yz.len()<128,Button::new("Profilpunkt ergänzen")).clicked(){t.form.yz.push([0.,0.]);}
 });
 ui.label(txt("Stirnseiten · Abtrag entlang X in mm = Grundmaß + Y × Steigung Y + Z × Steigung Z"));
 for (titel,q) in [("Anfang",&mut t.form.anfang),("Ende",&mut t.form.ende)]{
 ui.label(titel);ui.horizontal_wrapped(|ui|{
 zahl(ui,"Grundmaß",&mut q[0]);zahl(ui,"Steigung Y",&mut q[1]);zahl(ui,"Steigung Z",&mut q[2]);});
 }
 del=None;
 for(i,r)in t.form.abtrag.iter_mut().enumerate(){
 let zeile=ui.separator();
 if abtrag==Some(i){zeile.scroll_to_me(Some(Align::TOP));}
 feld(ui,if r.schlitz{"Schlitz"}else{"Ausklinkung"},&mut r.id);
 vektor(ui,"Lokaler Beginn",&mut r.start);vektor(ui,"Abmessungen",&mut r.mass);
 ui.push_id(("werkzeug",i),|ui|werkzeug(ui,&mut r.werkzeug,&["-X","+X","-Y","+Y","-Z","+Z"]));
 if ui.button("Abtrag entfernen").clicked(){del=Some(i)}
 }
 if let Some(i)=del{t.form.abtrag.remove(i);}
 ui.horizontal_wrapped(|ui|{for (name,schlitz) in [("Schlitz hinzufügen",true),("Ausklinkung hinzufügen",false)]{
 if ui.add_enabled(t.form.abtrag.len()<128,Button::new(name)).clicked(){
 t.form.abtrag.push(crate::kontur::Abtrag{schlitz,..Default::default()});
 }
 }});
 if !t.form_ok(){ui.colored_label(WARNUNG,"Profil ohne Kreuzungen und doppelte Kanten, positive Restlänge und Abtrag ab einer Außenfläche prüfen.");}
 });
    if t.form != alt {
        t.bohrbild_vollstaendig = false;
        t.lage_bestaetigt = false;
    }
}
fn teil(ui: &mut Ui, t: &mut Teil, loch: Option<usize>, abtrag: Option<usize>) {
    let old = t.id.clone();
    let vor = t.bohrungen.clone();
    let lage = (t.mass, t.drehung, t.ursprung);
    feld(ui, "Teil / Marke", &mut t.id);
    if let Some(id) = &t.plan_id {
        ui.label(txt(format!("PLAN · {id}")));
    }
    if let Some(q) = &t.tragwerk {
        ui.label(txt(format!(
            "Tragwerk · {} · {}",
            q.id,
            if q.platte {
                "Tafel · X durch die Dicke"
            } else {
                "Rechteckstab · X längs"
            }
        )));
    }
    feld(ui, "Teilrevision", &mut t.revision);
    feld(ui, "Material", &mut t.material);
    ui.checkbox(&mut t.holz, "Holz");
    if t.holz {
        vektor(ui, "Faser lokal", &mut t.faser);
    }
    vektor(ui, "Länge / Breite / Höhe", &mut t.mass);
    if let Some(r) = &t.planraum {
        ui.label(txt(r.beschreibung()));
        if let Some(b) = &r.bim {
            if r.lokal {
                ui.label(txt("Lokale Fachreferenz ohne CAD-Token"));
            }
            ui.collapsing("PLAN-Quelldaten in Metern", |ui| {
                ui.label(serde_json::to_string_pretty(b).unwrap());
            });
        }
        if !r.hinweis.is_empty() {
            ui.colored_label(WARNUNG, &r.hinweis);
            feld(ui, "Nachweis der verwendeten Geometrie", &mut t.formbeleg);
        }
        if r.basis.is_none() {
            let mut on = t.ersatz_z.is_some();
            if ui
                .checkbox(&mut on, "Fehlende Bezugshöhe manuell ergänzen")
                .changed()
            {
                t.ersatz_z = on.then_some(0.);
                t.lage_bestaetigt = false;
            }
            if let Some(z) = &mut t.ersatz_z {
                if ui.add(DragValue::new(z).suffix(" mm")).changed() {
                    t.lage_bestaetigt = false;
                }
            }
        }
        vektor(
            ui,
            "Versatz zur PLAN-Referenz in Projektachsen",
            &mut t.ursprung,
        );
        if t.basis().is_some() {
            ui.label(txt(format!("Einbau XYZ {:.2?} mm", t.einbau())));
        }
    } else {
        vektor(ui, "Ursprung", &mut t.ursprung);
    }

    vektor(ui, "Drehung °", &mut t.drehung);
    aufspannungen(ui, t);
    form(ui, t, abtrag);
    if lage != (t.mass, t.drehung, t.ursprung) {
        t.lage_bestaetigt = false;
        t.bohrbild_vollstaendig = false;
    }
    ui.checkbox(&mut t.lage_bestaetigt, "Einbaulage bestätigt");
    ui.label(txt("Bohrungen im lokalen Teilkoordinatensystem · mm"));
    let mut del = None;
    for (i, b) in t.bohrungen.iter_mut().enumerate() {
        let kopf = CollapsingHeader::new(format!("Bohrung {} · {}", i + 1, b.id))
            .open((loch == Some(i)).then_some(true))
            .id_salt(("loch", i))
            .show(ui, |ui| {
                bohrung(ui, b);
                if ui.button("Bohrung entfernen").clicked() {
                    del = Some(i)
                }
            });
        if loch == Some(i) {
            kopf.header_response.scroll_to_me(Some(Align::TOP))
        }
    }
    if let Some(i) = del {
        t.bohrungen.remove(i);
    }
    if ui
        .add_enabled(t.bohrungen.len() < 5000, Button::new("Bohrung hinzufügen"))
        .clicked()
    {
        t.bohrungen.push(Bohrung {
            quelle: "Manuelle Eingabe".into(),
            ..Default::default()
        })
    }
    if t.bohrungen != vor {
        t.bohrbild_vollstaendig = false;
    }
    ui.checkbox(&mut t.bohrbild_vollstaendig, "Bohrbild vollständig geprüft");
    if t.id != old {
        ui.label(txt("Zuordnung der Stifte prüfen."));
    }
}
fn stift(ui: &mut Ui, s: &mut Stift, teile: &[Teil]) {
    feld(ui, "Stift", &mut s.id);
    feld(ui, "Revision", &mut s.revision);
    feld(ui, "Typ / Werkstoff", &mut s.typ);
    achse(ui, &mut s.achse);
    ui.label(txt("Durchdrungene Teile · mindestens zwei"));
    ui.horizontal_wrapped(|ui| {
        for t in teile.iter().filter(|t| !t.id.trim().is_empty()) {
            let mut v = s.teile.contains(&t.id);
            if ui.checkbox(&mut v, &t.id).changed() {
                if v {
                    s.teile.push(t.id.clone())
                } else {
                    s.teile.retain(|id| *id != t.id)
                }
            }
        }
    });
    s.teile.retain(|id| {
        teile.iter().any(|t| t.id == *id)
            || !ui.button(format!("Offenen Bezug {id} entfernen")).clicked()
    });
}
pub(crate) fn aus_plan(p: &Plan, id: &str) -> Result<Teil, String> {
    let t = &p.teile[p.index(id).ok_or("PLAN-Objekt fehlt.")?];
    let mut teil = Teil {
        id: id.into(),
        plan_id: Some(id.into()),
        planraum: Some(t.raum.clone()),
        revision: p.bezug.revision.clone(),
        ..Default::default()
    };
    if !t.raum.hinweis.is_empty() {
        return Ok(teil);
    }
    if let Some(a) = &t.raum.wand {
        teil.mass = a.mass;
        teil.drehung = a.drehung;
        teil.form = a.form.clone();
        return Ok(teil);
    }
    teil.material = t.raum.stoff.clone();
    if !t.raum.umriss.is_empty() {
        teil.mass = [
            t.hoehe * 1000.,
            (t.b.x - t.a.x) * 1000.,
            (t.b.y - t.a.y) * 1000.,
        ];
        teil.drehung = [0., -90., -90.];
        teil.form.yz = t
            .raum
            .umriss
            .iter()
            .map(|q| [(q.x - t.a.x) * 1000., (q.y - t.a.y) * 1000.])
            .collect();
        for (token, a, b) in &t.raum.loecher {
            teil.form.abtrag.push(crate::kontur::Abtrag {
                werkzeug: None,
                id: token.clone().unwrap_or_default(),
                schlitz: false,
                start: [0., (a.x - t.a.x) * 1000., (a.y - t.a.y) * 1000.],
                mass: [teil.mass[0], (b.x - a.x) * 1000., (b.y - a.y) * 1000.],
            });
        }
    } else if t.laenge() > 0. {
        teil.mass = [t.laenge() * 1000., t.dicke * 1000., t.hoehe * 1000.];

        teil.drehung[2] = (t.b.y - t.a.y).atan2(t.b.x - t.a.x).to_degrees();
    }
    Ok(teil)
}
fn wandabgleich(ui: &mut Ui, t: &mut Teil, i: usize, ersetzen: &mut Option<usize>) {
    if !t.bimwand() {
        return;
    }
    ui.separator();
    ui.label(bold("Wandzuschnitt · BIM-10", 14.));
    if let Some(a) = t.planraum.as_ref().and_then(|r| r.wand.as_ref()) {
        ui.label(txt(a.text()));
        ui.label(txt("Lokale Achsen · X nach oben, Y entlang der Wand, Z von außen nach innen. Der Versatz bezieht sich auf die äußere Rohteilecke."));
        for o in &a.form.abtrag {
            ui.label(txt(format!(
                "{} · Brüstung {:.2} · ab {:.2} · Breite {:.2} · Höhe {:.2} mm",
                o.id, o.start[0], o.start[1], o.mass[1], o.mass[0]
            )));
        }
        if !t.wandtreu() {
            ui.colored_label(
                WARNUNG,
                "Werkstück und PLAN-Zuschnitt weichen voneinander ab.",
            );
            feld(ui, "Beleg für abweichende Geometrie", &mut t.formbeleg);
        }
        if ui.button("Vergleichsstand sichern und PLAN-Zuschnitt einsetzen").on_hover_text("Ersetzt Maße, Drehung, Profil und alle Abträge. Versatz und lokale Bohrungen bleiben erhalten. Werkzeugdaten bleiben bei unveränderten Öffnungen erhalten.").clicked(){*ersetzen=Some(i);}
    }
    match t.wand_pruefbar() {
        Err(e) => {
            ui.colored_label(WARNUNG, e);
        }
        Ok(()) => {
            let mut ok = t.wand_geprueft().is_ok();
            if ui
                .checkbox(&mut ok, "Holzwerkstück, Zuschnitt und Öffnungen geprüft")
                .changed()
            {
                t.wandabgleich = if ok { t.wandstand() } else { String::new() };
            }
        }
    }
}
fn teile(
    ui: &mut Ui,
    g: &mut Gruppe,
    p: &Plan,
    wahl: Option<&str>,
    ersetzen: &mut Option<usize>,
    ziel: Option<crate::Auswahl>,
) {
    use crate::Auswahl;
    if p.teile.iter().any(|b| b.raum.art == "BIM-10") {
        ui.collapsing("Wand aus PLAN auswählen",|ui|{
 ui.label(txt("Die Oberfläche legt den Werkstoff nicht fest. Prüfe den Aufbau und wähle Holz am Teil ausdrücklich aus."));
 for b in p.teile.iter().filter(|b|b.raum.art=="BIM-10"){
 ui.separator();
 ui.label(format!("{} · {}",p.ebenen.get(b.geschoss).map_or("Ebene offen",String::as_str),b.label()));
 if let Some(w)=&b.raum.wand{ui.label(txt(w.text()));}else{ui.colored_label(WARNUNG,&b.raum.hinweis);}
 if ui.add_enabled(g.teile.len()<500&&!g.teile.iter().any(|t|t.plan_id.as_ref()==Some(&b.token)),Button::new(format!("{} als Werkstück übernehmen",b.token))).clicked(){
 if let Ok(t)=aus_plan(p,&b.token){g.teile.push(t);}
 }
 }
 });
    }
    ui.label(txt(
        "Maße in mm · Bezug XYZ, Z nach oben · Nullmaße und unbestätigte Lagen bleiben offen.",
    ));
    let mut del = None;
    for i in 0..g.teile.len() {
        let old = g.teile[i].id.clone();
        let unique = !old.is_empty() && g.teile.iter().filter(|x| x.id == old).count() == 1;
        let t = &mut g.teile[i];
        let loch = if let Some(Auswahl::Bohrung(k, n)) = ziel {
            (k == i).then_some(n)
        } else {
            None
        };
        let abtrag = if let Some(Auswahl::Abtrag(k, n)) = ziel {
            (k == i).then_some(n)
        } else {
            None
        };
        let gewaehlt = ziel == Some(Auswahl::Teil(i));
        let kopf=CollapsingHeader::new(format!("Teil {}   {}   ·   {}", i + 1, t.id, t.material))
            .open((gewaehlt || loch.is_some() || abtrag.is_some()).then_some(true))
            .id_salt(("teil", i))
            .show(ui, |ui| {
                if let Some((id,i)) = wahl.and_then(|id|p.index(id).map(|i|(id,i))).filter(|(id,_)|t.plan_id.as_deref()!=Some(*id)) {
                    let titel=if t.tragwerk.as_ref().is_some_and(|q|q.id!=id) {
                        format!("Tragwerksbezug lösen und mit PLAN-Objekt {id} verknüpfen")
                    }else{format!("Mit PLAN-Objekt {id} verknüpfen")};
                    if ui.button(titel).clicked() {
                        t.verknuepfen(id.into(),p.teile[i].raum.clone());
                    }
                }
                if let Some(id)=&t.plan_id{
 if let Some(i)=p.index(id){if t.planraum.as_ref()!=Some(&p.teile[i].raum)&&ui.button("PLAN-Bezug bei gleicher Einbaulage aktualisieren").clicked(){t.verknuepfen(id.clone(),p.teile[i].raum.clone());}}
 }
                if let Some(id)=&t.plan_id{
 if !t.bimwand()&&ui.button("Maße und Orientierung erneut aus PLAN holen").on_hover_text("Ersetzt Rohmaße, Drehung und Plattenprofil. Lokale Versätze und Bohrungen bleiben erhalten.").clicked(){
 if let Ok(neu)=aus_plan(p,id){t.mass=neu.mass;t.drehung=neu.drehung;
 if neu.planraum.as_ref().is_some_and(|r|!r.umriss.is_empty()){t.form=neu.form;}
 t.formbeleg.clear();t.planraum=neu.planraum;t.lage_bestaetigt=false;t.bohrbild_vollstaendig=false;}
 }}
                teil(ui, t,loch,abtrag);
                wandabgleich(ui,t,i,ersetzen);
                if ui.button("Teil entfernen").clicked() {
                    del = Some(i)
                }
            });
        if gewaehlt {
            kopf.header_response.scroll_to_me(Some(Align::TOP))
        }
        if unique && old != t.id {
            for s in &mut g.stifte {
                for x in &mut s.teile {
                    if *x == old {
                        *x = t.id.clone();
                    }
                }
            }
        }
    }
    if let Some(i) = del {
        g.teile.remove(i);
    }
    if ui
        .add_enabled(g.teile.len() < 500, Button::new("Teil hinzufügen"))
        .clicked()
    {
        g.teile.push(Teil::default());
    }
    if let Some(id) = wahl {
        if ui
            .add_enabled(
                g.teile.len() < 500 && !g.teile.iter().any(|x| x.plan_id.as_deref() == Some(id)),
                Button::new(format!("PLAN-Auswahl {id} übernehmen")),
            )
            .clicked()
        {
            if let Ok(t) = aus_plan(p, id) {
                g.teile.push(t);
            }
        }
        ui.label(txt("PLAN liefert Referenz und Achsen in m. Bezugsecke, Drehsinn, Maße und fehlende Angaben vor Bestätigung prüfen."));
    }
    ui.separator();
    del = None;
    for (i, s) in g.stifte.iter_mut().enumerate() {
        let gewaehlt = ziel == Some(Auswahl::Stift(i));
        let kopf = CollapsingHeader::new(format!("Stift {}   {}   ·   {}", i + 1, s.id, s.typ))
            .open(gewaehlt.then_some(true))
            .id_salt(("stift", i))
            .show(ui, |ui| {
                stift(ui, s, &g.teile);
                if ui.button("Stift entfernen").clicked() {
                    del = Some(i)
                }
            });
        if gewaehlt {
            kopf.header_response.scroll_to_me(Some(Align::TOP))
        }
    }
    if let Some(i) = del {
        g.stifte.remove(i);
    }
    if ui
        .add_enabled(g.stifte.len() < 500, Button::new("Stift hinzufügen"))
        .clicked()
    {
        g.stifte.push(Stift::default())
    }
}
fn pfad(ui: &mut Ui, s: &mut String, t: &str, save: bool) {
    ui.label(txt(t));
    ui.horizontal_wrapped(|ui| {
        ui.add(
            TextEdit::singleline(s)
                .desired_width((ui.available_width() - 100.).max(122.))
                .hint_text("Dateipfad"),
        );
        #[cfg(windows)]
        if ui.button("Wählen …").clicked() {
            let d = rfd::FileDialog::new();
            if let Some(p) = if save { d.save_file() } else { d.pick_file() } {
                *s = p.display().to_string()
            }
        }
        #[cfg(not(windows))]
        let _ = save;
    });
}
fn meldung(e: Result<(), String>) -> String {
    match e {
        Ok(()) => "Datei gespeichert und wieder eingelesen.".into(),
        Err(e) => format!("Gesperrt · {e}"),
    }
}
impl Editor {
    pub fn stiftauswahl(&self) -> usize {
        self.kamera.stift
    }
    pub fn projektwechsel(&mut self) {
        *self = Self {
            assist: self.assist.ohne_kontext(),
            ..Default::default()
        };
    }
    pub fn bearbeiten(&mut self) {
        self.tab = 1;
    }
    fn sichern(&mut self, w: &mut Werk) -> bool {
        if w.verlauf.last() == Some(&w.projekt) {
            return true;
        }
        if w.verlauf.len() >= 40 {
            self.meldung =
                "40 Vergleichsstände erreicht. Projekt als eigene Datei archivieren.".into();
            return false;
        }
        w.verlauf.push(w.projekt.clone());
        self.aktuell = w.verlauf.len() - 1;
        true
    }
    pub(crate) fn detail(&mut self, i: usize, ziel: crate::Auswahl) {
        self.suchen(i);
        if let crate::Auswahl::Stift(j) = ziel {
            self.kamera.stift = j;
        }
        self.tab = 1;
        self.sprung = Some(ziel);
    }
    pub fn suchen(&mut self, i: usize) {
        self.sprung = None;
        self.gruppe = i;
        self.tab = 0;
        self.kamera = Kamera::default();
    }
    pub fn ui(&mut self, ui: &mut Ui, w: &mut Werk, p: &Plan, wahl: Option<&str>) {
        let alt = w.projekt.clone();
        let text = w.text.clone();
        let request = w.auftrag.clone();
        feld(ui, "Projekt", &mut w.projekt.name);
        ui.horizontal_wrapped(|ui| {
            for (i, t) in ["Prüfen", "Bearbeiten", "Revisionen", "Austausch", "Ausgabe"]
                .iter()
                .enumerate()
            {
                ui.selectable_value(&mut self.tab, i, *t);
            }
        });
        ui.separator();
        self.gruppe = self.gruppe.min(w.projekt.gruppen.len().saturating_sub(1));
        if self.tab < 2 {
            ui.horizontal_wrapped(|ui| {
                if let Some(g) = w.projekt.gruppen.get(self.gruppe) {
                    ComboBox::from_id_salt("gruppe")
                        .selected_text(format!("{} · {}", g.id, g.revision))
                        .show_ui(ui, |ui| {
                            for (i, g) in w.projekt.gruppen.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.gruppe,
                                    i,
                                    format!("{} · {}", i + 1, g.id),
                                );
                            }
                        });
                }
                if ui
                    .add_enabled(w.projekt.gruppen.len() < 256, Button::new("Neue Baugruppe"))
                    .clicked()
                {
                    self.gruppe = w.projekt.gruppen.len();
                    w.projekt.gruppen.push(Gruppe::default());
                    self.tab = 1;
                }
            });
            let befunde = w.projekt.werkzeugpruefung();
            if let Some(g) = w.projekt.gruppen.get_mut(self.gruppe) {
                let mut del = false;
                let mut ersetzen = None;
                ui.push_id(self.gruppe,|ui|{
 if self.tab==1{
 feld(ui,"Anschluss",&mut g.id);feld(ui,"Revision",&mut g.revision);
 let mut aktiv=g.toleranz.is_some();
 if ui.checkbox(&mut aktiv,"Achsabstand festlegen · maximal in mm").changed(){g.toleranz=aktiv.then_some(0.);}
 if let Some(t)=&mut g.toleranz{ui.add(DragValue::new(t).speed(0.05).range(0.0..=1_000_000.0).suffix(" mm"));}
 teile(ui,g,p,wahl,&mut ersetzen,self.sprung.take());
 ui.separator();del=ui.button("Baugruppe entfernen").clicked();
 }else{
 self.kamera.bild(ui,g,&befunde);
 for e in g.fehler(p){ui.colored_label(WARNUNG,e);}
 let funde=g.funde();
 for f in &funde{
 let d=f.versatz_mm.map(|v|format!(" · Δ {v:.3} mm")).unwrap_or_default();
 let label=format!("{} / {} / {}   {}{}",f.stift,f.teil,f.bohrung,f.status,d);
 if ui.selectable_label(g.stifte.get(self.kamera.stift).is_some_and(|s|s.id==f.stift),RichText::new(label).color(if f.status=="Passt"{GUT}else{RED})).clicked(){self.kamera.stift=g.stifte.iter().position(|s|s.id==f.stift).unwrap_or_default();}
 if g.stifte.get(self.kamera.stift).is_some_and(|s|s.id==f.stift){if let (Some(a),Some(b))=(f.eintritt,f.austritt){ui.label(txt(format!("Material entlang des Stifts in mm · {:.2?}",f.material_mm)));ui.label(txt(format!("Eintritt {a:.2?} → Austritt {b:.2?} mm")));}}
 }
 ui.label(txt("Prüfung der Achsen, Durchgangs- und Sackbohrungen. Statik und Randabstände separat nachweisen."));
 }
 ui.separator();
 ui.label(bold("Werkzeugzugang und Abstände",14.));
 ui.label(txt("Projektkoordinaten in mm · Rot markiert offene Bearbeitungen. Hüllen berücksichtigen keine freien Bereiche in Nachbarteilen."));
 for f in befunde.iter().filter(|f| f.gruppe==g.id){
 ui.colored_label(if f.offen.is_empty(){GUT}else{RED},f.text());
 if !f.maschine.fahrten.is_empty(){ui.push_id((&f.teil,&f.vorgang),|ui|{
 ui.collapsing("Maschinenwege und Verfahrbereich",|ui|{
 for x in &f.maschine.fahrten{ui.label(txt(format!("{} · {:.2?} → {:.2?} mm · Bereich {:.2?} bis {:.2?}",x.phase,x.von,x.bis,x.minimum,x.maximum)));}
 });
 });}
 if let Some((a,b))=f.weg{ui.label(txt(format!("Anfahrt {a:.2?} → Ziel {b:.2?} mm")));}
 }
 });
                if del {
                    w.projekt.gruppen.remove(self.gruppe);
                } else if let Some(i) = ersetzen {
                    if self.sichern(w) {
                        w.projekt.gruppen[self.gruppe].teile[i].wand_neu();
                        self.meldung="PLAN-Zuschnitt eingesetzt. Prüfe Versatz, Bohrungen, Aufspannungen und Revision.".into();
                    }
                }
            } else {
                ui.label("Lege eine Baugruppe an oder importiere Fachdaten über Austausch.");
            }
        } else if self.tab == 2 {
            if ui.button("Vergleichsstand sichern").clicked() && self.sichern(w) {
                self.meldung = "Vergleichsstand im Entwurf. Mit Strg+S als Datei sichern.".into();
            }
            for id in &w.ausgaben {
                ui.label(txt(format!("Bereits ausgegeben · {id}")));
            }
            if !w.verlauf.is_empty() && ui.button("Ältesten Vergleichsstand entfernen").clicked() {
                w.verlauf.remove(0);
                self.aktuell = 0;
            }
            for (i, a) in w.verlauf.iter().enumerate() {
                if ui
                    .selectable_label(
                        i == self.aktuell,
                        format!("Stand {} · {} · {}", i + 1, a.name, &hash(a)[..12]),
                    )
                    .clicked()
                {
                    self.aktuell = i
                }
            }
            if let Some(a) = w.verlauf.get(self.aktuell) {
                let davor = a.werkzeugpruefung();
                let danach = w.projekt.werkzeugpruefung();
                for x in &davor {
                    let neu = danach.iter().find(|y| {
                        y.gruppe == x.gruppe && y.teil == x.teil && y.vorgang == x.vorgang
                    });
                    if neu.is_none_or(|y| hash(y) != hash(x)) {
                        ui.label(format!(
                            "{} → {}",
                            x.text(),
                            neu.map_or("entfernt".into(), |y| y.text())
                        ));
                    }
                }
                for y in &danach {
                    if !davor
                        .iter()
                        .any(|x| y.gruppe == x.gruppe && y.teil == x.teil && y.vorgang == x.vorgang)
                    {
                        ui.label(format!("Neu · {}", y.text()));
                    }
                }
                let neu = w.projekt.funde();
                let alt = a.funde();
                for f in &alt {
                    let next = neu
                        .iter()
                        .find(|x| x.gruppe == f.gruppe && x.stift == f.stift && x.teil == f.teil);
                    ui.label(format!(
                        "{}/{}/{} · {} → {}",
                        f.gruppe,
                        f.stift,
                        f.teil,
                        f.status,
                        next.map_or("entfernt", |x| x.status.as_str())
                    ));
                }
                for f in &neu {
                    if !alt
                        .iter()
                        .any(|x| x.gruppe == f.gruppe && x.stift == f.stift && x.teil == f.teil)
                    {
                        ui.label(format!(
                            "Neu · {} / {} / {} · {}",
                            f.gruppe, f.stift, f.teil, f.status
                        ));
                    }
                }
                for g in &w.projekt.gruppen {
                    for t in &g.teile {
                        if let Some(v) = a
                            .gruppen
                            .iter()
                            .find(|x| x.id == g.id)
                            .and_then(|x| x.teile.iter().find(|x| x.id == t.id))
                        {
                            if (t.bimwand() || v.bimwand()) && t != v {
                                ui.label(txt(format!(
                                    "Vorher · {}",
                                    v.wand_bericht()
                                        .unwrap_or_else(|| "Keine BIM-10-Wand".into())
                                )));
                                ui.label(txt(format!(
                                    "Jetzt · {}",
                                    t.wand_bericht()
                                        .unwrap_or_else(|| "Keine BIM-10-Wand".into())
                                )));
                            }
                            if v.aufspannungen != t.aufspannungen {
                                ui.label(format!("{} / {} · Aufspannung geändert", g.id, t.id));
                            }
                            if v != t {
                                ui.label(format!(
                                    "{} / {} geändert · {} → {}",
                                    g.id, t.id, v.revision, t.revision
                                ));
                            }
                        }
                    }
                }
                if ui.button("Diesen Stand wiederherstellen").clicked() {
                    w.projekt = a.clone();
                    for t in w
                        .projekt
                        .gruppen
                        .iter_mut()
                        .flat_map(|g| &mut g.teile)
                        .filter(|t| t.bimwand())
                    {
                        t.wandabgleich.clear();
                        t.lage_bestaetigt = false;
                        t.bohrbild_vollstaendig = false;
                        for s in &mut t.aufspannungen {
                            s.bestaetigt = false;
                        }
                    }
                }
            }
        } else if self.tab == 3 {
            self.austausch(ui, w, p)
        } else {
            ui.add_enabled_ui(!self.abgleich_offen, |ui| self.ausgabe(ui, w, p));
        }
        if alt != w.projekt {
            self.vor_revision = None;
            self.import = None;
        }
        if alt.gruppen != w.projekt.gruppen {
            w.projekt.nachweis.clear();
            w.projekt.pruefer.clear();
        }
        if alt != w.projekt || request != w.auftrag {
            if text == w.text {
                w.text.clear()
            }
            self.bestaetigt = None;
        }
        if alt != w.projekt || request != w.auftrag || text != w.text {
            w.rueckgabe = None;
        }
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
    }
    fn austausch(&mut self, ui: &mut Ui, w: &mut Werk, p: &Plan) {
        band(ui, "Fachdaten · JSON");
        pfad(
            ui,
            &mut self.pfad,
            "Quelldatei oder neuer Ausgabepfad",
            false,
        );
        #[cfg(windows)]
        if ui.button("Neues JSON-Ziel wählen").clicked() {
            if let Some(p) = rfd::FileDialog::new()
                .add_filter("JSON", &["json"])
                .save_file()
            {
                self.pfad = p.display().to_string()
            }
        }
        let path = PathBuf::from(self.pfad.trim());
        if let Some(g) = w.projekt.gruppen.get(self.gruppe) {
            if ui
                .button(format!("Baugruppe {} als JSON speichern", g.id))
                .clicked()
            {
                self.meldung = meldung(schreiben(
                    &path,
                    "json",
                    &serde_json::to_vec_pretty(
                        &serde_json::json!({"format":"timber.group/1","quelle":p.bezug,"gruppe":g}),
                    )
                    .unwrap(),
                ));
            }
        }
        if ui.button("Baugruppe ergänzen oder aktualisieren").clicked() {
            self.vor_revision = None;
            self.import = None;
            let result = daten(&path)
                .and_then(|b| {
                    serde_json::from_slice::<serde_json::Value>(&b).map_err(|e| e.to_string())
                })
                .and_then(|v| {
                    if v["format"] != "timber.group/1" || v["quelle"]["beispiel"] != false {
                        return Err("Keine reale timber.group/1-Baugruppe.".into());
                    }
                    let g: Gruppe =
                        serde_json::from_value(v["gruppe"].clone()).map_err(|e| e.to_string())?;
                    if g.id.trim().is_empty() || g.revision.trim().is_empty() {
                        return Err("Baugruppenkennung oder Revision fehlt.".into());
                    }
                    if g.teile.iter().any(|t| t.plan_id.is_some())
                        && (v["quelle"] != serde_json::json!(p.bezug)
                            || g.teile
                                .iter()
                                .filter_map(|t| t.plan_id.as_ref())
                                .any(|id| p.index(id).is_none()))
                    {
                        return Err("Fremde oder veraltete PLAN-Verweise.".into());
                    }
                    let mut a = w.projekt.clone();
                    if let Some(alt) = a.gruppen.iter_mut().find(|x| x.id == g.id) {
                        if alt.revision == g.revision {
                            return Err("Für eine Korrektur neue Gruppenrevision angeben.".into());
                        }
                        *alt = g;
                    } else {
                        a.gruppen.push(g)
                    }
                    if !a.begrenzt() {
                        return Err("Zu große Baugruppe.".into());
                    }
                    Ok(a)
                });
            match result {
                Ok(a) => {
                    self.import = Some(a);
                    self.meldung.clear()
                }
                Err(e) => self.meldung = e,
            }
        }
        if ui.button("Projektdatei als Vorschau lesen").clicked() {
            self.vor_revision = None;
            self.import = None;
            match daten(&path).and_then(|b|serde_json::from_slice::<Projekt>(&b).map_err(|e|e.to_string())){
 Ok(a) if a.begrenzt() && a.gruppen.iter().flat_map(|x|&x.teile).all(|t|t.plan_id.is_none())=>{self.import=Some(a);self.meldung.clear();}
 Ok(_)=>self.meldung="Umfang oder PLAN-Verweise ungültig. Freie Fachdaten ohne PLAN-Kennungen importieren.".into(),
 Err(e)=>self.meldung=e}
        }
        if ui
            .button("Einzelteil als Revisionsvorschau lesen")
            .clicked()
        {
            self.vor_revision = None;
            self.import = None;
            let result = daten(&path)
                .and_then(|b| serde_json::from_slice::<Teil>(&b).map_err(|e| e.to_string()))
                .and_then(|mut t| {
                    let mut a = w.projekt.clone();
                    let g = a
                        .gruppen
                        .get_mut(self.gruppe)
                        .ok_or("Erst die Baugruppe auswählen.")?;
                    if g.teile.iter().filter(|x| x.id == t.id).count() != 1 {
                        return Err("Teil nicht eindeutig in der aktuellen Gruppe.".into());
                    }
                    let alt = g.teile.iter_mut().find(|x| x.id == t.id).unwrap();
                    if alt.plan_id != t.plan_id
                        || t.revision.trim().is_empty()
                        || t.revision == alt.revision
                    {
                        return Err("Gleicher Objektbezug und neue Revision erforderlich.".into());
                    }
                    t.bohrbild_vollstaendig = false;
                    t.wandabgleich.clear();
                    *alt = t;
                    if !a.begrenzt() {
                        return Err("Zu viele Bearbeitungen.".into());
                    }
                    Ok(a)
                });
            match result {
                Ok(a) => {
                    self.import = Some(a);
                    self.meldung.clear()
                }
                Err(e) => self.meldung = e,
            }
        }
        if let Some(g) = w.projekt.gruppen.get(self.gruppe) {
            ui.collapsing("Teil für Korrektur ausgeben", |ui| {
                for t in &g.teile {
                    if ui.button(format!("{} als JSON speichern", t.id)).clicked() {
                        self.meldung = meldung(schreiben(
                            &path,
                            "json",
                            &serde_json::to_vec_pretty(t).unwrap(),
                        ));
                    }
                }
            });
        }
        if let Some(a) = &self.import {
            ui.label(format!(
                "{} · {} Gruppen · {} offene Punkte",
                a.name,
                a.gruppen.len(),
                a.fehler(p).len()
            ));
            let vorher = w.projekt.funde();
            for t in a
                .gruppen
                .iter()
                .flat_map(|g| &g.teile)
                .filter(|t| t.planraum.is_some() && !t.lage_bestaetigt)
            {
                ui.label(txt(format!(
                    "{} · räumliche Zuordnung prüfen · {}",
                    t.id,
                    t.planraum.as_ref().unwrap().beschreibung()
                )));
                if let Some(text) = t.wand_bericht() {
                    ui.label(txt(text));
                }
            }
            for f in a.funde() {
                let status = vorher
                    .iter()
                    .find(|x| x.gruppe == f.gruppe && x.teil == f.teil && x.stift == f.stift)
                    .map_or("Neu", |x| x.status.as_str());
                ui.label(format!(
                    "{}/{}/{} · {} → {}",
                    f.gruppe, f.teil, f.stift, status, f.status
                ));
            }
            if ui
                .button("Vorschau nach Sicherung des Vergleichsstands übernehmen")
                .clicked()
                && self.sichern(w)
            {
                if let Some(v) = self.vor_revision.as_ref() {
                    if w.verlauf.last() != Some(v) {
                        if w.verlauf.len() >= 40 {
                            self.meldung =
                                "Platz für früheren PLAN-Stand im Verlauf schaffen.".into();
                            return;
                        }
                        w.verlauf.push(v.clone());
                    }
                    self.aktuell = w.verlauf.len() - 1;
                }
                self.vor_revision = None;
                w.projekt = self.import.take().unwrap();
                self.tab = 0;
            } else if ui.button("Import abbrechen").clicked() {
                self.vor_revision = None;
                self.import = None
            }
        }
        if p.datei.is_some()
            && ui
                .button("Früheren PLAN-Entwurf zur Neuzuordnung lesen")
                .clicked()
        {
            self.vor_revision = None;
            self.import = None;
            match crate::entwurf::revision(&path, p) {
                Ok((vorher, a)) => {
                    self.vor_revision = Some(vorher);
                    self.import = Some(a);
                    self.meldung =
                        "Früherer Stand · Lagen aller PLAN-Teile erneut bestätigen.".into()
                }
                Err(e) => self.meldung = e,
            }
        }
        if ui.button("Fachdaten als JSON speichern").clicked() {
            self.meldung = meldung(schreiben(
                &path,
                "json",
                &serde_json::to_vec_pretty(&w.projekt).unwrap(),
            ))
        }
        if p.datei.is_some() {
            band(ui, "PLAN · lokaler Entwurfsauftrag");
            if ui.button("Aktiven Auftrag suchen").clicked() {
                self.auswahl = None;
                match auftrag(p) {
                    Ok(r) => self.auswahl = Some(r),
                    Err(e) => self.meldung = e,
                }
            }
            if let Some(r) = &self.auswahl {
                ui.label(format!(
                    "Modell {} · {} · Auswahl {}",
                    r["modelId"], r["revisionId"], r["focus"]
                ));
                if ui
                    .button("Auftrag verknüpfen und Auswahl ergänzen")
                    .clicked()
                {
                    if auftrag(p).as_ref() == Ok(r) {
                        let mut teile = vec![];
                        for id in r["focus"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .filter_map(|v| v.as_str())
                        {
                            if !w
                                .projekt
                                .gruppen
                                .iter()
                                .flat_map(|g| &g.teile)
                                .any(|t| t.plan_id.as_deref() == Some(id))
                            {
                                if let Ok(t) = aus_plan(p, id) {
                                    teile.push(t)
                                }
                            }
                        }
                        if w.projekt.gruppen.is_empty() {
                            w.projekt.gruppen.push(Gruppe::default());
                        }
                        w.projekt.gruppen[self.gruppe].teile.extend(teile);
                        w.auftrag = self.auswahl.take();
                        self.meldung = "Auswahl übernommen. Räumliche Angaben prüfen.".into();
                    } else {
                        self.meldung = "Auftrag geändert.".into()
                    }
                }
            }
            if let Some(r) = &w.auftrag {
                ui.label(format!(
                    "Gebunden · {} / {} / {}",
                    r["modelId"], r["revisionId"], r["operationId"]
                ));
                if ui.button("Verknüpfung lösen").clicked() {
                    w.auftrag = None;
                }
            }
        }
        band(ui, "Prüftext und Rückfrage");
        if ui.button("Aus Befunden erstellen").clicked() {
            w.text = w.projekt.bericht(p);
        }
        ui.add(
            TextEdit::multiline(&mut w.text)
                .desired_rows(5)
                .desired_width(f32::INFINITY),
        );
        if w.auftrag.is_some() && !self.abgleich_offen {
            if ui.button("Rückgabe zur Prüfung vorbereiten").clicked() {
                match rueckgabe(w, p) {
                    Ok(v) => w.rueckgabe = Some(v),
                    Err(e) => self.meldung = e,
                }
            }
            if let Some(v) = &w.rueckgabe {
                ui.collapsing("timber.check ansehen", |ui| {
                    ui.monospace(serde_json::to_string_pretty(v).unwrap());
                });
                if ui
                    .button("PLAN-Entwurf als neue JSON-Datei speichern")
                    .clicked()
                {
                    self.meldung = meldung(export(w, p, &path));
                }
                if ui.button("Lokale Rückgabe zurücknehmen").clicked() {
                    w.rueckgabe = None;
                }
            }
        }
    }
    fn ausgabe(&mut self, ui: &mut Ui, w: &mut Werk, p: &Plan) {
        let m = &w.projekt;
        let e = m.sperren(p);
        band(ui, "Arbeitsfolge und Aufspannungen");
        for f in m.werkzeugpruefung() {
            ui.colored_label(if f.offen.is_empty() { GUT } else { RED }, f.text());
        }
        band(ui, "Stückliste und Bearbeitungen");
        for g in &m.gruppen {
            ui.label(bold(format!("{} · {}", g.id, g.revision), 14.));
            for t in &g.teile {
                if let Some(text) = t.wand_bericht() {
                    ui.label(txt(text));
                }
                if m.menge_offen(t) {
                    ui.colored_label(
                        WARNUNG,
                        format!("{} · Menge offen, PLAN-Bezug klären", t.id),
                    );
                    continue;
                }
                ui.label(format!(
                    "1 × {} · {} · {} · {:?} mm · {} Bohrungen",
                    t.id,
                    t.revision,
                    t.material,
                    t.mass,
                    t.bohrungen.len()
                ));
                ui.label(txt(format!(
                    "{} Profilpunkte · {} Abträge · {} Sackbohrungen",
                    t.profil().len(),
                    t.form.abtrag.len(),
                    t.bohrungen.iter().filter(|b| b.sack).count()
                )));
            }
            for s in &g.stifte {
                ui.label(format!(
                    "1 × {} · {} · {} · Ø {} × {} mm",
                    s.id, s.revision, s.typ, s.achse.durchmesser, s.achse.laenge
                ));
            }
        }
        pfad(
            ui,
            &mut self.pfad,
            "Neuer Dateiname · .csv, .html oder .json",
            true,
        );
        let path = Path::new(self.pfad.trim());
        if ui.button("Prüfliste als CSV speichern").clicked() {
            self.meldung = meldung(schreiben(
                path,
                "csv",
                csv(m, "Entwurf · gesperrt").as_bytes(),
            ))
        }
        if ui.button("Druckbericht mit Bohrbild speichern").clicked() {
            self.meldung = meldung(schreiben(
                path,
                "html",
                crate::bericht::bericht(w, p).as_bytes(),
            ));
        }
        if ui.button("Prüfbericht mit Rückfrage speichern").clicked() {
            self.meldung=meldung(schreiben(path,"json",&serde_json::to_vec_pretty(&serde_json::json!({"status":"Entwurf","quelle":p.bezug,"projekt":m,"werkzeugpruefung":m.werkzeugpruefung(),"befunde":m.funde(),"offen":e,"rueckfrage":w.text,"einheit":"mm"})).unwrap()))
        }
        band(ui, "Werkstattfreigabe");
        if !e.is_empty() {
            for x in &e {
                ui.colored_label(WARNUNG, x);
            }
            return;
        }
        let m = &mut w.projekt;
        feld(ui, "Nachweisreferenzen", &mut m.nachweis);
        feld(ui, "Prüfperson", &mut m.pruefer);
        ui.label(txt(format!("Für die Freigabe den unveränderten Prüfstand durch die berechtigte Stelle signieren lassen. Öffentlicher Projektschlüssel unter {}",key(p))));
        if ui.button("Prüfstand zur Signatur speichern").clicked() {
            self.meldung = meldung(pruefpaket(w, p).and_then(|b| schreiben(path, "json", &b)))
        }
        pfad(ui, &mut self.sig, "Separate Signatur", false);
        let id = hash(&w.projekt);
        let mut ok = self.bestaetigt.as_ref() == Some(&id);
        if ui
            .checkbox(&mut ok, "Nachweise und bezeichneten Stand geprüft")
            .changed()
        {
            self.bestaetigt = ok.then_some(id)
        }
        if ui
            .add_enabled(
                ok,
                Button::new("Signatur prüfen und JSON oder CSV ausgeben"),
            )
            .clicked()
        {
            match freigabe(w, p, Path::new(&self.sig), path) {
                Ok(id) => {
                    if !w.ausgaben.contains(&id) {
                        w.ausgaben.push(id);
                    }
                    self.bestaetigt = None;
                    self.meldung =
                        "Signatur bestätigt. Ausgabe gespeichert und wieder eingelesen.".into()
                }
                Err(e) => self.meldung = e,
            }
        }
        for a in &w.ausgaben {
            ui.label(txt(format!("Ausgabevermerk · {a}")));
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    pub(crate) fn klickfolge(p: &Plan, stand: &mut crate::entwurf::Stand, aktionen: &[&str]) {
        let ctx = Context::default();
        crate::design::style(&ctx);
        let mut editor = Editor::default();
        let mut zeit = 0.;
        {
            let mut frame = |events: Vec<Event>| {
                zeit += 0.4;
                ctx.run(
                    RawInput {
                        time: Some(zeit),
                        screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280., 1800.))),
                        events,
                        ..Default::default()
                    },
                    |c| {
                        CentralPanel::default()
                            .show(c, |ui| editor.ui(ui, &mut stand.werk, &p, None));
                    },
                )
            };
            for &name in aktionen {
                frame(vec![]);
                let out = frame(vec![]);
                let pos = out
                    .shapes
                    .iter()
                    .find_map(|s| {
                        if let eframe::egui::Shape::Text(t) = &s.shape {
                            t.galley
                                .text()
                                .starts_with(name)
                                .then(|| t.pos + vec2(5., 6.))
                        } else {
                            None
                        }
                    })
                    .unwrap_or_else(|| panic!("Bedienelement fehlt · {name}"));
                for pressed in [true, false] {
                    frame(vec![
                        Event::PointerMoved(pos),
                        Event::PointerButton {
                            pos,
                            button: PointerButton::Primary,
                            pressed,
                            modifiers: Modifiers::NONE,
                        },
                    ]);
                }
            }
        }
    }
    #[test]
    fn ruestplan_im_editor() {
        let p = Plan::neu();
        let mut stand = crate::entwurf::Stand::neu(&p);
        klickfolge(
            &p,
            &mut stand,
            &[
                "Neue Baugruppe",
                "Teil hinzufügen",
                "Teil 1",
                "Aufspannungen und Maschinenlage",
                "Aufspannung ergänzen",
                "Spannzone ergänzen",
            ],
        );
        assert_eq!(
            stand.werk.projekt.gruppen[0].teile[0].aufspannungen[0]
                .zonen
                .len(),
            1
        );
        let path = std::env::temp_dir().join(format!("{}-editor.json", p.bezug.projekt_id));
        crate::entwurf::speichern(&path, &p, &stand).unwrap();
        let p2 = crate::entwurf::eigen(&path).unwrap().unwrap();
        assert_eq!(crate::entwurf::lesen(&path, &p2).unwrap(), stand);
        std::fs::remove_file(path).unwrap();
    }
}
