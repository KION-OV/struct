use crate::{
    anschluss::{Anschluss, Stelle},
    anzeige::*,
    bilanz::Rolle,
    design::*,
    entwurf::Stand,
    fem::{self, Lauf, Netz, Punkt},
    plan::Plan,
    system::*,
};
use eframe::egui::*;
use serde_json::{json, Value};
use std::sync::{
    atomic::{AtomicBool, Ordering},
    mpsc::{channel, Receiver},
    Arc,
};

use crate::netzpruefung::kontrolle;

pub(crate) struct Ergebnis {
    pub(crate) m: Netz,
    pub(crate) l: Lauf,
    pub(crate) teile: crate::bauwerkslauf::bauteile::Katalog,
    pub(crate) wege: crate::tragweg::Bericht,
    pub(crate) eingang: crate::lastmanager::eingang::Pruefung,
    pub(crate) eigentest: Option<Value>,
    pub(crate) beben: Option<crate::erdbeben::ersatz::Bericht>,
    pub(crate) schnitte: crate::bauwerkslauf::schnitte::Bericht,
    pub(crate) vergleich: Option<kontrolle::Bericht>,
}
impl Ergebnis {
    fn rechnen(
        m: Arc<Netz>,
        s: &System,
        kontrolle: Option<&kontrolle::Zweitnetz>,
        key: &str,
        stop: &AtomicBool,
    ) -> R<Self> {
        let mut l = fem::mit_abbruch(&m, false, stop)?;
        let eingang = crate::lastmanager::eingang::Pruefung::neu(s, &m, &l, key, stop)?;
        let beben = crate::erdbeben::ersatz::auswerten(s, key, &m, &l, stop)?;
        let schnitte = crate::bauwerkslauf::schnitte::Bericht::neu(s, key, &m, &l, stop)?;
        if let Some(q) = &schnitte.shear_recovery {
            q.verbinden(&mut l)?;
        }
        let vergleich = kontrolle
            .map(|z| kontrolle::rechnen(s, key, &m, &l, z, stop, &schnitte))
            .transpose()?;
        if let Some(z) = &vergleich {
            z.farbwerte(&m, &mut l)?;
        }
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        let teile = crate::bauwerkslauf::bauteile::Katalog::neu(s, &m, &l, key, stop)?;
        let wege = crate::tragweg::Bericht::neu(s, key, &m, &l, stop)?;
        let eigentest = crate::erdbeben::vergleich::berechnen(s, &m, key, stop);
        if stop.load(Ordering::Relaxed) {
            return Err("Rechnung abgebrochen.".into());
        }
        Ok(Self {
            eigentest,
            eingang,
            wege,
            teile,
            m: Arc::try_unwrap(m).unwrap_or_else(|x| (*x).clone()),
            l,
            beben,
            schnitte,
            vergleich,
        })
    }
}
#[derive(Default)]
pub struct Platz {
    probe_mode: usize,
    referenz: crate::referenz::Sicht,
    tragweg: crate::tragweg::Sicht,
    lastmanager: crate::lastmanager::Sicht,
    bauwerk: crate::bauwerkslauf::Sicht,
    bebenziel: Option<(String, usize, crate::raum::Modus)>,
    feldsicht: crate::bauwerkslauf::bemessung::Sicht,
    sohlen: crate::sohllinie::Sicht,
    pruefplan: crate::nachweisplan::Sicht,
    pruefvorschlag: crate::nachweisplan::Vorgaben,
    vorlauf: crate::bauwerkslauf::Vorlauf,
    gebaeude: crate::gebaeude::Sicht,
    stuetzen: crate::druckglied::Sicht,
    stahlbau: crate::stahlbau::Sicht,
    holzbau: crate::holzbau::Sicht,
    holzdetails: crate::holzdetails::Sicht,
    holzdecke: crate::holzdecke::Sicht,
    holztafel: crate::holztafel::Sicht,
    betontraeger: crate::betontraeger::Sicht,
    kaltprofil: crate::kaltprofil::Sicht,
    betonwand: crate::betonwand::Sicht,
    stabwerk: crate::stabwerk::Sicht,
    vorspannung: crate::vorspannung::Sicht,
    stuetzenfuss: crate::stuetzenfuss::Sicht,
    blech: crate::blech::Sicht,
    erdbeben: crate::erdbeben::Sicht,
    bebenraum: crate::bebenraum::Sicht,
    knicklast: crate::knicklast::Sicht,
    gruendung: crate::gruendung::Sicht,
    baugrund: crate::baugrund::Sicht,
    pfahlgruppe: crate::pfahlgruppe::Sicht,
    stahlermuedung: crate::stahlermuedung::Sicht,
    brettsperrholz: crate::brettsperrholz::Sicht,
    stuetzwand: crate::stuetzwand::Sicht,
    aluminium: crate::aluminium::Sicht,
    stahlanschluss: crate::stahlanschluss::Sicht,
    holzbrand: crate::holzbrand::Sicht,
    verbund: crate::verbund::Sicht,
    mauerwerk: crate::mauerwerk::Sicht,
    stahlbrand: crate::stahlbrand::Sicht,
    holzanschluss: crate::holzanschluss::Sicht,
    betonbrand: crate::betonbrand::Sicht,
    schnitte: crate::stabschnitt::Anzeige,
    pub ebene: usize,
    pub meldung: String,
    auswahl: usize,
    fall: usize,
    netz: Option<(String, Arc<Netz>)>,
    zweitnetz: Option<Arc<kontrolle::Zweitnetz>>,
    lauf: Option<(String, Receiver<R<Ergebnis>>, Arc<AtomicBool>)>,
    fertig: Option<(String, Ergebnis)>,
    vorschlag: Option<(String, System)>,
    feldvorschlag: Vec<crate::bauwerkslauf::bemessung::Feld>,
    sohlenvorschlag: Vec<crate::sohllinie::Linie>,
    ki: Option<(String, Receiver<R<crate::agent::Reaktion>>)>,
    fokus: bool,
    frage: String,
    verlauf: Vec<(String, String)>,
    eingabe: String,
    dienst: String,
    seite: usize,
    pfad: String,
    geprueft: bool,
    zuvor: Option<(
        String,
        String,
        std::collections::BTreeMap<(String, String), f64>,
    )>,
    studien: Vec<crate::netzpruefung::Studie>,
    netzform: crate::netzpruefung::Kennwerte,
    blick: crate::fach::Fach,
}
impl Drop for Platz {
    fn drop(&mut self) {
        if let Some((_, _, stop)) = &self.lauf {
            stop.store(true, Ordering::Relaxed)
        }
    }
}
pub(crate) fn punkt(ui: &mut Ui, name: &str, q: &mut Punkt) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for (d, x) in ["X ", "Y ", "Z "].into_iter().zip(q) {
            ui.add(DragValue::new(x).prefix(d).speed(0.01).max_decimals(6));
        }
    });
}
fn option(ui: &mut Ui, name: &str, x: &mut Option<f64>) {
    let mut ok = x.is_some();
    if ui.checkbox(&mut ok, name).changed() {
        *x = ok.then_some(0.)
    }
    if let Some(v) = x {
        ui.add(DragValue::new(v).speed(0.01));
    }
}
fn ring(ui: &mut Ui, r: &mut Vec<Punkt>) {
    let mut weg = None;
    let mut neu = None;
    for (i, q) in r.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            punkt(ui, &format!("P{}", i + 1), q);
            ui.horizontal_wrapped(|ui| {
                if ui.small_button("Danach einfügen").clicked() {
                    neu = Some(i)
                }
                if ui.small_button("Punkt entfernen").clicked() {
                    weg = Some(i)
                }
            });
        });
    }
    if let Some(i) = neu {
        let a = r[i];
        let b = r[(i + 1) % r.len()];
        r.insert(i + 1, std::array::from_fn(|j| (a[j] + b[j]) / 2.));
    }
    if let Some(i) = weg {
        r.remove(i);
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Ecke ergänzen").clicked() {
            r.push(r.last().copied().unwrap_or_default());
        }
        if ui.button("Umlauf wenden").clicked() && r.len() > 1 {
            r[1..].reverse();
        }
    });
}
fn bauteil(ui: &mut Ui, t: &mut Körper, quelle: bool) {
    ui.horizontal_wrapped(|ui| {
        ui.label("Kennung");
        ui.add_enabled(!quelle, TextEdit::singleline(&mut t.id).desired_width(120.));
        ui.label("Geschoss");
        ui.add(TextEdit::singleline(&mut t.geschoss).desired_width(90.));
        ui.checkbox(&mut t.gesperrt, "Für den KI-Agenten sperren");
    });
    ui.horizontal_wrapped(|ui| {
        for r in [
            Rolle::Offen,
            Rolle::Tragend,
            Rolle::Nichttragend,
            Rolle::Ersetzt,
        ] {
            ui.selectable_value(&mut t.rolle, r, format!("{r:?}"));
        }
    });
    if t.rolle == Rolle::Ersetzt {
        ui.label("Tragende Ersatz-ID");
        ui.text_edit_singleline(&mut t.ersatz);
    }
    if t.rolle == Rolle::Tragend {
        ui.horizontal_wrapped(|ui| {
            ui.selectable_value(&mut t.flaeche, false, "Stabachse");
            ui.selectable_value(&mut t.flaeche, true, "Mittelfläche");
            if t.kontur.is_empty() {
                let mut aktiv = t.punkte.is_some();
                if ui.checkbox(&mut aktiv, "Geometrie in m").changed() {
                    t.punkte = aktiv.then_some([[0.; 3]; 2]);
                }
            }
        });
        if let Some([a, b]) = &mut t.punkte {
            if t.flaeche {
                ui.label(txt(
                    "Gegenüberliegende Ecken · horizontal oder vertikale Wand",
                ));
            }
            punkt(ui, "A", a);
            punkt(ui, "B", b);
        }
        if t.bogen.is_some() || t.grenzen().is_some() && (!t.flaeche || !t.kontur.is_empty()) {
            let mut aktiv = t.bogen.is_some();
            if ui
                .checkbox(&mut aktiv, "Quadratische Bézierkurve")
                .changed()
            {
                t.bogen = if aktiv {
                    t.grenzen().map(|[a, b]| crate::kurve::Bogen {
                        kontrolle: plus(a, b).map(|x| x / 2.),
                        segmente: 8,
                        mantel: false,
                    })
                } else {
                    None
                };
            }
            if let Some(b) = &mut t.bogen {
                punkt(ui, "Kontrollpunkt in m", &mut b.kontrolle);
                ui.add(
                    DragValue::new(&mut b.segmente)
                        .range(2..=128)
                        .prefix("Abschnitte "),
                );
                if t.flaeche {
                    ui.checkbox(&mut b.mantel, "Mantel zwischen zwei gebogenen Kanten");
                    ui.label(txt("Die Kurve ersetzt die erste Kante. Beim Mantel verschiebt sich die Kurve parallel zur vierten Ecke. Rechteckige Öffnungen im ebenen Ausgangsviereck eintragen."));
                }
            }
            if let Some(b) = &t.bogen {
                match b.punkte(t) {
                    Ok((q, d)) => {
                        ui.label(format!(
                            "Sehnenzug {:.4} m · maximale Abweichung ≤ {:.3} mm",
                            q.windows(2)
                                .map(|p| fem::norm(minus(p[1], p[0])))
                                .sum::<f64>(),
                            1000. * d
                        ));
                        ui.collapsing("Abschnittspunkte vor Versatz", |ui| {
                            for p in q {
                                ui.monospace(format!("{p:.6?}"));
                            }
                        });
                    }
                    Err(e) => {
                        ui.label(e);
                    }
                }
            }
        }
        if !t.kontur.is_empty() {
            ui.label(txt(
                "Rand in m · Punkte der Reihe nach. Erste Kante definiert x, Umlauf die Normale.",
            ));
            ui.push_id("aussen", |ui| ring(ui, &mut t.kontur));
            if ui.button("Kontur entfernen").clicked() {
                t.kontur.clear();
            }
        } else if t.flaeche && ui.button("Polygonrand bearbeiten").clicked() {
            t.kontur = t
                .punkte
                .take()
                .map(crate::polygon::rechteck)
                .unwrap_or_else(|| vec![[0.; 3]; 3]);
        }
        if t.flaeche || !t.aussparungen.is_empty() {
            let mut entfernen = None;
            for (i, r) in t.aussparungen.iter_mut().enumerate() {
                ui.push_id(("ring", i), |ui| {
                    ui.collapsing(
                        format!("Öffnungsrand {} · {} Ecken", i + 1, r.len()),
                        |ui| {
                            ring(ui, r);
                            if ui.button("Öffnungsrand entfernen").clicked() {
                                entfernen = Some(i);
                            }
                        },
                    );
                });
            }
            if let Some(i) = entfernen {
                t.aussparungen.remove(i);
            }
            if ui.button("Polygonale Öffnung ergänzen").clicked() {
                t.aussparungen.push(vec![[0.; 3]; 3]);
            }
        }
        if t.flaeche || !t.loecher.is_empty() {
            let mut weg = None;
            for (i, [a, b]) in t.loecher.iter_mut().enumerate() {
                ui.push_id(i, |ui| {
                    punkt(ui, "Öffnung A", a);
                    punkt(ui, "Öffnung B", b);
                    if ui.button("Öffnung entfernen").clicked() {
                        weg = Some(i)
                    }
                });
            }
            if let Some(i) = weg {
                t.loecher.remove(i);
            }
            if ui.button("Öffnung ergänzen").clicked() {
                t.loecher.push([[0.; 3]; 2]);
            }
        }
        ui.horizontal_wrapped(|ui| {
            ui.label(if t.flaeche { "Dicke" } else { "Breite" });
            ui.add(DragValue::new(&mut t.b).speed(0.001).suffix(" m"));
            if !t.flaeche {
                ui.label("Höhe");
                ui.add(DragValue::new(&mut t.h).speed(0.001).suffix(" m"));
            }
            let mut v = t.versatz.is_some();
            if ui.checkbox(&mut v, "Geometrieversatz festlegen").changed() {
                t.versatz = v.then_some([0.; 3]);
            }
        });
        if let Some(v) = &mut t.versatz {
            punkt(ui, "Verschiebung der Achse oder Fläche · m", v);
        }
        if !t.flaeche {
            if t.kaltprofil.is_none() && t.beton_gurt.is_none() {
                crate::stahlbau::profil_ui(ui, t);
            }
            if t.stahlprofil.is_none() && t.beton_gurt.is_none() || t.kaltprofil.is_some() {
                crate::kaltprofil::profil_ui(ui, t);
            }
            if t.stahlprofil.is_none() && t.kaltprofil.is_none() || t.beton_gurt.is_some() {
                crate::betontraeger::profil_ui(ui, t);
            }
        } else if (t.g_gpa.is_some()
            || t.stahlprofil.is_some()
            || t.beton_gurt.is_some()
            || t.kaltprofil.is_some())
            && ui
                .button("Stabprofil und gesonderten Schubmodul für Schale entfernen")
                .clicked()
        {
            t.g_gpa = None;
            t.stahlprofil = None;
            t.beton_gurt = None;
            t.kaltprofil = None;
        }
        ui.horizontal_wrapped(|ui| {
            ui.label("Baustoff");
            ui.add(TextEdit::singleline(&mut t.material).desired_width(110.));
            ui.label("E");
            ui.add(DragValue::new(&mut t.e_gpa).speed(0.1).suffix(" GPa"));
            option(ui, "ν", &mut t.nu);
            option(ui, "Wichte · kN/m³", &mut t.wichte);
        });
        if t.flaeche || t.bettung.is_some() {
            crate::bettung::eingabe(ui, t);
        }
        if !t.flaeche {
            ui.horizontal_wrapped(|ui| {
                option(ui, "Schubmodul G für Torsion · GPa", &mut t.g_gpa);
                if t.g_gpa.is_none() {
                    ui.weak("Aus E und ν bestimmt");
                }
            });
            if t.stahlprofil.is_some()
                || t.g_gpa.is_some()
                || t.beton_gurt.is_some()
                || t.kaltprofil.is_some()
            {
                match t.stabwerte() {
                    Ok([a, iy, iz, j, g]) => {
                        ui.label(format!(
                            "A {:.3} cm² · Iy {:.2} cm⁴ · Iz {:.2} cm⁴ · J {:.2} cm⁴ · G {:.4} GPa",
                            a * 1e4,
                            iy * 1e8,
                            iz * 1e8,
                            j * 1e8,
                            g / 1e6
                        ));
                    }
                    Err(e) => {
                        ui.colored_label(ui.visuals().error_fg_color, e);
                    }
                }
            }
        }
        ui.horizontal_wrapped(|ui| {
            let mut v = t.gelenke.is_some();
            if ui.checkbox(&mut v, "Gemeinsame Knoten").changed() {
                t.gelenke = v.then_some([false; 2]);
            }
            if let Some([a, b]) = &mut t.gelenke {
                if !t.flaeche {
                    ui.checkbox(a, "Biegegelenk A");
                    ui.checkbox(b, "Biegegelenk B");
                }
            }
        });
    }
    if (t.rolle == Rolle::Tragend && !t.flaeche) || t.verhalten.is_some() {
        ui.horizontal_wrapped(|ui| {
            ui.label("Stabmodell");
            ui.selectable_value(&mut t.verhalten, None, "Balken I. Ordnung");
            ui.selectable_value(
                &mut t.verhalten,
                Some(Verhalten::ZweiteOrdnung),
                "Balken II. Ordnung",
            );
            ui.selectable_value(&mut t.verhalten, Some(Verhalten::NurZug), "Nur Zug");
            ui.selectable_value(&mut t.verhalten, Some(Verhalten::NurDruck), "Nur Druck");
        });
        if t.verhalten.is_some() {
            ui.label(txt("Unter Netz und Lauf Lastschritte aktivieren. Axialstäbe mit beiden Biegegelenken und ohne Linienlast. II. Ordnung ohne Endfreigaben, Teilung ab 2."));
        }
    }
    if t.rolle == Rolle::Tragend {
        crate::stabschnitt::eingabe(ui, t);
    }
    ui.label(txt("Begründung und Annahmen"));
    ui.add(
        TextEdit::multiline(&mut t.grund)
            .desired_rows(2)
            .desired_width(f32::INFINITY),
    );
    ui.label(txt("Offene Punkte · erst nach Klärung entfernen"));
    ui.add(TextEdit::singleline(&mut t.offen).desired_width(f32::INFINITY));
}
fn lasten(ui: &mut Ui, s: &mut System, p: &Plan) {
    let mut kopie = None;
    let mut weg = None;
    for (i, l) in s.lasten.iter_mut().enumerate() {
        if l.raum.is_some() || s.wetter.as_ref().is_some_and(|b| b.gehoert(l)) {
            continue;
        }
        ui.push_id(("last",i),|ui|{
 if l.thermisch{
    ui.separator();
    ui.horizontal_wrapped(|ui|{
        ui.strong("Temperaturbrand · Ad");
        ui.add(TextEdit::singleline(&mut l.fall).hint_text("Eigene Ereigniskennung").desired_width(165.));
        if ui.button("Entfernen").clicked(){weg=Some(i)}
    });
    ui.label("Außergewöhnliche Kombination ohne zusätzliche mechanische Brandkraft. Die Bemessung der Bauteile erfolgt im Brandbereich. Eine behinderte Wärmedehnung wird hier nicht berechnet.");
    ui.label("Indirekte Einwirkungen nach EN 1991-1-2, 4.1 · Vereinfachung und Randbedingungen am Projekt begründen");
    ui.add(TextEdit::multiline(&mut l.brandbeleg).desired_rows(2).desired_width(f32::INFINITY));
    return
 }
 if l.modell.is_some(){
 crate::lastmodelle::zeile(ui,l,&s.teile,p);
 ui.horizontal_wrapped(|ui|{
 if ui.button("Als neue Laststellung kopieren").clicked(){
 let mut neu=l.clone();neu.fall.clear();neu.modell.as_mut().unwrap().stand.clear();kopie=Some(neu);
 }
 if ui.button("Lastmodell entfernen").clicked(){weg=Some(i)}
 });
 return
 }
 ui.separator();ui.horizontal_wrapped(|ui|{
 ui.label("Fall");ui.add(TextEdit::singleline(&mut l.fall).desired_width(88.));
 ComboBox::from_id_salt("ziel").selected_text(if l.id.is_empty(){"Bauteil"}else{&l.id}).show_ui(ui,|ui|{for t in s.teile.iter().filter(|t|t.rolle==Rolle::Tragend){ui.selectable_value(&mut l.id,t.id.clone(),&t.id);}});
 if ui.checkbox(&mut l.eigengewicht,"Eigengewicht").changed(){
    l.gewichtshoehe=None;
    if l.eigengewicht{l.punkt=None;l.linie=None;l.moment=None;l.manuelles_gewicht=false;l.lokal=false;l.v=[0.;3];}
 }
 if ui.button("Entfernen").clicked(){weg=Some(i)}
 });
 ui.horizontal_wrapped(|ui|{ui.label("Quell-ID (optional)");ui.text_edit_singleline(&mut l.quelle);});
 if !l.eigengewicht{
 if l.linie.is_none(){ui.checkbox(&mut l.manuelles_gewicht,"Manuell angesetztes Eigengewicht");}
 ui.horizontal_wrapped(|ui|{
 let mut v=l.punkt.is_some();if ui.checkbox(&mut v,"Einzellast").changed(){l.punkt=v.then_some([0.;3]);if !v{l.moment=None;}else{l.linie=None;}}
 if l.linie.is_some()||s.teile.iter().any(|t|t.id==l.id&&t.flaeche){
   let mut bereit=l.linie.is_some();if ui.checkbox(&mut bereit,"Streckenlast auf Schale").changed(){
       l.linie=bereit.then(Default::default);
       if bereit{l.manuelles_gewicht=false;l.punkt=None;l.moment=None;}
   }
 }
 ui.checkbox(&mut l.lokal,"Lokale Achsen");
 });
 if let Some(q)=&mut l.linie{
    punkt(ui,"A · global in m",&mut q.a);
    punkt(ui,"B · global in m",&mut q.b);
    ui.horizontal_wrapped(|ui|{
        ui.label("Endfaktor qB / qA");ui.add(eframe::egui::DragValue::new(&mut q.faktor_b).speed(0.01));
        ui.label(format!("Länge {:.3} m · Resultierende {:.3?} kN",q.laenge(),l.v.map(|x|x*q.betrag())));
    });
    ui.small("Der Lastvektor bezieht sich auf A. Faktor 1 ergibt eine konstante Last, Faktor 0 eine Dreieckslast. Die gesamte Strecke muss innerhalb der Schale liegen.");
 }
 if let Some(q)=&mut l.punkt{
    punkt(ui,"Angriff · global in m",q);
    let mut aktiv=l.moment.is_some();
    if ui.checkbox(&mut aktiv,"Einzelmoment am Knoten").changed(){l.moment=aktiv.then_some([0.;3]);}
    if let Some(m)=&mut l.moment{punkt(ui,"Moment · kNm",m);}
 }
 punkt(ui,if l.punkt.is_some(){"kN"}else if l.linie.is_some(){"qA · kN/m"}else if s.teile.iter().any(|t|t.id==l.id&&t.flaeche){"kN/m²"}else{"kN/m"},&mut l.v);
 }else{
    ui.label(txt("Global −Z aus Wichte und Nettovolumen. Für Eigengewicht eine eigene Lastzeile verwenden."));
    if l.gewichtshoehe.is_some()||s.teile.iter().any(|t|t.id==l.id&&t.flaeche){
       let mut band=l.gewichtshoehe.is_some();
       if ui.checkbox(&mut band,"Eigengewicht zwischen zwei globalen Höhen").changed(){
          l.gewichtshoehe=band.then_some([0.;2]);
       }
       if let Some([a,b])=&mut l.gewichtshoehe{
            ui.horizontal_wrapped(|ui|{
               ui.label("Unterkante");ui.add(DragValue::new(a).speed(0.01).suffix(" m"));
               ui.label("Oberkante");ui.add(DragValue::new(b).speed(0.01).suffix(" m"));
            });
       }
    }
 }
 });
    }
    if let Some(i) = weg {
        s.lasten.remove(i);
    }
    if let Some(neu) = kopie {
        s.lasten.push(neu);
    }
    crate::lastmodelle::neuer_fall(ui, s);
    if s.lasten.iter().any(|l| l.modell.is_some()) {
        if let Err(e) = crate::lastmodelle::pruefen(s, p) {
            ui.colored_label(crate::design::WARNUNG, e);
        }
    }
    ui.horizontal_wrapped(|ui| {
        if ui.button("Last hinzufügen").clicked() {
            s.lasten.push(Last::default());
        }
        if ui.button("Temperaturbrand ohne Ersatzkraft").clicked() {
            s.lasten.push(Last {
                thermisch: true,
                ..Default::default()
            });
        }
    });
    let faelle = s.faelle();
    let mut weg = None;
    for (i, c) in s.kombinationen.iter_mut().enumerate() {
        ui.push_id(("kombi", i), |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Kombination");
                ui.text_edit_singleline(&mut c.name);
                if ui.button("Entfernen").clicked() {
                    weg = Some(i)
                }
            });
            ui.horizontal_wrapped(|ui| {
                for k in &faelle {
                    ui.label(k);
                    let mut f = c.faktoren.get(k).copied().unwrap_or_default();
                    if ui.add(DragValue::new(&mut f).speed(0.05)).changed() {
                        c.faktoren.insert(k.clone(), f);
                    }
                }
            });
            if c.faktoren.keys().any(|k| !faelle.contains(k))
                && ui.button("Verwaiste Faktoren entfernen").clicked()
            {
                c.faktoren.retain(|k, _| faelle.contains(k));
            }
        });
    }
    if let Some(i) = weg {
        s.kombinationen.remove(i);
    }
    if ui.button("Kombination hinzufügen").clicked() {
        s.kombinationen.push(Default::default());
    }
}
pub(crate) fn ankerwahl(
    ui: &mut Ui,
    teile: &[Körper],
    lager: &[Lager],
    id: &mut String,
    stelle: &mut Stelle,
    bezug: bool,
) {
    ui.push_id(bezug, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(if bezug { "Bezug" } else { "Armende" });
            ComboBox::from_id_salt("teil")
                .width(ui.available_width().clamp(120., 174.))
                .truncate()
                .selected_text(if !id.is_empty() {
                    id.as_str()
                } else if bezug {
                    "Lager"
                } else {
                    "Bauteil wählen"
                })
                .show_ui(ui, |ui| {
                    if bezug && ui.selectable_label(id.is_empty(), "Lager").clicked() {
                        id.clear();
                        *stelle = Stelle::Global(lager.first().map_or([0.; 3], |l| l.ort));
                    }
                    for t in teile.iter().filter(|t| t.rolle == Rolle::Tragend) {
                        if ui
                            .selectable_value(
                                id,
                                t.id.clone(),
                                format!("{} · {}", t.id, t.geschoss),
                            )
                            .changed()
                        {
                            *stelle = if t.flaeche {
                                Stelle::Ecke(0)
                            } else {
                                Stelle::Anfang
                            };
                        }
                    }
                });
            if let Some(t) = teile.iter().find(|t| &t.id == id) {
                if t.flaeche {
                    if ui
                        .selectable_label(matches!(stelle, Stelle::Ecke(_)), "Randpunkt")
                        .clicked()
                    {
                        *stelle = Stelle::Ecke(0)
                    }
                    if let Stelle::Ecke(i) = stelle {
                        let mut nr = i.saturating_add(1);
                        if ui
                            .add(DragValue::new(&mut nr).range(
                                1..=if t.kontur.is_empty() {
                                    4
                                } else {
                                    t.kontur.len()
                                },
                            ))
                            .changed()
                        {
                            *i = nr - 1;
                        }
                    }
                } else {
                    ui.selectable_value(stelle, Stelle::Anfang, "Anfang");
                    ui.selectable_value(stelle, Stelle::Ende, "Ende");
                }
            }
            if ui
                .selectable_label(matches!(stelle, Stelle::Global(_)), "XYZ")
                .clicked()
            {
                *stelle = Stelle::Global(stelle.ort(teile, id).unwrap_or_default());
            }
            if bezug && id.is_empty() {
                ComboBox::from_id_salt("lager")
                    .selected_text("Lagerpunkt wählen")
                    .show_ui(ui, |ui| {
                        for l in lager {
                            ui.selectable_value(
                                stelle,
                                Stelle::Global(l.ort),
                                format!("{:.4?}", l.ort),
                            );
                        }
                    });
            }
        });
        if let Stelle::Global(q) = stelle {
            punkt(ui, "XYZ · m", q);
        }
    });
}
fn arme(ui: &mut Ui, s: &mut System, wahl: &Option<String>) {
    ui.label(txt("Starre Versatzarme koppeln alle Bauteile am Armende an den Bezug. Lager am Bezug anordnen. Biegegelenke bleiben am jeweiligen Stabende wirksam."));
    if ui.button("Starren Anschluss hinzufügen").clicked() {
        let mut a = Anschluss {
            bezug: Stelle::Global([0.; 3]),
            ..Default::default()
        };
        if let Some(t) = s
            .teile
            .iter()
            .find(|t| t.rolle == Rolle::Tragend && Some(&t.id) == wahl.as_ref())
        {
            a.id = t.id.clone();
            if t.flaeche {
                a.stelle = Stelle::Ecke(0);
            }
            if let (Ok(p), Some(v)) = (a.stelle.ort(&s.teile, &a.id), t.versatz) {
                a.bezug = Stelle::Global(minus(p, v));
            }
        }
        s.arme.push(a);
    }
    let mut weg = None;
    for (i, a) in s.arme.iter_mut().enumerate() {
        ui.push_id(("arm", i), |ui| {
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                ui.strong(format!("Arm {}", i + 1));
                if ui.button("Anschluss entfernen").clicked() {
                    weg = Some(i);
                }
            });
            ankerwahl(ui, &s.teile, &s.lager, &mut a.id, &mut a.stelle, false);
            ankerwahl(ui, &s.teile, &s.lager, &mut a.ziel, &mut a.bezug, true);
            match a.punkte(&s.teile) {
                Ok([b, e]) => {
                    let r = minus(e, b);
                    ui.label(format!(
                        "Bezug {b:.4?} → Ende {e:.4?} · r {r:.4?} · {:.4} m",
                        fem::norm(r)
                    ));
                    if a.ziel.is_empty()
                        && !s.lager.iter().any(|l| fem::norm(minus(l.ort, b)) < 1e-8)
                        && ui
                            .button("Lager am Bezug anlegen und unten definieren")
                            .clicked()
                    {
                        s.lager.push(Lager {
                            ort: b,
                            ..Default::default()
                        });
                    }
                }
                Err(fehler) => {
                    ui.label(fehler);
                }
            }
        });
    }
    if let Some(i) = weg {
        s.arme.remove(i);
    }
    ui.separator();
}
pub(crate) fn lager(ui: &mut Ui, s: &mut System) {
    ui.label(txt(
        "Fixierung oder Feder je Freiheitsgrad · kN/m und kNm/rad. 0 bedeutet frei.",
    ));
    let mut weg = None;
    for (i, l) in s.lager.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            punkt(ui, "Lagerpunkt · m", &mut l.ort);
            ui.horizontal_wrapped(|ui| {
                for (j, d) in ["X", "Y", "Z", "Rx", "Ry", "Rz"].iter().enumerate() {
                    ui.checkbox(&mut l.fix[j], *d);
                    ui.add(DragValue::new(&mut l.feder[j]).speed(10.));
                }
            });
            let mut k=l.kontakt.unwrap_or_default();
            ui.label(txt("Zulässige Richtung der Lagerreaktion bei Kontakt · Fixierung oder Feder erforderlich"));
            ui.horizontal_wrapped(|ui|{
                for (j,d) in k.iter_mut().enumerate(){
                    ui.push_id(("kontakt",j),|ui|{ui.horizontal(|ui|{
                        ui.strong(["X","Y","Z"][j]);
                        ui.selectable_value(d,0,"beide");
                        ui.selectable_value(d,1,"nur +");
                        ui.selectable_value(d,-1,"nur −");
                    });});
                }
            });
            l.kontakt=(k!=[0;3]).then_some(k);
            if ui.button("Lager entfernen").clicked() {
                weg = Some(i)
            }
            ui.separator();
        });
    }
    if let Some(i) = weg {
        s.lager.remove(i);
    }
    crate::linienlager::zeigen(ui, s);
    crate::polster::eingabe(ui, s);
    if ui.button("Lager hinzufügen").clicked() {
        s.lager.push(Default::default());
    }
}
pub fn auftrag(p: &Plan) -> R<Value> {
    p.aktuell()?;
    if p.pfad.is_none() {
        return Err("Zuerst die zugehörige PLAN-Datei öffnen".into());
    }
    let b = &p.bezug;
    let a = crate::planauftrag::auftrag("struct", &b.projekt_id, &b.revision, &b.digest)?;
    let mut ids = std::collections::BTreeSet::new();
    for id in a["focus"].as_array().ok_or("Fokus fehlt")? {
        let k = id.as_str().ok_or("Ungültige Objektkennung")?;
        if p.index(k).is_none() || !ids.insert(k) {
            return Err(format!("PLAN-Fokus {k} fehlt oder ist doppelt"));
        }
    }
    if p.modell.as_ref().is_some_and(|id| a["modelId"] != *id) {
        return Err("Modellkennung stimmt nicht überein".into());
    }
    Ok(a)
}
/// Ausgabe großer Gesamtmodelle ohne mehrere vollständige JSON-Kopien.
/// Schon beim Schreiben den Prüfwert bilden und aus der Datei gegenlesen.
pub(crate) fn rechendaten(path: &std::path::Path, daten: &Value) -> R<()> {
    use sha2::{Digest, Sha256};
    use std::io::{BufWriter, Write};
    struct Ausgabe(std::fs::File, Sha256);
    impl Write for Ausgabe {
        fn write(&mut self, bytes: &[u8]) -> std::io::Result<usize> {
            let n = self.0.write(bytes)?;
            self.1.update(&bytes[..n]);
            Ok(n)
        }
        fn flush(&mut self) -> std::io::Result<()> {
            self.0.flush()
        }
    }
    let write = || -> std::io::Result<()> {
        let file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(path)?;
        let mut out = BufWriter::with_capacity(256 * 1024, Ausgabe(file, Sha256::new()));
        serde_json::to_writer(&mut out, daten)?;
        let Ausgabe(file, hash) = out.into_inner().map_err(|e| e.into_error())?;
        file.sync_all()?;
        drop(file);
        let mut test = Sha256::new();
        std::io::copy(&mut std::fs::File::open(path)?, &mut test)?;
        if hash.finalize() != test.finalize() {
            return Err(std::io::Error::other("Prüfwert der Rechendaten weicht ab."));
        }
        Ok(())
    };
    write().map_err(|e| format!("{} · {e}", path.display()))
}
fn schreiben(pfad: &str, daten: &Value) -> R<()> {
    use std::io::Write;
    let path = std::path::Path::new(pfad.trim());
    if path.extension().and_then(|v| v.to_str()) != Some("json") {
        return Err("Neuer Dateiname mit .json erforderlich".into());
    }
    let bytes = serde_json::to_vec_pretty(daten).map_err(|e| e.to_string())?;
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|e| e.to_string())?;
    if std::fs::read(path).map_err(|e| e.to_string())? != bytes {
        return Err("Wiederlesen fehlgeschlagen".into());
    }
    Ok(())
}

