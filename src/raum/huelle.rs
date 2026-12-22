//! Punktweiser Vergleich abgeschlossener Ergebnisse. Eine Ordinatenhülle
//! ist keine Lastkombination. Zu jeder Probe bleibt genau ein Fall erhalten.
//! Keine zusammengesetzten Verformungs- oder Schnittgrößenvektoren.
use super::*;
use crate::system::R;
use messung::Stelle;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet, HashMap};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
enum Art {
    Min,
    Max,
    Betrag,
}
impl Art {
    fn text(self) -> &'static str {
        match self {
            Self::Min => "Minimum",
            Self::Max => "Maximum",
            Self::Betrag => "Größter Betrag",
        }
    }
    fn besser(self, v: f64, alt: f64) -> bool {
        match self {
            Self::Min => v < alt,
            Self::Max => v > alt,
            Self::Betrag => v.abs() > alt.abs(),
        }
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Auswahl {
    art: Art,
    gruppe: Option<String>,
    pub(super) achse: usize,
}
impl Auswahl {
    fn titel(&self) -> String {
        format!(
            "{} · {}",
            self.art.text(),
            self.gruppe.as_deref().unwrap_or("Alle Fälle")
        )
    }
    pub fn gueltig(&self, modus: Modus) -> bool {
        modus.result()
            && self.achse < 6
            && self
                .gruppe
                .as_ref()
                .is_none_or(|n| !n.is_empty() && n.len() < 128 && !n.chars().any(char::is_control))
    }
    fn faelle(&self, m: &Netz) -> R<Vec<usize>> {
        let liste = (0..m.faelle.len())
            .filter(|&i| self.gruppe.as_deref().is_none_or(|g| g == m.familie(i)))
            .collect::<Vec<_>>();
        if liste.is_empty() {
            return Err(format!("Keine Fälle für diese Hülle · {}", self.titel()));
        }
        Ok(liste)
    }
    pub fn pruefen(&self, m: &Netz, modus: Modus) -> R<()> {
        if !self.gueltig(modus) {
            return Err("Komponente oder Fallgruppe der Hülle prüfen.".into());
        }
        match modus {
            Modus::Schale(_) if m.schalen.is_empty() => return Err("Keine Schalen im Netz.".into()),
            Modus::Stab(_) if m.staebe.is_empty() => return Err("Keine Stäbe im Netz.".into()),
            Modus::Reaktion if m.lager.is_empty() => return Err("Keine Lager im Netz.".into()),
            _ => {}
        }
        self.faelle(m)?;
        Ok(())
    }
}
#[derive(Default)]
pub(super) struct Vergleich {
    pub aktiv: Option<Auswahl>,
    vorher: Option<(Modus, Auswahl)>,
    gruppe: Option<String>,
}
impl Vergleich {
    pub(super) fn zurueck_moeglich(&self, modus: Modus) -> bool {
        self.aktiv.is_none() && self.vorher.as_ref().is_some_and(|(m, _)| *m == modus)
    }
    pub(super) fn zurueck(&mut self, modus: Modus, achse: &mut usize) {
        if let Some((_, a)) = self.vorher.clone().filter(|(m, _)| *m == modus) {
            *achse = a.achse;
            self.wechsel(modus, Some(a));
        }
    }
    pub fn wechsel(&mut self, modus: Modus, an: Option<Auswahl>) {
        if let Some(q) = an.as_ref() {
            self.gruppe = q.gruppe.clone();
            self.vorher = None;
        } else if let Some(alt) = self.aktiv.take() {
            self.vorher = Some((modus, alt));
        }
        self.aktiv = an;
    }
    pub fn einheit(&self, modus: Modus) -> &'static str {
        if let Some(a) = self.aktiv.as_ref().filter(|_| modus == Modus::Reaktion) {
            extrem::LAGER[a.achse]
        } else {
            modus.text()
        }
    }
    pub fn titel(&self) -> String {
        self.aktiv
            .as_ref()
            .map_or_else(String::new, |a| format!("Hülle · {}", a.titel()))
    }
}
impl Raum {
    pub(crate) fn huellenstart(
        &mut self,
        m: &Netz,
        key: &str,
        art: &str,
        gruppe: Option<String>,
    ) -> R<()> {
        let art = match art {
            "min" => Art::Min,
            "max" => Art::Max,
            "betrag" => Art::Betrag,
            _ => return Err("Hülle als min, max oder betrag angeben.".into()),
        };
        let wert = Auswahl {
            art,
            gruppe,
            achse: 2,
        };
        wert.pruefen(m, self.modus)?;
        self.stand = key.into();
        self.spitzen.reaktion = wert.achse;
        self.huelle.wechsel(self.modus, Some(wert));
        Ok(())
    }
    pub(super) fn huellmenue(&mut self, ui: &mut Ui, d: &Daten) {
        let Some(m) = d.netz.filter(|_| {
            self.modus.result() && d.lauf.is_some() && !d.p.bezug.beispiel && !d.vorschau
        }) else {
            self.huelle = Default::default();
            return;
        };
        let vorher = self.huelle.aktiv.clone();
        let knopf = vorher
            .as_ref()
            .map_or_else(|| "Hülle".into(), |q| format!("Hülle · {}", q.titel()));
        ui.menu_button(knopf,|ui|{
            ui.set_width(290.);
            ui.small("Ein Wert je Stelle. Ein Klick im Modell öffnet den zugehörigen vollständigen Fall.");
            if self.huelle.aktiv.is_some() && ui.button("Zum Einzelfall").clicked(){
                self.huelle.wechsel(self.modus,None);
                ui.close_menu();
            }
            if let Some((_,a))=self.huelle.vorher.clone().filter(|(modus,_)|*modus==self.modus){
                if ui.button(format!("Zurück · {}",a.titel())).clicked(){
                    self.huelle.zurueck(self.modus,&mut self.spitzen.reaktion);
                    ui.close_menu();
                }
            }
            ui.separator();
            let gruppen=(0..m.faelle.len()).map(|i|m.familie(i)).collect::<BTreeSet<_>>();
            ComboBox::from_id_salt("gruppe_huelle").selected_text(self.huelle.gruppe.as_deref().unwrap_or("Alle Fälle"))
                .show_ui(ui,|ui|{
                    ui.selectable_value(&mut self.huelle.gruppe,None,"Alle Fälle");
                    for g in gruppen{ui.selectable_value(&mut self.huelle.gruppe,Some(g.into()),g);}
                });
            if self.modus==Modus::Reaktion{
                if !m.polster.is_empty() {
                    ui.small("Knotenhülle einschließlich FE-Anteilen der Auflagerflächen. Ganze Flächen mit Min / Max auswerten.");
                }
                ui.horizontal_wrapped(|ui|{
                    for (i,n) in extrem::LAGER.iter().enumerate(){ui.selectable_value(&mut self.spitzen.reaktion,i,*n);}
                });
            }
            ui.small("Gruppe und Komponente mit dem gewünschten Vergleich anwenden");
            for art in [Art::Min,Art::Max,Art::Betrag]{
                let a=Auswahl{art,gruppe:self.huelle.gruppe.clone(),achse:self.spitzen.reaktion};
                if ui.add_enabled(a.pruefen(m,self.modus).is_ok(), Button::new(art.text())).clicked(){
                    self.huelle.wechsel(self.modus,Some(a));
                    ui.close_menu();
                }
            }
            ui.small("Unverformtes Netz. Größter Betrag behält das Vorzeichen. Bei Gleichstand zählt der erste Fall.");
            if matches!(self.modus,Modus::Stab(_)){ui.small("Nur belegte Stationswerte. Zwischenwerte werden nicht verbunden.");}
            if matches!(self.modus,Modus::U(_))&&!m.staebe.is_empty()&&m.iteration.is_none(){
                ui.checkbox(&mut self.nur_knoten,"Nur FE-Knoten");
                if !self.nur_knoten {ui.small("Farbfelder am unverformten Stab zeigen diskrete Stationen und innere Extrema der Einzelfälle.");}
            }
            if self.modus.boden(){ui.small("Spannungs- und Wegvergleich ohne Prüfung der Grenzwerte.");}
        }).response.on_hover_text("Mehrere Fälle an jeder Stelle vergleichen");
        if self.huelle.aktiv.is_some() && ui.button("Einzelfall").clicked() {
            self.huelle.wechsel(self.modus, None);
        }
        if vorher != self.huelle.aktiv {
            self.spitzen.pin = None;
            self.messung = Default::default();
            self.hinweis.clear();
        }
    }
}

