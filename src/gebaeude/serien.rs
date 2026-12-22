//! Aus der gelesenen Revision abgeleitete, fachlich zu ergänzende
//! Zuordnungsvorlage. Kein Überschreiben des Arbeitsblatts oder Einzelmodells.
use super::*;
use eframe::egui::{self, Ui};
mod konzept;
use konzept::Konzept;

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Herleitung {
    stand: String,
    quelle: String,
    annahmen: Vec<String>,
}

fn systemstand(s: &System) -> String {
    hash(&(
        &s.teile,
        &s.arme,
        &s.lager,
        &s.linienlager,
        &s.auflagerflaechen,
        &s.hoehen,
        &s.profile,
    ))
}

impl Eingabe {
    pub(crate) fn bericht(&self, s: &System, p: &Plan) -> serde_json::Value {
        let mut last = BTreeMap::new();
        for l in &s.lasten {
            *last.entry(hash(l)).or_insert(0usize) += 1;
        }
        let aktuell = self.digest == p.bezug.digest;
        let teile = s
            .teile
            .iter()
            .map(|t| (t.id.as_str(), t))
            .collect::<BTreeMap<_, _>>();
        let ids=self.ansaetze.iter().map(|(id,v)|{
            serde_json::json!({"object":id, "assignment":v,
                "geometryCurrent":aktuell && teile.get(id.as_str()).is_some_and(|t|self.bindung.teile.get(id)==Some(&form(t)))})
        }).collect::<Vec<_>>();
        serde_json::json!({"sourceDigest":self.digest,"sourceCurrent":aktuell,
            "assignments":ids,"assignmentsCurrent":aktuell && self.bindung.ansatz==hash(&self.ansaetze),
            "assignedLoadsPresent":self.bindung.lasten.iter().all(|(k,n)| last.get(k).is_some_and(|m|m>=n)),
            "acceptedSystem":self.herleitung,"acceptedSystemCurrent":self.herleitung.as_ref().map(|h|h.quelle==p.bezug.digest&&h.stand==systemstand(s)),
            "method":"PLAN · regelbasierte Tragwerkserkennung. Verbindlich für den Lauf ist das geprüfte Fachmodell."})
    }
}

