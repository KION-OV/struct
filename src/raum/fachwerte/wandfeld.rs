//! Wandabschnitt in genau einer Kombination. EC2 verwendet die Nettoanteile
//! der Dreiecke, EC6 die tatsächlich geprüften Streifen und ihre beiden Ufer.
mod pfeiler;
use super::*;
use crate::betonwand::netz::{clip, Geometrie};
use ergebnis::Status;

#[derive(Default)]
pub(super) struct Felder {
    liste: BTreeMap<usize, Abschnitt>,
    wahl: Option<(usize, usize)>,
    pub sprung: Option<usize>,
}
struct Abschnitt {
    id: String,
    name: String,
    rand: Vec<Vec<Punkt>>,
    achsen: [Punkt; 3],
    felder: Vec<Feld>,
    pfeiler: Option<pfeiler::Gebiet>,
    faelle: Vec<Lastfall>,
    spitze: usize,
}
struct Feld {
    index: usize,
    anteil: f64,
    rand: Vec<Punkt>,
    ort: Punkt,
    randzone: &'static str,
}
struct Lastfall {
    index: usize,
    name: String,
    art: String,
    werte: Vec<Wert>,
    maximum: Option<f64>,
    schnitte: Option<pfeiler::Streifen>,
}
struct Wert {
    eta: Option<f64>,
    punkt: Option<Punkt>,
    status: Status,
    text: String,
    schnitt: [f64; 8],
}
fn grenze(v: &Value) -> String {
    match v {
        Value::Array(a) => a
            .iter()
            .filter_map(Value::as_str)
            .collect::<Vec<_>>()
            .join("\n"),
        _ => v.as_str().unwrap_or_default().into(),
    }
}
impl Felder {
    pub fn lesen(bericht: &Value, s: &Stand, m: &Netz) -> R<Self> {
        let mut res = Self::default();
        let waende = &s.betonwand.as_ref().ok_or("Wandabschnitte fehlen")?.waende;
        for (i, v) in bericht["walls"]
            .as_array()
            .ok_or("Wandbericht fehlt")?
            .iter()
            .enumerate()
        {
            let Some(faelle) = v["cases"].as_array().filter(|v| !v.is_empty()) else {
                continue;
            };
            let w = waende
                .get(i)
                .filter(|w| v["memberId"] == w.id && v["section"] == w.name)
                .ok_or("Wandabschnitt und Bericht passen nicht zusammen")?;
            let t = s
                .system
                .teile
                .iter()
                .find(|t| t.id == w.id)
                .ok_or("Tragwerksteil fehlt")?;
            let g = Geometrie::neu(w, t, m)?;
            let welt =
                |[x, y]: [f64; 2]| plus(g.null, plus(mal(g.achsen[0], x), mal(g.achsen[1], y)));
            let ring = |v: &Vec<[f64; 2]>| v.iter().copied().map(welt).collect::<Vec<_>>();
            let mut a = Abschnitt {
                id: w.id.clone(),
                name: w.name.clone(),
                rand: g.ringe.iter().map(ring).collect(),
                achsen: g.achsen,
                felder: Vec::new(),
                pfeiler: None,
                faelle: Vec::new(),
                spitze: 0,
            };
            for f in &g.felder {
                let mut rand = ring(&clip(f.dreieck.to_vec(), g.bereich));
                rand.dedup_by(|a, b| norm(minus(*a, *b)) < 1e-10);
                if rand.len() > 2 && norm(minus(rand[0], *rand.last().unwrap())) < 1e-10 {
                    rand.pop();
                }
                if rand.len() < 3 {
                    return Err("Leerer Schalenanteil".into());
                }
                let ort = mal(
                    rand.iter().copied().fold([0.; 3], plus),
                    1. / rand.len() as f64,
                );
                let randzone = if f.loch {
                    "Öffnungsbereich gesondert prüfen"
                } else if f.rand {
                    "Randzone gesondert prüfen"
                } else {
                    "Wandfeld"
                };
                a.felder.push(Feld {
                    index: f.index,
                    anteil: f.anteil,
                    rand,
                    ort,
                    randzone,
                });
            }
            let mut max = -1.;
            for fall in faelle {
                let index = fall["caseIndex"].as_u64().ok_or("Fallindex fehlt")? as usize;
                let name = m
                    .faelle
                    .get(index)
                    .filter(|n| fall["combination"]["case"] == **n)
                    .ok_or("Fallname stimmt nicht mit dem Lauf überein")?;
                let rows = fall["rows"]
                    .as_array()
                    .filter(|v| v.len() == a.felder.len())
                    .ok_or("Die Zahl der FE-Werte weicht vom Abschnitt ab.")?;
                let mut l = Lastfall {
                    index,
                    name: name.clone(),
                    art: fall["combination"]["kind"]
                        .as_str()
                        .unwrap_or_default()
                        .into(),
                    werte: Vec::new(),
                    maximum: None,
                    schnitte: None,
                };
                for (f, r) in a.felder.iter().zip(rows) {
                    if r["element"] != f.index {
                        return Err("Schalenindex stimmt nicht mit dem Wandnetz überein.".into());
                    }
                    let lokal = r.get("fieldPeak").filter(|p| p["check"].is_object());
                    let stelle = lokal.unwrap_or(r);
                    let check = &stelle["check"];
                    let punkt = lokal
                        .map(|p| {
                            serde_json::from_value::<Punkt>(p["xyzM"].clone())
                                .map_err(|_| "Ort der Feldprüfung fehlt")
                        })
                        .transpose()?;
                    let eta = check["eta"].as_f64().filter(|v| v.is_finite() && *v >= 0.);
                    let (mut status, mut text) = if !check["blocked"].is_null() {
                        (Status::Gesperrt, grenze(&check["blocked"]))
                    } else if eta.is_some_and(|x| x > 1.) {
                        (Status::Grenze, grenze(&check["unresolved"]))
                    } else if check["criteriaMet"] != true
                        || eta.is_none()
                        || check["unresolved"]
                            .as_array()
                            .is_some_and(|v| !v.is_empty())
                    {
                        (Status::Offen, grenze(&check["unresolved"]))
                    } else {
                        (Status::Wert, String::new())
                    };
                    if let Some(p) = punkt {
                        text.push_str(&format!(
                            "\nÖrtliche Prüfung XYZ {:.4?} m · {} Stellen im Zuschnitt",
                            p, stelle["stations"]
                        ));
                    }
                    if let Some(u) = r["fieldShear"]["eta"].as_f64() {
                        text.push_str(&format!("\nGetrennte Schubobergrenze {u:.4}"));
                    }
                    if status == Status::Wert
                        && (stelle["allSampleChecksAndShearBoundMet"] == false
                            || v["fieldPeak"]["variableMoments"] == true)
                    {
                        status = Status::Offen;
                        text.push_str("\nZwischenwerte und gesonderte Schubgrenze prüfen.");
                    }
                    let eta = eta.filter(|_| status != Status::Gesperrt);
                    if let Some(q) = eta {
                        l.maximum = Some(l.maximum.map_or(q, |m| m.max(q)));
                        if q > max {
                            max = q;
                            a.spitze = a.faelle.len();
                        }
                    }
                    let schnitt = serde_json::from_value(stelle["wall"].clone())
                        .map_err(|_| "Schalenschnitt unvollständig")?;
                    l.werte.push(Wert {
                        eta,
                        punkt,
                        status,
                        text,
                        schnitt,
                    });
                }
                a.faelle.push(l);
            }
            res.liste.insert(i, a);
        }
        Ok(res)
    }
    fn aktiv(&self) -> Option<(&Abschnitt, &Lastfall)> {
        let (i, j) = self.wahl?;
        let a = self.liste.get(&i)?;
        Some((a, a.faelle.get(j)?))
    }
    pub fn auswahl(&self) -> Option<(usize, usize)> {
        self.wahl
    }
    pub fn setzen(&mut self, ziel: Option<(usize, usize)>) -> R<()> {
        if ziel.is_some_and(|(i, j)| !self.liste.get(&i).is_some_and(|a| j < a.faelle.len())) {
            return Err("Abschnitt oder Kombination fehlt.".into());
        }
        self.wahl = ziel;
        Ok(())
    }
    pub fn hat(&self, i: usize) -> bool {
        self.liste.contains_key(&i)
    }
    pub fn fallname(&self) -> Option<&str> {
        self.aktiv().map(|(_, q)| q.name.as_str())
    }
    pub fn titel(&self, id: &str) -> Option<String> {
        let (a, l) = self.aktiv()?;
        if a.id != id {
            return None;
        }
        let wert = l
            .maximum
            .map_or_else(|| "offen".into(), |x| format!("η max {x:.4}"));
        Some(format!("{} · {wert}", a.name))
    }
    pub fn hinweis(&self) -> Option<String> {
        let (a, l) = self.aktiv()?;
        if let Some(q) = &l.schnitte {
            return Some(format!(
                "{} · {} · {} · {} · {}",
                a.id, a.name, l.art, l.name, q.hinweis
            ));
        }
        Some(format!(
            "{} · {} · {} · {} · FE-Anteile · Randbereiche gesondert prüfen",
            a.id, a.name, l.art, l.name
        ))
    }
    pub fn menue(&mut self, ui: &mut Ui, wahl: &mut Option<String>, fall: &mut Option<usize>) {
        if self.liste.is_empty() {
            return;
        }
        let mut neu = self.sprung.take();
        let mw = self.liste.values().any(|a| a.pfeiler.is_some());
        ui.menu_button(if mw{"Wandschnitte"}else{"Schalenwerte"},|ui|{
            ui.set_max_width(320.);
            ui.strong("Abschnitt im Wandnetz");
            if ui.selectable_label(self.wahl.is_none(),"Bauteilübersicht").clicked(){self.wahl=None;ui.close_menu();}
            ScrollArea::vertical().id_salt("Wandabschnitte").max_height(280.).show(ui,|ui|{
                for (&i,a) in &self.liste{
                    let text=format!("{} · {}",kurz(&a.id),a.name);
                    if ui.selectable_label(self.wahl.is_some_and(|x|x.0==i),text).clicked(){
                        neu=Some(i);
                        ui.close_menu();
                    }
                }
            });
            ui.separator();
            ui.small("Der Abschnitt öffnet mit dem höchsten berechneten Kennwert. Die Kombination ist umschaltbar.");
        });
        if let Some(i) = neu {
            if let Some(a) = self.liste.get(&i) {
                self.wahl = Some((i, a.spitze));
                *wahl = Some(a.id.clone());
            }
        }
        if let Some((i, j)) = self.wahl {
            let a = &self.liste[&i];
            let mut index = j;
            if ui.available_width() < 151. {
                ui.end_row();
            }
            ComboBox::from_id_salt("3d-wand-fall")
                .width(143.)
                .truncate()
                .height(260.)
                .selected_text(&a.faelle[j].name)
                .show_ui(ui, |ui| {
                    for (h, q) in a.faelle.iter().enumerate() {
                        let eta = q
                            .maximum
                            .map_or_else(|| "offen".into(), |x| format!("η {x:.4}"));
                        ui.selectable_value(&mut index, h, format!("{} · {eta}", q.name));
                    }
                });
            self.wahl = Some((i, index));
            if ui
                .button("FEM-Fall")
                .on_hover_text("Verschiebung im selben Lastfall des Gesamtmodells")
                .clicked()
            {
                *fall = Some(a.faelle[index].index);
            }
            if ui.button("Übersicht").clicked() {
                self.wahl = None;
            }
        }
    }
}

