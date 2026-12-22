//! Gruppenbearbeitung und Gesamtprüfung importierter Flächen.
//! Alle Zuordnungen bleiben an genau einen STRUCT-Lauf gebunden.
use super::*;
use eframe::egui::{self, Ui};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};
#[cfg(test)]
mod test;
/// Geschossplatten des PLAN-Hausmodells stehen im Bauteilregister und
/// besitzen keine eigene 2D-Zeichnungszeile. Auch ihre Geometrie abgleichen.
pub(super) fn planplatte(p: &Plan, f: &Feld, id: &str) -> R<()> {
    let Some(e) = p
        .hoehen
        .iter()
        .find(|q| q.platte.as_deref() == Some(id) || q.dach.as_deref() == Some(id))
    else {
        return Ok(());
    };
    let dach = e.dach.as_deref() == Some(id);
    let z = e.ffb_mm.ok_or("Höhenbezug der PLAN-Platte fehlt.")? as f64;
    let (a, d, umriss, loecher) = if dach {
        let uk = z + e.licht_mm.ok_or("Dachunterkante fehlt.")? as f64;
        (
            uk,
            e.dach_ok_mm.ok_or("Dachoberkante fehlt.")? as f64 - uk,
            &e.dachrand,
            &[][..],
        )
    } else {
        let d = e.slab_mm.ok_or("Dicke der Geschossplatte fehlt.")? as f64;
        (
            z - e.finish_mm.ok_or("Dicke des Aufbaus fehlt.")? as f64 - d,
            d,
            &e.umriss,
            e.loecher.as_slice(),
        )
    };
    if f.eingabe.wand
        || f.achsen[2][2] < 1. - 1e-8
        || d <= 0.
        || (d - f.dicke_mm).abs() > 1.51
        || (f.nullpunkt_m[2] * 1000. - a - d / 2.).abs() > 1.51
        || f.ringe_mm.len() != 1 + loecher.len()
    {
        return Err(format!(
            "{id} · Dicke, Höhenlage oder Öffnungen weichen von der PLAN-Rohplatte ab."
        ));
    }
    let passt = |r: &[crate::plan::Pt], ring: &[Punkt]| {
        let n = r.len();
        let n = if n > 1 && (r[0].x - r[n - 1].x).hypot(r[0].y - r[n - 1].y) < 1e-8 {
            n - 1
        } else {
            n
        };
        if n != ring.len() || n < 3 {
            return false;
        }
        let nah = |i: usize, j: usize| {
            let [u, v] = ring[i];
            let delta = |k: usize, x: f64| {
                (f.nullpunkt_m[k] - x) * 1000. + u * f.achsen[0][k] + v * f.achsen[1][k]
            };
            delta(0, r[j].x).hypot(delta(1, r[j].y)) < 0.01
        };
        (0..n)
            .filter(|&j| nah(0, j))
            .any(|j| (1..n).all(|i| nah(i, (i + j) % n)) || (1..n).all(|i| nah(i, (n + j - i) % n)))
    };
    if !passt(umriss, &f.ringe_mm[0]) {
        return Err(format!("{id} · Der Außenrand weicht von PLAN ab."));
    }
    let mut gefunden = BTreeSet::new();
    for r in loecher {
        if let Some((i, _)) = f
            .ringe_mm
            .iter()
            .enumerate()
            .skip(1)
            .find(|(i, q)| !gefunden.contains(i) && passt(r, q))
        {
            gefunden.insert(i);
        } else {
            return Err(format!("{id} · Treppenöffnung weicht von PLAN ab."));
        }
    }
    Ok(())
}