#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Vorlage {
    je_geschoss: bool,
    gruppen: BTreeMap<String, Gruppe>,
    fuss: Fuss,
    raeume: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    konzept: Option<Konzept>,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Gruppe {
    ids: Vec<String>,
    ansatz: Ansatz,
    gewaehlt: bool,
}
#[derive(Default, Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct Fuss {
    wand: bool,
    stab: bool,
    hoehe: f64,
    fix: [bool; 3],
    feder: [f64; 3],
    beleg: String,
}
pub(super) fn stab(t: &Bauteil) -> Stab {
    Stab {
        hoehe_m: if t.art == "Stütze" { 0. } else { t.hoehe },
        gelenke: [false; 2],
        versatz: t.fach.exzentrizitaet_m.unwrap_or_default(),
    }
}
fn start(t: &Bauteil) -> Ansatz {
    let q = &t.fach;
    let art = match t.art.as_str() {
        "Maß" | "Linie" | "Kreis" if q.rolle != Rolle::Tragend => Art::Ohne,
        "Wand" if q.rolle == Rolle::Nichttragend && Art::Fest.passt(t) => Art::Fest,
        _ if q.rolle != Rolle::Nichttragend && Art::Schale.passt(t) => Art::Schale,
        _ if q.rolle != Rolle::Nichttragend && Art::Stab.passt(t) => Art::Stab,
        _ if Art::Fuellung.passt(t) => Art::Fuellung,
        "Treppe" => Art::Treppe,
        "Bodenaufbau" => Art::Aufbau,
        _ => Art::Einzel,
    };
    let mut a = Ansatz {
        art,
        ..Default::default()
    };
    if art == Art::Ohne {
        a.beleg = "PLAN-Zeichenhilfe ohne eigenen physischen Körper.".into();
    }
    if matches!(art, Art::Schale | Art::Stab | Art::Fest) {
        a.material = q.material.clone().unwrap_or_default();
        a.e_gpa = q.e_gpa.unwrap_or_default();
        a.nu = q.nu.unwrap_or_default();
        a.wichte = q.wichte.unwrap_or_default();
        if art == Art::Stab {
            a.stab = Some(stab(t));
        }
    }
    a
}
fn schluessel(t: &Bauteil, geschoss: bool) -> String {
    let q = &t.fach;
    hash(&(
        geschoss.then_some(t.geschoss),
        &t.art,
        t.dicke,
        q.rolle,
        &q.material,
        q.nu,
        q.wichte,
        q.e_gpa,
        q.exzentrizitaet_m,
        &q.anschluss,
        t.art.as_str() != "Wand" && q.linie.is_some(),
        t.fach.bim.is_some(),
        t.fach.bogen.is_some(),
        &q.annahmen,
        start(t),
    ))
}
fn vorlage(p: &Plan, s: &System, blatt: &Eingabe, je_geschoss: bool) -> Vorlage {
    let mut v = Vorlage {
        je_geschoss,
        ..Default::default()
    };
    let quelle = System::quelle(p);
    let im_modell = s
        .teile
        .iter()
        .map(|t| (t.id.as_str(), t))
        .collect::<BTreeMap<_, _>>();
    for (t, alt) in p.teile.iter().zip(&quelle.teile) {
        let Some(k) = im_modell.get(t.token.as_str()) else {
            continue;
        };
        if blatt.ansaetze.contains_key(&t.token)
            || blatt.bindung.teile.contains_key(&t.token)
            || k.gesperrt
            || form(k) != form(alt)
            || s.profile.contains_key(&k.id)
            || !t.fach.annahmen.is_empty()
            || t.fach.bim.is_some()
            || t.fach.bogen.is_some()
            || t.fach.rolle == Rolle::Ersetzt
            || s.lasten.iter().any(|l| {
                l.quelle == k.id || l.id == k.id && (l.eigengewicht || l.manuelles_gewicht)
            })
        {
            continue;
        }
        let key = schluessel(t, je_geschoss);
        let z = v.gruppen.entry(key.clone()).or_insert_with(|| {
            let u = blatt.serie.as_ref().and_then(|a| a.gruppen.get(&key));
            Gruppe {
                ids: vec![],
                ansatz: u.map_or_else(|| start(t), |r| r.ansatz.clone()),
                gewaehlt: u.is_some_and(|r| r.gewaehlt),
            }
        });
        z.ids.push(t.token.clone());
    }
    if let Some(q) = &blatt.serie {
        v.fuss = q.fuss.clone();
        v.raeume = q.raeume;
        v.konzept = q.konzept.clone();
    }
    v
}
struct Paket {
    bereich: Vorschau,
    ansaetze: BTreeMap<String, Ansatz>,
    meldung: Vec<String>,
    netz: Option<Box<crate::fem::Netz>>,
}
impl Vorlage {
    fn uebertragen(&self, p: &Plan, s: &System, e: &Eingabe) -> R<Paket> {
        p.aktuell()?;
        if self.konzept.as_ref().is_some_and(|k| !k.aktuell()) {
            return Err(
                "Vorgaben geändert. Zuerst die Gruppen und Regelvorschläge aktualisieren.".into(),
            );
        }
        let neu = vorlage(p, s, e, self.je_geschoss);
        let mut b = e.clone();
        let mut meldung = vec![];
        let mut ids = BTreeSet::new();
        for (k, g) in &self.gruppen {
            if !g.gewaehlt || g.ansatz.art == Art::Einzel {
                continue;
            }
            if neu.gruppen.get(k).is_none_or(|a| a.ids != g.ids) {
                return Err("Gruppe oder Zuordnung hat sich geändert. Gruppen aktualisieren, Einzeländerungen bleiben erhalten.".into());
            }
            for id in &g.ids {
                let t = p
                    .index(id)
                    .and_then(|j| p.teile.get(j))
                    .ok_or("PLAN-Bezug fehlt.")?;
                if !ids.insert(id.clone()) || b.ansaetze.contains_key(id) {
                    return Err(format!("{id} · Mehrfache Gruppenzuordnung."));
                }
                g.ansatz.pruefen(t).map_err(|x| format!("{id} · {x}"))?;
                b.ansaetze.insert(id.clone(), g.ansatz.clone());
            }
        }
        let mut bereich = if ids.is_empty() {
            Vorschau {
                system: s.clone(),
                bindung: e.bindung.clone(),
                lastzahl: 0,
                summe: BTreeMap::new(),
                frei: s
                    .teile
                    .iter()
                    .filter(|v| v.rolle == Rolle::Offen || !v.offen.is_empty())
                    .count(),
            }
        } else {
            if (!e.ansaetze.is_empty() || !e.bindung.teile.is_empty())
                && e.bindung.ansatz != hash(&e.ansaetze)
            {
                return Err("Geänderte Einzelzuordnungen im Arbeitsblatt zuerst separat prüfen und übernehmen.".into());
            }
            b.vorbereiten(p, s)?
        };
        let v = &mut bereich.system;
        meldung.push(format!(
            "{} neue Zuordnungen · {} Lastzeilen des Arbeitsblatts insgesamt.",
            ids.len(),
            bereich.lastzahl
        ));
        meldung.extend(self.fuss.lager(v)?);
        if let Some(k) = &self.konzept {
            meldung.extend(k.verbinden(p, v)?);
        }
        if self.raeume {
            meldung.extend(crate::lastmanager::vorbelegen(v, p)?);
        }
        if *v == *s {
            return Err("Keine neue Zuordnung. Gruppen auswählen oder einen neuen Raum- bzw. Lageransatz wählen.".into());
        }
        v.bestaetigt.clear();
        let netz = match v.netz(p) {
            Ok(m) => {
                meldung.push(format!("Vorschau des gemeinsamen Netzes · {} Knoten, {} Stabelemente, {} Schalenelemente. Die Stabilität ist erst im Lauf prüfbar.",m.punkte.len(),m.staebe.len(),m.schalen.len()));
                Some(Box::new(m))
            }
            Err(x) => {
                meldung.push(format!("Bis zur Klärung kein Gebäudelauf · {x}"));
                None
            }
        };
        Ok(Paket {
            netz,
            bereich,
            ansaetze: b.ansaetze,
            meldung,
        })
    }
}
impl Fuss {
    fn lager(&self, s: &mut System) -> R<Vec<String>> {
        if !self.wand && !self.stab {
            return Ok(vec![]);
        }
        if self.beleg.trim().len() < 8
            || !self.hoehe.is_finite()
            || !(0..3).any(|j| self.fix[j] || self.feder[j] > 0.)
            || (0..3).any(|j| {
                !self.feder[j].is_finite()
                    || self.feder[j] < 0.
                    || self.fix[j] && self.feder[j] != 0.
            })
        {
            return Err("Lagerkonzept · Höhe und Beleg angeben. Je Richtung eine positive Feder, fest oder frei auswählen.".into());
        }
        if self.stab && self.wand && self.feder.iter().any(|&v| v > 0.) {
            return Err(
                "Linien- und Punktfedern haben verschiedene Einheiten. Getrennt anlegen.".into(),
            );
        }
        if !s.lager.is_empty()
            || !s.linienlager.is_empty()
            || !s.auflagerflaechen.is_empty()
            || s.teile.iter().any(|q| q.bettung.is_some())
        {
            return Err("Lagerung oder Bettung vorhanden. Auflager nur im Einzelmodell ergänzen, den automatischen Lageransatz abwählen.".into());
        }
        let mut linien = vec![];
        let mut einzel = vec![];
        for t in s
            .teile
            .iter()
            .filter(|t| t.rolle == Rolle::Tragend && !t.gesperrt && t.bogen.is_none())
        {
            let p = t.eckpunkte();
            if p.iter().any(|q| q[2] < self.hoehe - 1e-7)
                || !p.iter().any(|q| q[2] > self.hoehe + 1e-7)
            {
                continue;
            }
            if self.wand && t.flaeche {
                for (&a, &b) in p.iter().zip(p.iter().cycle().skip(1)) {
                    if (a[2] - self.hoehe).abs() < 1e-7 && (b[2] - self.hoehe).abs() < 1e-7 {
                        let lager = crate::linienlager::Linie {
                            name: format!("Fuß {} · {}", linien.len() + 1, t.id),
                            a,
                            b,
                            id: t.id.clone(),
                            fix: self.fix,
                            feder: self.feder,
                            drehung: Default::default(),
                            beleg: self.beleg.clone(),
                        };
                        lager.pruefen(s)?;
                        linien.push(lager)
                    }
                }
            } else if self.stab && !t.flaeche {
                for ort in p.into_iter().filter(|p| (p[2] - self.hoehe).abs() < 1e-7) {
                    if !einzel.contains(&ort) {
                        einzel.push(ort)
                    }
                }
            }
        }
        if linien.is_empty() && einzel.is_empty() {
            return Err("Keine geraden Fußkanten bzw. Stabenden auf der Auflagerhöhe.".into());
        }
        for ort in einzel {
            if linien
                .iter()
                .any(|l| crate::polygon::parameter(l.a, l.b, ort).is_some())
            {
                return Err(
                    "Punktlager fällt auf neues Linienlager. Anschlüsse einzeln klären.".into(),
                );
            }
            let mut l = crate::system::Lager {
                ort,
                ..Default::default()
            };
            l.fix[..3].copy_from_slice(&self.fix);
            l.feder[..3].copy_from_slice(&self.feder);
            s.lager.push(l);
        }
        s.linienlager = linien;
        let info=format!("Lagerkonzept auf z = {:.4} m · {} Fußkanten, {} Einzelpunkte · Translationen {:?}, Federn {:?}, Drehungen frei. {}",self.hoehe,s.linienlager.len(),s.lager.len(),self.fix,self.feder,self.beleg);
        s.annahmen.push(' ');
        s.annahmen.push_str(&info);
        Ok(vec![info])
    }
}
#[derive(Default)]
pub(super) struct Sicht {
    geschoss: bool,
    entwurf: Option<(String, R<Paket>)>,
    undo: Option<(String, Eingabe, System)>,
    text: String,
    form: Option<(String, System)>,
    original: bool,
    auf: bool,
    vorrat: konzept::Vorrat,
}