#[derive(Clone, Copy)]
struct Probe {
    wert: f64,
    fall: usize,
    stelle: Stelle,
}
struct Vergleichsfeld<'a> {
    m: &'a Netz,
    l: &'a Lauf,
    modus: Modus,
    auswahl: &'a Auswahl,
    faelle: Vec<usize>,
    bereich: [f64; 2],
}
impl Vergleichsfeld<'_> {
    fn pruefe(&mut self, stelle: Stelle, wert: impl Fn(usize, &Fall) -> Option<f64>) -> R<Probe> {
        let mut top = None::<Probe>;
        for &i in &self.faelle {
            let v = wert(i, &self.l.faelle[i])
                .filter(|x| x.is_finite())
                .ok_or_else(|| {
                    format!("Hülle unvollständig · {} · {stelle:?}", self.m.faelle[i])
                })?;
            if top.is_none_or(|p| self.auswahl.art.besser(v, p.wert)) {
                top = Some(Probe {
                    wert: v,
                    fall: i,
                    stelle,
                });
            }
        }
        let p = top.ok_or("Hülle ohne Fälle")?;
        self.bereich[0] = self.bereich[0].min(p.wert);
        self.bereich[1] = self.bereich[1].max(p.wert);
        Ok(p)
    }
    fn peak(&self) -> f64 {
        self.bereich[0].abs().max(self.bereich[1].abs()).max(1e-15)
    }
    fn farbe(&self, p: Probe) -> Rgb {
        match self.modus {
            t if t.betragsskala() => szene::betrag(p.wert / self.peak()),
            Modus::Sohldruck | Modus::Setzung => boden::farbe(p.wert, self.bereich),
            _ => szene::farbe(p.wert, self.peak()),
        }
    }
    fn id(&self, z: &mut Szene, name: &str, text: &str, p: Probe) -> u32 {
        let fall = &self.m.faelle[p.fall];
        let titel = if name.is_empty() {
            text.into()
        } else {
            format!("{name} · {text}")
        };
        let einheit = if self.modus == Modus::Reaktion {
            extrem::LAGER[self.auswahl.achse]
        } else {
            self.modus.text()
        };
        let id=z.teil(name,format!("{titel}\nHülle · {} · {einheit} · {:.6}\n{fall} · Klick öffnet den vollständigen Fall",self.auswahl.art.text(),p.wert),None);
        z.probe(id, p.stelle);
        z.obj[id as usize - 1].massgebend = Some(p.fall);
        id
    }
}

