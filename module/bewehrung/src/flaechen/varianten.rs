//! Varianten verwenden ausschließlich engere Teilungen als im bestätigten Ansatz.
//! Die Variante ist eine Vorschau. Die Übernahme macht die Feldbestätigung ungültig.
use super::*;
use eframe::egui;
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver, TryRecvError},
    Arc,
};

pub(super) struct Zeile {
    pub raster: [f64; 4],
    pub kg: f64,
    pub staebe: usize,
    pub fehler: Vec<String>,
    pub offen: usize,
    pub unvollstaendig: usize,
    pub tatsaechlich: [Option<f64>; 4],
}
pub(super) struct Vergleich {
    pub ergebnisse: Vec<Zeile>,
    pub hinweise: Vec<String>,
}
pub(super) fn suchen(
    f: &Feld,
    auswahl: [bool; 4],
    schritt: f64,
    grenze: f64,
    stop: &AtomicBool,
) -> R<Vergleich> {
    if !auswahl.contains(&true)
        || !schritt.is_finite()
        || schritt < 1.
        || !(10.0..=500.).contains(&grenze)
    {
        return Err("Lagen wählen, Schrittweite ab 1 mm und untere Teilungsgrenze zwischen 10 und 500 mm angeben.".into());
    }
    if f.stand() != f.bestaetigt {
        return Err("Nur für den bestätigten Ausgangsstand verfügbar.".into());
    }
    let basis = f.rastergrenze.unwrap_or(f.eingabe.teilung_mm);
    if !basis
        .iter()
        .enumerate()
        .any(|(i, &s)| auswahl[i] && s > grenze)
    {
        return Err("Die Mindestteilung liegt schon auf oder über der gewählten Teilung.".into());
    }
    let mut neu = f.clone();
    let mut ergebnisse = Vec::new();
    let mut hinweise = Vec::new();
    let mut letzter = basis;
    let mut gesehen = BTreeSet::new();
    for j in 1..=16 {
        if stop.load(Ordering::Acquire) {
            return Err("Variantenvergleich abgebrochen.".into());
        }
        let raster = std::array::from_fn(|i| {
            if auswahl[i] && basis[i] > grenze {
                (basis[i] - schritt * j as f64).max(grenze)
            } else {
                basis[i]
            }
        });
        if raster == letzter {
            break;
        }
        letzter = raster;
        neu.rastergrenze = Some(raster);
        let (plan, lasten) = match neu.vorbereiten() {
            Ok(q) => q,
            Err(e) => {
                hinweise.push(format!("{raster:?} · {e}"));
                continue;
            }
        };
        if !gesehen.insert(plan.abstand_mm.map(|v| v.map(f64::to_bits))) {
            continue;
        }
        let q = match ec2::rechnen_mit_raster(
            &neu.eingabe,
            neu.dicke_mm,
            &neu.land,
            &neu.region,
            &lasten,
            plan.abstand_mm,
        ) {
            Ok(q) => q,
            Err(e) => {
                hinweise.push(format!("{raster:?} · {e}"));
                continue;
            }
        };
        let mut unvollstaendig = q.ohne_bedarf.len();
        if q.je_element.len() != neu.netz.len().max(1) || q.vorhanden.contains(&None) {
            unvollstaendig = unvollstaendig.max(1);
        }
        let mut fehler = q.fehler;
        if !q.offen.is_empty()
            && q.offen.iter().any(|v| {
                v.contains("Gleichgewicht nicht") || v.contains("Kräftegleichgewicht nicht")
            })
        {
            unvollstaendig += 1;
        }
        let mut anzahl = plan.offen.len() + q.offen.len();
        if let Some(v) = &neu.verformung {
            match neu
                .verformungskontext(&plan, &lasten)
                .and_then(|k| crate::plattenverformung::rechnen(v, &k, &q.je_element))
            {
                Ok(e) => {
                    anzahl += e.offen.len();
                    fehler.extend(e.fehler);
                }
                Err(m) => {
                    unvollstaendig += 1;
                    hinweise.push(format!("{raster:?} · Verformung · {m}"));
                }
            }
        }
        if let Some(v) = &neu.wandabgleich {
            match neu.wandpruefung(v, &plan, None, false, &q.je_element) {
                Ok(e) => {
                    anzahl += e.offen.len();
                    fehler.extend(e.fehler);
                }
                Err(m) => {
                    unvollstaendig += 1;
                    hinweise.push(format!("{raster:?} · Wandabgleich · {m}"));
                }
            }
        }
        fehler.sort();
        fehler.dedup();
        ergebnisse.push(Zeile {
            raster,
            kg: plan.kg,
            staebe: plan.staebe.len(),
            fehler,
            offen: anzahl,
            unvollstaendig,
            tatsaechlich: plan.abstand_mm,
        });
    }
    ergebnisse.sort_by(|a, b| a.kg.total_cmp(&b.kg));
    Ok(Vergleich {
        ergebnisse,
        hinweise,
    })
}
struct Lauf {
    stand: String,
    stop: Arc<AtomicBool>,
    rx: Receiver<R<Vergleich>>,
}
impl Drop for Lauf {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release)
    }
}
pub(super) struct Sicht {
    wahl: [bool; 4],
    schritt: f64,
    grenze: f64,
    lauf: Option<Lauf>,
    vergleich: Option<(String, R<Vergleich>)>,
}
impl Default for Sicht {
    fn default() -> Self {
        Self {
            wahl: [true; 4],
            schritt: 10.,
            grenze: 50.,
            lauf: None,
            vergleich: None,
        }
    }
}
impl Sicht {
    pub fn zeigen(&mut self, ui: &mut egui::Ui, f: &mut Feld, e: &Ergebnis) -> bool {
        let mut ziel = None;
        if let Some(job) = &self.lauf {
            let wert = match job.rx.try_recv() {
                Ok(q) => Some(q),
                Err(TryRecvError::Disconnected) => {
                    Some(Err("Berechnung wurde unterbrochen.".into()))
                }
                Err(TryRecvError::Empty) => None,
            };
            if let Some(w) = wert {
                self.vergleich = Some((job.stand.clone(), w));
                self.lauf = None;
            }
        }
        egui::CollapsingHeader::new("Engere Teilungen vergleichen").default_open(!e.nachweis.fehler.is_empty()).show(ui,|ui|{
            ui.label("Die Suche rechnet höchstens 16 Varianten derselben Lagen und Durchmesser. Verglichen werden Flächennachweise und Stahlmenge. Jede Änderung erfordert die separate erneute Prüfung von Stützen, Durchstanzen, Deckung und Details.");
            ui.horizontal_wrapped(|ui|{
                for (i,name) in f.lagnamen().iter().enumerate(){ui.checkbox(&mut self.wahl[i],*name);}
            });
            ui.horizontal_wrapped(|ui|{
                ui.label("Schritt");ui.add(egui::DragValue::new(&mut self.schritt).range(1.0..=100.0).suffix(" mm"));
                ui.label("Bis");ui.add(egui::DragValue::new(&mut self.grenze).range(10.0..=500.0).suffix(" mm"));
                if self.lauf.is_some(){
                    ui.spinner();if ui.button("Abbrechen").clicked(){self.lauf=None;}
                }else if ui.button("Varianten rechnen").clicked(){
                    let (tx,rx)=channel();let stop=Arc::new(AtomicBool::new(false));
                    self.lauf=Some(Lauf{stand:e.stand.clone(),stop:stop.clone(),rx});self.vergleich=None;
                    let ctx=ui.ctx().clone();let neu=f.clone();
                    let(art,schritt,grenze)=(self.wahl,self.schritt,self.grenze);
                    std::thread::spawn(move||{let _=tx.send(suchen(&neu,art,schritt,grenze,&stop));ctx.request_repaint();});
                }
            });
            if let Some((_,v))=self.vergleich.as_ref().filter(|(k,_)|k==&e.stand){
                match v{
                    Err(fehler)=>{ui.colored_label(ui.visuals().error_fg_color,fehler);}
                    Ok(v)=>{
                        ui.label("Reihenfolge nach Stahlmenge. Die offenen Konstruktions- und Rechenhinweise bleiben maßgebend.");
                        for (i,row)in v.ergebnisse.iter().enumerate(){
                            ui.push_id(i,|ui|{
                                ui.horizontal_wrapped(|ui|{
                                    ui.strong(format!("{:.2} kg ({:+.2} kg) · {} Stäbe",row.kg,row.kg-e.plan.kg,row.staebe));
                                    ui.label(format!("{} Fehler · {} Hinweise",row.fehler.len(),row.offen));
                                    if row.unvollstaendig>0{ui.colored_label(ui.visuals().warn_fg_color,"unvollständig");}
                                    if ui.add_enabled(row.unvollstaendig==0,egui::Button::new("Als Eingabe wählen")).clicked(){ziel=Some(row.raster);}
                                });
                                let werte=row.tatsaechlich.iter().map(|q|q.map(|s|format!("{s:.2}")).unwrap_or_else(||"offen".into())).collect::<Vec<_>>().join(" / ");
                                ui.label(format!("Teilung {:.1?} mm · ausgeführt {werte} mm",row.raster));
                                if !row.fehler.is_empty(){ui.collapsing("Überschreitungen",|ui|for t in &row.fehler{ui.label(t);});}
                                ui.separator();
                            });
                        }
                        for t in &v.hinweise{ui.label(t);}
                    }
                }
            }
        });
        if let Some(r) = ziel {
            f.rastergrenze = Some(r);
            f.bestaetigt.clear();
            if let Some(q) = &mut f.durchstanzen {
                q.stand.clear();
            }
            self.vergleich = None;
            true
        } else {
            false
        }
    }
}
