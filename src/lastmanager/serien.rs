//! Stufenweise Übernahme. Geometrie, Wichten und Nutzungszuordnung werden
//! getrennt belegt. Nur freie Felder ändern sich nach einer Vorschau.
use super::{
    feld::{toleranz, Gebiet, Platte},
    *,
};
use eframe::egui::{self, Ui};

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Vorgaben {
    pub(super) raumweise: bool,
    schichten: BTreeMap<String, Stoff>,
    regeln: Vec<Regel>,
    fall_g: String,
    beleg: String,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Stoff {
    wichte: f64,
    quelle: String,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Regel {
    geschoss: String,
    nutzung: String,
    klasse: String,
    aufbau: String,
    stellung: String,
}

fn empfaenger(p: &Plan, s: &System, u: &Planraum, r: &Raum) -> R<BTreeSet<String>> {
    if !u.offen.is_empty() {
        return Err(format!("PLAN-Kontur offen · {}", u.offen));
    }
    let gebiet = Gebiet::neu(&r.rand)?;
    let ebene = p.geschosse.get(u.geschoss).ok_or("Höhenbezug fehlt.")?;
    let mut ids = BTreeSet::new();
    let mut teile = Vec::<Gebiet>::new();
    for t in s
        .teile
        .iter()
        .filter(|t| t.geschoss == r.geschoss && t.rolle == Rolle::Tragend && t.flaeche)
    {
        let Ok(pl) = Platte::neu(t) else { continue };
        if pl.rand[0].iter().any(|x| (x[2] - ebene.mitte).abs() > 1e-6) {
            continue;
        }
        let Some((a, _)) = pl.schnitt(&gebiet) else {
            continue;
        };
        if teile
            .iter()
            .any(|q| q.gemeinsam(&a) > toleranz(a.flaeche.min(q.flaeche)))
        {
            return Err("Mehrere Platten in gleicher Lage. Empfänger einzeln auswählen.".into());
        }
        ids.insert(t.id.clone());
        teile.push(a);
    }
    if ids.is_empty() {
        return Err("Keine passende horizontale Tragfläche auf der PLAN-Plattenmitte.".into());
    }
    Ok(ids)
}
pub(crate) fn vorbelegen(s: &mut System, p: &Plan) -> R<Vec<String>> {
    let mut b = s.raumlasten.as_deref().cloned().unwrap_or_default();
    if b.land.is_empty() {
        b.land = s
            .norm
            .as_ref()
            .map(|n| n.country.clone())
            .unwrap_or_default();
    }
    let mut meldung = vec![];
    let (vorlagen, offen) = planbezug::vorlagen(p);
    meldung.extend(offen);
    let vorher = (b.aufbauten.len(), b.raeume.len());
    for v in vorlagen {
        if b.aufbauten
            .iter()
            .any(|a| a.plan.as_ref().is_some_and(|q| q.id == v.id))
        {
            if !b.aufbauten.iter().any(|a| a.plan.as_ref() == Some(&v)) {
                meldung.push(format!(
                    "{} · Bisherige Schichten und aktuelle PLAN-Revision prüfen.",
                    v.titel
                ));
            }
            continue;
        }
        if s.lasten
            .iter()
            .any(|l| l.quelle == v.id && l.raum.is_none())
        {
            meldung.push(format!(
                "{} · Bereits vorhandene G-Last der Quelle bleibt erhalten. Kein weiterer Aufbau.",
                v.titel
            ));
            continue;
        }
        if b.aufbauten
            .iter()
            .any(|a| a.name.eq_ignore_ascii_case(&v.titel))
        {
            meldung.push(format!(
                "{} · Name belegt. Bestehende Vorlage unverändert.",
                v.titel
            ));
            continue;
        }
        b.aufbauten.push(v.anlegen());
    }
    for q in &p.raeume {
        if b.raeume
            .iter()
            .any(|u| u.plan.as_ref().is_some_and(|a| a.key == q.key))
        {
            continue;
        }
        let mut r = Raum::aus_plan(p, q, s);
        if b.raeume
            .iter()
            .any(|x| x.nummer == r.nummer && x.geschoss == r.geschoss)
        {
            meldung.push(format!(
                "{} · Nummer belegt. Abgleich einzeln durchführen.",
                r.titel()
            ));
            continue;
        }
        r.traeger = match empfaenger(p, s, q, &r) {
            Ok(ids) => ids,
            Err(m) => {
                meldung.push(format!("{} · {m}", r.titel()));
                BTreeSet::new()
            }
        };
        if !q.offen.is_empty() {
            continue;
        }
        let moeglich = b
            .aufbauten
            .iter()
            .filter(|g| {
                g.plan
                    .as_ref()
                    .is_some_and(|v| v.digest == p.bezug.digest && r.traeger.contains(&v.platte))
            })
            .collect::<Vec<_>>();
        if let [aufbau] = moeglich.as_slice() {
            r.aufbau = aufbau.name.clone();
        }
        if r.traeger.len() > 1 {
            meldung.push(format!(
                "{} · {} getrennte Empfänger. Flächenabgrenzung und Aufbau prüfen.",
                r.titel(),
                r.traeger.len()
            ))
        }
        b.raeume.push(r);
    }
    if b.aufbauten.len() > 256 || b.raeume.len() > 1024 {
        return Err("Projekt überschreitet die Kapazität des Raumlastbuchs.".into());
    }
    if vorher != (b.aufbauten.len(), b.raeume.len()) {
        meldung.insert(0,format!("{} zusätzliche Räume und {} PLAN-Aufbauten. Wichten, Nutzung und Lastbilanz im Lastmanager vervollständigen.",b.raeume.len()-vorher.1,b.aufbauten.len()-vorher.0));
        s.raumlasten = Some(Box::new(b));
        s.bestaetigt.clear();
    } else {
        meldung.insert(0, "Keine zusätzlichen PLAN-Räume oder Aufbauten.".into());
    }
    Ok(meldung)
}

impl Vorgaben {
    fn aus_buch(b: &Buch) -> Self {
        let mut v = b.vorgaben.clone().unwrap_or_else(|| Self {
            fall_g: "G".into(),
            raumweise: true,
            ..Default::default()
        });
        for a in b.aufbauten.iter().filter(|v| v.plan.is_some()) {
            for g in &a.lagen {
                if g.direkt.is_none() && !pos(g.wichte) {
                    v.schichten.entry(g.material.clone()).or_default();
                }
            }
        }
        for r in b.raeume.iter().filter(|r| !r.ausgenommen) {
            if r.nutzung.is_empty()
                || v.regeln
                    .iter()
                    .any(|q| q.nutzung == r.nutzung && q.geschoss == r.geschoss)
            {
                continue;
            }
            let klassen = b
                .raeume
                .iter()
                .filter(|u| {
                    u.nutzung == r.nutzung
                        && u.geschoss == r.geschoss
                        && !u.ausgenommen
                        && !u.klasse.is_empty()
                })
                .map(|r| &r.klasse)
                .collect::<BTreeSet<_>>();
            v.regeln.push(Regel {
                geschoss: r.geschoss.clone(),
                nutzung: r.nutzung.clone(),
                klasse: if klassen.len() == 1 {
                    klassen.first().unwrap().to_string()
                } else {
                    String::new()
                },
                ..Default::default()
            })
        }
        v
    }
    fn ergaenzen(&self, s: &System, b: &Buch, p: &Plan) -> R<(Buch, Vec<String>)> {
        let mut neu = b.clone();
        let mut info = vec![];
        let bekannte = |kl: &str| b.klassen.iter().find(|q| q.name == kl);
        for a in &mut neu.aufbauten {
            let Some(v) = &a.plan else { continue };
            if v.digest != p.bezug.digest || v.revision != p.bezug.revision {
                return Err(format!(
                    "{} · Aufbau zuerst mit der neuen Revision abgleichen.",
                    a.name
                ));
            }
            if a.fall.is_empty() && name(&self.fall_g) {
                a.fall = self.fall_g.clone();
                info.push(format!("{} · Basisfall {}", a.name, a.fall));
            }
            if a.beleg.is_empty() && beleg(&self.beleg) {
                a.beleg = self.beleg.clone();
                info.push(format!("{} · Beleg {}", a.name, a.beleg));
            }
            for l in &mut a.lagen {
                if l.direkt.is_some() || l.wichte != 0. || !l.beleg.is_empty() {
                    continue;
                }
                if let Some(stoff) = self
                    .schichten
                    .get(&l.material)
                    .filter(|v| pos(v.wichte) && beleg(&v.quelle))
                {
                    l.wichte = stoff.wichte;
                    l.beleg = stoff.quelle.clone();
                    info.push(format!(
                        "{} · {} · {:.2} mm × {:.3} kN/m³ → {:.4} kN/m²",
                        a.name,
                        l.material,
                        l.dicke_mm,
                        l.wichte,
                        l.dicke_mm * l.wichte / 1000.
                    ));
                }
            }
        }
        for r in neu.raeume.iter_mut().filter(|r| !r.ausgenommen) {
            if let Some(o) = &r.plan {
                r.pruefe_quelle(p)?;
                if r.traeger.is_empty() {
                    let u = p
                        .raeume
                        .iter()
                        .find(|q| q.key == o.key)
                        .ok_or("Raum fehlt in PLAN.")?;
                    match empfaenger(p, s, u, r) {
                        Ok(ids) => {
                            info.push(format!("{} · {} Empfänger", r.titel(), ids.len()));
                            r.traeger = ids
                        }
                        Err(e) => info.push(format!("{} · {e}", r.titel())),
                    }
                }
            }
            if r.nutzung.is_empty() {
                continue;
            }
            let regeln = self
                .regeln
                .iter()
                .filter(|q| q.nutzung == r.nutzung && q.geschoss == r.geschoss)
                .collect::<Vec<_>>();
            if regeln.len() > 1 {
                return Err(format!("{} · doppelte Nutzungsregel.", r.titel()));
            }
            let Some(g) = regeln.first() else { continue };
            if r.klasse.is_empty() && !g.klasse.is_empty() {
                let k =
                    bekannte(&g.klasse).ok_or_else(|| format!("{} · Klasse fehlt.", g.klasse))?;
                let q = k.pruefen(&b.land)?;
                r.klasse = g.klasse.clone();
                if r.stellung.is_empty() {
                    r.stellung = g.stellung.clone();
                }
                info.push(format!(
                    "{} · {} · {:.3} kN/m² · {}",
                    r.titel(),
                    k.kategorie,
                    q,
                    if r.stellung.is_empty() {
                        &k.fall
                    } else {
                        &r.stellung
                    }
                ));
            }
            if r.aufbau.is_empty() && !g.aufbau.is_empty() {
                let a = neu
                    .aufbauten
                    .iter()
                    .find(|x| x.name == g.aufbau)
                    .ok_or("Aufbau der Raumgruppe fehlt.")?;
                a.berechnen()?;
                r.aufbau = g.aufbau.clone();
                info.push(format!("{} · Aufbau {}", r.titel(), r.aufbau));
            }
        }
        neu.vorgaben = Some(self.clone());
        if &neu == b {
            return Err(
                "Keine freien, eindeutigen Felder. Bereits belegte Einträge bleiben unverändert."
                    .into(),
            );
        }
        if info.is_empty() {
            info.push("Nur die Regeln für spätere Übernahmen ändern sich.".into());
        }
        Ok((neu, info))
    }
}

#[derive(Default)]
pub(super) struct Sicht {
    entwurf: Option<(String, R<(Buch, Vec<String>)>)>,
    letzte: Option<(String, Option<Box<Buch>>)>,
    muster: Muster,
    reihe: Option<(String, R<Stellungen>)>,
    rasterstand: String,
    raster_alt: Option<(String, usize, usize)>,
    faktoren: Option<(String, R<(crate::norm::Ansatz, Vec<String>)>)>,
    text: String,
}
use super::sicht::{aussuchen, belegfeld, text, warnung, zahl};
impl Sicht {
    pub(super) fn zeigen(&mut self, ui: &mut Ui, s: &mut System, p: &Plan) {
        ui.collapsing("Räume und Schichten gemeinsam vorbereiten",|ui|{
            ui.label("Die Vorschau lässt eigene Ansätze bestehen. Erst in der Lastbilanz werden aus dem Lastbuch wirksame Lasten.");
            if ui.button("Fehlende PLAN-Räume und Aufbauten suchen").clicked(){
                self.text.clear();
                let mut neu=s.clone();
                let v=vorbelegen(&mut neu,p).and_then(|m|{
                    if neu.raumlasten==s.raumlasten{return Err(m.join("\n"))}
                    let b=neu.raumlasten.ok_or("Keine eindeutigen PLAN-Angaben.")?;
                    let mut msg=m;
                    let bisher=s.raumlasten.as_deref();
                    for a in b.aufbauten.iter().skip(bisher.map_or(0,|v|v.aufbauten.len())){
                        if let Some(q)=&a.plan{msg.push(format!("{} · {} · {}",a.name,q.beschreibung(),q.id));}
                    }
                    for r in b.raeume.iter().skip(bisher.map_or(0,|v|v.raeume.len())){
                        msg.push(format!("{} · {} · Aufbau {} · {}",r.titel(),r.nutzung,wenn(&r.aufbau),if r.traeger.is_empty(){"Empfänger offen".to_owned()}else{r.traeger.iter().cloned().collect::<Vec<_>>().join(", ")}));
                    }
                    Ok((*b,msg))
                });
                self.entwurf=Some((s.stand(p),v));
            }
            if let Some(b)=s.raumlasten.as_mut(){
                if ui.button("Regeln aus vorhandenen Nutzungen und Materialien vorbereiten").clicked(){
                    let v=Vorgaben::aus_buch(b);
                    if b.vorgaben.as_ref()!=Some(&v){s.bestaetigt.clear();}
                    b.vorgaben=Some(v);
                }
                if let Some(v)=b.vorgaben.as_mut(){
                    ui.small("Geschoss und Nutzung müssen genau übereinstimmen. Änderungen an den Regeln wirken nur auf freie Felder.");
                    ui.checkbox(&mut v.raumweise,"Für jeden fehlenden Aufbau und jede fehlende Klasse einen Raumbeleg verlangen");
                    if !v.schichten.is_empty(){
                        ui.strong("G aus PLAN-Schichten");
                        text(ui,"Basisfall G",&mut v.fall_g);
                        belegfeld(ui,"Projektbeleg für Aufbauten",&mut v.beleg);
                        for (name,g) in &mut v.schichten{
                            ui.push_id(name,|ui|{
                                zahl(ui,name,&mut g.wichte,"kN/m³");
                                belegfeld(ui,"Produkt oder Gutachten mit Fundstelle",&mut g.quelle);
                            });
                        }
                    }
                    ui.collapsing(format!("{} Raumgruppen",v.regeln.len()),|ui|{
                        for (i,u) in v.regeln.iter_mut().enumerate(){
                            ui.push_id(i,|ui|{
                                let r=b.raeume.iter().filter(|r|!r.ausgenommen&&u.geschoss==r.geschoss&&u.nutzung==r.nutzung).collect::<Vec<_>>();
                                ui.label(format!("{} · {} · {} Räume",u.geschoss,u.nutzung,r.len()));
                                ui.small(r.iter().map(|u|u.nummer.as_str()).collect::<Vec<_>>().join(" · "));
                                aussuchen(ui,"Nutzung",&mut u.klasse,b.klassen.iter().map(|k|k.name.as_str()),"offen");
                                text(ui,"Abweichende Stellung für neue Zuordnungen",&mut u.stellung);
                                aussuchen(ui,"Aufbau",&mut u.aufbau,b.aufbauten.iter().map(|k|k.name.as_str()),"offen");
                                ui.separator();
                            });
                        }
                    });
                    if ui.button("Ergänzungen für freie Felder prüfen").clicked(){
                        self.text.clear();
                        let b=s.raumlasten.as_ref().unwrap();
                        self.entwurf=Some((s.stand(p),b.vorgaben.as_ref().unwrap().ergaenzen(s,b,p)));
                    }
                }
            }
            let mut weg=false;
            if let Some((stand,v))=&self.entwurf{
                ui.separator();
                ui.strong("Vorschau der Änderungen");
                if *stand!=s.stand(p){warnung(ui,"Eingaben geändert. Bitte neu vorbereiten.");}
                else{match v{
                    Err(e)=>warnung(ui,e),
                    Ok((b,m))=>{
                        zeilen(ui,m);
                        if ui.button("Ins Lastbuch übernehmen").clicked(){
                            match p.aktuell(){
                                Err(e)=>self.text=e,
                                Ok(_)=>{
                                    let alt=s.raumlasten.replace(Box::new(b.clone()));
                                    s.bestaetigt.clear();
                                    self.letzte=Some((s.stand(p),alt));
                                    self.text="Lastbuch ergänzt. Quellen, Aufbau, Nutzung und Lastbilanz prüfen.".into();
                                    weg=true
                                }
                            }
                        }
                    }
                }}
                weg|=ui.small_button("Vorschau schließen").clicked();
            }
            if weg{self.entwurf=None;}
            if self.letzte.as_ref().is_some_and(|(k,_)|*k==s.stand(p))&&ui.button("Letzte Ergänzung zurücknehmen").clicked(){
                s.raumlasten=self.letzte.take().unwrap().1;
                self.entwurf=None;
                s.bestaetigt.clear();
                self.text="Vorheriges Lastbuch wiederhergestellt.".into();
            }
            if !self.text.is_empty(){ui.label(&self.text);}
        });
    }
}
fn wenn(s: &str) -> &str {
    if s.is_empty() {
        "offen"
    } else {
        s
    }
}
fn zeilen(ui: &mut Ui, m: &[String]) {
    egui::ScrollArea::vertical()
        .id_salt("zuweisungen")
        .max_height(240.)
        .show(ui, |ui| {
            for q in m {
                ui.label(q);
            }
        });
}

#[derive(Default, Debug, Clone, Serialize)]
struct Muster {
    start: XY,
    abstand: XY,
    winkel: f64,
    anzahl: [usize; 2],
    fuss: XY,
    prefix: String,
    quelle: String,
}
struct Stellungen {
    zulaessig: Vec<Extra>,
    hinweise: Vec<String>,
}
impl Muster {
    fn berechnen(&self, b: &Buch, s: &System, i: usize, p: &Plan) -> R<Stellungen> {
        let r = b.raeume.get(i).ok_or("Raum fehlt.")?;
        r.pruefe_quelle(p)?;
        if r.ausgenommen || r.traeger.is_empty() {
            return Err("Aktiven Raum mit Lastempfänger wählen.".into());
        }
        let mut passende = b
            .klassen
            .iter()
            .filter(|k| k.name == r.klasse && !r.klasse.is_empty());
        let k = passende
            .next()
            .filter(|_| passende.next().is_none())
            .ok_or("Raumklasse eindeutig zuweisen.")?;
        k.pruefen(&b.land)?;
        let q = k
            .einzelkn
            .ok_or("Für die Nutzung ist keine Qk-Einzellast hinterlegt.")?;
        if !beleg(&self.quelle) || !name(&self.prefix) || self.prefix.len() > 100 {
            return Err("Kurzen Fallnamen und Beleg für das Lastbild ergänzen.".into());
        }
        if b.land == "DE"
            && !k.tabelle.is_empty()
            && self.fuss.iter().any(|a| (*a - 0.05).abs() > 1e-8)
        {
            return Err("DE-Raumkatalog · Aufstand 0,05 × 0,05 m erforderlich.".into());
        }
        let [nx, ny] = self.anzahl;
        if !(1..=64).contains(&nx)
            || !(1..=64).contains(&ny)
            || nx * ny > 64
            || self
                .abstand
                .iter()
                .zip(self.anzahl)
                .any(|(d, n)| n > 1 && !pos(*d))
        {
            return Err(
                "1 bis 64 Positionen und positive Schritte in benutzten Richtungen vorgeben."
                    .into(),
            );
        }
        let raum = Gebiet::neu(&r.rand)?;
        let platten = r
            .traeger
            .iter()
            .map(|id| {
                let t = s
                    .teile
                    .iter()
                    .find(|t| t.id == *id)
                    .ok_or("Empfänger fehlt.")?;
                Ok((id, Platte::neu(t)?))
            })
            .collect::<R<Vec<_>>>()?;
        let (sn, c) = self.winkel.to_radians().sin_cos();
        let mut ergebnis = Stellungen {
            zulaessig: vec![],
            hinweise: vec![],
        };
        let mut faelle = s.faelle().into_iter().collect::<BTreeSet<_>>();
        faelle.extend(
            b.raeume
                .iter()
                .flat_map(|u| u.ergaenzung.iter().map(|g| g.fall.clone())),
        );
        faelle.extend(b.klassen.iter().map(|v| v.fall.clone()));
        faelle.extend(b.aufbauten.iter().map(|v| v.fall.clone()));
        faelle.extend(
            b.raeume
                .iter()
                .map(|u| u.stellung.clone())
                .filter(|n| !n.is_empty()),
        );
        faelle.remove("");
        for y in 0..ny {
            for x in 0..nx {
                let [u, v] = [x as f64 * self.abstand[0], y as f64 * self.abstand[1]];
                let [px, py] = [
                    self.start[0] + u * c - v * sn,
                    self.start[1] + u * sn + v * c,
                ];
                let key = format!("{}-{:02}", self.prefix, 1 + y * nx + x);
                let e = Extra {
                    name: format!("Qk · {key}"),
                    fall: key.clone(),
                    art: Art::Q,
                    form: Form::Kategorie,
                    quelle: self.quelle.clone(),
                    ort: [px, py],
                    abmessung: self.fuss,
                    winkel: self.winkel,
                    ..Default::default()
                };
                let g = Gebiet::neu(&e.rechteck()?)?;
                let kennung = format!("{key} · ({px:.3}, {py:.3}) m");
                let schnitte = platten
                    .iter()
                    .filter_map(|(id, t)| t.schnitt(&g).map(|(_, a)| (*id, a.flaeche)))
                    .collect::<Vec<_>>();
                let ort = r.ergaenzung.iter().any(|a| {
                    a.form == Form::Kategorie && (a.ort[0] - px).hypot(a.ort[1] - py) < 1e-6
                });
                if (raum.gemeinsam(&g) - g.flaeche).abs() > toleranz(g.flaeche) {
                    ergebnis
                        .hinweise
                        .push(format!("{kennung} · entfällt an der Raumgrenze."));
                } else if schnitte.len() != 1
                    || (schnitte[0].1 - g.flaeche).abs() > toleranz(g.flaeche)
                {
                    ergebnis.hinweise.push(format!(
                        "{kennung} · entfällt an Öffnung, Bauteilgrenze oder Überlappung."
                    ));
                } else if ort {
                    ergebnis
                        .hinweise
                        .push(format!("{kennung} · Qk an dieser Stelle bereits erfasst."));
                } else {
                    if r.ergaenzung.iter().any(|a| a.name == e.name)
                        || !faelle.insert(key.clone())
                        || s.kombinationen.iter().any(|a| a.name == key)
                        || s.norm
                            .as_ref()
                            .is_some_and(|a| a.aktionen.contains_key(&key))
                    {
                        return Err(format!("{key} bereits verwendet. Anderes Kürzel wählen."));
                    }
                    ergebnis
                        .hinweise
                        .push(format!("{kennung} · {q:.3} kN auf {}", schnitte[0].0));
                    ergebnis.zulaessig.push(e);
                }
            }
        }
        if faelle.len() > 64 || r.ergaenzung.len() + ergebnis.zulaessig.len() > 256 {
            return Err(
                "Laststellungen reduzieren. Höchstens 64 Basisfälle und 256 Zusatzlasten je Raum."
                    .into(),
            );
        }
        Ok(ergebnis)
    }
}
impl Sicht {
    pub(super) fn stellungen(&mut self, ui: &mut Ui, b: &mut Buch, s: &System, p: &Plan, i: usize) {
        let Some(r) = b.raeume.get(i).filter(|r| !r.ausgenommen) else {
            return;
        };
        let Some(k) = b
            .klassen
            .iter()
            .find(|k| k.name == r.klasse && k.einzelkn.is_some())
        else {
            return;
        };
        let kontext = hash(&(&p.bezug, i, &r.geschoss, &r.nummer, &r.rand, k));
        if kontext != self.rasterstand {
            let start = std::array::from_fn(|j| {
                r.rand.iter().map(|x| x[j]).sum::<f64>() / (r.rand.len().max(1) as f64)
            });
            self.muster = Muster {
                start,
                anzahl: [1; 2],
                fuss: if b.land == "DE" && !k.tabelle.is_empty() {
                    [0.05; 2]
                } else {
                    [0.; 2]
                },
                prefix: format!("Qk-{:03}", i + 1),
                ..Default::default()
            };
            self.reihe = None;
            self.rasterstand = kontext;
            self.raster_alt = None;
        }
        let titel = r.titel();
        let r = r.clone();
        let k = k.clone();
        ui.collapsing(format!("Qk · Prüfstellungen für {titel}"),|ui|{
            ui.label(format!("{} · Qk {:.3} kN je Stellung",k.kategorie,k.einzelkn.unwrap()));
            ui.small("Klicke in die Skizze, um den ersten Lastmittelpunkt festzulegen. Das Raster prüft nur die gewählten Lagen. Kritische Zwischenlagen und den lokalen Lastabtrag separat beurteilen.");
            let z=&mut self.muster;
            let positionen=||self.reihe.as_ref().and_then(|(a,v)|(*a==hash(&(&self.rasterstand,&*z,&*b,&s.stand(p)))).then_some(v)).and_then(|r|r.as_ref().ok()).map(|g|g.zulaessig.as_slice()).unwrap_or_default();
            if let Some(q)=super::sicht::raum::grundriss(ui,&r,s,p.pfad.is_some(),positionen()){z.start=q}
            for (j,a) in ["x","y"].into_iter().enumerate(){
                ui.push_id(j,|ui|{
                    zahl(ui,&format!("Start {a}"),&mut z.start[j]," m");
                    ui.horizontal_wrapped(|ui|{
                        ui.label(format!("Anzahl {a}"));
                        ui.add(egui::DragValue::new(&mut z.anzahl[j]).range(1..=64));
                        if z.anzahl[j]>1{
                            ui.label("Abstand");
                            ui.add(egui::DragValue::new(&mut z.abstand[j]).speed(0.01).suffix(" m"));
                        }
                    });
                    zahl(ui,&format!("Aufstand {a}"),&mut z.fuss[j]," m");
                });
            }
            zahl(ui,"Winkel von +x nach +y",&mut z.winkel,"°");
            text(ui,"Kürzel der Basisfälle",&mut z.prefix);
            belegfeld(ui,"Quelle und Wahl der Lagen",&mut z.quelle);
            let stand=s.stand(p);
            let key=hash(&(&self.rasterstand,&*z,&*b,&stand));
            if ui.button("Lagen prüfen und anzeigen").clicked(){
                self.reihe=Some((key.clone(),z.berechnen(b,s,i,p)));
            }
            let mut weg=false;
            if let Some((id,v))=&self.reihe{
                if *id!=key{warnung(ui,"Raum, System oder Raster geändert. Lagen neu prüfen.");}
                else{match v{
                    Err(e)=>warnung(ui,e),
                    Ok(x)=>{
                        zeilen(ui,&x.hinweise);
                        if !x.zulaessig.is_empty()&&ui.button(format!("{} getrennte Qk-Stellungen ins Lastbuch",x.zulaessig.len())).clicked(){
                            match p.aktuell(){
                                Err(e)=>warnung(ui,&e),
                                Ok(_)=>{
                                    let alt=b.raeume[i].ergaenzung.len();
                                    b.raeume[i].ergaenzung.extend(x.zulaessig.clone());
                                    self.raster_alt=Some((hash(&(&*b,&stand)),i,alt));
                                    weg=true;
                                }
                            }
                        }
                    }
                }}
                weg|=ui.small_button("Vorschau verwerfen").clicked();
            }
            if weg{self.reihe=None;}
            if let Some((h,j,n))=&self.raster_alt{
                if *j==i&&*h==hash(&(&*b,&stand)){
                    ui.label("Stellungen unter Zusatzlasten einzeln bearbeitbar. Bilanz und Kombinationsfaktoren prüfen.");
                    if ui.button("Stellungen zurücknehmen").clicked(){
                        b.raeume[i].ergaenzung.truncate(*n);
                        self.raster_alt=None;
                        self.reihe=None;
                    }
                }
            }
        });
    }
}
fn faktoren(s: &System, p: &Plan) -> R<(crate::norm::Ansatz, Vec<String>)> {
    let b = s.raumlasten.as_ref().ok_or("Lastbuch fehlt.")?;
    let x = b.pruefen(s, p)?;
    let n = s.norm.as_ref().ok_or("Einwirkungen fehlen.")?;
    let mut neu = n.clone();
    let mut meldung = vec![];
    for (id, f) in x.faelle.iter().filter(|(_, a)| a.lokal) {
        let Some(a) = n.aktionen.get(id) else {
            return Err("Lastbilanz zuerst mit Einwirkungen abgleichen.".into());
        };
        if !a.quelle.is_empty() {
            continue;
        }
        let u = x
            .zeilen
            .iter()
            .find(|l| l.fall == *id)
            .and_then(|l| l.raum.as_ref())
            .and_then(|z| z.index)
            .and_then(|i| b.raeume.get(i))
            .ok_or("Lastbezug fehlt.")?;
        let k = b
            .klassen
            .iter()
            .find(|k| k.name == u.klasse)
            .ok_or("Raumklasse fehlt.")?;
        let von = if u.stellung.is_empty() {
            &k.fall
        } else {
            &u.stellung
        };
        if x.faelle
            .get(von)
            .is_none_or(|v| v.klasse != f.klasse || v.lokal || v.art != Art::Q)
        {
            return Err(format!("{id} · zugehörige Flächenlast fehlt."));
        }
        let q = k.einzelkn.ok_or("Einzellast fehlt.")?;
        let kopie = crate::einwirkung::einzelstellung(n, von, id, q, &f.klasse)
            .map_err(|e| format!("{id} · {e}"))?;
        meldung.push(format!("{} · {id} · {q:.3} kN · Quelle {von} · {} · γSTR {:?} · γEQU {:?} · ψ {:?} · α 1 · Ausschlüsse {}",u.titel(),k.kategorie,kopie.gamma,kopie.equ,kopie.psi.unwrap_or_default(),kopie.ausschluss.iter().cloned().collect::<Vec<_>>().join(", ")));
        neu.aktionen.insert(id.clone(), kopie);
    }
    if meldung.is_empty() {
        return Err("Keine neue Qk-Stellung ohne eigenen Beleg.".into());
    }
    let faelle = neu.bilden(s)?;
    x.fallbildung(&faelle)?;
    meldung.push(format!("{} Kombinationen. Keine gleichzeitigen örtlichen Stellungen oder überlagerte qk auf derselben Platte.",faelle.len()));
    Ok((neu, meldung))
}
impl Sicht {
    pub(super) fn faktoren(&mut self, ui: &mut Ui, s: &mut System, p: &Plan) {
        if s.norm.is_none()
            || !s.raumlasten.as_ref().is_some_and(|b| {
                b.raeume
                    .iter()
                    .any(|r| r.ergaenzung.iter().any(|e| e.form == Form::Kategorie))
            })
        {
            return;
        }
        ui.collapsing("Kombinationsfaktoren für örtliche Qk-Stellungen",|ui|{
            ui.label("Zuerst Lastbilanz und Faktoren der zugehörigen qk-Fälle prüfen. Vorhandene Belege bleiben erhalten. Die Faktoren dürfen nur für dieselbe Nutzung und Bemessungssituation übernommen werden.");
            if ui.button("Faktoren und Ausschlüsse vorbereiten").clicked(){self.faktoren=Some((s.stand(p),faktoren(s,p)))}
            let mut weg=false;
            if let Some((stand,v))=&self.faktoren{
                if *stand!=s.stand(p){warnung(ui,"Stand geändert. Prüfung wiederholen.");}
                else{match v{
                    Err(e)=>warnung(ui,e),
                    Ok((n,m))=>{
                        zeilen(ui,m);
                        if ui.button("Faktoren für diese Stellungen übernehmen").clicked(){
                            match p.aktuell(){
                                Err(e)=>warnung(ui,&e),
                                Ok(_)=>{s.norm=Some(n.clone());s.bestaetigt.clear();weg=true;}
                            }
                        }
                    }
                }}
                weg|=ui.small_button("Verwerfen").clicked();
            }
            if weg{self.faktoren=None;}
        });
    }
}

#[cfg(test)]
pub(super) fn rasterprobe(s: &System, p: &Plan) {
    let mut neu = s.clone();
    let b = neu.raumlasten.as_ref().unwrap();
    let muster = Muster {
        start: [2. + 0.8 * 0.5 - 0.6 * 2., 0.6 * 0.5 + 0.8 * 2.],
        abstand: [1., 0.],
        winkel: 0.6_f64.asin().to_degrees(),
        fuss: [0.05; 2],
        anzahl: [4, 1],
        prefix: "Reihe".into(),
        quelle: "Künstliches Lastbild für die Rechenprobe.".into(),
    };
    let v = muster.berechnen(b, s, 0, p).unwrap();
    assert_eq!(v.zulaessig.len(), 2, "{:?}", v.hinweise);
    assert!(v.hinweise[2].contains("Öffnung") && v.hinweise[3].contains("Raumgrenze"));
    neu.raumlasten.as_mut().unwrap().raeume[0]
        .ergaenzung
        .extend(v.zulaessig);
    let b = neu.raumlasten.as_ref().unwrap();
    assert!(muster
        .berechnen(b, &neu, 0, p)
        .unwrap()
        .zulaessig
        .is_empty());
    let x = b.vorschau(&neu, p).unwrap();
    let bilanz = ableitung::anwenden(&mut neu, p, &x.stand).unwrap();
    let (n, _) = faktoren(&neu, p).unwrap();
    let fe = n.bilden(&neu).unwrap();
    bilanz.fallbildung(&fe).unwrap();
    assert!(fe.iter().all(|f| ["Q", "Qk", "Reihe-01", "Reihe-02"]
        .into_iter()
        .filter(|k| f.factors.get(*k).is_some_and(|&a| a != 0.))
        .count()
        <= 1));
    neu.norm = Some(n);
    let m = neu.netz(p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    for id in ["Reihe-01", "Reihe-02"] {
        let i = m.faelle.iter().position(|v| v == id).unwrap();
        assert!((bilanz.faelle[id].summe_kn - 3.).abs() < 1e-8);
        let kraft = l.faelle[i].lager.iter().map(|f| f[2]).sum::<f64>();
        assert!((kraft - 3.).abs() < 1e-6);
    }
}
#[cfg(test)]
pub(super) fn hausprobe(s: &System, p: &Plan, b: &Buch) {
    let mut neu = s.clone();
    neu.lasten.clear();
    neu.raumlasten = None;
    vorbelegen(&mut neu, p).unwrap();
    let alt = neu.raumlasten.clone();
    vorbelegen(&mut neu, p).unwrap();
    assert_eq!(alt, neu.raumlasten);
    let a = neu.raumlasten.as_mut().unwrap();
    assert_eq!(a.raeume.len(), 16);
    assert_eq!(a.aufbauten.len(), 3);
    for r in &a.raeume {
        assert_eq!(
            r.traeger,
            b.raeume
                .iter()
                .find(|q| q.nummer == r.nummer && q.geschoss == r.geschoss)
                .unwrap()
                .traeger,
            "{}",
            r.titel()
        );
    }
    a.klassen = b.klassen.clone();
    a.raeume[0].klasse = "Schützen".into();
    let mut v = Vorgaben::aus_buch(a);
    v.beleg = "Prüfannahme ohne Freigabe".into();
    for (name, k) in &mut v.schichten {
        k.wichte = if name == "Trittschalldämmung" {
            1.
        } else {
            20.
        };
        k.quelle = v.beleg.clone();
    }
    for g in &mut v.regeln {
        g.klasse = if g.nutzung == "Nebenfläche" {
            "Nebenflächen"
        } else {
            "Aufenthalt"
        }
        .into()
    }
    let (z, _) = v
        .ergaenzen(&neu, neu.raumlasten.as_ref().unwrap(), p)
        .unwrap();
    assert_eq!(z.raeume[0].klasse, "Schützen");
    assert!(z
        .raeume
        .iter()
        .all(|r| !r.klasse.is_empty() || r.nutzung.is_empty()));
    assert!(z
        .aufbauten
        .iter()
        .all(|g| (g.berechnen().unwrap() - 1.535).abs() < 1e-9));
}