#[derive(Clone, Copy)]
struct Station {
    probe: Probe,
    t: f64,
}
impl Vergleichsfeld<'_> {
    // Alle Fälle an derselben Stelle vergleichen. Die Vereinigung der
    // Einzelfallextrema enthält auch das globale Minimum und Maximum.
    // Zur Anzeige ergänzen wir feste Stützstellen. Eine Verformungsfigur
    // aus Bewegungen verschiedener Fälle wäre kein zulässiger Zustand.
    fn feldwege(&mut self, z: &mut Szene, j: usize) -> R<Vec<Vec<Station>>> {
        let m = self.m;
        let l = self.l;
        let mut aus = vec![vec![]; m.staebe.len()];
        let mut budget = 8_000_000usize;
        let mut marken = 250_000usize;
        let mut fehlt = 0;
        for (i, teil) in aus.iter_mut().enumerate() {
            let mut linien = vec![None; m.faelle.len()];
            let mut t = (1..16).map(|k| k as f64 / 16.).collect::<Vec<_>>();
            let mut gueltig = true;
            for &fall in &self.faelle {
                let Some(linie) = biegelinie::Linie::neu(m, &l.faelle[fall], fall, i) else {
                    gueltig = false;
                    break;
                };
                t.extend(linie.innen(j));
                linien[fall] = Some(linie);
            }
            if !gueltig {
                fehlt += 1;
                continue;
            }
            t.sort_by(f64::total_cmp);
            t.dedup_by(|a, b| (*a - *b).abs() < 1e-10);
            let aufwand = t.len().saturating_mul(self.faelle.len());
            if aufwand > budget || t.len() > marken {
                return Err("Zu viele Feldvergleiche für die 3D-Hülle. Eine einzelne Fallfamilie oder „Nur FE-Knoten“ wählen.".into());
            }
            budget -= aufwand;
            marken -= t.len();
            for x in t {
                let p = self.pruefe(Stelle::Feld(i, x), |k, _| {
                    Some(biegelinie::wert(linien[k]?.u(x), j))
                })?;
                teil.push(Station { probe: p, t: x });
            }
            z.biegelinien += 1;
        }
        if fehlt > 0 {
            z.offen.push(format!(
                "{fehlt} Stabelemente ohne vollständige Feldrekonstruktion · nur Knotenwerte."
            ));
        }
        Ok(aus)
    }
    fn stabwerte(&mut self, z: &mut Szene, k: &Raum, d: &Daten, j: usize) -> R<Vec<Vec<Station>>> {
        let m = self.m;
        let l = self.l;
        let mut werte = vec![vec![]; m.staebe.len()];
        let mut gruppen = BTreeMap::<&str, Vec<usize>>::new();
        for (i, (_, _, _, _, name)) in m.staebe.iter().enumerate() {
            gruppen.entry(name).or_default().push(i);
        }
        let mut zahl = 0;
        for t in &d.system.teile {
            let Some(ids) = gruppen.remove(t.id.as_str()) else {
                continue;
            };
            if !k.enden && zahl <= 250000 {
                match crate::stabschnitt::auswerten(t, m, l, &ids) {
                    Ok(reihe) => {
                        let erster = reihe.cases.first().ok_or("Keine Stabfälle")?;
                        let mut start = HashMap::new();
                        if reihe.cases.len() != m.faelle.len()
                            || reihe.cases.iter().zip(&m.faelle).any(|(q, n)| {
                                q.case != *n || q.samples.len() != erster.samples.len()
                            })
                        {
                            return Err(format!("{} · Stationsbezug uneindeutig", t.id));
                        }
                        for (a, ref_s) in erster.samples.iter().enumerate() {
                            let e = ref_s.element_index;
                            let (u, v, ..) = m.staebe[e];
                            let x = ref_s.x_m;
                            let x0 = *start.entry(e).or_insert(x);
                            let pos = (x - x0) / norm(minus(m.punkte[u], m.punkte[v]));
                            let p = self.pruefe(Stelle::Schnitt(e, x), |i, _| {
                                let q = &reihe.cases[i].samples[a];
                                (q.element_index == e && q.x_m == x && q.side == ref_s.side)
                                    .then_some(q.values[j])
                            })?;
                            werte[e].push(Station {
                                probe: p,
                                t: pos.clamp(0., 1.),
                            });
                        }
                        zahl += erster.samples.len();
                    }
                    Err(e) => z.offen.push(format!("{} · nur Endordinaten · {e}", t.id)),
                }
            } else if !k.enden && zahl > 250000 {
                z.offen
                    .push("Über 250.000 Stationen · weitere Stäbe nur mit Endordinaten".into());
                break;
            }
        }
        z.stationen = zahl;
        for (i, reihe) in werte.iter_mut().enumerate() {
            if !reihe.is_empty() {
                continue;
            }
            for ende in [false, true] {
                let p = self.pruefe(Stelle::Ende(i, ende), |_, f| {
                    let q = f.enden.get(i)?;
                    Some(if ende { q[j + 6] } else { -q[j] })
                })?;
                reihe.push(Station {
                    probe: p,
                    t: if ende { 1. } else { 0. },
                });
            }
        }
        Ok(werte)
    }
    fn zeichnen(&mut self, z: &mut Szene, k: &Raum, d: &Daten, wahl: Option<&str>) -> R<()> {
        let m = self.m;
        let modus = self.modus;
        let mut knoten = HashMap::new();
        let mut platten = Vec::new();
        let mut staebe = Vec::new();
        let mut beschriftung = String::new();
        let mut signal = BTreeSet::new();
        let mut bett = None;
        match modus {
            Modus::U(_) | Modus::Drehung(_) => {
                for i in 0..m.punkte.len() {
                    let v = self.pruefe(Stelle::Knoten(i), |_, f| match modus {
                        Modus::U(j) => Some(biegelinie::wert(*f.u.get(i)?, j)),
                        Modus::Drehung(j) => Some(f.drehung.get(i)?[j]),
                        _ => None,
                    })?;
                    knoten.insert(i, v);
                }
                if let Modus::U(j) = modus {
                    if !k.nur_knoten && !m.staebe.is_empty() && m.iteration.is_none() {
                        staebe = self.feldwege(z, j)?;
                    }
                }
                beschriftung.push_str(if z.biegelinien > 0 {
                    "FE-Knoten und Stabstationen mit Einzelfallextrema"
                } else if m.staebe.is_empty() || matches!(modus, Modus::Drehung(_)) {
                    "FE-Knoten"
                } else {
                    "FE-Knoten · ohne Feldwege"
                });
            }
            Modus::Schale(j) => {
                for i in 0..m.schalen.len() {
                    platten.push(self.pruefe(Stelle::Schale(i), |_, f| {
                        Some(schalen::lesen(m, f, i, j)?.wert)
                    })?);
                }
                beschriftung.push_str(schalen::quelle(j));
            }
            Modus::Stab(j) => {
                staebe = self.stabwerte(z, k, d, j)?;
                beschriftung.push_str(if z.stationen > 0 {
                    "Einzelne Stationen · keine Zwischenwerte"
                } else {
                    "Nur Elementenden"
                });
            }
            Modus::Reaktion => {
                let j = self.auswahl.achse;
                for (idx, &i) in m.lager.iter().enumerate() {
                    let q = self.pruefe(Stelle::Reaktion(i), |_, f| Some(f.lager.get(idx)?[j]))?;
                    knoten.insert(i, q);
                }
                beschriftung.push_str("FE-Knoten · ");
                beschriftung.push_str(extrem::LAGER[j]);
            }
            Modus::Sohldruck | Modus::Setzung => {
                let familien = (0..m.faelle.len())
                    .map(|i| m.familie(i))
                    .collect::<Vec<_>>();
                let lager = boden::netz(d.system, m)?;
                for (&i, l) in &lager {
                    let p = self.pruefe(Stelle::Boden(i), |fall, f| {
                        Some(l.wert(f, modus, familien[fall])?.wert)
                    })?;
                    let zug = self.faelle.iter().any(|&fall| {
                        l.wert(&self.l.faelle[fall], modus, familien[fall])
                            .is_some_and(|q| q.zug)
                    });
                    if zug {
                        signal.insert(i);
                    }
                    knoten.insert(i, p);
                }
                beschriftung.push_str("Bettung · ohne Grenzvergleich");
                if !signal.is_empty() {
                    z.offen.push(format!("Kontakt prüfen · an {} Knoten tritt in mindestens einem Vergleichsfall Zug auf",signal.len()));
                }
                bett = Some(lager);
            }
            _ => return Err("Keine Hülle für diese Komponente".into()),
        }
        if !self.bereich.iter().all(|v| v.is_finite()) {
            return Err("Keine Messstellen vorhanden".into());
        }
        z.bereich = Some(self.bereich);
        z.lastinfo = Some(format!(
            "{} Fälle · {beschriftung} · Klick öffnet den maßgebenden Fall",
            self.faelle.len()
        ));
        let sichtbar: BTreeSet<_> = d
            .system
            .teile
            .iter()
            .filter(|t| k.sichtbar(t, wahl))
            .map(|t| t.id.as_str())
            .collect();
        let mut namen = BTreeSet::new();
        let mut punkte = BTreeSet::new();
        let mut sektoren = HashMap::new();
        let mut knotenid = |z: &mut Szene, i: usize, name: &str| {
            let p = knoten.get(&i).copied()?;
            let key = *sektoren
                .entry((i, name.to_owned()))
                .or_insert_with(|| self.id(z, name, &format!("K{i}"), p));
            Some((self.farbe(p), key))
        };
        let grau = [161, 178, 193];
        let rand = [95, 122, 142];
        for (i, (q, _, name)) in m.schalen.iter().enumerate() {
            if !sichtbar.contains(name.as_str()) {
                continue;
            }
            punkte.extend(q.iter().copied());
            let winkel = q.iter().map(|&i| m.punkte[i]).collect::<Vec<_>>();
            let ort = mal(
                winkel.iter().copied().fold([0.; 3], plus),
                1. / winkel.len() as f64,
            );
            if namen.insert(name) {
                z.namen.push((ort, name.clone()));
            }
            let fall = platten.get(i).copied();
            let id = if let Some(p) = fall {
                let mut text = format!("Schale {i}");
                let mut pos = ort;
                if let Modus::Schale(j) = modus {
                    let v = schalen::lesen(m, &self.l.faelle[p.fall], i, j)
                        .ok_or("Schalenkarte ist unvollständig.")?;
                    if let Some(k) = v.ecke {
                        pos = m.punkte[k]
                    }
                    if let Some([a, b]) = v.kante {
                        pos = mitte(m.punkte[a], m.punkte[b]);
                    }
                    if j >= 10 {
                        text.push_str(&format!("\n{}", v.detail()))
                    }
                }
                let id = self.id(z, name, &text, p);
                z.zahlen.push((pos, p.wert, id));
                id
            } else {
                z.teil(name, format!("{name} · Schale {i}"), None)
            };
            let sektoren = matches!(modus, Modus::U(_) | Modus::Drehung(_))
                || q.len() == 3
                    && bett.as_ref().is_some_and(|b| {
                        q.iter().all(|i| b.get(i).is_some_and(|k| k.name == name))
                    });
            for j in 1..q.len() - 1 {
                let ix = [0, j, j + 1];
                if let Some(p) = fall {
                    z.flaechen.push((ix.map(|a| winkel[a]), self.farbe(p), id));
                } else if sektoren {
                    let c = mal(ix.iter().map(|&a| winkel[a]).fold([0.; 3], plus), 1. / 3.);
                    for l in 0..3 {
                        let [a, b, e] = [ix[l], ix[(l + 1) % 3], ix[(l + 2) % 3]];
                        let (col, key) = knotenid(z, q[a], name).ok_or("Knotenwert fehlt")?;
                        z.vier(
                            [
                                winkel[a],
                                mitte(winkel[a], winkel[b]),
                                c,
                                mitte(winkel[a], winkel[e]),
                            ],
                            col,
                            key,
                        );
                    }
                }
            }
            for (p, q) in winkel.iter().zip(winkel.iter().cycle().skip(1)) {
                z.linie(
                    *p,
                    *q,
                    if fall.is_some() || sektoren {
                        rand
                    } else {
                        grau
                    },
                    id,
                    0.8,
                );
            }
            if k.achsen {
                if let Some(b) = m.basis(i, name) {
                    z.basis(ort, *b, id);
                }
            }
        }

        let (_, durchmesser) = szene::grenzen(m.punkte.iter().copied());
        let faktor =
            durchmesser * 0.105 * (if k.diagramm > 0. { k.diagramm } else { 1. }) / self.peak();
        for (i, (a, b, _, _, name)) in m.staebe.iter().enumerate() {
            if !sichtbar.contains(name.as_str()) {
                continue;
            }
            let (u, v) = (m.punkte[*a], m.punkte[*b]);
            punkte.extend([*a, *b]);
            if namen.insert(name) {
                z.namen.push((mitte(u, v), name.clone()));
            }
            let id = z.teil(name, format!("{name} · Stab E{i}"), None);
            let basis = crate::stabschnitt::achsen(minus(v, u));
            if k.achsen {
                z.basis(mitte(u, v), basis, id);
            }
            if let Modus::Stab(j) = modus {
                z.linie(u, v, szene::DUNKEL, id, 1.8);
                let richtung = basis[if matches!(j, 1 | 5) { 1 } else { 2 }];
                for &Station { probe: p, t } in &staebe[i] {
                    let ort = plus(u, mal(minus(v, u), t));
                    let ziel = plus(ort, mal(richtung, p.wert * faktor));
                    let text = match p.stelle {
                        Stelle::Schnitt(_, x) => format!("E{i} · x = {x:.5} m"),
                        Stelle::Ende(_, ende) => {
                            format!("E{i} · {}", if ende { "Ende B" } else { "Anfang A" })
                        }
                        _ => unreachable!(),
                    };
                    let key = self.id(z, name, &text, p);
                    z.linie(ort, ziel, self.farbe(p), key, 2.1);
                    z.marke(ziel, key, None, self.farbe(p), "·");
                    z.zahlen.push((ziel, p.wert, key));
                }
            } else if matches!(modus, Modus::U(_))
                && staebe.get(i).is_some_and(|werte| !werte.is_empty())
            {
                let werte = &staebe[i];
                let pos = |t: f64| plus(u, mal(minus(v, u), t));
                let laenge = norm(minus(v, u));
                let mut start = 0.;
                for (j, p) in werte.iter().enumerate() {
                    let links = 0.5 * (start + p.t);
                    let rechts = 0.5 * (p.t + werte.get(j + 1).map_or(1., |q| q.t));
                    let text = format!("E{i} · {:.5} m ab Elementanfang", p.t * laenge);
                    let key = self.id(z, name, &text, p.probe);
                    z.linie(pos(links), pos(rechts), self.farbe(p.probe), key, 4.2);
                    z.zahlen.push((pos(p.t), p.probe.wert, key));
                    start = p.t;
                }
                for (k, von, bis) in [(*a, 0., werte[0].t * 0.5), (*b, (1. + start) * 0.5, 1.)] {
                    let (farbe, key) = knotenid(z, k, name).ok_or("Stabknoten fehlt")?;
                    z.linie(pos(von), pos(bis), farbe, key, 4.2);
                }
            } else if matches!(modus, Modus::U(_) | Modus::Drehung(_)) {
                for (i, q) in [(*a, u), (*b, v)] {
                    let (farbe, key) = knotenid(z, i, name).ok_or("Stabknoten fehlt")?;
                    z.linie(q, mitte(u, v), farbe, key, 4.2);
                }
            } else {
                z.linie(u, v, grau, id, 1.4);
            }
        }

        if !k.ohne_lager && !modus.boden() && modus != Modus::Reaktion {
            for &i in &m.lager {
                if punkte.contains(&i) {
                    let id = z.teil("", format!("Lager K{i} · {}", ort(m.punkte[i])), None);
                    z.marke(
                        m.punkte[i],
                        id,
                        None,
                        [0, 135, 105],
                        szene::lagerzeichen(m, i),
                    );
                }
            }
        }
        for i in punkte {
            let Some(&v) = knoten.get(&i) else { continue };
            let ort = m.punkte[i];
            let name = bett.as_ref().and_then(|b| b.get(&i)).map_or("", |q| q.name);
            if !name.is_empty() && !sichtbar.contains(name) {
                continue;
            }
            let (col, key) = knotenid(z, i, name).ok_or("Knotenwert fehlt")?;
            z.zahlen.push((ort, v.wert, key));
            if modus == Modus::Reaktion {
                let j = self.auswahl.achse;
                z.marke(ort, key, None, col, szene::lagerzeichen(m, i));
                if v.wert.abs() > 1e-10 {
                    let mut kraft = [0.; 3];
                    kraft[j % 3] = v.wert;
                    z.marke(ort, key, Some(kraft), col, if j < 3 { "R" } else { "M" });
                }
            } else {
                z.marke(ort, key, None, col, "·");
                if signal.contains(&i) {
                    z.marke(ort, key, None, [184, 52, 55], "○");
                }
            }
        }
        Ok(())
    }
}
impl Szene {
    pub(super) fn huellbild(
        &mut self,
        k: &Raum,
        d: &Daten,
        m: &Netz,
        a: &Auswahl,
        wahl: Option<&str>,
    ) -> R<()> {
        a.pruefen(m, k.modus)?;
        let l = d.lauf.ok_or("Kein Gesamtlauf")?;
        if l.faelle.len() != m.faelle.len() {
            return Err("Unvollständige Ergebnisse".into());
        }
        self.fallnamen = m.faelle.clone();
        let mut v = Vergleichsfeld {
            m,
            l,
            modus: k.modus,
            auswahl: a,
            faelle: a.faelle(m)?,
            bereich: [f64::INFINITY, f64::NEG_INFINITY],
        };
        v.zeichnen(self, k, d, wahl)
    }
}