impl Sicht {
    pub(super) fn erkennen(&mut self, p: &Plan, s: &System, e: &mut Eingabe) {
        if p.bezug.digest != e.digest {
            self.text = "Arbeitsblatt zuerst auf den gelesenen PLAN-Stand bringen.".into();
            return;
        }
        self.geschoss = e.serie.as_ref().is_some_and(|v| v.je_geschoss);
        let mut v = vorlage(p, s, e, self.geschoss);
        let info = v.erkennen(p, s);
        self.entwurf = None;
        self.form = None;
        self.original = false;
        self.auf = true;
        let skizze = v.skizze(p, s);
        e.serie = Some(v);
        self.text = info;
        self.form = Some((hash(&(&p.bezug, e, s)), skizze));
    }
    pub(super) fn ansicht<'a>(
        &'a self,
        p: &Plan,
        s: &System,
        e: &Eingabe,
    ) -> Option<(&'a System, Option<&'a crate::fem::Netz>)> {
        if self.original || (self.entwurf.is_none() && self.form.is_none()) {
            return None;
        }
        let id = hash(&(&p.bezug, e, s));
        if let Some((_, Ok(q))) = self.entwurf.as_ref().filter(|(k, _)| k == &id) {
            return Some((&q.bereich.system, q.netz.as_deref()));
        }
        self.form
            .as_ref()
            .filter(|(k, _)| k == &id)
            .map(|(_, v)| (v, None))
    }
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        e: &mut Eingabe,
        s: &mut System,
        wahl: &mut Option<String>,
    ) {
        let auf = std::mem::take(&mut self.auf);
        if self.ansicht_unabhaengig(p, s, e) {
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.original, false, "3D-Vorschlag");
                ui.selectable_value(&mut self.original, true, "Bisheriges Modell");
                if ui.button("Verwerfen").clicked() {
                    self.verwerfen()
                }
            });
        }
        egui::CollapsingHeader::new("Gesamtvorschlag aus PLAN").open(auf.then_some(true)).show(ui,|ui|{
            ui.small("Neue, unbearbeitete Bauteile nach Art, Dicke und PLAN-Eigenschaften zusammenstellen. Jede Gruppe vor Übernahme prüfen. Einzeländerungen, Profilierungen und bereits angesetzte Eigengewichte bleiben geschützt.");
            ui.checkbox(&mut self.geschoss,"Nach Geschoss trennen");
            if ui.button("Gruppen aus PLAN aktualisieren").clicked(){
                e.serie=Some(vorlage(p,s,e,self.geschoss));self.text.clear();
            }
            let key=||hash(&(&p.bezug,&e,&s));
            let vor=key();
            if self.undo.as_ref().is_some_and(|x|x.0==vor)&&ui.button("Letzte gemeinsame Übernahme zurücknehmen").clicked(){
                let (_,blatt,mut system)=self.undo.take().unwrap();
                system.bestaetigt.clear();*s=system;*e=blatt;self.entwurf=None;
                self.text="Zurückgenommen. Vor der Berechnung neu prüfen.".into();
                return
            }
            if !self.text.is_empty(){ui.label(&self.text);}
            let Some(v)=e.serie.as_mut()else{return};
            if v.konzept.is_some(){
                if v.eingabe(ui,p,s,&mut self.vorrat){
                    self.text=v.erkennen(p,s);
                    self.original=false;
                }
                if ui.button("Zuordnung in 3D ansehen").clicked(){
                    self.form=Some((hash(&(&p.bezug,&e,&s)),e.serie.as_ref().unwrap().skizze(p,s)));
                    self.entwurf=None;
                    self.original=false;
                }
            }
            let Some(v)=e.serie.as_mut()else{return};
            let mut gruppen=v.gruppen.iter_mut().filter_map(|(id,g)|{
                let t=&p.teile[p.index(g.ids.first()?)?];Some((id,g,t))
            }).collect::<Vec<_>>();
            gruppen.sort_by(|x,y|x.2.art.cmp(&y.2.art).then(x.2.dicke.total_cmp(&y.2.dicke)));
            let n=gruppen.iter().map(|(_,g,_)|g.ids.len()).sum::<usize>();
            ui.label(format!("{n} von {} PLAN-Körpern in {} Gruppen. Übrige Positionen einzeln oder im bisherigen Arbeitsblatt prüfen.",p.teile.len(),gruppen.len()));
            for (id,g,t) in gruppen{
                let ebene=if v.je_geschoss{format!(" · {}",p.ebenen[t.geschoss])}else{String::new()};
                ui.push_id(id,|ui|{
                    let status=if g.gewaehlt{"eingeplant"}else{"zurückgestellt"};
                    ui.collapsing(format!("{} × {} · {:.1} mm{ebene} · {status}",g.ids.len(),t.art,t.dicke*1000.),|ui|{
                        ui.small(format!("Vorschlag nach Bauteilart · PLAN-Rolle {:?} · Material {}",t.fach.rolle,t.fach.material.as_deref().unwrap_or("offen")));
                        super::sicht::felder(ui,t,&mut g.ansatz);
                        let fehler=g.ansatz.pruefen(t).err();
                        if let Some(m)=&fehler{ui.colored_label(crate::design::WARNUNG,m);}
                        if g.ansatz.art!=Art::Einzel{
                            ui.add_enabled(fehler.is_none(),egui::Checkbox::new(&mut g.gewaehlt,"Ansatz und alle Eingabewerte für diese Gruppe in die Vorschau nehmen"));
                        }else{g.gewaehlt=false}
                        ui.collapsing("Betroffene Bauteile",|ui|{
                            for k in &g.ids{
                                if ui.link(k).clicked(){*wahl=Some(k.clone())}
                            }
                        });
                    });
                });
            }
            ui.checkbox(&mut v.raeume,"PLAN-Räume und Schichtdicken im Lastmanager vorbereiten");
            if v.raeume{ui.small("Für eine Abrechnung über die Nettoflächen den Bodenaufbau nur einmal erfassen. Wichten, Nutzungsgruppen und Flächenabgrenzung belegen.");}
            ui.collapsing("Lagerkonzept auf vorgegebener Höhe",|ui|{
                let a=&mut v.fuss;
                ui.checkbox(&mut a.wand,"Unterkanten aufgehender Schalen");
                ui.checkbox(&mut a.stab,"Untere Stabenden");
                if a.stab||a.wand{
                    ui.small("Keine automatische Einspannung. Die Auswahl betrifft alle passenden, nicht gesperrten geraden Teile an dieser Kote. Rotationen bleiben frei.");
                    ui.add(egui::DragValue::new(&mut a.hoehe).prefix("z ").suffix(" m").speed(0.01));
                    for j in 0..3{
                        ui.horizontal_wrapped(|ui|{
                            ui.checkbox(&mut a.fix[j],["X fest","Y fest","Z fest"][j]);
                            ui.add(egui::DragValue::new(&mut a.feder[j]).prefix("Feder ").suffix(if a.wand{" kN/m²"}else{" kN/m"}));
                        });
                    }
                    ui.label("Grundlage der Lagerung");
                    ui.text_edit_multiline(&mut a.beleg);
                }
            });
            let id=hash(&(&p.bezug,&e,&s));
            if self.entwurf.as_ref().is_some_and(|r|r.0!=id){self.entwurf=None;}
            if ui.button("Bauteile, Lager und Lasten gemeinsam vorbereiten").clicked(){
                self.original=false;
                self.form=None;
                self.entwurf=Some((id.clone(),e.serie.as_ref().unwrap().uebertragen(p,s,e)));
            }
            if let Some((_,r))=&self.entwurf{
                match r{
                    Err(m)=>{ui.colored_label(crate::design::WARNUNG,m);}
                    Ok(v)=>{
                        for m in &v.meldung{ui.label(m);}
                        for ((f,art),w) in &v.bereich.summe{ui.small(format!("{f} · {art} · {w:.3} kN ↓"));}
                        ui.label(format!("{} noch offene Einzelzuordnungen. Nutzungs- und Kombinationsansätze im Lastmanager kontrollieren.",v.bereich.frei));
                        if ui.button("Vorschau ins Fachmodell übernehmen").clicked(){
                            if let Err(m)=p.aktuell(){self.text=m;return}
                            let old=(e.clone(),s.clone());
                            let (_,Ok(v))=self.entwurf.take().unwrap()else{return};
                            e.bindung=v.bereich.bindung;e.ansaetze=v.ansaetze;
                            e.herleitung=Some(Herleitung{stand:systemstand(&v.bereich.system),quelle:p.bezug.digest.clone(),annahmen:v.meldung});
                            *s=v.bereich.system;
                            self.text="Übernommen. Vor dem Lauf Lastbilanz und Tragmodell prüfen.".into();
                            self.undo=Some((hash(&(&p.bezug,&e,&s)),old.0,old.1));
                        }
                    }
                }
            }
        });
    }
    pub(super) fn verwerfen(&mut self) {
        self.entwurf = None;
        self.form = None;
        self.original = false;
    }
    pub(super) fn ansicht_unabhaengig(&mut self, p: &Plan, s: &System, e: &Eingabe) -> bool {
        if self.form.is_none() && self.entwurf.is_none() {
            return false;
        }
        let k = hash(&(&p.bezug, e, s));
        if self.form.as_ref().is_some_and(|q| q.0 != k) {
            self.form = None;
        }
        if self.entwurf.as_ref().is_some_and(|q| q.0 != k) {
            self.entwurf = None;
        }
        self.form.is_some() || self.entwurf.as_ref().is_some_and(|q| q.1.is_ok())
    }
}