impl Platz {
    pub fn start() -> Self {
        Self::default()
    }
    pub fn wechsel(&mut self, revision: Option<String>) {
        let vorher = revision.and_then(|r| {
            self.fertig
                .as_ref()
                .map(|(_, e)| (r, e.m.regelstand.clone(), spitzen(e)))
        });
        let mut neu = Self::default();
        neu.zuvor = vorher;
        *self = neu;
    }

    pub fn migration(&mut self, alt: &System, p: &Plan, s: System, vorher: &Stand) {
        self.feldvorschlag = crate::bauwerkslauf::bemessung::fortschreiben(&vorher.felder);
        self.sohlenvorschlag = vorher.sohllinien.clone();
        self.pruefvorschlag = crate::nachweisplan::vorrevision(&vorher.pruefplan);
        for l in &mut self.sohlenvorschlag {
            l.neu_bewerten();
        }
        self.vorschlag = Some((alt.stand(p), s));
        self.meldung =
            "Neue Revision · Fortschreibung von Lasten, Lagern und Zuordnungen im Agentendialog prüfen."
                .into();
    }
    fn starten(&mut self, ui: &mut Ui, m: Arc<Netz>, key: String, s: &System) {
        if self.zweitnetz.is_some() != s.kontrollnetz.is_some() {
            self.meldung = "Netzprüfung mit der aktuellen Vergleichsvorgabe wiederholen.".into();
            return;
        }
        let vergleich = self.zweitnetz.clone();
        let system = s.clone();
        let (tx, rx) = channel();
        let flag = Arc::new(AtomicBool::new(false));
        self.lauf = Some((key.clone(), rx, flag.clone()));
        self.fertig = None;
        self.geprueft = false;

        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let r = Ergebnis::rechnen(m, &system, vergleich.as_deref(), &key, &flag);
            let _ = tx.send(r);
            ctx.request_repaint();
        });
    }
    fn laufstatus(&mut self, ui: &mut Ui, p: &Plan, s: &System, key: String) {
        if let Some((k, rx, stop)) = &self.lauf {
            if *k != key {
                stop.store(true, Ordering::Relaxed);
                self.lauf = None;
                self.meldung = "Änderung · alter Lauf verworfen".into();
            } else {
                match rx.try_recv() {
                    Ok(Ok(e)) => {
                        if let Err(err) = p.aktuell() {
                            self.meldung = err
                        } else {
                            crate::netzpruefung::Studie::neu(s, p, &e.m, &e.l)
                                .aufnehmen(&mut self.studien);
                            self.fertig = Some((key.clone(), e));
                            self.meldung = "Gebäudelauf abgeschlossen. Ergebnisse prüfen.".into();
                            self.seite = 4;
                        }
                        self.lauf = None;
                    }
                    Ok(Err(e)) => {
                        self.meldung = e;
                        self.lauf = None
                    }
                    Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                        self.lauf = None;
                        self.meldung = "Rechenprozess abgebrochen".into()
                    }
                    Err(_) => {
                        ui.spinner();
                        if let Some(q) = &s.netzfolge {
                            ui.label(format!("Netzfolge · bis zu {} Läufe für das gesamte Gebäude, einschließlich aller Kombinationen.",q.schritte+1));
                        } else if s.kontrollnetz.is_some() {
                            ui.label("Gesamtmodell und feineres Kontrollnetz werden nacheinander gerechnet.");
                        }
                        if ui.button("Gesamtlauf abbrechen").clicked() {
                            stop.store(true, Ordering::Relaxed);
                            self.lauf = None;
                            self.meldung = "Lauf verworfen".into();
                        }
                    }
                }
            }
        }
    }
    /// Direkter expliziter Einstieg aus der Ergebnisansicht. Dieselbe
    /// Rechenmenge und dieselben Sperren wie beim regulären Bericht.
    pub(crate) fn bildlauf(
        &mut self,
        p: &Plan,
        stand: &Stand,
        modus: crate::raum::Modus,
        fall: Option<&str>,
    ) -> R<()> {
        use crate::raum::Modus;
        let s = &stand.system;
        let key = s.stand(p);
        if modus.boden() && !s.teile.iter().any(|t| t.bettung.is_some()) {
            return Err("Für Sohldruck und Setzung fehlt eine Platte mit Flächenbettung.".into());
        }
        if modus.result() || modus == Modus::Karte {
            let e = vollstaendig(p, stand)?;
            self.fall = fall_index(&e.m, fall)?;
            if modus != Modus::Karte {
                self.seite = 4;
            }
            self.fertig = Some((key, e));
        } else if matches!(modus, Modus::Netz | Modus::Knoten | Modus::Qualitaet(_)) {
            if modus == Modus::Knoten && s.iteration.is_some() {
                return Err("FE-Knotenlasten sind nur im linearen Lauf verfügbar".into());
            }
            p.aktuell()?;
            let m = s.netz(p)?;
            if let Modus::Qualitaet(j) = modus {
                if j == 5 && m.staebe.is_empty()
                    || j != 5 && !m.schalen.iter().any(|e| e.0.len() == 3)
                {
                    return Err(
                        "Diese Netzqualität ist für die vorhandenen Elementtypen nicht verfügbar"
                            .into(),
                    );
                }
            }
            self.fall = fall_index(&m, fall)?;
            self.netzform = crate::netzpruefung::qualitaet(&m);
            self.zweitnetz = kontrolle::vorbereiten(s, p, &m)?;
            self.netz = Some((key, Arc::new(m)));
            self.seite = 3;
        }
        Ok(())
    }
    /// Sprünge über die Suche verwenden nur den bestätigten, schon gelösten Stand.
    pub(crate) fn fall_anzeigen(&mut self, key: &str, i: usize) -> R<()> {
        if self.bildnetz(key).is_none_or(|m| i >= m.faelle.len()) {
            return Err("Für diesen Fall fehlt der aktuelle Gesamtlauf.".into());
        }
        self.fall = i;
        Ok(())
    }
    pub(crate) fn bild_voraussetzung(
        &self,
        modus: crate::raum::Modus,
        s: &System,
        p: &Plan,
    ) -> R<()> {
        use crate::raum::Modus;
        if !modus.result()
            && !matches!(
                modus,
                Modus::Eigen | Modus::Netz | Modus::Qualitaet(_) | Modus::Knoten
            )
        {
            return Ok(());
        }
        let key = s.stand(p);
        let lauf = self.bildnetz(&key).filter(|_| s.bestaetigt == key);
        if (modus.result() || modus == Modus::Eigen) && lauf.is_none() {
            return Err("Für diese 3D-Ansicht zuerst den Modellstand prüfen und das gesamte Gebäude berechnen.".into());
        }
        let m = lauf
            .or_else(|| {
                self.netz
                    .as_ref()
                    .filter(|(k, _)| k == &key)
                    .map(|(_, m)| m.as_ref())
            })
            .ok_or("Bitte zuerst das FE-Netz für diesen Modellstand aufbauen.")?;
        if modus.boden() && !s.teile.iter().any(|t| t.bettung.is_some()) {
            return Err("Diese Ansicht braucht mindestens eine Platte mit Flächenbettung.".into());
        }
        if matches!(modus, Modus::Stab(_) | Modus::Qualitaet(5)) && m.staebe.is_empty() {
            return Err("Das Netz enthält keine Stabelemente.".into());
        }
        if matches!(modus, Modus::Schale(_)) && m.schalen.is_empty() {
            return Err("Das Netz enthält keine Schalenelemente.".into());
        }
        if matches!(modus, Modus::Schale(10)) && m.schalen.iter().any(|q| q.0.len() != 3) {
            return Err("Eckwerte sind nur für Dreieckselemente verfügbar.".into());
        }
        if matches!(modus, Modus::Schale(13..=15 | 17..=18))
            && !(s.schubkontrolle || s.innenrotation)
        {
            return Err(
                "Unter Netz und Lauf die örtliche Schubkontrolle einschalten und neu rechnen."
                    .into(),
            );
        }
        if matches!(modus, Modus::Schale(16)) && !s.innenrotation {
            return Err("Kantenmomente benötigen den Schalenansatz mit inneren Rotationen.".into());
        }
        if matches!(modus, Modus::Schale(11..=12)) && s.kontrollnetz.is_none() {
            return Err(
                "Unter Netz und Lauf zuerst einen Vergleich mit feinerem Netz rechnen.".into(),
            );
        }
        if matches!(modus, Modus::Qualitaet(0..=4)) && !m.schalen.iter().any(|q| q.0.len() == 3) {
            return Err("Diese Netzkennzahl braucht Dreieckselemente.".into());
        }
        if modus == Modus::Knoten && s.iteration.is_some() {
            return Err("FE-Knotenlasten sind nur im linearen Modell verfügbar.".into());
        }
        p.aktuell()
    }
    pub(crate) fn ergebnisleiste(
        &mut self,
        ui: &mut Ui,
        raum: &mut crate::raum::Raum,
        key: &str,
        wahl: &mut Option<String>,
    ) -> (bool, bool) {
        let Some((_, e)) = self
            .fertig
            .as_ref()
            .filter(|(k, _)| k == key && !key.is_empty())
        else {
            return (false, false);
        };
        let zustand = raum.ergebnisleiste(ui, &e.m, key, self.fall, wahl);
        if zustand.1 {
            self.fall = raum.fall;
        }
        zustand
    }
    pub(crate) fn bildnetz(&self, key: &str) -> Option<&Netz> {
        self.fertig
            .as_ref()
            .filter(|(k, _)| k == key)
            .map(|(_, e)| &e.m)
    }
    pub(crate) fn schnitt_im_bild(&self, ui: &mut Ui, key: &str, i: usize, j: usize) {
        if let Some((_, e)) = self.fertig.as_ref().filter(|(k, _)| k == key) {
            let fein = e
                .vergleich
                .as_ref()
                .and_then(|b| b.section_balance.as_ref());
            e.schnitte.abschnitt(ui, i, j, self.fall, fein);
        }
    }
    pub(crate) fn raum_im_bild(
        &mut self,
        ui: &mut Ui,
        key: &str,
        i: usize,
        kante: &mut Option<crate::bauwerkslauf::schnitte::raum::Kantenblick>,
    ) -> bool {
        let Some((_, e)) = self.fertig.as_ref().filter(|(k, _)| k == key) else {
            return false;
        };
        let Some(p) = e.schnitte.cuts.get(i) else {
            return false;
        };
        let Some(b) = &p.boundary else {
            return false;
        };
        let kontrollschnitt = e
            .vergleich
            .as_ref()
            .and_then(|v| v.section_balance.as_ref())
            .and_then(|v| v.cuts.get(i));
        crate::bauwerkslauf::schnitte::raum::fallwahl(ui, p, kontrollschnitt, &mut self.fall);
        let Some(x) = p.cases.get(self.fall) else {
            return false;
        };
        let kontroll = kontrollschnitt
            .and_then(|v| v.cases.get(self.fall))
            .filter(|v| v.case == x.case)
            .and_then(|v| v.boundary_field.as_ref());
        crate::bauwerkslauf::schnitte::raum::raum_zeigen(
            ui,
            p,
            b,
            x,
            kontroll,
            kontrollschnitt.and_then(|z| z.boundary.as_ref()),
            Some(kante),
        );
        true
    }
    pub(crate) fn gemerkte_ansicht(
        &mut self,
        p: &Plan,
        s: &Stand,
        k: &mut crate::raum::Raum,
        wahl: &mut Option<String>,
        name: &str,
    ) -> R<()> {
        let key = s.system.stand(p);
        let a = crate::raum::ansichten::Ansicht::suchen(s, &key, name)?;
        self.bildlauf(p, s, a.modus(), None)?;
        k.startmodus(a.modus(), self.seite);
        let komplett = self
            .fertig
            .as_ref()
            .filter(|(q, _)| q == &key)
            .map(|(_, e)| e);
        let netz = komplett.map(|e| &e.m).or_else(|| {
            self.netz
                .as_ref()
                .filter(|(q, _)| q == &key)
                .map(|(_, m)| m.as_ref())
        });
        let d = crate::raum::Daten {
            gesamt: komplett,
            formen: vec![],
            stand: Some(s),
            system: &s.system,
            p,
            netz,
            lauf: komplett.map(|e| &e.l),
            probe: None,
            fall: self.fall,
            vorschau: false,
        };
        a.oeffnen(k, &d, &key, wahl, &mut self.fall)
    }
    pub fn raum(
        &mut self,
        ui: &mut Ui,
        p: &Plan,
        s: &System,
        stand: &Stand,
        vorschau: bool,
        wahl: &mut Option<String>,
        raum: &mut crate::raum::Raum,
    ) {
        if self.seite == 0 && ui.input(|i| i.key_pressed(Key::Escape)) {
            self.gebaeude.abbrechen()
        }
        if !vorschau && raum.gross && self.lauf.is_some() {
            self.laufstatus(ui, p, s, s.stand(p));
            if !self.meldung.is_empty() {
                ui.label(&self.meldung);
            }
        }
        let plan = if self.seite == 0 && !vorschau {
            self.gebaeude.ansicht(p, s, &stand.gebaeude)
        } else {
            None
        };
        let v = self.lastmanager.ansicht(self.seite, s, p, vorschau);
        raum.systemvorschau = plan.is_some();
        raum.lastvorschau = v.is_some();
        let s = plan.map(|v| v.0).or(v.as_ref()).unwrap_or(s);
        if let Some((i, fall)) = self
            .lastmanager
            .sprung
            .take()
            .filter(|_| self.seite == 2 && !vorschau)
        {
            raum.zeige_last(i, &fall, s, wahl.as_deref())
        }
        let vorschau = vorschau || v.is_some() || plan.is_some();
        let key = s.stand(p);
        let last = self
            .fertig
            .as_ref()
            .filter(|(k, _)| !vorschau && k == &key && s.bestaetigt == key)
            .map(|(_, e)| e);
        let netz = plan
            .and_then(|v| v.1)
            .or_else(|| last.map(|e| &e.m))
            .or_else(|| {
                self.netz
                    .as_ref()
                    .filter(|(k, _)| !vorschau && k == &key)
                    .map(|(_, m)| m.as_ref())
            });
        let mut formen = vec![];
        if let Some(e) = last {
            if let Some(v) = &e.eigentest {
                formen.extend(crate::raum::Satz::modal(&key, v, self.probe_mode, true));
            }
            if let Some(v) = &stand.knicklast {
                formen.extend(self.knicklast.formen(v, &key, &e.m, &e.l));
            }
            if let Some(v) = &stand.erdbeben {
                if let Some(b) = &stand.bebenraum {
                    formen.extend(self.bebenraum.formen(b, v, &key));
                }
                formen.extend(self.erdbeben.formen(v, &key));
            }
        }
        if let Some(f) = self.bauwerk.sprung.take().filter(|f| {
            self.seite == 4 && last.is_some() && f.key == key && f.wert.ort.fall == self.fall
        }) {
            raum.kennwert(f, s);
        }
        if let Some((_, i, modus)) = self.bebenziel.take().filter(|(k, i, _)| {
            self.seite == 4 && *k == key && last.is_some_and(|e| *i < e.m.faelle.len())
        }) {
            raum.erdbebenfall(i, modus);
        }
        let daten = crate::raum::Daten {
            gesamt: last,
            formen,
            stand: (!vorschau).then_some(stand),
            system: s,
            p,
            netz,
            lauf: last.map(|e| &e.l),
            probe: None,
            fall: self.fall,
            vorschau,
        };
        self.tragweg
            .ansicht(raum, &key, self.seite, wahl.as_deref(), self.fall);
        raum.zeigen(ui, daten, wahl, &key, self.seite);
        if !vorschau {
            self.fall = raum.fall;
        }
    }
    pub(crate) fn gewicht(&mut self) {
        self.lastmanager.gewicht();
    }
    pub fn bauteile(&mut self) {
        self.seite = 0;
    }
    pub fn fachziel(&mut self, seite: usize, index: Option<usize>) {
        self.fachseite(seite);
        if let Some(i) = index {
            match seite {
                19 => self.betonwand.zeige_abschnitt(i),
                33 => self.betontraeger.zeige_traeger(i),
                _ => {}
            }
        }
    }
    pub(super) fn nachweisziel(
        &mut self,
        n: usize,
        i: Option<usize>,
        stand: &Stand,
        wahl: Option<&str>,
    ) {
        let id = wahl.unwrap_or_default();
        let i = i.or_else(|| match n {
            19 => stand
                .betonwand
                .as_ref()?
                .waende
                .iter()
                .position(|w| w.id == id),
            13 => stand
                .mauerwerk
                .as_ref()?
                .waende
                .iter()
                .position(|w| w.objekt == id),
            33 => stand.betontraeger.as_ref()?.ids().position(|k| k == id),
            40 => stand.sohllinien.iter().position(|l| l.id() == id),
            _ => None,
        });
        match n {
            5 => self.stuetzen.waehlen(id),
            6 => self.stahlbau.waehlen(id),
            7 => self.holzbau.waehlen(id),
            13 => {
                if let Some(i) = i {
                    self.mauerwerk.abschnitt(i);
                }
            }
            40 => {
                if let Some(i) = i {
                    self.sohlen.waehlen(i);
                }
            }
            9 | 11 | 16 | 20 | 24 | 26 | 28 => {
                if let Some(i) = i {
                    self.anschlussziel(n, i, stand, wahl);
                }
            }
            _ => {}
        }
        self.fachziel(n, i);
    }
    pub fn anschlussziel(&mut self, id: usize, i: usize, s: &Stand, wahl: Option<&str>) {
        match id {
            2 => self.lastmanager.anwaehlen(i),
            9 => self.gruendung.sprung(i),
            11 => {
                if let Some(name) = s.holzanschluss.keys().nth(i) {
                    self.holzanschluss.sprung(name)
                }
            }
            16 => {
                if let Some(name) = s.stahlanschluss.keys().nth(i) {
                    self.stahlanschluss.sprung(name)
                }
            }
            20 => {
                if let Some(name) = wahl {
                    self.holzdetails.sprung(name)
                }
            }
            24 => self.baugrund.sprung(i),
            26 => {
                if let Some(name) = wahl {
                    self.stuetzenfuss.sprung(name)
                }
            }
            28 => self.pfahlgruppe.sprung(i, s.pfahlgruppe.as_ref()),
            _ => {}
        }
    }
    pub fn fachseite(&mut self, seite: usize) {
        self.seite = seite;
    }
    pub fn geaendert(&mut self, stand: &mut Stand) {
        stand.system.bestaetigt.clear();
        stand.vorschlag = None;
        self.geprueft = false;
        self.meldung.clear();
        self.vorschlag = None;
        self.feldvorschlag.clear();
        self.sohlenvorschlag.clear();
        self.pruefvorschlag.clear();
    }
    pub fn status(&self) -> &'static str {
        if self.ki.is_some() {
            "Anfrage läuft"
        } else if self.vorschlag.is_some() {
            "Vorschlag prüfen"
        } else {
            "Bereit"
        }
    }
    pub fn vorschau(&self, p: &Plan, s: &Stand) -> Option<&System> {
        self.vorschlag
            .as_ref()
            .filter(|(k, _)| *k == s.system.stand(p))
            .map(|(_, x)| x)
    }
    pub fn verlauf_laden(&mut self, stand: &Stand) {
        self.verlauf = stand.gespraech.clone().unwrap_or_default();
    }
    pub fn auftrag_einsetzen(&mut self, text: &str) {
        if !self.frage.is_empty() {
            self.frage.push('\n');
        }
        self.frage.push_str(text);
    }
    pub fn fokus(&mut self) {
        self.fokus = true;
    }
    pub fn seite(&self) -> usize {
        self.seite
    }
    fn anfordern(&mut self, ctx: &Context, p: &Plan, stand: &Stand, wahl: Option<&str>) -> R<()> {
        p.aktuell()?;
        if self.frage.trim().is_empty() {
            return Err("Bitte eine Frage oder Änderung eingeben.".into());
        }
        let key = stand.system.stand(p);
        let s = self
            .vorschlag
            .as_ref()
            .map(|(_, v)| v)
            .unwrap_or(&stand.system)
            .clone();
        if wahl.is_some_and(|id| s.teile.iter().any(|t| t.gesperrt && t.id == id)) {
            return Err("Die Auswahl ist für den KI-Agenten gesperrt. Für diese Anfrage die Sperre am Bauteil lösen oder die Auswahl wechseln.".into());
        }
        let regeln = if self.vorschlag.is_none() {
            let mut v = s.clone();
            v.regeln(p);
            Some(v)
        } else {
            None
        };
        let mut ergebnis = Value::Null;
        if let Some((_, e)) = self.fertig.as_ref().filter(|(k, _)| {
            *k == key && self.vorschlag.is_none() && stand.system.bestaetigt == key
        }) {
            let i = self.fall.min(e.m.faelle.len() - 1);
            let f = &e.l.faelle[i];
            ergebnis = json!({"fall":e.m.faelle[i],"globalMaxMm":f.spitze().1,"wahlMaxMm":wahl.and_then(|id|spitzen(e).get(&(id.to_owned(),e.m.faelle[i].clone())).copied()),"lagerSummeKnKnm":f.reaktion,"rest":f.fehler});
        }
        let client = agenten::Client::fuer(ctx)?;
        self.dienst = client.titel();
        let kon = crate::agent::Kontext {
            wahl: wahl.map(str::to_owned),
            verlauf: self.verlauf.clone(),
            ergebnis,
            regeln,
        };
        let (tx, rx) = channel();
        self.eingabe = std::mem::take(&mut self.frage);
        self.meldung.clear();
        let frage = self.eingabe.clone();
        let ctx = ctx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(crate::agent::anfragen(s, frage, client, &ctx, kon));
            ctx.request_repaint();
        });
        self.ki = Some((hash(&(&key, &self.vorschlag, wahl)), rx));
        Ok(())
    }
    pub fn agent(&mut self, ui: &mut Ui, p: &Plan, stand: &mut Stand, wahl: Option<&str>) {
        let key = stand.system.stand(p);
        if self.vorschlag.as_ref().is_some_and(|(k, _)| *k != key) {
            self.vorschlag = None;
            self.feldvorschlag.clear();
            self.sohlenvorschlag.clear();
            self.pruefvorschlag.clear();
        }
        if let Some(id) = wahl {
            ui.label(txt(format!("Auswahl · {id}")));
        }
        let mut mit_dialog = stand.gespraech.is_some();
        ui.checkbox(&mut mit_dialog,"Gespräch im Entwurf speichern").on_hover_text("Speichert die letzten sechs Fragen und Antworten in der lokalen JSON-Datei. Der Rechenbericht enthält keinen Chat.");
        if !self.verlauf.is_empty() {
            ScrollArea::vertical()
                .id_salt("agent-verlauf")
                .max_height(220.)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    for (frage, antwort) in &self.verlauf {
                        ui.label(txt(format!("Du · {frage}")));
                        ui.label(antwort);
                    }
                });
            if self.ki.is_none() && ui.small_button("Gespräch zurücksetzen").clicked() {
                self.verlauf.clear();
                self.frage.clear();
                self.meldung.clear();
            }
        }
        let id = ui.make_persistent_id("agent-auftrag");
        let senden = ui.memory(|m| m.has_focus(id))
            && ui.input_mut(|i| i.consume_key(Modifiers::NONE, Key::Enter));
        let feld = ui.add(
            TextEdit::multiline(&mut self.frage)
                .id(id)
                .desired_rows(3)
                .desired_width(f32::INFINITY)
                .hint_text("Frage oder Auftrag · / für Vorschläge"),
        );
        if std::mem::take(&mut self.fokus) {
            feld.request_focus()
        }
        if self.frage.is_empty() || self.frage.starts_with('/') {
            ui.horizontal_wrapped(|ui| {
                for (befehl, text) in [
                    (
                        "/system",
                        "Schlage ein statisches System vor und erkläre die Annahmen.",
                    ),
                    (
                        "/lasten",
                        "Prüfe die Lastannahmen und zeige fehlende Angaben.",
                    ),
                    (
                        "/prüfen",
                        if wahl.is_some() {
                            "Prüfe den Lastpfad der Auswahl bis zum Lager."
                        } else {
                            "Prüfe das gesamte Netz und erkläre offene Anschlüsse."
                        },
                    ),
                ] {
                    if befehl.starts_with(&self.frage)
                        && ui.small_button(befehl).on_hover_text(text).clicked()
                    {
                        self.frage = text.into();
                        feld.request_focus();
                    }
                }
            });
        }
        if self.ki.is_none() {
            if ui
                .button("KI-Agent fragen")
                .on_hover_text("Enter sendet · Umschalt+Enter für neue Zeile")
                .clicked()
                || senden
            {
                if let Err(e) = self.anfordern(ui.ctx(), p, stand, wahl) {
                    self.meldung = e;
                }
            }
            if let Some((frage, _)) = self.verlauf.last() {
                if ui.small_button("Auftrag ändern …").clicked() {
                    self.frage = frage.clone();
                    feld.request_focus();
                }
            }
        }
        if self.ki.is_none()
            && self.vorschlag.is_none()
            && ui.button("System vorbereiten · lokale Regeln").clicked()
        {
            let mut s = stand.system.clone();
            s.regeln(p);
            self.vorschlag = Some((key.clone(), s));
        }
        if let Some((k, rx)) = &self.ki {
            match rx.try_recv() {
                Ok(r) => {
                    let aktuell = *k == hash(&(&key, &self.vorschlag, wahl)) && p.aktuell().is_ok();
                    if !aktuell {
                        self.meldung = "Stand oder Auswahl geändert. Antwort verworfen.".into();
                    } else {
                        let text = match r {
                            Ok(mut reaktion) => {
                                if let Some(v) = reaktion.vorschlag {
                                    self.vorschlag = Some((key.clone(), v));
                                }
                                if reaktion.pruefen {
                                    let v = self
                                        .vorschlag
                                        .as_ref()
                                        .map(|(_, s)| s)
                                        .unwrap_or(&stand.system);
                                    let hinweis=match v.netz(p){
                                        Ok(m)=>format!("{} Knoten, {} Stäbe, {} Schalen. {} Keine Stabilitätsfreigabe.",m.punkte.len(),m.staebe.len(),m.schalen.len(),wahl.map(|id|format!("Weg zum Lager {:?}",m.pfad(id))).unwrap_or_default()),
                                        Err(e)=>e
                                    };
                                    reaktion.text.push_str(&format!(
                                        "
Netzprüfung · {hinweis}"
                                    ));
                                }
                                format!(
                                    "{} · {}\nFachlich prüfen. Keine Freigabe.",
                                    self.dienst, reaktion.text
                                )
                            }
                            Err(e) => {
                                if self.frage.is_empty() {
                                    self.frage = self.eingabe.clone();
                                }
                                format!("Der KI-Agent konnte die Anfrage nicht ausführen. {e} Manuelle Eingabe bleibt möglich.")
                            }
                        };
                        self.verlauf.push((std::mem::take(&mut self.eingabe), text));
                        if self.verlauf.len() > 6 {
                            self.verlauf.remove(0);
                        }
                    }
                    self.ki = None;
                }
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    self.ki = None;
                    self.meldung = "KI-Verbindung abgebrochen".into();
                }
                Err(_) => {
                    ui.label(txt(&self.eingabe));
                    ui.spinner();
                    if ui.button("Abbrechen · Antwort verwerfen").clicked() {
                        if self.frage.is_empty() {
                            self.frage = std::mem::take(&mut self.eingabe);
                        }
                        self.ki = None;
                    }
                }
            }
        }
        let mut fertig = false;
        if let Some((_, s)) = &mut self.vorschlag {
            band(ui, "Vorschau · vor Übernahme korrigieren");
            for a in &s.aenderungen {
                ui.label(txt(a));
            }
            if s.lager != stand.system.lager || s.lasten != stand.system.lasten {
                ui.label(format!(
                    "Lager {} → {} · Lasten {} → {}",
                    stand.system.lager.len(),
                    s.lager.len(),
                    stand.system.lasten.len(),
                    s.lasten.len()
                ));
            }
            if s.teilung != stand.system.teilung {
                ui.add(
                    DragValue::new(&mut s.teilung)
                        .range(1..=24)
                        .prefix("Netzteilung "),
                );
            }
            ui.label(txt(&s.annahmen));
            for (i, t) in s.teile.iter_mut().enumerate() {
                let vorher = stand.system.teile.iter().find(|a| a.id == t.id);
                if vorher != Some(t) {
                    ui.push_id(i, |ui| {
                        ui.label(format!("{} · {:?} · {}", t.id, t.rolle, t.grund));
                        if let Some(alt) = vorher {
                            let a = json!(alt);
                            if let Value::Object(felder) = json!(&*t) {
                                for (feld, neu) in felder {
                                    if a[&feld] != neu {
                                        let zeile = format!("{feld} · {} → {neu}", a[&feld]);
                                        ui.add(Label::new(txt(&zeile)).truncate())
                                            .on_hover_text(zeile);
                                    }
                                }
                            }
                        } else {
                            ui.label("Neues Bauteil");
                        }
                        ui.collapsing("Korrigieren", |ui| bauteil(ui, t, true));
                    });
                }
            }
            ui.label(format!("{} Lager · {}", s.lager.len(), s.annahmen));
            ui.collapsing("Lasten prüfen", |ui| lasten(ui, s, p));
            ui.collapsing("Lager prüfen", |ui| lager(ui, s));
            if !self.sohlenvorschlag.is_empty() {
                ui.label(format!("{} Setzungslinien der Vorrevision als Eingabe beibehalten. Lage, Bettung und Projektbelege erneut prüfen.",self.sohlenvorschlag.len()));
            }
            if !self.pruefvorschlag.is_empty() {
                ui.label(format!("{} Nachweisaufgaben als unbestätigten Arbeitsstand übernehmen. Materialeingaben und Bauteilbezug für die neue Revision prüfen.",self.pruefvorschlag.len()));
            }
            if !self.feldvorschlag.is_empty() {
                ui.label(format!("{} Feldprüfungen der Vorrevision als unbestätigte Eingaben beibehalten. Lage, Werkstoff und Grenzwerte erneut prüfen.",self.feldvorschlag.len()));
            }
            if primary(ui, "Vorschlag übernehmen").clicked() {
                match p.aktuell() {
                    Ok(()) => {
                        if let Some((_, antwort)) = self.verlauf.last_mut() {
                            antwort.push_str(" Vorschau ausdrücklich übernommen.");
                        }
                        stand.system = s.clone();
                        stand.felder.append(&mut self.feldvorschlag);
                        stand.sohllinien.append(&mut self.sohlenvorschlag);
                        for (id, q) in std::mem::take(&mut self.pruefvorschlag) {
                            stand.pruefplan.entry(id).or_insert(q);
                        }
                        stand.vorschlag=Some("Systemvorschlag im lokalen Entwurf übernommen. Annahmen vor der Rechnung prüfen.".into());
                        fertig = true;
                    }
                    Err(e) => self.meldung = e,
                }
            }
            if ui.button("Verwerfen").clicked() {
                if let Some((_, antwort)) = self.verlauf.last_mut() {
                    antwort.push_str(" Vorschau verworfen.");
                }
                fertig = true
            }
        }
        if fertig {
            self.vorschlag = None;
            self.feldvorschlag.clear();
            self.sohlenvorschlag.clear();
            self.pruefvorschlag.clear();
        }
        stand.gespraech = mit_dialog.then(|| self.verlauf.clone());
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
    }
    pub fn zeigen(&mut self, ui: &mut Ui, p: &Plan, stand: &mut Stand, wahl: &mut Option<String>) {
        if self.seite == 39 {
            let key = stand.system.stand(p);
            let e = self
                .fertig
                .as_ref()
                .filter(|(k, _)| *k == key && stand.system.bestaetigt == key)
                .map(|(_, e)| e);
            let alt = crate::system::hash(&stand.pruefplan);
            let vorher = crate::raum::fachwerte::eingaben(stand);
            if let Some(z) = self.pruefplan.zeigen(ui, p, stand, wahl, &key, e) {
                match z {
                    crate::nachweisplan::Ziel::Ort(z) => {
                        self.seite = 4;
                        self.fall = z.wert.ort.fall;
                        *wahl = Some(z.wert.ort.bauteil.clone());
                        self.bauwerk.sprung = Some(z);
                    }
                    crate::nachweisplan::Ziel::Fach(n, i) => {
                        self.nachweisziel(n, i, stand, wahl.as_deref());
                    }
                }
                ui.ctx().request_repaint();
            }
            if alt != crate::system::hash(&stand.pruefplan)
                || vorher != crate::raum::fachwerte::eingaben(stand)
            {
                self.geprueft = false;
            }
            return;
        }
        let bereiche = crate::nachweise::liste(stand);
        let kalt_konflikt = kaltprofil_konflikt(stand);
        let s = &mut stand.system;
        let vor = s.stand(p);
        ui.horizontal_wrapped(|ui| {
            ui.label("Projekt");
            ui.add(TextEdit::singleline(&mut s.name).desired_width(160.));
            ui.label("Revision");
            ui.add(TextEdit::singleline(&mut s.revision).desired_width(98.));
            if p.pfad.is_some() && ui.button("PLAN-Auftrag verknüpfen").clicked() {
                match auftrag(p) {
                    Ok(a) if s.modell(p,Some(&a)).is_err() => self.meldung="Die Modellkennung des PLAN-Auftrags weicht ab. Lokale Kennung und Auftrag prüfen.".into(),
                    Ok(a) => {
                        *wahl = a["focus"][0].as_str().map(String::from);
                        if stand.auftrag.as_ref() != Some(&a) {
                            s.bestaetigt.clear();
                            self.geprueft = false;
                            self.fertig = None;
                        }
                        stand.auftrag = Some(a);
                        self.meldung = "Auftrag gebunden. Keine Freigabe.".into();
                    }
                    Err(e) => self.meldung = e,
                }
            }
        });
        if !s.aenderungen.is_empty() {
            ui.collapsing("Revisionsvergleich", |ui| {
                for a in &s.aenderungen {
                    ui.label(txt(a));
                }
            });
        }
        if let Some(a) = &stand.auftrag {
            ui.label(txt(format!(
                "{} · Modell {} · Fokus {}",
                a["operationId"], a["modelId"], a["focus"]
            )));
        }
        if self.seite == usize::MAX {
            let mut vorher = "";
            for f in &bereiche {
                if f.gruppe != vorher {
                    ui.separator();
                    ui.strong(f.gruppe);
                    vorher = f.gruppe;
                }
                let text = if f.aktiv {
                    format!("{} · angelegt", f.name)
                } else {
                    f.name.into()
                };
                if ui.selectable_label(false, text).clicked() {
                    self.seite = f.id;
                }
            }
        }
        ui.separator();
        if self.seite == 0 {
            if p.pfad.is_some() {
                self.gebaeude
                    .zeigen(ui, p, s, &mut stand.gebaeude, wahl, &vor);
                if p.modell.is_none() && stand.auftrag.is_none() {
                    ui.horizontal_wrapped(|ui|{
                        ui.label("Modellkennung für die Bewehrung");
                        ui.add(TextEdit::singleline(&mut s.modellkennung).desired_width(210.).hint_text("wie in PLAN").char_limit(255));
                        ui.small("Hilfe").on_hover_text("Die Datei enthält keine Modellkennung. Trage die Kennung aus PLAN ein, um den Bericht lokal zu übergeben. So entsteht kein Auftrag und keine Freigabe. Ein verknüpfter Auftrag liefert sie selbst.");
                    });
                }
                ui.collapsing("Geschosshöhen für Systemvorschläge · PLAN-Wände",|ui|{
 ui.label(txt("OK Fertigfußboden in m. Eigene Höhen ändern die Wandvorschläge, die Platten bleiben an der PLAN-Kote. Danach System erneut vorbereiten und Anschlüsse prüfen."));
 for (i,name) in p.ebenen.iter().enumerate(){
 if let Some(g)=p.geschosse.get(i){
    ui.label(txt(format!("{name} · {} · PLAN FFB {:.4} m · lichte Höhe {:.4} m · Aufbau {:.4} m · Plattenmitten {:.4} / {:.4} m",g.kennung,g.ffb,g.licht,g.aufbau,g.mitte,g.oben)));
    if s.hoehen.get(name)!=Some(&g.ffb)&&ui.button(format!("{name} auf PLAN-Höhe zurücksetzen")).clicked(){s.hoehen.insert(name.clone(),g.ffb);}
 }
 ui.horizontal_wrapped(|ui|{
 let mut z=s.hoehen.get(name).copied();option(ui,&format!("{} · m",name),&mut z);if let Some(h)=z{s.hoehen.insert(name.clone(),h);}else{s.hoehen.remove(name);}
 });}
 });
            }
            if s.teile.is_empty() {
                ui.add_space(12.);
                ui.label(title("Erstes Bauteil", 19.));
                ui.label(txt("Lege eine Stabachse oder eine Mittelfläche an. Geometrie, Material und Anschlüsse kannst du anschließend ergänzen."));
            } else {
                let mut n = [0usize; 4];
                for t in &s.teile {
                    n[t.rolle as usize] += 1
                }
                werte(
                    ui,
                    &[
                        ("Tragend", n[0].to_string()),
                        ("Nichttragend", n[1].to_string()),
                        ("Offen", n[2].to_string()),
                        ("Ersetzt", n[3].to_string()),
                    ],
                );
                if let Some(i) = s.teile.iter().position(|t| Some(&t.id) == wahl.as_ref()) {
                    self.auswahl = i;
                }
                self.auswahl = self.auswahl.min(s.teile.len().saturating_sub(1));
                ui.horizontal_wrapped(|ui| {
                    ComboBox::from_id_salt("sys-id")
                        .selected_text(
                            s.teile
                                .get(self.auswahl)
                                .map(|t| t.id.as_str())
                                .unwrap_or("Bauteil"),
                        )
                        .show_ui(ui, |ui| {
                            for (i, t) in s.teile.iter().enumerate() {
                                ui.selectable_value(
                                    &mut self.auswahl,
                                    i,
                                    format!("{} · {} · {:?}", t.id, t.geschoss, t.rolle),
                                );
                            }
                        });
                    if ui.button("Nächster offener Punkt").clicked() {
                        if let Some(i) = (1..=s.teile.len())
                            .map(|i| (i + self.auswahl) % s.teile.len())
                            .find(|&i| {
                                s.teile[i].rolle == Rolle::Offen || !s.teile[i].offen.is_empty()
                            })
                        {
                            self.auswahl = i;
                        }
                    }
                    for name in ["Neu", "Kopie"] {
                        if ui.button(name).clicked() {
                            let mut t = if name == "Kopie" {
                                s.teile.get(self.auswahl).cloned().unwrap_or_default()
                            } else {
                                Körper::default()
                            };
                            self.auswahl = s.teile.len();
                            // Eine lokale Kopie erhält keine Verknüpfung zum Zeichenobjekt.
                            t.planpunkt = None;
                            t.id = (1..)
                                .map(|i| format!("L-{i}"))
                                .find(|id| !s.teile.iter().any(|k| k.id == *id))
                                .unwrap();
                            s.teile.push(t);
                        }
                    }
                });
                let mut uebertragen = false;
                let profilteil = s
                    .teile
                    .get(self.auswahl)
                    .is_some_and(|t| s.profile.values().any(|g| g.ids.contains(&t.id)));
                if let Some(t) = s.teile.get_mut(self.auswahl) {
                    let quelle = p.index(&t.id);
                    if let Some(i) = quelle {
                        let q = &p.teile[i];
                        if let Some(b) = &q.fach.bim {
                            ui.collapsing("PLAN · Originalprofil und Schichten", |ui| {
                                ui.monospace(serde_json::to_string_pretty(b).unwrap_or_default());
                                if let Some(d) = &q.fach.bezugsdach {
                                    ui.monospace(
                                        serde_json::to_string_pretty(d).unwrap_or_default(),
                                    );
                                }
                            });
                        }
                        ui.label(txt(format!(
                            "PLAN · {} · {} · {} · XY ({}, {}) → ({}, {}) m",
                            p.bezug.revision,
                            q.art,
                            p.ebenen[q.geschoss],
                            q.a.x,
                            q.a.y,
                            q.b.x,
                            q.b.y
                        )));
                    }
                    let vorher = t.clone();
                    ui.push_id(self.auswahl, |ui| {
                        crate::planpunkt::eingabe(ui, p, t);
                        bauteil(ui, t, quelle.is_some() || profilteil)
                    });
                    let mut vorher = vorher;
                    vorher.raster = t.raster.clone();
                    if *t != vorher && t.gesperrt == vorher.gesperrt && t.rolle != Rolle::Offen {
                        t.gesperrt = true;
                    }
                    if let Some(i) = quelle {
                        if ui
                            .button("Lokale Idealisierung auf PLAN zurücksetzen")
                            .clicked()
                        {
                            *t = System::quelle(p).teile[i].clone();
                        }
                    }
                    if let Some([a, b]) = t.punkte {
                        if !t.flaeche {
                            ui.label(txt(format!(
                                "Achslänge {:.4} m",
                                fem::norm(std::array::from_fn(|j| a[j] - b[j]))
                            )));
                        }
                    }

                    if quelle.is_some()
                        && !s.aenderungen.is_empty()
                        && ui
                            .button("Lasten dieses Bauteils aus PLAN wiederherstellen")
                            .clicked()
                    {
                        s.lasten.retain(|l| l.id != t.id || l.modell.is_some());
                        s.lasten.extend(
                            System::quelle(p)
                                .lasten
                                .into_iter()
                                .filter(|l| l.id == t.id),
                        );
                    }
                    if t.rolle == Rolle::Tragend
                        && !t.material.is_empty()
                        && t.e_gpa > 0.
                        && t.nu.is_some()
                    {
                        uebertragen = ui
                        .button(
                            "Material auf alle ungesperrten Tragteile ohne Werkstoff übertragen",
                        )
                        .clicked();
                    }
                    *wahl = Some(t.id.clone());
                    if t.rolle == Rolle::Tragend
                        && ui.button("Starre Anschlüsse bearbeiten").clicked()
                    {
                        self.seite = 1;
                    }
                    if !profilteil
                        && quelle.is_none()
                        && ui.button("Lokales Bauteil entfernen").clicked()
                    {
                        s.teile.remove(self.auswahl);
                        *wahl = None;
                    }
                }
                if let Some(id) = wahl.clone() {
                    crate::ideal::editor(ui, s, p, &id, wahl, &mut self.meldung);
                }
                if uebertragen {
                    if let Some(q) = s.teile.get(self.auswahl).cloned() {
                        for t in &mut s.teile {
                            if t.rolle == Rolle::Tragend && !t.gesperrt && t.material.is_empty() {
                                t.material = q.material.clone();
                                t.e_gpa = q.e_gpa;
                                t.nu = q.nu;
                                t.wichte = q.wichte;
                            }
                        }
                    }
                }
            }
        } else if self.seite == 1 {
            arme(ui, s, wahl);
            lager(ui, s)
        } else if self.seite == 2 {
            if self
                .lastmanager
                .zeigen(ui, s, p, wahl, stand.erdbeben.as_ref())
            {
                lasten(ui, s, p);
            }
        } else if self.seite == 3 {
            if let Some(ziel) = self.vorlauf.zeigen(ui, s, p, &vor, wahl) {
                self.fachseite(ziel);
                return;
            }
            ui.horizontal_wrapped(|ui| {
                ui.label("Teilung je Rasterintervall");
                ui.add(DragValue::new(&mut s.teilung).range(1..=24));
            });
            if s.teile
                .iter()
                .any(|t| t.rolle == Rolle::Tragend && t.flaeche)
            {
                ui.horizontal_wrapped(|ui| {
                    let mut aktiv = s.zielweite.is_some();
                    if ui
                        .checkbox(&mut aktiv, "Schalennetz mit Zielweite")
                        .changed()
                    {
                        s.zielweite = aktiv.then_some(1.);
                    }
                    if let Some(h) = &mut s.zielweite {
                        ui.add(
                            DragValue::new(h)
                                .range(0.001..=500.)
                                .speed(0.02)
                                .suffix(" m"),
                        );
                    }
                });
                ui.checkbox(&mut s.innenrotation, "Schalen mit inneren Rotationen");
                if s.innenrotation {
                    ui.small("Örtliche Schubkontrolle aktiv. Sie verwendet die tatsächlichen Elementkräfte.");
                } else {
                    ui.checkbox(
                        &mut s.schubkontrolle,
                        "Örtliche Schubkontrolle aller ebenen Schalen",
                    );
                }
                ui.small("Für Wandfüße, Auflager und Ecken im Abschnitt Gebäudeschnitte eine Schalenlinie mit festen Messabschnitten anlegen. Die Gegenrechnung ersetzt keine Anschlussbemessung.");
                if s.innenrotation {
                    ui.small("Zwei lokale Drehungen pro Dreieck nach dem MITC3+-Ansatz. Ebene isotrope Schalen. Geänderte Biege- und Schubsteifigkeit im gesamten Lauf. Momente im Feld zusätzlich prüfen. Einen Netzvergleich mit gleicher Elementwahl rechnen.");
                } else {
                    ui.small("Standard · Kantenschub mit linearer Rotation. Die Elementwahl gilt für alle Geschosse und das Kontrollnetz.");
                }
                if s.zielweite.is_some() {
                    ui.small("Gemeinsame Zwischenknoten an Rändern und Anschlüssen. Die Zielweite steuert das Grundnetz. Die Rasterteilung verfeinert anschließend jedes Dreieck. Zuerst mit Teilung 1 beginnen.");
                }
            }
            kontrolle::eingabe(ui, s, wahl.as_deref());
            crate::erdbeben::vergleich::eingabe(ui, s, wahl.as_deref());
            crate::bauwerkslauf::schnitte::eingabe(ui, s, wahl.as_deref());
            let mut an = s.iteration.is_some();
            if ui
                .checkbox(
                    &mut an,
                    "Lastschritte für Kontakte, Ausfall oder II. Ordnung",
                )
                .changed()
            {
                s.iteration = an.then(Iteration::default);
            }
            if let Some(it) = &mut s.iteration {
                ui.horizontal_wrapped(|ui| {
                    ui.label("Schritte");
                    ui.add(DragValue::new(&mut it.schritte).range(1..=100));
                    ui.label("Iterationen je Schritt");
                    ui.add(DragValue::new(&mut it.limit).range(2..=200));
                    ui.label("Relative Toleranz");
                    ui.add(
                        DragValue::new(&mut it.toleranz)
                            .speed(1e-8)
                            .fixed_decimals(10)
                            .range(1e-10..=1e-5),
                    );
                });
                ui.label(txt("Jeder Fall und jede Kombination wird separat hochgefahren. Nur markierte Balken berücksichtigen II. Ordnung. Schalen und Versatzarme bleiben linear."));
            }
            ui.label("Annahmen und Rechenbasis");
            ui.add(
                TextEdit::multiline(&mut s.annahmen)
                    .desired_rows(2)
                    .desired_width(f32::INFINITY),
            );
            ui.label("Fachliche Prüfung durch");
            ui.text_edit_singleline(&mut s.pruefer);
            if ui.button("Gesamtes Netz prüfen").clicked() {
                self.meldung.clear();
                match p
                    .aktuell()
                    .and_then(|_| s.netz(p))
                    .and_then(|m| Ok((kontrolle::vorbereiten(s, p, &m)?, m)))
                {
                    Ok((z, m)) => {
                        self.zweitnetz = z;
                        self.netzform = crate::netzpruefung::qualitaet(&m);
                        self.netz = Some((s.stand(p), Arc::new(m)));
                    }
                    Err(e) => {
                        self.netz = None;
                        self.zweitnetz = None;
                        self.meldung = e
                    }
                }
            }
        }
        let key = s.stand(p);
        if key != vor {
            stand.vorschlag = None;
            s.bestaetigt.clear();
            self.geprueft = false;
            self.meldung.clear();
        }
        if self.fertig.as_ref().is_some_and(|(k, _)| *k != key) {
            self.geprueft = false;
        }
        self.laufstatus(ui, p, s, key.clone());
        if self.seite == 3 {
            if let Some((_, m)) = self.netz.as_ref().filter(|(k, _)| *k == key) {
                ui.label(format!(
                    "{} Knoten · {} Stäbe · {} Schalen · {} Fälle",
                    m.punkte.len(),
                    m.staebe.len(),
                    m.schalen.len(),
                    m.faelle.len()
                ));
                self.netzform.zeigen(ui, m);
                self.tragweg.pruefen(ui, &key, m, s, wahl);
                if let Some(z) = &self.zweitnetz {
                    ui.push_id("zweites-netz",|ui|{
                        ui.strong(format!("Kontrollnetz · {} Knoten · {} Stäbe · {} Schalen · {} Fälle", z.m.punkte.len(),z.m.staebe.len(),z.m.schalen.len(),z.m.faelle.len()));
                        z.qualitaet.zeigen(ui,&z.m);
                        ui.small("Deine Bestätigung gilt für beide Netze. Die Auswertung des Tragwerks verwendet weiter das Ausgangsnetz.");
                    });
                }
                ui.collapsing("Zusätzliche Netzprojektion", |ui| {
                    crate::fach::zeichne(ui, m, None, &mut self.blick, wahl, false)
                });
                if !m.arme.is_empty() {
                    ui.label(txt("Orange · starrer Anschluss, Kreis am Bezug"));
                    for (i, a) in m.arme.iter().enumerate() {
                        if ui
                            .button(format!(
                                "Arm {} · K{} → K{} · {} · r {:.4?} m",
                                i + 1,
                                a.bezug,
                                a.ende,
                                a.id,
                                a.vektor
                            ))
                            .clicked()
                        {
                            *wahl = Some(a.id.clone());
                        }
                    }
                }
                if let Some(id) = wahl.as_deref() {
                    ui.collapsing(format!("{id} · kürzester Anschlussweg zum Lager"), |ui| {
                        ui.label(txt(
                            "Topologischer Weg. Die tatsächlichen Kräfte liefert der Gesamtlauf.",
                        ));
                        for i in m.pfad(id) {
                            ui.label(txt(m.bezug(i)));
                        }
                    });
                }
                if s.pruefer.trim().is_empty() {
                    ui.label("Prüfperson eintragen und Modell kontrollieren.");
                } else if s.bestaetigt != key {
                    if self.lauf.is_none() && primary(ui,"Modell bestätigen und Gesamtgebäude rechnen").on_hover_text("Du bestätigst Zuordnung, Lasten, Verbindungen und Netz für diesen Stand. Alle Basisfälle und Kombinationen werden gerechnet.").clicked(){
                        if let Err(e)=p.aktuell(){self.meldung=e;return;}
                        s.bestaetigt=key.clone();
                        self.starten(ui,m.clone(),key.clone(),s);
                        return;
                    }
                    if ui
                        .button("Zuordnung, Lasten, Verbindungen und Netz bestätigen")
                        .clicked()
                    {
                        s.bestaetigt = key.clone();
                    }
                } else if self.lauf.is_none() && primary(ui, "Gesamtes Gebäude berechnen").clicked()
                {
                    if let Err(e) = p.aktuell() {
                        self.meldung = e;
                        return;
                    }
                    self.starten(ui, m.clone(), key.clone(), s);
                }
            }
        }
        if self.seite == 39 {
            ui.ctx().request_repaint();
            return;
        }
        if bereiche.iter().any(|f| f.id == self.seite) {
            let fem = self
                .fertig
                .as_ref()
                .filter(|(k, _)| k == &key && s.bestaetigt == key)
                .map(|(_, e)| (&e.m, &e.l));
            // Ein gemeinsamer Prüfwert für alle Fachseiten. System wird separat geprüft.
            macro_rules! fachstand {
                () => {
                    crate::system::hash(&(
                        (
                            &stand.erdbeben,
                            &stand.bebenraum,
                            &stand.gruendung,
                            &stand.knicklast,
                            &stand.baugrund,
                            &stand.pfahlgruppe,
                            &stand.stahlermuedung,
                            &stand.brettsperrholz,
                            &stand.felder,
                            &stand.sohllinien,
                        ),
                        (
                            &stand.stuetzen,
                            &stand.betonbrand,
                            &stand.mauerwerk,
                            &stand.betontraeger,
                            &stand.kaltprofil,
                            &stand.betonwand,
                            &stand.stabwerk,
                            &stand.vorspannung,
                        ),
                        (
                            &stand.stahlbau,
                            &stand.stahlbrand,
                            &stand.stahlanschluss,
                            &stand.verbund,
                            &stand.aluminium,
                            &stand.blech,
                            &stand.stuetzenfuss,
                        ),
                        (
                            &stand.holzbau,
                            &stand.holzbrand,
                            &stand.holzanschluss,
                            &stand.holzdetails,
                            &stand.holzdecke,
                            &stand.holztafel,
                        ),
                    ))
                };
            }
            let alt = fachstand!();
            if let Some(id) = stand
                .holzbau
                .keys()
                .find(|id| stand.stuetzen.contains_key(*id) || stand.stahlbau.contains_key(*id))
                .or_else(|| {
                    stand
                        .stahlbau
                        .keys()
                        .find(|id| stand.stuetzen.contains_key(*id))
                })
            {
                ui.colored_label(ui.visuals().error_fg_color,format!("{id} · Mehrere Baustoffnachweise am selben Stab. Zuordnung im jeweiligen Reiter bereinigen."));
            }
            let alu = aluminium_ids(stand.aluminium.as_ref());
            if let Some(id) = alu.iter().find(|id| {
                stand.stahlbau.contains_key(**id)
                    || stand.stahlbrand.contains_key(**id)
                    || stand.stahlanschluss.values().any(|q| q.bauteil == **id)
            }) {
                ui.colored_label(ui.visuals().error_fg_color,format!("{id} · Aluminium und EC3 wurden gleichzeitig zugeordnet. Zuordnung im entsprechenden Bereich entfernen."));
            }
            if let Some(id) = kalt_konflikt {
                ui.colored_label(ui.visuals().error_fg_color, format!("{id} · Kaltprofil und abweichender Baustoffnachweis. Zuordnung im jeweiligen Reiter prüfen."));
            }
            let gerechnet = self
                .fertig
                .as_ref()
                .filter(|(k, _)| k == &key && s.bestaetigt == key)
                .map(|(_, e)| e);
            if let Some(e) = gerechnet.filter(|_| self.seite != 38) {
                crate::bauwerkslauf::bemessung::hinweis(ui, e, wahl.as_deref());
            }
            match self.seite {
                40 => {
                    if let Some((i, modus)) =
                        self.sohlen
                            .zeigen(ui, s, &mut stand.sohllinien, wahl, &key, gerechnet)
                    {
                        self.seite = 4;
                        self.fall = i;
                        self.bebenziel = Some((key.clone(), i, modus));
                        ui.ctx().request_repaint();
                    }
                }
                38 => {
                    if let Some(ziel) =
                        self.feldsicht
                            .zeigen(ui, s, &mut stand.felder, wahl, &key, gerechnet)
                    {
                        self.seite = 4;
                        self.fall = ziel.wert.ort.fall;
                        *wahl = Some(ziel.wert.ort.bauteil.clone());
                        self.bauwerk.sprung = Some(ziel);
                        ui.ctx().request_repaint();
                    }
                }
                5 => self.stuetzen.zeigen(
                    ui,
                    s,
                    (
                        p,
                        stand
                            .auftrag
                            .as_ref()
                            .and_then(|a| a["modelId"].as_str())
                            .or(p.modell.as_deref())
                            .or_else(|| {
                                (!s.modellkennung.is_empty()).then_some(s.modellkennung.as_str())
                            }),
                        &mut stand.ruecklaeufe,
                        stand.bewehrung.as_deref(),
                    ),
                    &mut stand.stuetzen,
                    wahl,
                    &key,
                    fem,
                ),
                6 => self.stahlbau.zeigen(
                    ui,
                    s,
                    &mut stand.stahlbau,
                    &alu,
                    &verbund_ids(stand.verbund.as_ref()),
                    wahl.as_deref(),
                    &key,
                    fem,
                ),
                7 => self
                    .holzbau
                    .zeigen(ui, s, &mut stand.holzbau, wahl.as_deref(), &key, fem),
                8 => {
                    self.erdbeben.zeigen(ui, s, &mut stand.erdbeben, &key, fem);
                    if let Some(v) = stand
                        .erdbeben
                        .as_ref()
                        .and_then(|v| self.erdbeben.perioden(ui, s, p, v))
                    {
                        s.ersatzbeben = Some(v);
                        s.bestaetigt.clear();
                        self.seite = 2;
                        self.lastmanager.erdbeben();
                    }
                    if stand
                        .erdbeben
                        .as_ref()
                        .is_some_and(|v| v.erforderlich == Some(true) && v.vertikal == Some(true))
                    {
                        self.bebenraum.zeigen(
                            ui,
                            s,
                            &mut stand.bebenraum,
                            &key,
                            fem,
                            stand.erdbeben.as_ref(),
                        );
                    } else {
                        self.bebenraum = Default::default();
                        if stand.bebenraum.is_some() {
                            ui.small("Räumliche Eingaben sind gespeichert und bei ausgeschaltetem Vertikalanteil inaktiv.");
                            ui.collapsing("Räumlichen Ansatz entfernen", |ui| {
                                if ui.button("Gespeicherte XYZ-Eingaben verwerfen").clicked() {
                                    stand.bebenraum = None;
                                }
                            });
                        }
                    }
                }
                9 => self
                    .gruendung
                    .zeigen(ui, s, &mut stand.gruendung, &key, fem),
                10 => self
                    .betonbrand
                    .zeigen(ui, s, &mut stand.betonbrand, &key, fem),
                11 => self.holzanschluss.zeigen(
                    ui,
                    s,
                    &mut stand.holzanschluss,
                    wahl.as_deref(),
                    &key,
                    fem,
                ),
                12 => self.stahlbrand.zeigen(
                    ui,
                    s,
                    &mut stand.stahlbrand,
                    &alu,
                    wahl.as_deref(),
                    &key,
                    fem,
                ),
                13 => self
                    .mauerwerk
                    .zeigen(ui, s, &mut stand.mauerwerk, &key, fem),
                14 => self.verbund.zeigen(ui, s, &mut stand.verbund, &key, fem),
                15 => {
                    self.holzbrand
                        .zeigen(ui, s, &mut stand.holzbrand, wahl.as_deref(), &key, fem)
                }
                16 => self.stahlanschluss.zeigen(
                    ui,
                    s,
                    &mut stand.stahlanschluss,
                    &alu,
                    wahl.as_deref(),
                    &key,
                    fem,
                ),
                17 => self
                    .aluminium
                    .zeigen(ui, s, &mut stand.aluminium, &key, fem),
                18 => self
                    .knicklast
                    .zeigen(ui, s, &mut stand.knicklast, &key, fem),
                30 => self
                    .kaltprofil
                    .zeigen(ui, s, &mut stand.kaltprofil, &key, fem),
                33 => self
                    .betontraeger
                    .zeigen(ui, s, &mut stand.betontraeger, &key, fem),
                19 => self
                    .betonwand
                    .zeigen(ui, s, &mut stand.betonwand, &key, fem),
                20 => self.holzdetails.zeigen(
                    ui,
                    s,
                    &mut stand.holzdetails,
                    &stand.holzbau,
                    &key,
                    fem,
                ),
                21 => self.stabwerk.zeigen(ui, s, &mut stand.stabwerk, &key, fem),
                22 => self
                    .blech
                    .zeigen(ui, s, &mut stand.blech, &stand.stahlbau, &key, fem),
                23 => self
                    .holzdecke
                    .zeigen(ui, s, &mut stand.holzdecke, &stand.holzbau, &key, fem),
                24 => self.baugrund.zeigen(
                    ui,
                    s,
                    &mut stand.baugrund,
                    &key,
                    fem,
                    stand.gruendung.as_ref(),
                ),
                25 => self
                    .vorspannung
                    .zeigen(ui, s, &mut stand.vorspannung, &key, fem),
                26 => self
                    .stuetzenfuss
                    .zeigen(ui, s, &mut stand.stuetzenfuss, &key, fem),
                27 => self
                    .holztafel
                    .zeigen(ui, s, &mut stand.holztafel, &key, fem),
                29 => self
                    .stahlermuedung
                    .zeigen(ui, s, &mut stand.stahlermuedung, &key, fem),
                31 => self
                    .brettsperrholz
                    .zeigen(ui, s, &mut stand.brettsperrholz, &key, fem),
                32 => self.stuetzwand.zeigen(ui, s, &key, fem),
                28 => self
                    .pfahlgruppe
                    .zeigen(ui, s, &mut stand.pfahlgruppe, &key, fem),
                _ => unreachable!(),
            }
            if alt != fachstand!() {
                self.geprueft = false;
            }
        }
        if self.seite == 4 {
            if let Some((_, e)) = self
                .fertig
                .as_ref()
                .filter(|(k, _)| *k == key && s.bestaetigt == key)
            {
                self.fall = self.fall.min(e.m.faelle.len() - 1);
                self.bauwerk.fallwahl(ui, &e.m, &mut self.fall);
                match crate::referenz::Bindung::neu(s, p, stand.auftrag.as_ref(), &key) {
                    Ok(b) => {
                        let (neu, ziel) = self.referenz.zeigen(
                            ui,
                            &b,
                            s,
                            e,
                            &mut stand.referenzen,
                            self.fall,
                            wahl.as_deref(),
                        );
                        if neu {
                            self.geprueft = false;
                        }
                        if let Some(z) = ziel {
                            self.fall = z.wert.ort.fall;
                            *wahl = (!z.wert.ort.bauteil.is_empty())
                                .then(|| z.wert.ort.bauteil.clone());
                            self.bauwerk.sprung = Some(z);
                            ui.ctx().request_repaint();
                        }
                    }
                    Err(w) => {
                        ui.colored_label(WARNUNG, w);
                    }
                }
                self.tragweg.ergebnis(ui, &e.wege, &e.m, wahl, self.fall);
                e.eingang.anzeigen(ui, &e.m, self.fall, wahl);
                if let Some(q) = &e.eigentest {
                    crate::erdbeben::vergleich::anzeigen(ui, q, &mut self.probe_mode);
                }
                if let Some(q) = e.vergleich.as_ref().and_then(|v| v.adaptive.as_ref()) {
                    let (sprung, stufe) = q.zeigen(ui, e, self.fall);
                    if let Some(j) = stufe {
                        match q.uebernehmen(s, p, j) {
                            Ok(()) => {
                                self.seite = 3;
                                self.geprueft = false;
                                self.meldung=format!("Netz aus Vergleich {} im Entwurf. Gesamtes Netz prüfen und den Stand vor der Berechnung neu bestätigen.",j+1);
                            }
                            Err(h) => self.meldung = h,
                        }
                        ui.ctx().request_repaint();
                        return;
                    }
                    if let Some(ziel) = sprung {
                        self.fall = ziel.wert.ort.fall;
                        *wahl = Some(ziel.wert.ort.bauteil.clone());
                        self.bauwerk.sprung = Some(ziel);
                        ui.ctx().request_repaint();
                    }
                }
                // Konvergenz und Restfehler des ausgewählten Laufes gehören an
                // den Fall, auch wenn die Ergebnistabellen lang sind.
                let f = &e.l.faelle[self.fall];
                if let Some(ende) = f.schritte.last() {
                    ui.strong(format!(
                        "{} Lastschritte konvergiert · Zusatzmoment XYZ {:+.5?} kNm",
                        f.schritte.len(),
                        f.zusatzmoment
                    ));
                    ui.collapsing("Endzustand und Lastschritte",|ui|{
                        for text in &ende.status{ui.label(text);}
                        for (i,s) in f.schritte.iter().enumerate(){
                            ui.collapsing(format!("Schritt {} · λ {:.4} · {} Iterationen · Δ {:.2e} · Rest {:.2e} · {:.5} mm",i+1,s.faktor,s.anzahl,s.aenderung,s.rest,s.maximum_mm),|ui|{
                                for text in &s.status{ui.label(text);}
                            });
                        }
                    });
                }
                let (max, u) = f.spitze();
                ui.label(format!(
                    "{} Gleichungen · max. Knotenweg {u:.5} mm an K{max} · Restfehler {:.2e}",
                    f.schritte.last().map_or(e.l.anzahl, |s| s.gleichungen),
                    f.fehler
                ));
                self.bauwerk.zeigen(ui, s, e, &key, &mut self.fall, wahl);
                if let Some((i, modus)) =
                    e.beben.as_ref().and_then(|b| b.zeigen(ui, &e.m, self.fall))
                {
                    self.fall = i;
                    self.bebenziel = Some((key.clone(), i, modus));
                    ui.ctx().request_repaint();
                }
                if let Some(ziel) = e.schnitte.zeigen(
                    ui,
                    &mut self.fall,
                    e.vergleich
                        .as_ref()
                        .and_then(|t| t.section_balance.as_ref()),
                ) {
                    *wahl = Some(ziel.wert.ort.bauteil.clone());
                    self.bauwerk.sprung = Some(ziel);
                    ui.ctx().request_repaint();
                }
                if s.schnitte.as_ref().is_some_and(|p| p.grenzen.is_some()) && e.vergleich.is_none()
                {
                    ui.colored_label(
                        crate::design::WARNUNG,
                        "Projektziele noch offen. Für die Kontrolle ein zweites Netz beauftragen.",
                    );
                }
                if let Some(t) = &e.vergleich {
                    if let Some(ziel) = t.zeigen(ui, self.fall) {
                        self.fall = ziel.wert.ort.fall;
                        *wahl = (!ziel.wert.ort.bauteil.is_empty())
                            .then(|| ziel.wert.ort.bauteil.clone());
                        self.bauwerk.sprung = Some(ziel);
                        ui.ctx().request_repaint();
                    }
                }
                if !e.m.design.is_empty() {
                    ui.strong(format!("Hüllwerte innerhalb {}", e.m.familie(self.fall)));
                    if let Some(f) = e.m.design.iter().find(|f| f.case == e.m.faelle[self.fall]) {
                        ui.label(f.text());
                    }
                }
                crate::bettung::ergebnis(ui, s, &e.m, &e.l, &mut self.fall);
                let f = &e.l.faelle[self.fall];
                ui.collapsing("Zusätzliche Ergebnisprojektion", |ui| {
                    crate::fach::zeichne(ui, &e.m, Some(f), &mut self.blick, wahl, true);
                    self.blick.anzeige(ui);
                });
                ComboBox::from_id_salt("ergebnis-id")
                    .selected_text(wahl.as_deref().unwrap_or("Bauteil auswählen"))
                    .show_ui(ui, |ui| {
                        for t in s
                            .teile
                            .iter()
                            .filter(|t| t.rolle == Rolle::Tragend || s.profile.contains_key(&t.id))
                        {
                            ui.selectable_value(wahl, Some(t.id.clone()), &t.id);
                        }
                    });
                if let Some((revision, regelstand, werte)) = &self.zuvor {
                    ui.collapsing("Vergleich mit vorigem Gesamtlauf",|ui|{
                    if regelstand!=&e.m.regelstand{ui.label("Andere Kombinationsgrundlage · Vergleich gesperrt");return;}
 ui.label(txt(format!("Vorher {revision} · maximaler Verschiebungsbetrag in mm · gleicher Fall, ggf. anderes Netz")));
                    for ((teil,fall),wert) in spitzen(e){
                        if fall==e.m.faelle[self.fall]{
                            if let Some(alt)=werte.get(&(teil.clone(),fall)){
                                if ui.button(format!("{teil} · {alt:.5} → {wert:.5} · Δ {:+.5}",wert-alt)).clicked(){*wahl=Some(teil.clone());}
                            }
                        }
                    }
                    });
                }
                if let Some((id, _)) = s
                    .profile
                    .iter()
                    .find(|(_, g)| wahl.as_ref().is_some_and(|k| g.ids.contains(k)))
                {
                    if ui.button(format!("Gesamter PLAN-Körper {id}")).clicked() {
                        *wahl = Some(id.clone());
                    }
                }
                let id = wahl.as_deref().unwrap_or_default();
                let gehoert = |key: &String| {
                    key == id || s.profile.get(id).is_some_and(|g| g.ids.contains(key))
                };
                if s.profile.contains_key(id) {
                    ui.label("Teilflächen haben eigene lokale Achsen. Zum Vergleich globale Tensoren verwenden.");
                }
                if let Some([x, y, z]) = e.m.rahmen.get(id) {
                    ui.label(txt(format!(
                        "Flächenachsen in XYZ · x {x:.3?} · y {y:.3?} · n {z:.3?}"
                    )));
                }
                let mut knoten = std::collections::BTreeSet::new();
                for (a, b, _, _, k) in &e.m.staebe {
                    if gehoert(k) {
                        knoten.extend([*a, *b]);
                    }
                }
                for (q, _, k) in &e.m.schalen {
                    if gehoert(k) {
                        knoten.extend(q.iter().copied());
                    }
                }
                for (i, a) in
                    e.m.arme
                        .iter()
                        .enumerate()
                        .filter(|(_, a)| id.is_empty() || gehoert(&a.id) || gehoert(&a.ziel))
                {
                    let kraft = &f.armkraefte[i];
                    ui.strong(format!(
                        "Arm {} · {} → {} · r {:.4?} m",
                        i + 1,
                        if a.ziel.is_empty() { "Lager" } else { &a.ziel },
                        a.id,
                        a.vektor
                    ));
                    for (name, k, v) in [
                        ("Bezug", a.bezug, kraft.am_bezug),
                        ("Ende", a.ende, kraft.am_ende),
                    ] {
                        ui.label(format!(
                            "{name} K{k} · XYZ {:.4?} m · u {:.5?} mm · φ {:.5?} mrad",
                            e.m.punkte[k],
                            f.u[k],
                            f.drehung[k].map(|x| x * 1000.)
                        ));
                        ui.label(format!(
                            "Arm auf Knoten · F {:.5?} kN · M {:.5?} kNm (global)",
                            &v[..3],
                            &v[3..]
                        ));
                    }
                }
                if !knoten.is_empty() {
                    band(
                        ui,
                        &format!("{} · {} Knoten im Gebäudelauf", id, knoten.len()),
                    );
                    if let Some((v, i, j)) = e
                        .l
                        .faelle
                        .iter()
                        .enumerate()
                        .filter(|(k, _)| e.m.familie(*k) == e.m.familie(self.fall))
                        .flat_map(|(j, f)| knoten.iter().map(move |&i| (fem::norm(f.u[i]), i, j)))
                        .max_by(|a, b| a.0.total_cmp(&b.0))
                    {
                        if ui
                            .button(format!(
                                "Hüllwert |u| {v:.4} mm · K{i} · zu {}",
                                e.m.faelle[j]
                            ))
                            .clicked()
                        {
                            self.fall = j;
                        }
                    }
                    if let Some(t) = s
                        .teile
                        .iter()
                        .find(|t| t.id == id && !t.flaeche && t.rolle == Rolle::Tragend)
                    {
                        self.schnitte.zeigen(ui, t, &e.m, &e.l, &mut self.fall);
                    }
                    ui.collapsing("Elementenden und Schalenmitten · Betragsmaxima", |ui| {
                        for flaeche in [false, true] {
                            let namen: &[&str] = if flaeche {
                                &["Nx", "Ny", "Nxy", "Mx", "My", "Mxy", "Qx", "Qy"]
                            } else {
                                &["N", "Vy", "Vz", "Mt", "My", "Mz"]
                            };
                            for (j, name) in namen.iter().enumerate() {
                                let mut wert: Option<(f64, usize, usize, String)> = None;
                                let mut pruefe = |x: f64, k, i, ort: &str| {
                                    if wert.as_ref().is_none_or(|(a, _, _, _)| x.abs() > a.abs()) {
                                        wert = Some((x, k, i, ort.into()))
                                    }
                                };
                                for (k, f) in e.l.faelle.iter().enumerate() {
                                    if e.m.familie(k) != e.m.familie(self.fall) {
                                        continue;
                                    }
                                    if flaeche {
                                        for (i, (_, _, ziel)) in e.m.schalen.iter().enumerate() {
                                            if gehoert(ziel) {
                                                pruefe(f.mitte[i][j], k, i, "Mitte")
                                            }
                                        }
                                    } else {
                                        for (i, (_, _, _, _, ziel)) in e.m.staebe.iter().enumerate()
                                        {
                                            if gehoert(ziel) {
                                                pruefe(-f.enden[i][j], k, i, "A");
                                                pruefe(f.enden[i][6 + j], k, i, "B");
                                            }
                                        }
                                    }
                                }
                                if let Some((v, k, i, ort)) = wert {
                                    let einheit = match (flaeche, j) {
                                        (true, 3..=5) => "kNm/m",
                                        (true, _) => "kN/m",
                                        (false, 0..=2) => "kN",
                                        _ => "kNm",
                                    };
                                    if ui
                                        .button(format!(
                                            "{name} {v:+.4} {einheit} · Element {i} {ort} · {}",
                                            e.m.faelle[k]
                                        ))
                                        .clicked()
                                    {
                                        self.fall = k;
                                    }
                                }
                            }
                        }
                    });
                    ui.collapsing("Verschiebung XYZ in mm und Elementkräfte", |ui| {
                        for k in knoten {
                            ui.monospace(format!("K{k} {:+.5?}", f.u[k]));
                        }
                        for (i, (a, b, _, _, k)) in e.m.staebe.iter().enumerate() {
                            if gehoert(k) {
                                ui.label(format!(
                                    "K{a} → K{b} · lokale Endkräfte N Vy Vz Mt My Mz · kN und kNm"
                                ));
                                for v in f.enden[i].chunks(6) {
                                    ui.monospace(format!("{v:+.4?}"));
                                }
                            }
                        }
                        for (i, (q, _, k)) in e.m.schalen.iter().enumerate() {
                            if gehoert(k) {
                                ui.label(format!(
                                    "{q:?} · innere Knotenkräfte {} in kN {:+.4?}",
                                    normal(&e.m, q),
                                    f.schalen[i]
                                ));
                                let v = f.mitte[i];
                                if let Some(&basis) = e.m.basis(i,k) {
                                    let (n, m, q) = global(basis, v);
                                    if s.profile.contains_key(id)||e.m.segmentbasis.contains_key(&i){ui.label(format!("Element {i} · x y n in XYZ {basis:.4?}"));}
                                    ui.label(format!("Global · N {n:+.3?} kN/m · M {m:+.3?} kNm/m · Q {q:+.3?} kN/m"));
                                    ui.label(txt("Tensoren XX YY ZZ XY XZ YZ · Querkraft XYZ"));
                                }
                                ui.label(format!("Mitte · N (x,y,xy) {:+.3?} kN/m · M (x,y,xy) {:+.3?} kNm/m · Q (x,y) {:+.3?} kN/m",&v[..3],&v[3..6],&v[6..]));
                            }
                        }
                    });
                }
                ui.collapsing(
                    "Gleichgewicht und Lagerreaktionen · XYZ · kN und kNm",
                    |ui| {
                        ui.label(format!("Last {:+.4?}", f.last));
                        ui.label(format!("Reaktion {:+.4?}", f.reaktion));
                        crate::linienlager::ergebnis(ui, s, &e.m, f);
                        crate::polster::zeigen(ui, &e.schnitte.pads, self.fall);
                        for (i, v) in e.m.lager.iter().zip(&f.lager) {
                            ui.label(format!("K{i} {v:+.4?}"));
                        }
                    },
                );
                ui.collapsing("Netzvergleich · Verformungen und Schnittgrößen", |ui| {
                    crate::netzpruefung::vergleich(ui, &self.studien, s, p, &e.m.faelle[self.fall]);
                });
                ui.checkbox(
                    &mut self.geprueft,
                    "Ergebnisse fachlich geprüft · keine Bemessungsfreigabe",
                );
                ui.horizontal_wrapped(|ui|{
                    if ui.button("Prüfmappe erstellen …").on_hover_text("In einem neuen Unterordner Statik.html, vollständige Rechendaten und CSV-Tabellen speichern. Je nach Netz mehrere hundert MB.").clicked(){
                        if let Some(path)=rfd::FileDialog::new().set_title("Zielordner für neuen Unterordner wählen").pick_folder(){
                            let name=format!("Statik-{}",key.trim_start_matches("sha256:").chars().take(12).collect::<String>());
                            let mut ziel=path.join(&name);
                            for i in 2..=10000{if !ziel.exists(){break}ziel=path.join(format!("{name}-{i}"));}
                            self.meldung=p.aktuell().and_then(|_|bericht(stand,p,e,self.geprueft))
                                .and_then(|d|crate::pruefbericht::mappe::schreiben(&ziel,&d,p)).map_or_else(|w|format!("Keine vollständige Prüfmappe · {w}"),|_|format!("Prüfmappe geschrieben und gegengelesen · {}",ziel.display()));
                        }
                    }
                    if ui.button("Mappe prüfen …").clicked(){
                        if let Some(path)=rfd::FileDialog::new().set_title("Prüfmappe auswählen").pick_folder(){
                            self.meldung=crate::pruefbericht::mappe::pruefen(&path).unwrap_or_else(|e|format!("Prüfung offen · {e}"));
                        }
                    }
                });
                ui.add(
                    TextEdit::singleline(&mut self.pfad)
                        .hint_text("Neuer Dateipfad mit .html oder .json")
                        .desired_width(f32::INFINITY),
                );
                let ziel = std::path::Path::new(self.pfad.trim());
                if ui
                    .add_enabled(
                        ziel.extension()
                            .is_some_and(|x| x.eq_ignore_ascii_case("html")),
                        Button::new("Druckbericht als HTML speichern"),
                    )
                    .clicked()
                {
                    self.meldung = p
                        .aktuell()
                        .and_then(|_| bericht(stand, p, e, self.geprueft))
                        .and_then(|d| crate::pruefbericht::speichern(ziel, &d))
                        .map_or_else(
                            |e| e,
                            |_| "Druckbericht gespeichert und wieder gelesen.".into(),
                        );
                }
                for plan in [false, true] {
                    if ui
                        .add_enabled(
                            ziel.extension().is_some_and(|x| x == "json")
                                && (!plan || self.geprueft && stand.auftrag.is_some()),
                            Button::new(if plan {
                                "Entwurf für PLAN speichern"
                            } else {
                                "Rechendaten als JSON speichern"
                            }),
                        )
                        .clicked()
                    {
                        let data = bericht(stand, p, e, self.geprueft);
                        self.meldung = data
                            .and_then(|data| export(p, stand.auftrag.as_ref(), plan, data))
                            .and_then(|v| schreiben(&self.pfad, &v))
                            .map_or_else(|e| e, |_| "Datei gespeichert und wieder gelesen.".into());
                    }
                }
            } else {
                ui.label("Kein aktuelles Ergebnis. Unter „Netz und Lauf“ prüfen und rechnen.");
            }
        }
        ui.label(txt("Elastisches Material · keine Bemessungsfreigabe"));
        if !self.meldung.is_empty() {
            ui.label(&self.meldung);
        }
    }
}
fn normal(m: &Netz, q: &[usize]) -> &'static str {
    if q.len() == 3 {
        return "entlang n";
    }
    let a = m.punkte[q[0]];
    if a[2] == m.punkte[q[3]][2] {
        "Z"
    } else if a[0] == m.punkte[q[1]][0] {
        "X"
    } else {
        "Y"
    }
}
fn global([x, y, _]: [Punkt; 3], v: [f64; 8]) -> ([f64; 6], [f64; 6], Punkt) {
    let tensor = |j: usize| {
        [(0, 0), (1, 1), (2, 2), (0, 1), (0, 2), (1, 2)].map(|(a, b)| {
            v[j] * x[a] * x[b] + v[j + 1] * y[a] * y[b] + v[j + 2] * (x[a] * y[b] + y[a] * x[b])
        })
    };
    (
        tensor(0),
        tensor(3),
        std::array::from_fn(|i| v[6] * x[i] + v[7] * y[i]),
    )
}