impl Felder {
    pub fn zeichnen(&self, z: &mut Szene, id: &str, achsen: bool) -> bool {
        let Some((a, l)) = self.aktiv().filter(|(a, _)| a.id == id) else {
            return false;
        };
        let basis=z.teil(id,format!("{id} · {} · {}\nWandgrenze und Öffnungen · Werte nur auf der markierten Mittelfläche",a.name,l.name),None);
        for ring in &a.rand {
            z.fang.extend(ring);
            for (&p, &q) in ring.iter().zip(ring.iter().cycle().skip(1)) {
                z.linie(p, q, [137, 153, 172], basis, 1.3);
            }
        }
        if let (Some(b), Some(q)) = (&a.pfeiler, &l.schnitte) {
            self.streifen(z, a, l, b, q, achsen);
            return true;
        }
        let mut groesse = 0.;
        let mut mitte = None;
        for (f, w) in a.felder.iter().zip(&l.werte) {
            let betrag = w
                .eta
                .map_or_else(|| w.status.text().into(), |x| format!("η {x:.4}"));
            let info=format!("{id} · {} · {} · {} · Schale {} · Anteil {:.1} %\n{betrag} · {} · {}\nNh / Nv / Nhv {:.4?} kN/m\nMh / Mv / Mhv {:.4?} kNm/m\nQh / Qv {:.4?} kN/m\n{}",a.name,l.name,l.art,f.index,100.*f.anteil,w.status.text(),f.randzone,&w.schnitt[0..3],&w.schnitt[3..6],&w.schnitt[6..8],w.text);
            let key = z.teil(id, info, None);
            if let Some(p) = w.punkt.filter(|_| w.eta.is_some() && w.eta == l.maximum) {
                z.marke(p, key, None, [255, 173, 39], "◎");
            }
            let farbe = if w.status == Status::Wert {
                mix(
                    [212, 235, 243],
                    Status::Wert.farbe(),
                    w.eta.unwrap_or_default().min(1.) as f32,
                )
            } else {
                w.status.farbe()
            };
            let mut size = 0.;
            for j in 1..f.rand.len() - 1 {
                let [p, q, r] = [f.rand[0], f.rand[j], f.rand[j + 1]];
                let d = norm(kreuz(minus(q, p), minus(r, p)));
                if d > 1e-14 {
                    z.flaechen.push(([p, q, r], farbe, key));
                    size += d;
                }
            }
            if size > groesse {
                groesse = size;
                mitte = Some(f.ort);
            }
            for (&p, &q) in f.rand.iter().zip(f.rand.iter().cycle().skip(1)) {
                z.linie(p, q, [67, 92, 115], key, 0.9);
            }
            z.beschriftung.push((f.ort, betrag, key));
        }
        if let Some(p) = mitte {
            if achsen {
                z.basis(p, a.achsen, basis);
            }
        }
        true
    }
}
impl Karte {
    pub fn abschnittstitel(&self) -> Option<String> {
        let (a, l) = self.felder.aktiv()?;
        Some(format!(
            "{} · {} · {}",
            kurz(&a.id),
            self.felder.titel(&a.id)?,
            l.name
        ))
    }
    pub fn wandwahl(&self) -> Option<(usize, usize)> {
        self.felder.auswahl()
    }
    pub fn waehlen(&mut self, wahl: Option<(usize, usize)>) -> R<()> {
        self.felder.setzen(wahl)
    }
    pub fn wandwerte(&mut self, ui: &mut Ui) {
        self.felder.menue(ui, &mut self.auswahl, &mut self.fall);
    }
    pub fn wandbild(&self, z: &mut Szene, id: &str, achsen: bool) -> bool {
        self.felder.zeichnen(z, id, achsen)
    }
}