#[cfg(test)]
#[test]
fn rechteckstaebe_gruppieren_ohne_manuelle_eingriffe_zu_verlieren() {
    // Bereits eingelesene Objektliste als isolierte Fachprobe. Keine Datei
    // öffnen und keine Bestätigung oder PLAN-Schreibrechte simulieren.
    let mut p = Plan::neu();
    p.pfad = Some("synthetische-objektliste.kplan".into());
    p.ebenen = vec!["EG".into()];
    p.geschosse = vec![crate::plan::Geschoss {
        kennung: "EG".into(),
        ffb: 0.,
        licht: 3.,
        aufbau: 0.,
        bodenlagen: None,
        platte: "P".into(),
        mitte: -0.1,
        oben: 3.,
        dachgruppe: None,
    }];
    for (id, art, achsen) in [
        ("S1", "Stütze", [[0., 0., 0.], [0., 0., 3.]]),
        ("S2", "Stütze", [[6., 0., 0.], [6., 0., 3.]]),
        ("B", "Träger", [[0., 0., 3.], [6., 0., 3.]]),
    ] {
        p.teile.push(Bauteil {
            token: id.into(),
            a: Pt {
                x: achsen[0][0],
                y: 0.,
            },
            b: Pt {
                x: achsen[1][0],
                y: 0.,
            },
            art: art.into(),
            dicke: 0.25,
            hoehe: if id == "B" { 0.5 } else { 3. },
            geschoss: 0,
            bezug: None,
            fach: crate::bilanz::Quelle {
                linie: Some(achsen),
                material: Some("C30/37".into()),
                wichte: Some(25.),
                nu: Some(0.2),
                e_gpa: Some(33.),
                ..Default::default()
            },
        });
    }
    let mut s = System::quelle(&p);
    let mut b = Eingabe {
        digest: p.bezug.digest.clone(),
        ..Default::default()
    };
    let gruppe = vorlage(&p, &s, &b, false);
    assert_eq!(gruppe.gruppen.len(), 2);
    for (_, g) in gruppe.gruppen {
        let mut a = g.ansatz;
        assert_eq!(a.art, Art::Stab);
        a.beleg = "Prüfannahme aus synthetischem Rahmen".into();
        if g.ids.len() == 2 {
            assert!(a.pruefen(&p.teile[0]).is_err());
            a.stab.as_mut().unwrap().hoehe_m = 0.25;
        }
        for id in g.ids {
            b.ansaetze.insert(id, a.clone());
        }
    }
    let mut v = b.vorbereiten(&p, &s).unwrap();
    let fuss = Fuss {
        stab: true,
        fix: [true; 3],
        beleg: "Nur die beiden Stützenfüße bei z=0".into(),
        ..Default::default()
    };
    fuss.lager(&mut v.system).unwrap();
    assert_eq!(v.system.lager.len(), 2);
    assert_eq!(v.lastzahl, 3);
    assert!((v.summe.values().sum::<f64>() - 28.125).abs() < 1e-8);
    assert!(fuss.lager(&mut v.system).is_err());
    s.teile[1].h = 0.28;
    assert!(b.vorbereiten(&p, &s).is_err());
    assert!(vorlage(&p, &s, &Eingabe::default(), false)
        .gruppen
        .values()
        .all(|g| !g.ids.iter().any(|id| id == "S2")));
}