fn spitzen(e: &Ergebnis) -> std::collections::BTreeMap<(String, String), f64> {
    let mut werte = std::collections::BTreeMap::new();
    for (fall, f) in e.m.faelle.iter().zip(&e.l.faelle) {
        let mut add = |id: &str, i: usize| {
            let v = werte.entry((id.to_string(), fall.clone())).or_insert(0_f64);
            *v = (*v).max(fem::norm(f.u[i]));
        };
        for (a, b, _, _, id) in &e.m.staebe {
            add(id, *a);
            add(id, *b);
        }
        for (q, _, id) in &e.m.schalen {
            for &i in q {
                add(id, i);
            }
        }
    }
    werte
}
pub(crate) fn verbund_ids(v: Option<&crate::verbund::Eingabe>) -> std::collections::BTreeSet<&str> {
    v.into_iter()
        .flat_map(|e| &e.traeger)
        .map(|t| t.id.as_str())
        .filter(|id| !id.trim().is_empty())
        .collect()
}
pub(crate) fn aluminium_ids(
    alu: Option<&crate::aluminium::Eingabe>,
) -> std::collections::BTreeSet<&str> {
    alu.into_iter()
        .flat_map(|a| &a.staebe)
        .map(|a| a.id.as_str())
        .filter(|id| !id.trim().is_empty())
        .collect()
}
fn kaltprofil_konflikt(stand: &Stand) -> Option<String> {
    let alu = aluminium_ids(stand.aluminium.as_ref());
    let verbund = verbund_ids(stand.verbund.as_ref());
    stand
        .system
        .teile
        .iter()
        .find(|t| {
            let id = t.id.as_str();
            (t.kaltprofil.is_some()
                || stand
                    .kaltprofil
                    .as_ref()
                    .is_some_and(|v| v.staebe.contains_key(id)))
                && (t.stahlprofil.is_some()
                    || t.beton_gurt.is_some()
                    || alu.contains(id)
                    || verbund.contains(id)
                    || stand.stahlbau.contains_key(id)
                    || stand.stahlbrand.contains_key(id)
                    || stand.stahlanschluss.values().any(|q| q.bauteil == id)
                    || stand
                        .blech
                        .as_ref()
                        .is_some_and(|v| v.traeger.contains_key(id))
                    || stand.stuetzen.contains_key(id)
                    || stand.holzbau.contains_key(id)
                    || stand
                        .stuetzenfuss
                        .as_ref()
                        .is_some_and(|v| v.stuetzen.contains_key(id))
                    || stand
                        .vorspannung
                        .as_ref()
                        .is_some_and(|v| v.traeger.iter().any(|b| b.id == id))
                    || stand
                        .betonbrand
                        .as_ref()
                        .is_some_and(|v| v.teile.iter().any(|b| b.id == id))
                    || stand.holzbrand.contains_key(id))
        })
        .map(|t| t.id.clone())
}
pub(crate) fn materialpruefung(stand: &Stand) -> R<()> {
    if let Some(id) = kaltprofil_konflikt(stand) {
        return Err(format!(
            "{id} · Kaltprofil mit widersprüchlicher Material- oder Profilzuordnung."
        ));
    }
    let alu = aluminium_ids(stand.aluminium.as_ref());
    for &id in &alu {
        if stand.stahlbau.contains_key(id)
            || stand.stahlbrand.contains_key(id)
            || stand.stahlanschluss.values().any(|q| q.bauteil == id)
            || stand.stuetzen.contains_key(id)
            || stand.holzbau.contains_key(id)
            || stand.holzbrand.contains_key(id)
            || stand
                .verbund
                .as_ref()
                .is_some_and(|v| v.traeger.iter().any(|q| q.id == id))
        {
            return Err(format!("{id} · Aluminium und anderer Baustoff im selben Nachweisstand. Zuerst Materialzuordnung berichtigen."));
        }
    }
    let mut zugeordnet = std::collections::BTreeSet::new();
    for id in stand
        .stuetzen
        .keys()
        .chain(stand.stahlbau.keys())
        .chain(stand.holzbau.keys())
    {
        if !zugeordnet.insert(id) {
            return Err(format!("{id} · Mehrere Baustoffe zur Stabbemessung gewählt. Zuordnung eindeutig festlegen."));
        }
    }
    Ok(())
}
fn bericht(stand: &Stand, p: &Plan, e: &Ergebnis, geprueft: bool) -> R<Value> {
    let mut daten = fachbericht(stand, p, e, geprueft, Auszug::Bericht)?;
    crate::module::bericht(stand, p, &mut daten);
    Ok(daten)
}
impl Platz {
    pub(crate) fn aktueller_lauf(&self, stand: &Stand, p: &Plan) -> bool {
        let k = stand.system.stand(p);
        k == stand.system.bestaetigt && self.fertig.as_ref().is_some_and(|(key, _)| key == &k)
    }
    pub(crate) fn fachlauf(&self, stand: &Stand, p: &Plan) -> R<(String, Vec<u8>)> {
        self.details(stand, p, Auszug::Detail)
    }
    pub(crate) fn schalenlauf(
        &self,
        stand: &Stand,
        p: &Plan,
        id: Option<&str>,
    ) -> R<(String, Vec<u8>)> {
        self.details(stand, p, Auszug::Flaechen(id))
    }
    fn details(&self, stand: &Stand, p: &Plan, ziel: Auszug<'_>) -> R<(String, Vec<u8>)> {
        p.aktuell()?;
        if !self.aktueller_lauf(stand, p) || self.lauf.is_some() {
            return Err("Für diesen Stand fehlt eine abgeschlossene Gesamtberechnung. Modell bestätigen und unter FEM berechnen.".into());
        }
        let (_, e) = self
            .fertig
            .as_ref()
            .ok_or("Bitte zunächst die FEM berechnen.")?;
        let daten = fachbericht(stand, p, e, self.geprueft, ziel)?;
        let modell = daten
            .pointer("/sourceModel/modelId")
            .and_then(Value::as_str)
            .ok_or("Modellkennung im Tragwerk ergänzen.")?
            .to_owned();
        let bytes = serde_json::to_vec(&daten).map_err(|e| e.to_string())?;
        if bytes.len() > 128 * 1024 * 1024 {
            return Err(
                "Der Fachauszug überschreitet 128 MiB. Nur eine Fläche wählen oder den Abschnitt im Detailnachweis eingrenzen.".into(),
            );
        }
        Ok((modell, bytes))
    }
}
#[derive(Clone, Copy)]
enum Auszug<'a> {
    Bericht,
    Detail,
    Flaechen(Option<&'a str>),
}
fn fachbericht(
    stand: &Stand,
    p: &Plan,
    e: &Ergebnis,
    geprueft: bool,
    ziel: Auszug<'_>,
) -> R<Value> {
    let intern = !matches!(ziel, Auszug::Bericht);
    let nur_schale = matches!(ziel, Auszug::Flaechen(_));
    materialpruefung(stand)?;
    let alu = aluminium_ids(stand.aluminium.as_ref());
    let s = &stand.system;
    let a = stand.auftrag.as_ref();
    let stuetzen = &stand.stuetzen;
    let stahlbau = &stand.stahlbau;
    let holzbau = &stand.holzbau;
    if let Some(req) = a {
        let b = &p.bezug;
        let model = req["modelId"]
            .as_str()
            .filter(|x| !x.trim().is_empty())
            .ok_or("PLAN-Modell fehlt")?;
        let mut focus = std::collections::BTreeSet::new();
        for entry in req["focus"].as_array().ok_or("PLAN-Fokus fehlt")? {
            let key = entry.as_str().ok_or("PLAN-Kennung fehlt")?;
            if !focus.insert(key) || p.index(key).is_none() {
                return Err(format!("PLAN-Fokus {key} fehlt oder ist doppelt"));
            }
        }
        if req["schemaVersion"] != "kionov.plan-handoff/1"
            || req["source"] != "KIONOV.plan"
            || req["operationId"]
                .as_str()
                .is_none_or(|x| x.trim().is_empty())
            || req["projectId"] != b.projekt_id
            || req["revisionId"] != b.revision
            || req["appId"] != "struct"
            || req["scope"] != "wholeBuilding"
            || req["tool"] != "deriveSystem"
            || p.modell.as_ref().is_some_and(|x| x != model)
            || req["snapshotHash"]
                != crate::planauftrag::snapshot(&b.projekt_id, model, &b.revision, &b.digest)
        {
            return Err("PLAN-Auftrag und Rechenstand stimmen nicht überein".into());
        }
    }
    let run = s.stand(p);
    let modell_id = s
        .modell(p, a)?
        .or_else(|| (intern && p.lokal()).then_some(p.bezug.projekt_id.as_str()));
    let snapshot = modell_id.map(|id| {
        crate::planauftrag::snapshot(&p.bezug.projekt_id, id, &p.bezug.revision, &p.bezug.digest)
    });
    let mut referenzen = std::collections::BTreeMap::<String, Vec<usize>>::new();
    for (i, b) in e.m.staebe.iter().enumerate() {
        referenzen.entry(b.4.clone()).or_default().push(i);
    }
    let mut knotenmax = spitzen(e);
    let mut flaechen = std::collections::BTreeMap::<String, Vec<usize>>::new();
    for (i, (_, _, id)) in e.m.schalen.iter().enumerate() {
        flaechen.entry(id.clone()).or_default().push(i);
    }
    for (id, g) in &s.profile {
        let indices: Vec<_> =
            e.m.schalen
                .iter()
                .enumerate()
                .filter_map(|(i, (_, _, k))| g.ids.contains(k).then_some(i))
                .collect();
        flaechen.insert(id.clone(), indices);
        for fall in &e.m.faelle {
            let wert = g
                .ids
                .iter()
                .filter_map(|k| knotenmax.get(&(k.clone(), fall.clone())).copied())
                .fold(0., f64::max);
            knotenmax.insert((id.clone(), fall.clone()), wert);
        }
    }
    let objektwerte:Vec<_>=s.teile.iter().map(|t|{
        let faelle:Vec<_>=e.m.faelle.iter().enumerate().map(|(i,fall)|{
            let knoten=knotenmax.get(&(t.id.clone(),fall.clone())).copied();
            let feld=e.teile.members.get(&t.id).and_then(|v|v.field_maxima.get(i));
            json!({"case":fall,"maxDisplacementMm":feld.map(|v|v.maximum_mm).or(knoten),"maxNodalDisplacementMm":knoten,"barField":feld})
        }).collect();
        json!({"objectId":t.id,"profileParts":s.profile.get(&t.id).map(|g|&g.ids),"planParent":s.profile.iter().find(|(_,g)|g.ids.contains(&t.id)).map(|(id,_)|id),"localReference":t.id.starts_with("lokal/")||p.index(&t.id).is_none(),"rigidLinkIndices":e.m.arme.iter().enumerate().filter_map(|(i,a)|(a.id==t.id||a.ziel==t.id).then_some(i)).collect::<Vec<_>>(),"sourceRevision":p.bezug.revision,"role":t.rolle,"replacement":t.ersatz,"barIndices":referenzen.get(&t.id),"faceIndices":flaechen.get(&t.id),"cases":faelle,"run":run,"designApproved":false})
    }).collect();
    let mut members = vec![];
    let mut anzahl = 0;
    for t in s.teile.iter().filter(|_| !nur_schale) {
        let Some(bars) = referenzen.get(&t.id) else {
            continue;
        };
        let mut member = json!({"memberId":t.id,"projectId":p.bezug.projekt_id,"modelId":modell_id,"revisionId":p.bezug.revision,"snapshotHash":snapshot,"curveM":t.bogen,"axisM":t.punkte,"offsetM":t.versatz,"sectionM":[t.b,t.h],"elementIndices":bars,"run":run,"release":null,"designApproved":false});
        if let Some([a, iy, iz, j, g]) = e.m.querschnitte.get(&t.id) {
            member["stiffness"] =
                json!({"areaM2":a,"IyM4":iy,"IzM4":iz,"torsionConstantM4":j,"shearModulusKNM2":g});
        }
        if let Some(profil) = &t.kaltprofil {
            member["coldFormedSteelSection"] = json!(profil);
            member["envelopeM"] = member["sectionM"].take();
        }
        if let Some(gurt) = &t.beton_gurt {
            member["concreteTSection"] = json!(gurt);
            member["envelopeM"] = member["sectionM"].take();
        }
        if let Some(profil) = &t.stahlprofil {
            if alu.contains(t.id.as_str()) {
                member["aluminiumSection"] = json!(profil);
            } else {
                member["steelSection"] = json!(profil);
            }
            member["envelopeM"] = member["sectionM"].take();
        }
        if let Some(grenze) = crate::stabschnitt::grenze(t) {
            member["sectionLimit"] = json!(grenze);
        } else {
            let reihe = crate::stabschnitt::auswerten(t, &e.m, &e.l, bars)?;
            anzahl += reihe.cases.iter().map(|c| c.samples.len()).sum::<usize>();
            if anzahl > 500000 {
                return Err(
                    "Mehr als 500000 Schnittwerte · Fallzahl oder Auflösung reduzieren".into(),
                );
            }
            reihe.ausgabe(&mut member, &e.m);
        }
        members.push(member);
    }
    let auswahl = crate::schalenexport::Auswahl::neu(
        s,
        &e.m,
        match ziel {
            Auszug::Flaechen(x) => x,
            _ => None,
        },
        nur_schale,
    )?;
    let mut data = json!({"analysis":if s.iteration.is_some(){"incremental"}else{"linear"},"storeys":p.geschosse,"rigidLinks":e.m.arme,"objectResults":objektwerte,"elementReleases":e.m.frei,"segmentAxesXYZ":e.m.segmentbasis,"surfaceAxesXYZ":e.m.rahmen,"memberResults":members,"reviewed":geprueft,"fixtureOnly":false,"designApproved":false,"release":null,"source":p.bezug,"system":s,"run":s.stand(p),"pointsM":e.m.punkte,"bars":e.m.staebe,"faces":e.m.schalen,"supportNodes":e.m.lager,"cases":e.m.faelle,"equations":e.l.anzahl,"units":{"u":"mm","drehung":"rad","armkraefte":"arm on node XYZ [kN, kN, kN, kNm, kNm, kNm]","forces":"kN","moments":"kNm","axes":"XYZ","endForces":"A/B local N Vy Vz Mt My Mz","mitte":"Nx Ny Nxy [kN/m] Mx My Mxy [kNm/m] Qx Qy [kN/m]"}});

    data["results"]=match ziel{
        Auszug::Bericht=>{
            let globalwerte: Vec<_> =e.l.faelle.iter().map(|f|
                e.m.schalen.iter().enumerate().map(|(i,(_,_,id))|
                    e.m.basis(i,id).map(|&basis|global(basis,f.mitte[i]))).collect::<Vec<_>>()).collect();
            data["triangleResultantsXYZ"]=json!(globalwerte);
            json!(&e.l.faelle)
        }
        Auszug::Detail=>Value::Array(e.l.faelle.iter().map(|f|json!({
            "last":f.last,"reaktion":f.reaktion,"lager":f.lager,"fehler":f.fehler,
            "enden":f.enden,"my":f.my,"schritte":f.schritte,"zusatzmoment":f.zusatzmoment,
            "armkraefte":f.armkraefte
        })).collect()),
        Auszug::Flaechen(_)=>Value::Array(e.l.faelle.iter().map(|f|auswahl.ergebnis(f)).collect::<R<_>>()?),
    };
    if intern {
        data["internalProjection"] = json!(if nur_schale {
            "surface"
        } else {
            "member-and-support"
        });
    }
    // Lokale, reproduzierbare Rechenproben haben einen eigenen Namensraum.
    // Auch beim erneuten Öffnen ohne EN-1990-Lauf bleiben sie Testdaten.
    if p.lokal() && p.bezug.projekt_id.starts_with("struct-local-probe-") {
        data["fixtureOnly"] = json!(true);
    }
    if p.lokal() && p.bezug.projekt_id.starts_with("struct-local-referenz-") {
        data["fixtureOnly"] = json!(true);
        data["referenceOnly"] = json!(true);
    }
    if !intern {
        data["loadManager"] = crate::lastmanager::bericht(s, p, &e.m, &e.l)?;
        data["loadManager"]["verification"] = json!(&e.eingang);
        if let Some(b) = &s.wetter {
            data["weatherActions"] = b.bericht(s, p, &e.m)?;
        }
        if let Some(b) = &e.beben {
            data["seismicLateral"] = json!(b);
        }
        data["buildingResponse"] = json!(crate::bauwerkslauf::auswerten(s, &e.m, &e.l, None)?);
        data["buildingResponse"]["run"] = json!(s.stand(p));
        data["memberEnvelopes"] = json!(&e.teile);
        data["responseChecks"] = crate::bauwerkslauf::bemessung::ausgabe(&stand.felder, s, &run, e);
        data["meshQuality"] = json!(crate::netzpruefung::Studie::neu(s, p, &e.m, &e.l));
        if s.schnitte.is_some()
            || !s.auflagerflaechen.is_empty()
            || e.schnitte.shear_recovery.is_some()
        {
            data["sectionBalance"] = json!(&e.schnitte);
        }
        data["loadPaths"] = json!(&e.wege);
        if let Some(v) = &e.eigentest {
            data["modalComparison"] = v.clone();
        }
        let bindung = crate::referenz::Bindung::neu(s, p, a, &run)?;
        data["referenceComparison"] = crate::referenz::bericht(&stand.referenzen, &bindung, s, e)?;
        if let Some(b) = &stand.gebaeude {
            data["structureDerivation"] = b.bericht(s, p);
        }
    }
    if s.kontrollnetz.is_some() != e.vergleich.is_some() {
        return Err("Beauftragter Netzvergleich fehlt oder ist veraltet.".into());
    }
    if let Some(v) = &e.vergleich {
        if s.netzfolge.is_some() != v.adaptive.is_some() {
            return Err("Beauftragte automatische Netzfolge fehlt oder ist veraltet.".into());
        }
        if v.run != run {
            return Err("Netzvergleich gehört zu einem anderen Gebäudelauf.".into());
        }
        if !intern {
            data["meshStudy"] = json!(v);
        }
    }
    if !s.linienlager.is_empty() {
        data["lineSupports"] = crate::linienlager::ausgabe(s, &e.m, &e.l, &run)?;
    }
    if let Some(id) = modell_id {
        data["sourceModel"] = json!({"modelId":id,"snapshotHash":snapshot,"origin":if intern && p.lokal() {"struct-local"}else if a.is_some(){"plan-request"}else if p.modell.is_some(){"plan-file"}else{"struct-input"}});
    }
    if let Some(a) = &s.norm {
        data["designBasis"] = json!({"schema":"kionov.design-basis/1","country":a.country,"region":a.region,"generation":a.generation,"basis":a.basis,"run":run,"combinations":e.m.design});
        data["syntheticAssumptions"] = json!(a.probe);
        data["combinationRules"] = json!(e
            .m
            .design
            .iter()
            .map(|f| (&f.case, f.formel))
            .collect::<std::collections::BTreeMap<_, _>>());
        data["designScope"]=json!("Einwirkungskombinationen. Geltung, Lastansätze, Widerstände, Stabilität und Gebrauchstauglichkeit gesondert prüfen.");
    }
    if let Some(v) = &stand.betonwand {
        if nur_schale {
            let mut teil = v.clone();
            teil.waende.retain(|w| auswahl.ids.contains(&w.id));
            if !teil.waende.is_empty() {
                data["concreteWallDesign"] = crate::betonwand::ausgabe(&teil, s, &run, &e.m, &e.l);
            }
        } else if !intern {
            data["concreteWallDesign"] = crate::betonwand::ausgabe(v, s, &run, &e.m, &e.l);
        }
    }
    if !nur_schale {
        if s.lasten.iter().any(|l| l.modell.is_some()) {
            data["loadDerivations"] = crate::lastmodelle::bericht(s, p)?;
        }
        // EC4 bemisst Bau- und Endzustand getrennt. Nur auf ausdrückliche Eingabe
        // auch den nackten Stahlträger unter der vollen Endlast nach EC3 prüfen.
        let separat = alu
            .union(&verbund_ids(stand.verbund.as_ref()))
            .copied()
            .collect::<std::collections::BTreeSet<_>>();
        if !stahlbau.is_empty()
            || s.teile.iter().any(|t| {
                t.stahlprofil.is_some()
                    && t.rolle == Rolle::Tragend
                    && !t.flaeche
                    && !separat.contains(t.id.as_str())
            })
        {
            data["steelDesign"] =
                crate::stahlbau::fuer_stahl(stahlbau, s, &run, &e.m, &e.l, &separat);
        }
        if !holzbau.is_empty() {
            data["timberDesign"] = crate::holzbau::ausgabe(holzbau, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.erdbeben {
            data["seismicDesign"] = if v.erforderlich == Some(true) && v.vertikal == Some(true) {
                if let Some(r) = &stand.bebenraum {
                    crate::bebenraum::ausgabe(r, s, &run, &e.m, &e.l, Some(v))
                } else {
                    json!({"schema":"kionov.ec8-spatial/1","block":"Vertikalanteil erforderlich. Raumansatz in der Erdbebenbemessung ergänzen.","run":run,"basis":v,"designApproved":false})
                }
            } else {
                crate::erdbeben::ausgabe(v, s, &run, &e.m, &e.l)
            };
        }
        if let Some(v) = &stand.knicklast {
            data["elasticBuckling"] = crate::knicklast::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if stand.kaltprofil.is_some() || s.teile.iter().any(|t| t.kaltprofil.is_some()) {
            let leer = crate::kaltprofil::Eingabe::default();
            data["coldFormedSteelDesign"] = crate::kaltprofil::ausgabe(
                stand.kaltprofil.as_ref().unwrap_or(&leer),
                s,
                &run,
                &e.m,
                &e.l,
            );
        }
        if let Some(v) = &stand.betontraeger {
            data["concreteBeamDesign"] = crate::betontraeger::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.stabwerk {
            data["strutTieDesign"] = crate::stabwerk::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.vorspannung {
            data["prestressDesign"] = crate::vorspannung::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.stuetzenfuss {
            data["steelColumnBases"] = crate::stuetzenfuss::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.blech {
            data["plateGirderDesign"] = crate::blech::ausgabe(v, stahlbau, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.holzdetails {
            data["timberDetails"] = crate::holzdetails::ausgabe(v, holzbau, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.holzdecke {
            data["timberFloorDesign"] = crate::holzdecke::ausgabe(v, holzbau, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.holztafel {
            data["timberWallDesign"] = crate::holztafel::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &s.stuetzwand {
            data["retainingWallDesign"] = crate::stuetzwand::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.pfahlgruppe {
            data["pileFoundationDesign"] = crate::pfahlgruppe::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.stahlermuedung {
            data["steelFatigueDesign"] = crate::stahlermuedung::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.brettsperrholz {
            data["timberCltDesign"] = crate::brettsperrholz::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.gruendung {
            data["foundationDesign"] = crate::gruendung::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if s.teile.iter().any(|t| t.bettung.is_some()) {
            data["plateBedding"] = crate::bettung::ausgabe(s, &e.m, &e.l, &run)?;
        }
        if !intern && !stand.sohllinien.is_empty() {
            data["plateSettlement"] =
                crate::sohllinie::bericht(&stand.sohllinien, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.baugrund {
            data["groundDesign"] =
                crate::baugrund::ausgabe(v, s, &run, &e.m, &e.l, stand.gruendung.as_ref());
        }
        if !stuetzen.is_empty() {
            data["columnDesign"] = crate::druckglied::ausgabe(stuetzen, s, &run, &e.m, &e.l);
            crate::planpunkt::ergaenzen(&mut data["columnDesign"], p, &s.teile, &run)?;
            crate::druckglied::rueckgabe(&mut data["columnDesign"], &stand.ruecklaeufe);
        }
    }
    if stand.gruendung.is_some()
        || !stuetzen.is_empty()
        || stand.betonwand.is_some()
        || stand.betontraeger.is_some()
        || stand.kaltprofil.is_some()
        || s.teile.iter().any(|t| t.kaltprofil.is_some())
        || stand.stabwerk.is_some()
        || stand.vorspannung.is_some()
        || stand.stuetzenfuss.is_some()
        || stand.holztafel.is_some()
        || stand.pfahlgruppe.is_some()
        || stand.stahlermuedung.is_some()
        || stand.brettsperrholz.is_some()
        || s.stuetzwand.is_some()
    {
        if let (Some(n), Some(modell)) = (&s.norm, modell_id) {
            if !p.lokal() {
                let snap = crate::planauftrag::snapshot(
                    &p.bezug.projekt_id,
                    modell,
                    &p.bezug.revision,
                    &p.bezug.digest,
                );
                let quelle = json!({
                    "projectId":p.bezug.projekt_id,"modelId":modell,"revisionId":p.bezug.revision,
                    "snapshotHash":snap,"run":run,"country":n.country,"region":n.region,"generation":n.generation
                });
                for fach in [
                    "foundationDesign",
                    "columnDesign",
                    "concreteBeamDesign",
                    "coldFormedSteelDesign",
                    "concreteWallDesign",
                    "strutTieDesign",
                    "prestressDesign",
                    "steelColumnBases",
                    "timberWallDesign",
                    "retainingWallDesign",
                    "pileFoundationDesign",
                    "steelFatigueDesign",
                    "timberCltDesign",
                ] {
                    if let Some(f) = data.get_mut(fach) {
                        f["planReference"] = quelle.clone();
                    }
                }
            }
        }
    }
    if !intern {
        if let Some(v) = &stand.mauerwerk {
            data["masonryDesign"] = crate::mauerwerk::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.aluminium {
            data["aluminiumDesign"] = crate::aluminium::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if !stand.stahlanschluss.is_empty() {
            data["steelConnections"] =
                crate::stahlanschluss::ausgabe(&stand.stahlanschluss, s, &run, &e.m, &e.l);
        }
        if !stand.holzbrand.is_empty() {
            data["timberFireDesign"] =
                crate::holzbrand::ausgabe(&stand.holzbrand, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.verbund {
            data["compositeDesign"] = crate::verbund::ausgabe(v, s, &run, &e.m, &e.l);
        }
        if !stand.stahlbrand.is_empty() {
            data["steelFireDesign"] =
                crate::stahlbrand::fuer_stahl(&stand.stahlbrand, s, &run, &e.m, &e.l, &alu);
        }
        if !stand.holzanschluss.is_empty() {
            data["timberConnections"] =
                crate::holzanschluss::ausgabe(&stand.holzanschluss, s, &run, &e.m, &e.l);
        }
        if let Some(v) = &stand.betonbrand {
            data["concreteFireDesign"] = crate::betonbrand::ausgabe(v, s, &run, &e.m, &e.l);
        }
    }
    if !intern || nur_schale {
        crate::schalenexport::schreiben(s, p, a, &e.m, &run, &mut data)?;
        if nur_schale {
            auswahl.begrenzen(&mut data)?;
        }
        if let Some(q) = data["surfaceMembers"]["members"].as_array_mut() {
            let holz = stand
                .holztafel
                .iter()
                .flat_map(|x| x.ids())
                .chain(stand.brettsperrholz.iter().flat_map(|x| x.ids()))
                .collect::<std::collections::BTreeSet<_>>();
            let stein = stand
                .mauerwerk
                .iter()
                .flat_map(|q| &q.waende)
                .map(|w| w.objekt.as_str())
                .collect::<std::collections::BTreeSet<_>>();
            for t in q {
                let Some(id) = t["memberId"].as_str() else {
                    continue;
                };
                if stein.contains(id) {
                    t["materialSystem"] = json!("MASONRY");
                } else if holz.contains(id) && t["materialSystem"].is_null() {
                    t["materialSystem"] = json!("TIMBER");
                }
            }
        }
    }
    if !intern {
        if let Some(v) = crate::nachweisplan::beleg(stand, p, &run) {
            data["reinforcedSurfaceDesign"] = v;
        }
        data["materialSchedule"] = crate::nachweisplan::bericht(stand, &run, e, &data);
    }
    Ok(data)
}
fn export(p: &Plan, a: Option<&Value>, an_plan: bool, data: Value) -> R<Value> {
    p.aktuell()?;
    if !an_plan {
        return Ok(data);
    }
    let a = a.ok_or("Kein verknüpfter Auftrag")?;
    if &auftrag(p)? != a {
        return Err("Auftrag hat sich geändert".into());
    }
    if data["reviewed"] != true {
        return Err("Ergebnisprüfung fehlt".into());
    }
    crate::planauftrag::rueckgabe(a, &p.bezug.digest, data)
}

fn fall_index(m: &Netz, fall: Option<&str>) -> R<usize> {
    if let Some(name) = fall {
        m.faelle.iter().position(|v| v == name).ok_or_else(|| {
            format!(
                "Lastfall {name} fehlt. Zur Auswahl stehen {}",
                m.faelle.join(", ")
            )
        })
    } else {
        Ok(0)
    }
}
pub(crate) fn vollstaendig(p: &Plan, stand: &Stand) -> R<Ergebnis> {
    p.aktuell()?;
    let s = &stand.system;
    if p.bezug.beispiel || s.pruefer.trim().is_empty() || s.bestaetigt != s.stand(p) {
        return Err("Entwurf zuerst im Facharbeitsplatz prüfen und bestätigen.".into());
    }
    let m = s.netz(p)?;
    let z = kontrolle::vorbereiten(s, p, &m)?;
    let e = Ergebnis::rechnen(
        Arc::new(m),
        s,
        z.as_deref(),
        &s.bestaetigt,
        &AtomicBool::new(false),
    )?;
    p.aktuell()?;
    Ok(e)
}
pub fn erneut(p: &Plan, stand: &Stand) -> R<Value> {
    bericht(stand, p, &vollstaendig(p, stand)?, false)
}

#[test]
#[ignore = "Ein expliziter Aufruf des lokalen Grat-Modells mit einer synthetischen Wand"]
fn grat_wand_vorschau() {
    wand_vorschau(true);
}

#[test]
fn wand_vorschau_ohne_uebernahme() {
    wand_vorschau(false);
}

#[cfg(test)]
fn wand_vorschau(grat: bool) {
    let mut platz = Platz::start();
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    stand.system.teile.push(Körper {
        id: "W-SYN-17".into(),
        geschoss: "EG".into(),
        flaeche: true,
        kontur: vec![[0., 0., 0.], [4., 3., 0.], [4., 3., 3.], [0., 0., 3.]],
        grund: "Synthetische schräge Wand unter einer tragenden Decke auf Streifenfundament".into(),
        ..Default::default()
    });
    assert_eq!(
        crate::agent::flaechenlage(&stand.system.teile[0]),
        Some("lotrecht, nur im Grundriss gedreht")
    );
    let alt = stand.clone();
    platz.frage="Wie würdest du die schräge Wand unter der Decke ansetzen? Mach mir bitte einen Vorschlag für die Tragfunktion und sag kurz, wie sie die Lasten weitergibt und was alternativ infrage kommt.".into();
    let ctx = Context::default();
    crate::design::style(&ctx);
    if grat {
        agenten::Client::lokaltest(&ctx, "grat".into(), 18473).unwrap();
        platz.anfordern(&ctx, &p, &stand, Some("W-SYN-17")).unwrap();
    } else {
        let mut v = stand.system.clone();
        v.teile[0].grund = "Synthetische Antwort für den isolierten Vorschautest".into();
        v.teile[0].rolle = Rolle::Tragend;
        let (tx, rx) = channel();
        tx.send(Ok(crate::agent::Reaktion {
            text: "Lokale Testantwort".into(),
            vorschlag: Some(v),
            pruefen: false,
        }))
        .unwrap();
        platz.ki = Some((
            hash(&(&stand.system.stand(&p), &platz.vorschlag, Some("W-SYN-17"))),
            rx,
        ));
    }
    let start = std::time::Instant::now();
    while platz.ki.is_some() {
        assert!(start.elapsed().as_secs() < 320, "Zeitüberschreitung");
        std::thread::sleep(std::time::Duration::from_millis(100));
        let _ = ctx.run(Default::default(), |ctx| {
            CentralPanel::default()
                .show(ctx, |ui| platz.agent(ui, &p, &mut stand, Some("W-SYN-17")));
        });
    }
    println!("{:?}", platz.verlauf);
    assert_eq!(stand, alt);
    let (_, v) = platz.vorschlag.as_ref().expect(&platz.meldung);
    let t = &v.teile[0];
    assert_eq!(t.id, "W-SYN-17");
    if grat {
        assert!(t.grund.starts_with("KI-Agent · grat"));
    } else {
        assert_eq!(t.rolle, Rolle::Tragend);
    }
    println!("{} · {:?} · {} · Stand unverändert", t.id, t.rolle, t.grund);
}

#[test]
fn bedienung_lastschritte() {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    s.name = "Eingabetest".into();
    s.revision = "A".into();
    s.pruefer = "Softwaretest".into();
    let ende = [0., 0., 3.];
    s.teile.push(Körper {
        id: "S".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], ende]),
        gelenke: Some([false; 2]),
        versatz: Some([0.; 3]),
        b: 0.2,
        h: 0.3,
        material: "Test".into(),
        e_gpa: 28.,
        nu: Some(0.23),
        ..Default::default()
    });
    s.lager.push(Lager {
        fix: [true; 6],
        ..Default::default()
    });
    s.lasten.push(Last {
        id: "S".into(),
        fall: "P".into(),
        punkt: Some(ende),
        v: [10., 0., -1000.],
        ..Default::default()
    });
    let ctx = Context::default();
    let mut app = crate::app::App::neu(&ctx, p, false, None);
    app.wiederherstellen(stand);
    let mut frame = |events: Vec<Event>| {
        ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1920., 1600.))),
                events,
                ..Default::default()
            },
            |ctx| {
                app.bedienprobe(ctx);
            },
        )
    };
    for name in [
        "Balken II. Ordnung",
        "Netz und Lauf",
        "Lastschritte für Kontakte, Ausfall oder II. Ordnung",
        "Gesamtes Netz prüfen",
        "Zuordnung, Lasten, Verbindungen und Netz bestätigen",
        "Gesamtes Gebäude berechnen",
    ] {
        frame(vec![]);
        // In der geteilten Ansicht bleibt das Modell beim Scrollen stehen.
        // Kleine Radschritte vermeiden nachlaufendes Scrollen während des Klicks.
        let pos = (0..12)
            .find_map(|versuch| {
                if versuch > 0 {
                    let mut events = vec![Event::PointerMoved(pos2(400., 1480.))];
                    events.extend((0..30).map(|_| Event::MouseWheel {
                        unit: MouseWheelUnit::Point,
                        delta: vec2(0., -6.),
                        modifiers: Modifiers::NONE,
                    }));
                    frame(events);
                }
                frame(vec![]).shapes.iter().find_map(|s| match &s.shape {
                    Shape::Text(t) if t.galley.text() == name => {
                        let pos = t.pos + t.galley.size() * 0.5;
                        s.clip_rect.contains(pos).then_some(pos)
                    }
                    _ => None,
                })
            })
            .unwrap_or_else(|| panic!("Bedienelement fehlt · {name}"));
        frame(vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }
    }
    let start = std::time::Instant::now();
    loop {
        let bild = frame(vec![]);
        if bild.shapes.iter().any(|s|matches!(&s.shape,Shape::Text(t) if t.galley.text().contains("Lastschritte konvergiert"))){break}
        assert!(
            start.elapsed().as_secs() < 5,
            "Ergebnis fehlt. Sichtbare Felder {:?}",
            bild.shapes
                .iter()
                .filter_map(|s| match &s.shape {
                    Shape::Text(t) => Some(t.galley.text()),
                    _ => None,
                })
                .take(80)
                .collect::<Vec<_>>()
        );
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
    let _ = ctx.run(Default::default(), |ctx| {
        let (stand, platz) = app.bedienprobe(ctx);
        assert_eq!(
            stand.system.teile[0].verhalten,
            Some(Verhalten::ZweiteOrdnung)
        );
        assert_eq!(
            platz.fertig.as_ref().unwrap().1.l.faelle[0].schritte.len(),
            5
        );
    });
}

impl Platz {
    pub(crate) fn lokaler_bericht(&self, p: &Plan, s: &Stand, name: &str) -> R<()> {
        p.aktuell()?;
        if !self.aktueller_lauf(s, p) {
            return Err("Kein aktueller Gesamtlauf.".into());
        }
        let (_, e) = self.fertig.as_ref().ok_or("Ergebnis fehlt.")?;
        let daten = bericht(s, p, e, self.geprueft)?;
        let path = std::path::Path::new(name.trim());
        if path
            .extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("html"))
        {
            crate::pruefbericht::speichern(path, &daten)
        } else {
            schreiben(name, &daten)
        }
    }
}