fn gleich(a: &Feld, z: &Feld) -> bool {
    a.herkunft
        .as_ref()
        .zip(z.herkunft.as_ref())
        .is_some_and(|(x, y)| {
            x.lauf == y.lauf
                && x.snapshot == y.snapshot
                && x.bericht == y.bericht
                && x.stoff == y.stoff
                && x.probe == y.probe
        })
        && a.dicke_mm == z.dicke_mm
        && a.land == z.land
        && a.region == z.region
        && a.grundlage == z.grundlage
        && a.eingabe.wand == z.eingabe.wand
        && (a.eingabe.wand || a.achsen[2][2] > 1. - 1e-8 && z.achsen[2][2] > 1. - 1e-8)
}
/// Der Bezug auf Typ, Dicke und Quellstand ist Voraussetzung. Untere/obere
/// Seite bzw. beide Wandseiten beziehen sich immer auf die örtlichen Achsen.
fn kopieren(
    felder: &mut [Feld],
    vorlage: usize,
    ziele: &BTreeSet<String>,
    ersetzen: bool,
) -> R<usize> {
    let f = felder.get(vorlage).ok_or("Vorlage fehlt.")?.clone();
    if f.bestaetigt.is_empty() || f.stand() != f.bestaetigt {
        return Err("Die Vorlage zuerst vollständig eingeben und bestätigen.".into());
    }
    f.vorbereiten()?;
    if ziele.is_empty() || ziele.contains(&f.id) {
        return Err("Andere Flächen auswählen.".into());
    }
    let mut neu = vec![];
    for (i, z) in felder
        .iter()
        .enumerate()
        .filter(|(_, z)| ziele.contains(&z.id))
    {
        if !gleich(&f, z) {
            return Err(format!(
                "{} · Geometrie, Material oder Herkunft weichen ab.",
                z.id
            ));
        }
        if !ersetzen && !leer(z) {
            return Err(format!(
                "{} · Bereits bearbeitet. Zum Überschreiben ausdrücklich auswählen.",
                z.id
            ));
        }
        let mut v = z.clone();
        v.eingabe = f.eingabe.vorlage();
        v.stahl = f.stahl.clone();
        v.dichte = f.dichte;
        v.betrachter = f.betrachter.clone();
        v.bestaetigt.clear();
        // Objektbezogene Ergänzungen, Winkel, erste Staborte, tatsächliche
        // Auflager und Randbedingungen stets beim Ziel belassen.
        v.vorbereiten().map_err(|e| format!("{} · {e}", z.id))?;
        neu.push((i, v));
    }
    if neu.len() != ziele.len() {
        return Err("Die Auswahl ist nicht mehr aktuell.".into());
    }
    for (i, v) in neu {
        felder[i] = v
    }
    Ok(ziele.len())
}
fn leer(f: &Feld) -> bool {
    let mut e = Eingabe::default();
    e.wand = f.eingabe.wand;
    f.eingabe == e
        && f.bestaetigt.is_empty()
        && f.betrachter.is_empty()
        && f.stahl.is_empty()
        && f.dichte == 0.
        && f.randstahl.is_none()
        && f.plattenschub.is_none()
        && f.wandanschluss.is_none()
        && f.deckung.is_none()
        && f.rastergrenze.is_none()
        && f.durchstanzen.is_none()
        && f.verformung.is_none()
        && f.lagerlaenge_mm.is_none()
        && f.randstart == [None; 4]
        && f.winkel_grad == 0.
}
fn bestaetigen(p: &Plan, felder: &mut [Feld], ids: &BTreeSet<String>) -> R<usize> {
    pruefe_zuordnung(felder, p)?;
    if ids.is_empty() {
        return Err("Wähle die von dir geprüften Flächen.".into());
    }
    let mut fertig = vec![];
    for (i, f) in felder
        .iter()
        .enumerate()
        .filter(|(_, f)| ids.contains(&f.id))
    {
        let mut b = f.clone();
        b.eingabe
            .querschnitt_pruefen(b.dicke_mm, &b.land, &b.region)
            .map_err(|x| format!("{} · {x}", b.id))?;
        b.vorbereiten().map_err(|x| format!("{} · {x}", b.id))?;
        fertig.push((i, b.stand(), b.eingabe));
    }
    if fertig.len() != ids.len() {
        return Err("Die Auswahl ist nicht mehr aktuell.".into());
    }
    for (i, s, ein) in fertig {
        felder[i].eingabe = ein;
        felder[i].bestaetigt = s
    }
    Ok(ids.len())
}
struct Zeile {
    id: String,
    stand: String,
    ergebnis: R<Summe>,
}
struct Summe {
    masse: f64,
    anzahl: usize,
    positionen: usize,
    fehler: usize,
    offen: usize,
    hinweis: Option<String>,
}
fn pruefen(f: &Feld) -> Zeile {
    let ergebnis = f.rechnen().map(|e| Summe {
        masse: e.kg(),
        anzahl: e.anzahl(),
        positionen: e.positionen(),
        fehler: e.fehlerzahl(),
        offen: e.offen.len(),
        hinweis: e
            .nachweis
            .fehler
            .first()
            .or_else(|| e.offen.first())
            .cloned(),
    });
    Zeile {
        id: f.id.clone(),
        stand: f.stand(),
        ergebnis,
    }
}
struct Lauf {
    stopp: Arc<AtomicBool>,
    rueck: Receiver<Zeile>,
    gesamt: usize,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stopp.store(true, Ordering::Release)
    }
}
#[derive(Default)]
pub(super) struct Sicht {
    ziel: BTreeSet<String>,
    ersetzen: bool,
    gruppe: Option<String>,
    text: String,
    start: Option<Lauf>,
    werte: Vec<Zeile>,
    filter: String,
    pruefung: bool,
    export: String,
}
pub(super) fn titel(f: &Feld, p: &Plan) -> String {
    if f.herkunft.is_none() {
        return f.id.clone();
    }
    let v = f
        .herkunft
        .as_ref()
        .map(|x| x.quelle.as_str())
        .unwrap_or(&f.id);
    let geschoss = p
        .hoehen
        .iter()
        .enumerate()
        .find(|(_, q)| q.platte.as_deref() == Some(v) || q.dach.as_deref() == Some(v));
    let ort = p
        .teile
        .iter()
        .find(|t| t.token == v)
        .and_then(|t| p.ebenen.get(t.geschoss))
        .or_else(|| geschoss.and_then(|(i, _)| p.ebenen.get(i)))
        .cloned()
        .unwrap_or_else(|| format!("z = {:.2} m", f.nullpunkt_m[2]));
    let i = f.id.char_indices().rev().nth(7).map_or(0, |(i, _)| i);
    format!(
        "{} · {} · {:.0} mm · {}",
        ort,
        if f.eingabe.wand {
            "Wand"
        } else if geschoss.is_some_and(|(_, q)| q.dach.as_deref() == Some(v)) {
            "Dachplatte"
        } else {
            "Platte"
        },
        f.dicke_mm,
        &f.id[i..]
    )
}
impl Sicht {
    pub(super) fn auswahl(&self) -> &BTreeSet<String> {
        &self.ziel
    }
    pub(super) fn neu_berechnen(&mut self, ids: BTreeSet<String>) {
        self.wechseln();
        self.ziel = ids;
        self.gruppe = None;
    }
    fn wechseln(&mut self) {
        self.start = None;
        self.werte.clear();
        self.ziel.clear();
        self.pruefung = false;
        self.text.clear();
    }
    fn starten(&mut self, p: &Plan, felder: &[Feld]) -> R<()> {
        pruefe_zuordnung(felder, p)?;
        let stopp = Arc::new(AtomicBool::new(false));
        let ende = stopp.clone();
        let kopie = felder.to_vec();
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("REBAR-Gebäude".into())
            .spawn(move || {
                for f in &kopie {
                    if ende.load(Ordering::Acquire) || tx.send(pruefen(f)).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        self.start = Some(Lauf {
            stopp,
            rueck: rx,
            gesamt: felder.len(),
        });
        self.werte.clear();
        self.text.clear();
        Ok(())
    }
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        felder: &mut [Feld],
        aktiv: &mut usize,
    ) -> bool {
        if felder.len() < 2 {
            return false;
        }
        let mut geaendert = false;
        let mut wechsel = None;
        egui::CollapsingHeader::new(format!("Gesamtmodell · {} Flächen",felder.len())).id_salt("Mehrfeldbemessung").show(ui,|ui|{
            let f=&felder[*aktiv];
            let gruppe=hash(&(&p.bezug,&f.id,felder.iter().map(|v|(&v.id,&v.bestaetigt,v.stand())).collect::<Vec<_>>()));
            if self.gruppe.as_ref()!=Some(&gruppe){
                self.ersetzen=false;self.pruefung=false;self.gruppe=Some(gruppe);
                self.ziel.retain(|id|felder.iter().any(|v|v.id==*id));
            }
            ui.strong(format!("Vorlage · {}",titel(f,p)));
            ui.small(f.eingabe.bezuege());
            ui.small("Übertragen werden EC2-Eingabe, Lagen, Stahl und Bearbeitung. Jede Fläche behält ihre eigene Geometrie, ihre Schnittgrößen, ihre lokalen Achsen und ihre Detailnachweise. Geänderte Flächen müssen erneut bestätigt werden.");
            ui.horizontal_wrapped(|ui|{
                if ui.checkbox(&mut self.ersetzen,"Auch bearbeitete Flächen ändern").changed(){self.ziel.clear();self.pruefung=false;}
                if ui.button("Gleiche auswählen").clicked(){
                    self.ziel=felder.iter().filter(|v|v.id!=f.id&&gleich(f,v)&&(self.ersetzen||leer(v))).map(|v|v.id.clone()).collect();
                    self.pruefung=false;
                }
                if ui.button("Auswahl aufheben").clicked(){self.ziel.clear();self.pruefung=false;}
            });
            ui.add(egui::TextEdit::singleline(&mut self.filter).hint_text("Geschoss, Kennung oder Dicke"));
            let suche=self.filter.trim().to_lowercase();
            egui::ScrollArea::vertical().id_salt("Zuordnungen REBAR").max_height(256.).show(ui,|ui|{
                for (i,z) in felder.iter().enumerate(){
                    let name=titel(z,p);
                    if !suche.is_empty()&&!name.to_lowercase().contains(&suche)&&!z.id.to_lowercase().contains(&suche){continue}
                    ui.push_id(i,|ui|ui.horizontal_wrapped(|ui|{
                        let mut ja=self.ziel.contains(&z.id);
                        if ui.checkbox(&mut ja,&name).on_hover_text(&z.id).changed(){
                            if ja{self.ziel.insert(z.id.clone());}else{self.ziel.remove(&z.id);}
                            self.pruefung=false;
                        }
                        if i==*aktiv{ui.strong("Aktiv");}
                        else if ui.button("Anzeigen").clicked(){wechsel=Some(i)}
                        let status=if z.bestaetigt.is_empty(){"unbestätigt"}else if z.bestaetigt==z.stand(){"bestätigt"}else{"geändert"};
                        ui.small(format!("{} Elemente · {} Sätze · {status}",z.netz.len(),z.lasten.len()));
                        if ja{
                           ui.small(format!("X {:.2?} · Y {:.2?} · Z {:.2?} · {:.0}°",z.achsen[0],z.achsen[1],z.achsen[2],z.winkel_grad));
                           ui.small(z.eingabe.bezuege());
                        }
                    }));
                }
            });
            let n=self.ziel.len();
            ui.label(format!("{n} ausgewählt · Die Auswahl bleibt beim Filtern erhalten."));
            if n>0{
                if ui.button("Vorlage auf Auswahl übertragen").clicked(){
                    match kopieren(felder,*aktiv,&self.ziel,self.ersetzen){
                        Ok(k)=>{let ziel=self.ziel.clone();self.wechseln();self.ziel=ziel;self.text=format!("{k} Flächen geändert. Prüfe je Ort die Exposition, die Zwangsfälle, die Verankerung und die Bezugsachsen.");geaendert=true;}
                        Err(e)=>self.text=e,
                    }
                }
                ui.checkbox(&mut self.pruefung,"Ich habe für jede gewählte Fläche Geltung, Querschnitt, Exposition, Zwang, Verankerung, lokale Achsen und Bewehrungsseiten geprüft.");
                if ui.add_enabled(self.pruefung&&!self.ziel.is_empty(),egui::Button::new("Geprüfte Eingaben bestätigen")).clicked(){
                    match bestaetigen(p,felder,&self.ziel){
                        Ok(k)=>{self.wechseln();self.text=format!("{k} Eingabestände bestätigt. Die Nachweise bleiben zu prüfen.");geaendert=true;}
                        Err(e)=>self.text=e,
                    }
                }
            }
            ui.separator();
            if let Some(lauf)=&self.start{
                let mut zu=false;
                loop{
                    match lauf.rueck.try_recv(){
                        Ok(v)=>self.werte.push(v),
                        Err(TryRecvError::Disconnected)=>{zu=true;break;}
                        Err(TryRecvError::Empty)=>break,
                    }
                }
                ui.add(egui::ProgressBar::new(self.werte.len() as f32/lauf.gesamt as f32).show_percentage());
                if !zu&&ui.button("Gesamtlauf abbrechen").clicked(){self.start=None;self.werte.clear();self.text="Berechnung abgebrochen.".into();}
                else if zu{
                    if self.werte.len()!=lauf.gesamt{self.werte.clear();self.text="Berechnung unvollständig. Bitte erneut starten.".into();}
                    self.start=None;
                }
                ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
            }else if ui.button("Alle Flächen berechnen").clicked(){
                if let Err(e)=self.starten(p,felder){self.text=e;}
            }
            if !self.text.is_empty(){ui.label(&self.text);}
            if self.werte.is_empty(){return}
            let (mut kg,mut staebe,mut offen,mut fehler,mut ok)=(0.,0usize,0usize,0usize,0usize);
            for z in &self.werte{
                let Some(i)=felder.iter().position(|f|z.id==f.id)else{continue};
                let f=&felder[i];
                let alt=f.stand()!=z.stand||f.bestaetigt!=z.stand&&z.ergebnis.is_ok();
                ui.horizontal_wrapped(|ui|{
                    if ui.link(titel(f,p)).clicked(){wechsel=Some(i)}
                    if alt{ui.label("Neu rechnen");return}
                    match &z.ergebnis{
                        Err(e)=>{ui.colored_label(ui.visuals().error_fg_color,e);}
                        Ok(v)=>{
                            kg+=v.masse;staebe+=v.anzahl;fehler+=v.fehler;offen+=v.offen;ok+=1;
                            ui.label(format!("{:.2} kg · {} Stäbe · {} Positionen",v.masse,v.anzahl,v.positionen));
                            let label=format!("{} Überschreitungen · {} offen",v.fehler,v.offen);
                            let r=if v.fehler>0{ui.colored_label(ui.visuals().error_fg_color,label)}else{ui.label(label)};
                            if let Some(h)=&v.hinweis{r.on_hover_text(h);}
                        }
                    }
                });
            }
            ui.strong(format!("{} von {} berechnet · {:.2} kg · {} Stäbe",ok,felder.len(),kg,staebe));
            ui.label(format!("{fehler} Überschreitungen · {offen} Hinweise · keine Ausführungsfreigabe"));
            if ok==felder.len()&&self.start.is_none(){
                ui.horizontal_wrapped(|ui|{
                    ui.add(egui::TextEdit::singleline(&mut self.export).hint_text("Neue Datei · HTML, CSV, DXF oder JSON"));
                    if ui.button("Gesamtplan speichern").clicked(){
                        self.text=match super::ausgabe::export(Path::new(self.export.trim()),p,felder){
                            Ok(())=>"Gesamtplan geschrieben und wieder eingelesen.".into(),
                            Err(e)=>e
                        };
                    }
                });
            }
        });
        if let Some(i) = wechsel {
            *aktiv = i;
            geaendert = true
        }
        geaendert
    }
}
