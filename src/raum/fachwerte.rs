//! Prüfung am Bauteil. Der Benutzer ruft gezielt einen vorhandenen Fachbericht
//! auf. Die Farbe ist ein Wegweiser zu den Zeilen dieses Berichts, keine
//! Prüfung weiterer Kriterien und keine Bemessungs- oder Ausführungsfreigabe.
use super::*;
use crate::{entwurf::Stand, nachweise::Bereich, system::R};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};

pub(crate) mod ergebnis;
pub(super) mod geometrie;
mod wandfeld;
use ergebnis::Befund;
#[derive(Default)]
pub(super) struct Karte {
    pub fach: usize,
    pub ausserhalb: Option<String>,
    pub start: bool,
    pub version: u64,
    pub sprung: Option<(usize, Option<usize>)>,
    basis: String,
    daten: Option<Befund>,
    felder: wandfeld::Felder,
    hinweis: String,
    filter: String,
    nur_auffaellig: bool,
    pub auswahl: Option<String>,
    pub fall: Option<usize>,
}
pub(crate) fn eingaben(s: &Stand) -> String {
    crate::system::hash(&(
        (
            &s.stuetzen,
            &s.ruecklaeufe,
            &s.betonwand,
            &s.betontraeger,
            &s.vorspannung,
            &s.betonbrand,
            &s.stabwerk,
            &s.mauerwerk,
        ),
        (
            &s.stahlbau,
            &s.stahlbrand,
            &s.stahlanschluss,
            &s.stuetzenfuss,
            &s.kaltprofil,
            &s.blech,
            &s.stahlermuedung,
            &s.aluminium,
            &s.verbund,
        ),
        (
            &s.holzbau,
            &s.holzanschluss,
            &s.holzdecke,
            &s.holztafel,
            &s.holzbrand,
            &s.holzdetails,
            &s.brettsperrholz,
        ),
        (&s.gruendung, &s.baugrund, &s.pfahlgruppe),
    ))
}
pub(super) fn kartenschluessel(s: &Stand, fach: usize) -> String {
    match fach {
        34 | 39 => crate::system::hash(&(
            crate::nachweisplan::basis(s, &s.system.bestaetigt),
            &s.pruefplan,
        )),
        40 => crate::system::hash(&s.sohllinien),
        _ => eingaben(s),
    }
}
fn bereiche(s: &Stand) -> Vec<Bereich> {
    crate::nachweise::liste(s)
        .into_iter()
        .filter(|b| {
            (b.id < 34 || matches!(b.id, 34 | 39 | 40))
                && !matches!(b.id, 8 | 18)
                && (b.aktiv
                    || b.id == 39
                    || b.id == 6 && s.system.teile.iter().any(|t| t.stahlprofil.is_some()))
        })
        .collect()
}
/// Dieselben Funktionsaufrufe und Baustoffausschlüsse wie im Bericht.
pub(crate) fn auszug(nr: usize, v: &Stand, run: &str, m: &Netz, l: &Lauf) -> R<Value> {
    use crate::arbeit::{aluminium_ids, materialpruefung, verbund_ids};
    materialpruefung(v)?;
    let s = &v.system;
    if run.is_empty()
        || s.bestaetigt != run
        || m.faelle.len() != l.faelle.len()
        || m.faelle.is_empty()
    {
        return Err("Es fehlt ein bestätigter Gesamtlauf.".into());
    }
    let alu = aluminium_ids(v.aluminium.as_ref());
    macro_rules! opt {
        ($name:ident) => {
            v.$name.as_ref().ok_or("Facheingaben fehlen")?
        };
    }
    macro_rules! wert {
        ($name:ident) => {
            crate::$name::ausgabe(opt!($name), s, run, m, l)
        };
    }
    let r = match nr {
        5 => crate::druckglied::ausgabe(&v.stuetzen, s, run, m, l),
        6 => {
            let separat: BTreeSet<_> = alu
                .union(&verbund_ids(v.verbund.as_ref()))
                .copied()
                .collect();
            crate::stahlbau::fuer_stahl(&v.stahlbau, s, run, m, l, &separat)
        }
        7 => crate::holzbau::ausgabe(&v.holzbau, s, run, m, l),
        9 => wert!(gruendung),
        10 => wert!(betonbrand),
        11 => crate::holzanschluss::ausgabe(&v.holzanschluss, s, run, m, l),
        12 => crate::stahlbrand::fuer_stahl(&v.stahlbrand, s, run, m, l, &alu),
        13 => wert!(mauerwerk),
        14 => wert!(verbund),
        15 => crate::holzbrand::ausgabe(&v.holzbrand, s, run, m, l),
        16 => crate::stahlanschluss::ausgabe(&v.stahlanschluss, s, run, m, l),
        17 => wert!(aluminium),
        19 => wert!(betonwand),
        20 => crate::holzdetails::ausgabe(opt!(holzdetails), &v.holzbau, s, run, m, l),
        21 => wert!(stabwerk),
        22 => crate::blech::ausgabe(opt!(blech), &v.stahlbau, s, run, m, l),
        23 => crate::holzdecke::ausgabe(opt!(holzdecke), &v.holzbau, s, run, m, l),
        24 => crate::baugrund::ausgabe(opt!(baugrund), s, run, m, l, v.gruendung.as_ref()),
        25 => wert!(vorspannung),
        26 => wert!(stuetzenfuss),
        27 => wert!(holztafel),
        28 => wert!(pfahlgruppe),
        29 => wert!(stahlermuedung),
        30 => crate::kaltprofil::ausgabe(
            v.kaltprofil.as_ref().unwrap_or(&Default::default()),
            s,
            run,
            m,
            l,
        ),
        31 => wert!(brettsperrholz),
        32 => crate::stuetzwand::ausgabe(
            s.stuetzwand.as_ref().ok_or("Stützwand fehlt")?,
            s,
            run,
            m,
            l,
        ),
        33 => wert!(betontraeger),
        40 => crate::sohllinie::bericht(&v.sohllinien, s, run, m, l),
        _ => return Err("Kein objektbezogener Bereich".into()),
    };
    if r["run"] != run {
        return Err("Fachbericht und FEM-Lauf passen nicht zusammen.".into());
    }
    Ok(r)
}
impl Karte {
    pub fn bindung(&self) -> Option<&str> {
        self.daten.as_ref().map(|_| self.basis.as_str())
    }
    pub fn fehler(&mut self, e: String) {
        self.hinweis = e
    }
    pub fn verwerfen(&mut self) {
        self.daten = None;
        self.felder = Default::default();
        self.hinweis.clear();
        self.basis.clear();
        self.auswahl = None;
        self.ausserhalb = None;
        self.fall = None;
        self.version = self.version.wrapping_add(1);
    }
    pub fn aktualisieren(&mut self, d: &Daten, key: &str, seite: usize) {
        let Some(s) = d.stand else { return };
        if self.fach == 0 || !bereiche(s).iter().any(|q| q.id == self.fach) {
            let liste = bereiche(s);
            self.fach = liste
                .iter()
                .find(|f| f.id == seite)
                .or_else(|| liste.first())
                .map_or(0, |f| f.id);
        }
        if self.daten.is_some()
            && (d.lauf.is_none()
                || d.netz.is_none()
                || s.system.bestaetigt != key
                || self.basis != kartenschluessel(s, self.fach))
        {
            self.verwerfen();
            self.hinweis = "Stand geändert. Fachwerte neu abrufen.".into();
        }
    }
    pub fn laden(&mut self, d: &Daten, key: &str) -> R<()> {
        self.verwerfen();
        let s = d.stand.ok_or("Kein Entwurf")?;
        let (m, l) = d
            .netz
            .zip(d.lauf)
            .ok_or("Gesamtmodell bestätigen und berechnen.")?;
        d.p.aktuell()?;
        if key != s.system.stand(d.p) {
            return Err("Modell nach Berechnung geändert".into());
        }
        let aus = match self.fach {
            34 => crate::nachweisplan::beleg(s, d.p, key)
                .ok_or("Keine Flächenbewehrung mit Laufbezug.")?,
            39 => Value::Null,
            _ => auszug(self.fach, s, key, m, l)?,
        };
        let daten = if self.fach == 39 {
            crate::nachweisplan::karte(
                s,
                d.p,
                key,
                d.gesamt.ok_or("Vollständiger Gebäudelauf fehlt.")?,
            )?
        } else {
            Befund::lesen(self.fach, &aus, s, m)?
        };
        let felder = if self.fach == 13 {
            wandfeld::Felder::mauerwerk(&aus, m)?
        } else if self.fach == 19 {
            wandfeld::Felder::lesen(&aus, s, m)?
        } else {
            Default::default()
        };
        d.p.aktuell()?;
        self.felder = felder;
        self.basis = kartenschluessel(s, self.fach);
        self.daten = Some(daten);
        Ok(())
    }
    pub fn offen(&self) -> &[String] {
        self.daten.as_ref().map_or(&[], |b| &b.ohne)
    }
    pub fn info(&self, id: &str) -> (Rgb, String) {
        if self.wandwahl().is_some() && self.felder.titel(id).is_none() {
            return (
                [199, 207, 216],
                "Kontext · anderer Wandabschnitt aktiv".into(),
            );
        }
        let Some(b) = &self.daten else {
            return ([186, 199, 210], "Fachwerte noch nicht abgerufen".into());
        };
        let Some(zeilen) = b.teile.get(id) else {
            return (
                [195, 205, 216],
                "Kein Eintrag im gewählten Fachbericht".into(),
            );
        };
        let wert = zeilen.iter().map(|z| z.status()).max().unwrap_or_default();
        let txt = zeilen
            .iter()
            .take(5)
            .map(|z| z.kurz())
            .collect::<Vec<_>>()
            .join("\n");
        (wert.farbe(), txt)
    }
    pub fn schild(&self, id: &str) -> Option<String> {
        if self.wandwahl().is_some() {
            return self.felder.titel(id);
        }
        let zeilen = self.daten.as_ref()?.teile.get(id)?;
        let status = zeilen.iter().map(|z| z.status()).max()?;
        let mut kennwerte = zeilen.iter().filter_map(|z| z.eta);
        let mut text = status.text().to_owned();
        if let Some(eta) = kennwerte.next() {
            if let Some(rest) = kennwerte.max_by(f64::total_cmp) {
                text.push_str(&format!(" · η max {:.4}", eta.max(rest)));
            } else {
                text.push_str(&format!(" · η {eta:.4}"));
            }
        }
        Some(text)
    }
    pub fn bildtitel(&self, d: &Daten) -> String {
        let name = d
            .stand
            .and_then(|s| bereiche(s).into_iter().find(|q| q.id == self.fach))
            .map_or("Bemessung", |q| q.name);
        self.felder
            .fallname()
            .map_or_else(|| name.to_owned(), |f| format!("{name} · {f}"))
    }
    pub fn text(&self) -> String {
        if !self.hinweis.is_empty() {
            return self.hinweis.clone();
        }
        if let Some(text) = self.felder.hinweis() {
            return text;
        }
        if let Some(b) = &self.daten {
            format!(
                "Bauteile {} · {} · keine Freigabe",
                b.teile.len(),
                b.bilanz()
            )
        } else {
            "Bereich wählen und Werte abrufen · Grau ohne Zuordnung".into()
        }
    }
    pub fn menue(&mut self, ui: &mut Ui, d: &Daten, key: &str, wahl: Option<&str>) {
        let Some(s) = d.stand else { return };
        let liste = bereiche(s);
        let ziel = self.ausserhalb.clone();
        let wahl = wahl.or(ziel.as_deref());
        let name = liste.iter().find(|q| q.id == self.fach).map(|q| q.name);
        if liste.is_empty() {
            ui.weak("Zuerst unter Bemessung die Facheingaben anlegen.");
            if ui.button("Bemessung öffnen").clicked() {
                self.sprung = Some((usize::MAX, None))
            }
            return;
        }
        let alt = self.fach;
        if ui.available_width() < 183. {
            ui.end_row();
        }
        ComboBox::from_id_salt("fachkarte")
            .width(176.)
            .truncate()
            .height(315.)
            .selected_text(name.unwrap_or("Bereich wählen"))
            .show_ui(ui, |ui| {
                for a in &liste {
                    ui.selectable_value(&mut self.fach, a.id, a.name);
                }
            });
        if alt != self.fach {
            self.verwerfen();
            self.filter.clear();
            self.hinweis.clear();
        }
        if d.lauf.is_some() && name.is_some() {
            if ui
                .button(if self.daten.is_some() {
                    "Aktualisieren"
                } else {
                    "Werte abrufen"
                })
                .on_hover_text("Fachbericht zum aktuellen Gesamtlauf auswerten")
                .clicked()
            {
                if let Err(e) = self.laden(d, key) {
                    self.hinweis = e
                }
            }
        } else if d.lauf.is_none() {
            ui.weak("Bestätigter Gesamtlauf fehlt");
            if ui.button("Netz und Lauf").clicked() {
                self.sprung = Some((3, None))
            }
        }
        if let Some(b) = &self.daten {
            ui.menu_button(
                if b.ohne.is_empty() {
                    "Befunde".to_string()
                } else {
                    format!("Befunde · {} gesondert", b.ohne.len())
                },
                |ui| {
                    for a in [
                        ergebnis::Status::Wert,
                        ergebnis::Status::Offen,
                        ergebnis::Status::Gesperrt,
                        ergebnis::Status::Grenze,
                    ] {
                        ui.colored_label(farbe(a.farbe()), format!("●  {}", a.text()));
                    }
                    ui.set_max_width(348.);
                    ui.strong(name.unwrap_or_default());
                    ui.small(b.bilanz());
                    ui.small("Grau ohne Eintrag · keine Freigabe");
                    ui.horizontal_wrapped(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut self.filter)
                                .desired_width(166.)
                                .hint_text("Bauteil, Abschnitt, Fall"),
                        );
                        ui.checkbox(&mut self.nur_auffaellig, "Nur Hinweise");
                    });
                    let q = self.filter.trim().to_lowercase();
                    let mut n = 0;
                    ScrollArea::vertical()
                        .id_salt("fachpunkte")
                        .max_height(280.)
                        .show(ui, |ui| {
                            for (id, rows) in &b.teile {
                                for z in rows {
                                    if self.nur_auffaellig && z.status() == ergebnis::Status::Wert {
                                        continue;
                                    }
                                    if !q.is_empty()
                                        && !format!("{id} {}", z.lang()).to_lowercase().contains(&q)
                                    {
                                        continue;
                                    }
                                    n += 1;
                                    ui.horizontal_wrapped(|ui| {
                                        ui.colored_label(farbe(z.status().farbe()), "●");
                                        let antwort = ui
                                            .selectable_label(
                                                wahl == Some(id),
                                                format!("{} · {}", kurz(id), z.kurz()),
                                            )
                                            .on_hover_text(format!("{id}\n{}", z.lang()));
                                        if antwort.clicked() {
                                            self.auswahl = Some(id.clone());
                                            ui.close_menu()
                                        }
                                    });
                                }
                            }
                            for z in &b.ohne {
                                ui.colored_label(RED, z);
                            }
                            if n == 0 && b.ohne.is_empty() {
                                ui.small("Keine passenden Einträge");
                            }
                        });
                },
            );
            if let Some(zeilen) = wahl.and_then(|id| b.teile.get(id)) {
                ui.menu_button("Werte der Auswahl",|ui|{
                    ui.set_max_width(355.);
                    ScrollArea::vertical().id_salt("fachinfo").max_height(330.).show(ui,|ui|{
                        for z in zeilen{
                            ui.colored_label(farbe(z.status().farbe()),z.kurz());
                            ui.label(&z.info);
                            ui.horizontal_wrapped(|ui|{
                                if self.felder.hat(z.index)&&ui.button("Abschnitt 3D").clicked(){
                                    self.felder.sprung=Some(z.index);ui.close_menu()
                                }
                                if let Some((i,name))=z.fall.as_ref(){
                                    if ui.button(format!("FEM · {name}")).on_hover_text("Vollständigen Fall in der Verschiebungsansicht öffnen").clicked(){
                                        self.fall=Some(*i);ui.close_menu()
                                    }
                                }
                                if ui.button("Fachwerte öffnen").clicked(){self.sprung=Some((self.fach,Some(z.index)));ui.close_menu()}
                            });
                            ui.separator();
                        }
                        ui.small("Projektwerte im angegebenen Rechenbereich. Maßgebend bleibt der Fachbericht.");
                    });
                });
            }
        }
        if name.is_some() && ui.button("Zum Fachbereich").clicked() {
            self.sprung = Some((self.fach, None))
        }
        if !self.hinweis.is_empty() {
            ui.colored_label(RED, &self.hinweis);
        }
    }
}
impl Raum {
    /// Dieselben Zeilen wie an der Geometrie und unter „Befunde“.
    pub(crate) fn fachinfo(&mut self, ui: &mut Ui, wahl: Option<&str>) -> bool {
        if self.modus != Modus::Karte {
            return false;
        }
        let Some(b) = &self.karte.daten else {
            return false;
        };
        let Some(id) = wahl.or(self.karte.ausserhalb.as_deref()) else {
            return false;
        };
        let Some(zeilen) = b.teile.get(id) else {
            ui.small("Kein Eintrag im gewählten Fachbericht");
            return false;
        };
        ui.separator();
        if wahl.is_none() {
            ui.strong(id);
        }
        if let Some(t) = self.karte.felder.titel(id) {
            ui.strong("Im Bild");
            ui.label(t);
            if let Some(name) = self.karte.felder.fallname() {
                ui.small(name);
            }
        }
        ui.strong("Prüfkarte · je Abschnitt maßgebend");
        for (i, z) in zeilen.iter().enumerate() {
            ui.push_id(("befund", id, i), |ui| {
                let titel = z.kopf();
                let kompakt = if titel.chars().count() > 36 {
                    format!("{}…", titel.chars().take(35).collect::<String>())
                } else {
                    titel
                };
                let mut header = CollapsingHeader::new(RichText::new(kompakt).color(INK));
                let c = farbe(z.status().farbe());
                header = header.icon(move |ui, _, r| {
                    ui.painter().circle_filled(r.rect.center(), 4.3, c);
                });
                let r = header.show(ui, |ui| {
                    if !z.info.is_empty() {
                        ui.label(&z.info);
                    }
                    if self.karte.felder.hat(z.index) && ui.button("Abschnitt in 3D").clicked() {
                        self.karte.felder.sprung = Some(z.index);
                    }
                    if let Some((i, name)) = z.fall.as_ref() {
                        if ui
                            .button(format!("FEM · {name}"))
                            .on_hover_text("Verschiebung im vollständigen Fall")
                            .clicked()
                        {
                            self.karte.fall = Some(*i);
                        }
                    }
                    if ui.button("Fachwerte öffnen").clicked() {
                        self.karte.sprung = Some((self.karte.fach, Some(z.index)))
                    }
                });
                r.header_response.on_hover_text(z.lang());
                if !z.titel.is_empty() {
                    ui.horizontal_wrapped(|ui| {
                        ui.add_space(16.);
                        ui.add(Label::new(txt(&z.titel)).wrap());
                    });
                }
            });
        }
        ui.small("Angezeigte Kennwerte je Abschnitt · keine Freigabe");
        ui.separator();
        true
    }
}
fn farbe(c: Rgb) -> Color32 {
    Color32::from_rgb(c[0], c[1], c[2])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fachwerte_und_3d_geometrie_bleiben_am_lauf() {
        let Some(root) = std::env::var_os("STRUCT_3D_ABGLEICH") else {
            return;
        };
        let basis = std::path::Path::new(&root);
        for (entwurf, fach) in [
            ("Betontraeger/Betontraeger-DE.json", 33),
            ("Wand/DE/Tragwerk.json", 19),
            ("Pfahlgruppe/Pfahlgruppe-AT.json", 28),
            ("Baugrund/Baugrund-AT.json", 24),
        ] {
            let path = basis.join(entwurf);
            let plan = if fach == 19 {
                Plan::oeffnen(
                    &basis.join("Wand/DE/Wand.kplan"),
                    &std::sync::atomic::AtomicBool::new(false),
                )
                .unwrap()
            } else {
                crate::entwurf::lokal(&path).unwrap()
            };
            let s = crate::entwurf::lesen(&path, &plan).unwrap();
            let key = s.system.stand(&plan);
            assert_eq!(key, s.system.bestaetigt, "{entwurf}");
            let m = s.system.netz(&plan).unwrap();
            let l = crate::fem::rechnen(&m, false).unwrap();
            let mut k = Raum::default();
            k.modus = Modus::Karte;
            k.karte.fach = fach;
            let mut d = Daten {
                gesamt: None,
                formen: vec![],
                stand: Some(&s),
                p: &plan,
                system: &s.system,
                netz: Some(&m),
                lauf: Some(&l),
                probe: None,
                fall: 0,
                vorschau: false,
            };
            k.karte
                .laden(&d, &key)
                .unwrap_or_else(|e| panic!("{entwurf} · {e}"));
            let b = k.karte.daten.as_ref().unwrap();
            assert!(!b.teile.is_empty(), "{entwurf} · {:?}", b.ohne);
            let z = Szene::neu(&k, &d, None, "");
            assert!(
                b.teile.keys().all(|id| z.obj.iter().any(|a| &a.id == id)),
                "{entwurf} · {:?}",
                z.offen
            );
            let rows = b.teile.values().flatten().collect::<Vec<_>>();
            assert!(
                rows.iter().any(|v| v.eta.is_some_and(|eta| eta > 0.)),
                "{entwurf} · {:?}",
                rows.iter().map(|q| q.lang()).collect::<Vec<_>>()
            );
            let n = rows.iter().filter(|z| z.eta.is_some()).count();
            assert!(b.bilanz().starts_with(&format!("{n} Kennwert")));
            assert!(b
                .teile
                .keys()
                .filter_map(|id| k.karte.schild(id))
                .any(|t| t.contains('η')));
            if matches!(fach, 19 | 33) {
                let (i, name) = rows.iter().find_map(|r| r.fall.as_ref()).unwrap();
                assert_eq!(&m.faelle[*i], name)
            }
            if fach == 19 {
                let id = s.betonwand.as_ref().unwrap().waende[0].id.clone();
                let mut gemerkt = s.clone();
                for (i, titel, netto) in
                    [(0, "Gesamtfeld", 8.), (1, "Sturz", 3.), (2, "Brüstung", 3.)]
                {
                    k.karte.waehlen(Some((i, 0))).unwrap();
                    let z = Szene::neu(&k, &d, Some(&id), "");
                    let flaeche = z
                        .flaechen
                        .iter()
                        .filter(|q| z.objekt(q.2).is_some_and(|o| o.id == id))
                        .map(|([x, y, z], ..)| norm(kreuz(minus(*y, *x), minus(*z, *x))) / 2.)
                        .sum::<f64>();
                    assert!((flaeche - netto).abs() < 1e-7, "{titel} · {flaeche}");
                    assert!(z.beschriftung.iter().all(|(q, _, _)| i == 0
                        || i == 1 && q[2] >= 2. - 1e-7
                        || i == 2 && q[2] <= 1. + 1e-7));
                    assert!(!z.beschriftung.is_empty());
                    k.ansichten.name = titel.into();
                    gemerkt
                        .raumansichten
                        .push(ansichten::Ansicht::aus(&k, &d, &key, Some(&id)).unwrap());
                }
                assert!(k.karte.waehlen(Some((1, usize::MAX))).is_err());
                if let Some(neu) = std::env::var_os("STRUCT_3D_PRUEFANSICHT") {
                    let pfad = std::path::Path::new(&neu);
                    crate::entwurf::speichern(pfad, &plan, &gemerkt).unwrap();
                    assert_eq!(crate::entwurf::lesen(pfad, &plan).unwrap(), gemerkt);
                }
            }
            if fach == 33 {
                let mut neu = s.clone();
                neu.betontraeger = None;
                let geaendert = Daten {
                    gesamt: None,
                    stand: Some(&neu),
                    formen: vec![],
                    ..d
                };
                k.karte.aktualisieren(&geaendert, &key, fach);
                assert!(k.karte.daten.is_none());
            }
            d.lauf = None;
            k.karte.aktualisieren(&d, &key, fach);
            assert!(k.karte.daten.is_none());
        }
    }
}
