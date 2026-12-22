//! Gemeinsame Variantenwahl. Maßgebend ist jeder vollständige erneute Feldlauf.
//! Ein Suchergebnis hat keine exportierbare Bestätigung.
use super::*;
use eframe::egui::{self, Ui};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};

#[derive(Clone, Debug)]
struct Raster {
    d: [f64; 4],
    s: [f64; 4],
}
impl Raster {
    fn einsetzen(&self, f: &mut Feld) {
        f.eingabe = f.eingabe.vorlage();
        f.eingabe.stab_mm = self.d;
        f.eingabe.teilung_mm = self.s;
        f.bestaetigt.clear();
        // Eine explizit engere Teilung als obere Schranke erhalten.
        if let Some(ref mut r) = f.rastergrenze {
            for (i, v) in r.iter_mut().enumerate() {
                *v = v.min(self.s[i]);
            }
        }
    }
}
struct Treffer {
    raster: Raster,
    kg: f64,
    offen: usize,
    eta: f64,
    fall: String,
}
struct Zeile {
    id: String,
    ausgang: String,
    kg: f64,
    versuche: usize,
    beste: Option<Treffer>,
    info: String,
}
#[derive(Clone)]
struct Vorgabe {
    d: [bool; 7],
    aktiv: [bool; 4],
    min: u32,
    max: u32,
    schritt: u32,
}
const DG: [f64; 7] = [8., 10., 12., 14., 16., 20., 25.];
impl Default for Vorgabe {
    fn default() -> Self {
        Self {
            d: [false, true, true, false, true, false, false],
            aktiv: [true; 4],
            min: 100,
            max: 200,
            schritt: 25,
        }
    }
}
fn pruefen(f: &Feld, v: &Vorgabe, stop: &AtomicBool) -> R<Zeile> {
    let e = f.rechnen()?;
    let basis = &e.nachweis;
    let mut z = Zeile {
        id: f.id.clone(),
        ausgang: f.stand(),
        kg: e.kg(),
        versuche: 0,
        beste: None,
        info: format!(
            "Ausgang · {} Überschreitungen · {} offen",
            e.fehlerzahl(),
            e.offen.len()
        ),
    };
    let mut grund = String::new();
    for (_, d) in DG.into_iter().enumerate().filter(|(i, _)| v.d[*i]) {
        for s in (v.min..=v.max).step_by(v.schritt as usize) {
            if stop.load(Ordering::Acquire) {
                return Err("Variantenlauf abgebrochen.".into());
            }
            let raster = Raster {
                d: std::array::from_fn(|j| if v.aktiv[j] { d } else { f.eingabe.stab_mm[j] }),
                s: std::array::from_fn(|j| {
                    if v.aktiv[j] {
                        s as f64
                    } else {
                        f.eingabe.teilung_mm[j]
                    }
                }),
            };
            let mut t = f.clone();
            raster.einsetzen(&mut t);
            z.versuche += 1;
            let q = match t.details(None) {
                Ok(r) => r,
                Err(g) => {
                    grund = g;
                    continue;
                }
            };
            let n = &q.nachweis;
            if q.fehlerzahl() > 0
                || n.rechnung_offen
                || n.schub_ueber
                || !n.ohne_bedarf.is_empty()
                || n.vorhanden.contains(&None)
            {
                grund = n
                    .fehler
                    .first()
                    .or_else(|| n.offen.first())
                    .cloned()
                    .unwrap_or_else(|| "Detailnachweis offen oder überschritten.".into());
                continue;
            }
            if z.beste.as_ref().is_some_and(|a| a.kg <= q.kg()) {
                continue;
            }
            let Some((name, eta, last)) = n.massgebend().max_by(|a, b| a.1.total_cmp(&b.1)) else {
                continue;
            };
            if eta > 1. + 1e-8 {
                grund = format!("{name} · η {eta:.3}");
                continue;
            }
            z.beste = Some(Treffer {
                raster,
                kg: q.kg(),
                offen: q.offen.len(),
                eta,
                fall: format!("{name} · {} · Element {}", last.fall, last.element),
            });
        }
    }
    if z.beste.is_none() {
        z.info=format!("{} · Keine passende Variante. Bedarf im Ausgangsstand {:.0?} mm²/m. Letzter Befund · {grund}",z.info,basis.maxima);
    }
    Ok(z)
}
struct Lauf {
    stop: Arc<AtomicBool>,
    rx: Receiver<(String, R<Zeile>)>,
    n: usize,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
#[derive(Default)]
pub(super) struct Sicht {
    vorgabe: Vorgabe,
    arbeit: Option<Lauf>,
    zeilen: Vec<(String, R<Zeile>)>,
    auswahl: BTreeSet<String>,
    info: String,
    aktuell: String,
}
fn quelle(p: &Plan, felder: &[Feld]) -> R<()> {
    if let Some(path) = &p.pfad {
        let neu = Plan::oeffnen(path, &AtomicBool::new(false))?;
        if neu.bezug != p.bezug {
            return Err("Die PLAN-Datei wurde geändert. Erneut öffnen.".into());
        }
    }
    pruefe_zuordnung(felder, p)
}
impl Sicht {
    fn starten(&mut self, p: &Plan, felder: &[Feld], ids: &BTreeSet<String>) -> R<()> {
        quelle(p, felder)?;
        let v = self.vorgabe.clone();
        if v.min < 25
            || v.min > v.max
            || v.max > 500
            || v.schritt < 5
            || !v.aktiv.contains(&true)
            || !v.d.contains(&true)
        {
            return Err("Lagen, Durchmesser und gültigen Abstandsbereich wählen.".into());
        }
        let teil = felder
            .iter()
            .filter(|q| ids.contains(&q.id))
            .cloned()
            .collect::<Vec<_>>();
        let n = teil.len();
        if n == 0 || n != ids.len() {
            return Err("Aktuelle Flächen auswählen.".into());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let ab = stop.clone();
        let (tx, rx) = channel();
        std::thread::Builder::new()
            .name("REBAR-Lagenwahl".into())
            .spawn(move || {
                for f in &teil {
                    if ab.load(Ordering::Acquire) {
                        break;
                    }
                    if tx.send((f.id.clone(), pruefen(f, &v, &ab))).is_err() {
                        break;
                    }
                }
            })
            .map_err(|e| e.to_string())?;
        self.arbeit = Some(Lauf { stop, rx, n });
        self.zeilen.clear();
        self.auswahl.clear();
        self.info.clear();
        Ok(())
    }
    fn uebernehmen(&self, p: &Plan, felder: &mut [Feld]) -> R<BTreeSet<String>> {
        quelle(p, felder)?;
        let mut neu = vec![];
        for (i, q) in felder
            .iter()
            .enumerate()
            .filter(|(_, q)| self.auswahl.contains(&q.id))
        {
            let z = self
                .zeilen
                .iter()
                .find(|(id, _)| id == &q.id)
                .and_then(|(_, z)| z.as_ref().ok())
                .ok_or("Ergebnis fehlt.")?;
            if z.id != q.id || z.ausgang != q.stand() || z.ausgang != q.bestaetigt {
                return Err("Der Eingabestand wurde verändert. Erneut vergleichen.".into());
            }
            let mut t = q.clone();
            z.beste
                .as_ref()
                .ok_or("Keine verwendbare Variante.")?
                .raster
                .einsetzen(&mut t);
            neu.push((i, t));
        }
        if neu.is_empty() || neu.len() != self.auswahl.len() {
            return Err("Auswahl kontrollieren.".into());
        }
        for (i, t) in neu {
            felder[i] = t;
        }
        Ok(self.auswahl.clone())
    }
    pub(super) fn zeigen(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        felder: &mut [Feld],
        aktiv: &mut usize,
        wahl: &BTreeSet<String>,
    ) -> Option<BTreeSet<String>> {
        if felder.is_empty() {
            return None;
        }
        let mut aenderung = None;
        egui::CollapsingHeader::new("Stabdurchmesser und Abstände vergleichen").id_salt("lagenwahl").show(ui,|ui|{
       let key=hash(&(&p.bezug,felder.iter().map(|f|(&f.id,&f.bestaetigt,f.stand())).collect::<Vec<_>>()));
       if self.aktuell!=key{
          self.aktuell=key;self.arbeit=None;self.zeilen.clear();self.auswahl.clear();
       }
       ui.small("Die ausgewählten Lagen erhalten je Variante denselben Durchmesser und Nennabstand. Alle Kombinationen und hinterlegten Detailprüfungen werden mit den tatsächlichen Staborten neu gerechnet. Angezeigt wird die leichteste verwendbare Variante der untersuchten Auswahl. Offene Nachweise bleiben offen.");
       let mut start=None;
       let v=&mut self.vorgabe;
       let mut geaendert=false;
       ui.add_enabled_ui(self.arbeit.is_none(),|ui|{
          ui.horizontal_wrapped(|ui|for(i,x)in v.aktiv.iter_mut().enumerate(){geaendert|=ui.checkbox(x,SEITEN[i]).changed();});
          ui.horizontal_wrapped(|ui|for(i,x)in v.d.iter_mut().enumerate(){geaendert|=ui.checkbox(x,format!("Ø {}",DG[i])).changed();});
          ui.horizontal_wrapped(|ui|{
            for(t,x)in [("von ",&mut v.min),("bis ",&mut v.max),("Schritt ",&mut v.schritt)]{
               geaendert|=ui.add(egui::DragValue::new(x).range(5..=500).prefix(t).suffix(" mm")).changed();
            }
          });
          ui.horizontal_wrapped(|ui|{
             if ui.button("Aktive Fläche").clicked(){start=Some(BTreeSet::from([felder[*aktiv].id.clone()]));}
             if ui.add_enabled(!wahl.is_empty(),egui::Button::new(format!("Auswahl ({})",wahl.len()))).clicked(){start=Some(wahl.clone());}
             if ui.button("Alle Flächen").clicked(){start=Some(felder.iter().map(|f|f.id.clone()).collect());}
          });
       });
       if geaendert{self.zeilen.clear();self.auswahl.clear();self.info.clear();}
       if let Some(ids)=start{if let Err(x)=self.starten(p,felder,&ids){self.info=x;}}
       if let Some(l)=&self.arbeit{
          let mut zu=false;
          loop{match l.rx.try_recv(){
             Ok(z)=>self.zeilen.push(z),Err(TryRecvError::Disconnected)=>{zu=true;break},Err(TryRecvError::Empty)=>break,
          }}
          ui.add(egui::ProgressBar::new(self.zeilen.len() as f32/l.n as f32).show_percentage());
          if ui.button("Vergleich abbrechen").clicked()||zu&&self.zeilen.len()!=l.n{
             self.zeilen.clear();self.arbeit=None;self.info="Vergleich abgebrochen.".into();
          }else if zu{self.arbeit=None;}
          ui.ctx().request_repaint_after(std::time::Duration::from_millis(100));
       }
       for(id,r)in &self.zeilen{
          let Some(i)=felder.iter().position(|f|&f.id==id)else{continue};
          ui.separator();
          if ui.link(gebaeude::titel(&felder[i],p)).clicked(){*aktiv=i;aenderung=Some(BTreeSet::new());}
          match r{
            Err(e)=>{ui.label(e);}
            Ok(z)=>{
               ui.label(format!("{} Varianten · {}",z.versuche,z.info));
               if let Some(t)=&z.beste{
                  ui.label(format!("Ø {:.0?} · Abstand {:.0?} mm · {:.2} → {:.2} kg · η {:.3} · {} offen",t.raster.d,t.raster.s,z.kg,t.kg,t.eta,t.offen));
                  ui.small(&t.fall);
                  let mut ja=self.auswahl.contains(id);
                  if ui.push_id(id,|ui|ui.checkbox(&mut ja,"Als neue Eingabe vormerken")).inner.changed(){
                    if ja{self.auswahl.insert(id.clone());}else{self.auswahl.remove(id);}
                  }
               }
            }
          }
       }
       if self.arbeit.is_none()&&!self.auswahl.is_empty()&&ui.button("Vorgemerkte Eingaben unbestätigt übernehmen").clicked(){
          match self.uebernehmen(p,felder){
            Ok(ids)=>{aenderung=Some(ids);self.zeilen.clear();self.auswahl.clear();self.info="Querschnitte, Zwang, Deckung und Details prüfen und erneut bestätigen.".into();}
            Err(x)=>self.info=x,
          }
       }
       if !self.info.is_empty(){ui.label(&self.info);}
    });
        aenderung
    }
}
