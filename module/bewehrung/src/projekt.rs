//! Vom Modell getrennte Eingaben. Freigabedaten sind hier nie editierbar.
use crate::{anzeige::band, design::*, fach::*, plan::Plan};
use eframe::egui::*;
use serde::{Deserialize, Serialize};

impl Quelle {
    pub fn manuell(&self) -> bool {
        self.request.source == "KIONOV.rebar"
    }
}
impl Fach {
    pub fn alle(&self) -> impl Iterator<Item = &Feld> {
        self.feld.iter().chain(&self.weitere)
    }
    pub fn waehlen(&mut self, id: &str) {
        if let Some(i) = self
            .weitere
            .iter()
            .position(|f| f.quelle.plan.member_id == id)
        {
            if let Some(f) = &mut self.feld {
                std::mem::swap(f, &mut self.weitere[i])
            }
        }
    }
    pub fn hinzufuegen(&mut self, f: Feld) -> Result<(), String> {
        if self
            .alle()
            .any(|x| x.quelle.plan.member_id == f.quelle.plan.member_id)
        {
            return Err("Die Trägerkennung ist bereits vorhanden.".into());
        }
        if self.weitere.len() >= 255 {
            return Err("Maximal 256 Träger pro Projekt.".into());
        }
        if let Some(alt) = self.feld.replace(f) {
            self.weitere.push(alt)
        }
        Ok(())
    }
}
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Formular {
    #[serde(default)]
    pub aussparungen: String,
    #[serde(default)]
    pub lauf: Option<crate::rechenlauf::Lauf>,
    #[serde(default)]
    pub kontext: String,
    #[serde(skip)]
    pub datei: String,
    #[serde(skip)]
    pub modell: String,
    #[serde(skip)]
    pub meldung: String,
    #[serde(skip)]
    pub vorschau: Option<crate::rechenlauf::Lauf>,
    pub ersetzt: Option<String>,
    pub sperren: String,
    pub id: String,
    pub marke: String,
    pub stand: String,
    pub anfang: String,
    pub ende: String,
    pub hoehe: String,
    #[serde(default)]
    pub relativ: bool,
    #[serde(default)]
    pub profile: String,
    #[serde(default)]
    pub zones: Vec<Zone>,
    #[serde(default)]
    pub anker: Option<[i32; 2]>,
    pub schnitt: String,
    pub deckung: String,
    pub staebe: String,
    pub lager: String,
    pub start: String,
    pub ziel: String,
    pub abstand: String,
    pub maximum: bool,
    pub d: String,
    pub radius: String,
    pub stahl: String,
    pub haken: String,
    pub zugabe: String,
    #[serde(default)]
    pub geometrie: Option<crate::bogen::Haken>,
    #[serde(default)]
    pub lagerform: Option<Box<Vorgabe>>,
    pub fest: String,
    pub versatz: String,
}
fn liste(s: &str, feld: &str) -> Result<Vec<i32>, String> {
    s.split_whitespace().map(|n| zahl(n, feld)).collect()
}
fn zahl(s: &str, feld: &str) -> Result<i32, String> {
    s.trim()
        .parse()
        .map_err(|_| format!("{feld} · ganze Millimeter eingeben."))
}
fn masse<const N: usize>(s: &str, feld: &str) -> Result<[i32; N], String> {
    liste(s, feld)?
        .try_into()
        .map_err(|_| format!("{feld} · {N} Maße mit Leerzeichen trennen."))
}
fn option(s: &str, feld: &str) -> Result<Option<i32>, String> {
    (!s.trim().is_empty()).then(|| zahl(s, feld)).transpose()
}
fn text(v: &[i32]) -> String {
    v.iter().map(i32::to_string).collect::<Vec<_>>().join(" ")
}
impl Formular {
    pub fn von(f: &Feld) -> Self {
        let t = &f.quelle.plan;
        let s = &f.quelle.structure;
        let v = &f.entwurf;
        let [a, b] = t.axis_mm;
        Self {
            aussparungen: f.aussparungen.clone(),
            lauf: f.lauf.clone(),
            kontext: f.kontext.clone(),
            datei: String::new(),
            modell: f
                .lauf
                .as_ref()
                .map(|l| l.modell.clone())
                .unwrap_or_default(),
            meldung: String::new(),
            vorschau: None,
            sperren: t
                .exclusions_mm
                .iter()
                .map(|(k, a, b)| format!("{k} {a} {b}"))
                .collect::<Vec<_>>()
                .join("\n"),
            ersetzt: Some(t.member_id.clone()),
            id: t.member_id.clone(),
            marke: s.mark.clone(),
            stand: s.design_revision.clone(),
            anfang: text(&a[..2]),
            ende: text(&b[..2]),
            relativ: t.ffb_versatz_mm.is_some(),
            hoehe: text(&t.ffb_versatz_mm.unwrap_or([a[2], b[2]])),
            profile: t
                .sections_mm
                .iter()
                .map(|n| text(n))
                .collect::<Vec<_>>()
                .join("\n"),
            zones: v.zones.clone(),
            anker: v.anchorage,
            geometrie: v.haken.clone(),
            lagerform: v.lagerform.clone(),
            schnitt: text(&t.section_mm),
            deckung: text(&t.cover_mm),
            staebe: s
                .longitudinal_mm
                .iter()
                .map(|(id, x, y, d)| format!("{id} {x} {y} {d}"))
                .collect::<Vec<_>>()
                .join("\n"),
            lager: text(&s.supports_mm),
            start: v.start.to_string(),
            ziel: v.end.to_string(),
            abstand: v.spacing.clone(),
            maximum: v.maximum,
            d: v.diameter.to_string(),
            radius: v.radius.map(|x| x.to_string()).unwrap_or_default(),
            stahl: v.steel.clone(),
            haken: v.hook.clone().unwrap_or_default(),
            zugabe: v.zugabe.map(|x| x.to_string()).unwrap_or_default(),
            fest: text(&v.locks),
            versatz: v.shift.to_string(),
        }
    }
    pub fn aus_plan(p: &Plan, id: &str) -> Result<Self, String> {
        let obj = &p.teile[p
            .index(id)
            .ok_or("Bitte eine Trägerachse im Modell wählen.")?];
        if obj.art != "Linie" {
            return Err("Im PLAN-Modell eine gerade Linie als Trägerachse wählen.".into());
        }
        let punkt = |p: crate::plan::Pt| format!("{:.0} {:.0}", p.x * 1000., p.y * 1000.);
        Ok(Self {
            id: id.into(),
            relativ: p.niveau(id).and_then(|(_, e)| e.ffb_mm).is_some(),
            anfang: punkt(obj.a),
            ende: punkt(obj.b),
            ..Default::default()
        })
    }
    pub fn bauen(&self, p: &Plan) -> Result<Feld, String> {
        let id = self.id.trim().to_owned();
        if id.is_empty() || self.marke.trim().is_empty() || self.stand.trim().is_empty() {
            return Err("Träger, Marke und Stand der lokalen Vorgabe angeben.".into());
        }
        let [x, y] = masse(&self.anfang, "Anfang")?;
        let [u, v] = masse(&self.ende, "Ende")?;
        let heights = liste(&self.hoehe, "Höhenlage")?;
        let (z, end_z) = match heights.as_slice() {
            [a] => (*a, *a),
            [a, b] => (*a, *b),
            _ => return Err("Eine gemeinsame Höhe oder zwei Endhöhen eingeben.".into()),
        };
        let sections_mm: Vec<[i32; 3]> = self
            .profile
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| masse(l, "Station Breite Höhe"))
            .collect::<Result<_, _>>()?;
        let sections_m = sections_mm
            .iter()
            .map(|row| row.map(|x| x as f64 / 1000.))
            .collect();
        let ffb_versatz_mm = self.relativ.then_some([z, end_z]);
        let [z, end_z] = if self.relativ {
            let base = p
                .niveau(&id)
                .and_then(|(_, e)| e.ffb_mm)
                .ok_or("PLAN-Kote fehlt. Absolute Achshöhen eingeben.")?;
            let add = |n| base.checked_add(n).ok_or("Höhenversatz zu groß.");
            [add(z)?, add(end_z)?]
        } else {
            [z, end_z]
        };
        let axis_mm = [[x, y, z], [u, v, end_z]];
        let section_mm = masse(&self.schnitt, "Querschnitt")?;
        let cover_mm = masse(&self.deckung, "Deckung")?;
        let mut exclusions_mm = vec![];
        for line in self.sperren.lines().filter(|l| !l.trim().is_empty()) {
            let a = line.split_whitespace().collect::<Vec<_>>();
            if a.len() != 3 {
                return Err("Je Sperrbereich Kennung, Anfang und Ende angeben.".into());
            }
            exclusions_mm.push((
                a[0].to_owned(),
                zahl(a[1], "Anfang Sperrbereich")?,
                zahl(a[2], "Ende Sperrbereich")?,
            ));
        }
        let mut staebe = vec![];
        for line in self.staebe.lines().filter(|l| !l.trim().is_empty()) {
            let a = line.split_whitespace().collect::<Vec<_>>();
            if a.len() != 4 {
                return Err("Je Längsstab Kennung, X, Y und Durchmesser angeben.".into());
            }
            staebe.push((
                a[0].to_owned(),
                zahl(a[1], "X")?,
                zahl(a[2], "Y")?,
                zahl(a[3], "Ø")?,
            ))
        }
        let v = Vorgabe {
            zones: self.zones.clone(),
            anchorage: self.anker,
            haken: self.geometrie.clone(),
            lagerform: self.lagerform.clone(),
            start: zahl(&self.start, "Feldanfang")?,
            end: zahl(&self.ziel, "Feldende")?,
            spacing: self.abstand.trim().into(),
            maximum: self.maximum,
            diameter: zahl(&self.d, "Bügeldurchmesser")?,
            radius: option(&self.radius, "Radius")?,
            steel: self.stahl.trim().into(),
            hook: (!self.haken.trim().is_empty()).then(|| self.haken.trim().into()),
            zugabe: option(&self.zugabe, "Hakenanteil")?,
            shift: option(&self.versatz, "Versatz")?.unwrap_or_default(),
            locks: liste(&self.fest, "Fixpunkte")?,
        };
        let model = p.bezug.projekt_id.clone();
        let stand = self.stand.trim().to_owned();
        let q = Quelle {
            fixture_only: false,
            request: Auftrag {
                schema_version: "rebar.local/1".into(),
                source: "KIONOV.rebar".into(),
                app_id: "rebar".into(),
                project_id: model.clone(),
                model_id: model.clone(),
                revision_id: p.revision_id.clone(),
                snapshot_hash: String::new(),
                scope: "local".into(),
                focus: vec![id.clone()],
                tool: "layoutLinks".into(),
                operation_id: format!("lokal-{id}"),
            },
            plan: Traeger {
                model_id: model.clone(),
                snapshot_hash: String::new(),
                revision_digest: Some(p.bezug.digest.clone()),
                can_draft: false,
                member_id: id.clone(),
                object_version: stand.clone(),
                release: String::new(),
                ffb_versatz_mm,
                axis_mm,
                section_mm,
                sections_mm,
                cover_mm,
                exclusions_mm,
            },
            structure: Bemessung {
                member_id: id,
                model_id: model,
                revision_id: p.revision_id.clone(),
                snapshot_hash: String::new(),
                design_revision: stand,
                result_type: "manual".into(),
                status: "draft".into(),
                release: None,
                axis_m: axis_mm.map(|a| a.map(|n| n as f64 / 1000.)),
                sections_m,
                section_m: section_mm.map(|n| n as f64 / 1000.),
                mark: self.marke.trim().into(),
                longitudinal_mm: staebe,
                supports_mm: liste(&self.lager, "Auflager")?,
                initial: v.clone(),
                proposal: v.clone(),
            },
        };
        q.pruefen(p)?;
        if let Some(l) = &self.lauf {
            l.abgleich(p, &q)?;
        }
        let f = Feld {
            wahl: Default::default(),
            aussparungen: self.aussparungen.clone(),
            einbau: Default::default(),
            lauf: self.lauf.clone(),
            kontext: self.kontext.clone(),
            laengs: None,
            quelle: q,
            entwurf: v.clone(),
            eingabe: v,
            vorher: None,
        };
        f.layout(&f.entwurf)?;
        Ok(f)
    }
    pub fn zeigen(&mut self, ui: &mut Ui, plan: &Plan) -> Option<bool> {
        let lokal = plan.eigen();
        band(ui, "Träger und Bewehrung · lokale Vorgabe");
        ui.label(txt(
            "Alle Maße in mm. Mehrere Werte mit Leerzeichen trennen. Freigaben bleiben extern.",
        ));
        self.import_ui(ui, plan);
        let sperre = self.ersetzt.is_some();
        let row = |ui: &mut Ui, name: &str, s: &mut String| {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([174., 22.], Label::new(name).halign(Align::Min));
                ui.add(TextEdit::singleline(s).desired_width(228.).char_limit(1800));
            });
        };
        ui.add_enabled_ui(lokal && !sperre, |ui| {
            row(ui, "Trägerkennung", &mut self.id)
        });
        row(ui, "Bügelmarke", &mut self.marke);
        row(ui, "Vorgabestand", &mut self.stand);
        ui.add_enabled_ui(lokal, |ui| {
            row(ui, "Anfang X Y", &mut self.anfang);
            row(ui, "Ende X Y", &mut self.ende);
        });
        let mut basis = None;
        if let Some((name, e)) = plan.niveau(&self.id) {
            ui.label(txt(&format!("PLAN · {name} · {}", e.info())));
            basis = e.ffb_mm;
            if basis.is_some() || self.relativ {
                if ui
                    .checkbox(&mut self.relativ, "Achsversatz ab OK FFB statt absolutem Z")
                    .changed()
                {
                    self.hoehe.clear()
                }
            }
        }
        row(
            ui,
            if self.relativ {
                "Δ FFB Anfang / Ende"
            } else {
                "Z absolut Anfang / Ende"
            },
            &mut self.hoehe,
        );
        if let Some(z) = basis {
            if let Ok(werte) = liste(&self.hoehe, "Z") {
                if matches!(werte.len(), 1 | 2) {
                    let umgerechnet = werte
                        .iter()
                        .map(|&x| {
                            if self.relativ {
                                x.checked_add(z)
                            } else {
                                x.checked_sub(z)
                            }
                        })
                        .collect::<Option<Vec<_>>>();
                    if let Some(w) = umgerechnet {
                        ui.label(txt(&format!(
                            "{} · {} mm",
                            if self.relativ {
                                "Z absolut"
                            } else {
                                "Versatz ab FFB"
                            },
                            text(&w)
                        )));
                    }
                }
            }
        }
        row(ui, "Breite Höhe am Anfang", &mut self.schnitt);
        ui.label(txt("Variable Querschnitte · je Zeile Achsmaß, Breite, Höhe in mm. Dazwischen linear, danach konstant."));
        ui.add(TextEdit::multiline(&mut self.profile).desired_rows(2));
        ui.label(txt("Deckung links, rechts, oben, unten, Anfang, Ende"));
        row(ui, "Deckung L R O U A B [mm]", &mut self.deckung);
        ui.label("Rechteckige Aussparungen je Zeile · ID, Station von bis, X links rechts, Y oben unten, Mindestdeckung [mm]. Leer bei keiner lokalen Aussparung.");
        ui.add(TextEdit::multiline(&mut self.aussparungen).desired_rows(2));
        band(
            ui,
            "Längsstäbe · Stationen anschließend unter Längsbewehrung",
        );
        ui.label(txt("Je Zeile Kennung, X ab links, Y ab oben und Ø"));
        ui.add(
            TextEdit::multiline(&mut self.staebe)
                .desired_width(f32::INFINITY)
                .desired_rows(3)
                .char_limit(12000),
        );
        ui.label(txt(
            "Sperrbereiche · je Zeile Kennung, Anfang und Ende in mm",
        ));
        ui.add(
            TextEdit::multiline(&mut self.sperren)
                .desired_width(f32::INFINITY)
                .desired_rows(2)
                .char_limit(12000),
        );
        band(ui, "Bügel");
        row(ui, "Feldanfang", &mut self.start);
        row(ui, "Feldende", &mut self.ziel);
        row(ui, "Abstand mit mm oder cm", &mut self.abstand);
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.maximum, false, "Exakt");
            ui.selectable_value(&mut self.maximum, true, "Höchstens");
        });
        row(ui, "Durchmesser", &mut self.d);
        row(ui, "Stahl", &mut self.stahl);
        row(ui, "Biegeachsenradius", &mut self.radius);
        row(ui, "Form · Doppelhaken", &mut self.haken);
        crate::bogen::eingabe(ui, &mut self.geometrie);
        if self.geometrie.is_none() {
            row(ui, "Pauschale Zugabe", &mut self.zugabe);
        }
        row(ui, "Auflagerachsen", &mut self.lager);
        row(ui, "Feste Innenachsen", &mut self.fest);
        row(ui, "Seitlicher Versatz", &mut self.versatz);
        ui.label(txt("Leere Auflager- und Fixpunktlisten enthalten keine Achsen. Leerer Versatz bedeutet keine Verschiebung. Radius und Haken dürfen offenbleiben."));
        let mut aktion = None;
        ui.horizontal_wrapped(|ui| {
            if ui.button("Träger prüfen und übernehmen").clicked() {
                aktion = Some(true)
            }
            if ui.button("Eingaben verwerfen").clicked() {
                aktion = Some(false)
            }
        });
        aktion
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ausgabe, entwurf};
    #[test]
    fn eigenes_projekt_mit_zwei_traegern() {
        let mut p = Plan::neu();
        let mut stand = entwurf::Stand {
            name: "Halle <Nord>".into(),
            ..Default::default()
        };
        let mut a = Formular {
            id: "T9".into(),
            marke: "B8".into(),
            stand: "V2".into(),
            anfang: "0 0".into(),
            ende: "3000 4000".into(),
            hoehe: "2550".into(),
            schnitt: "280 450".into(),
            deckung: "25 25 25 25 25 25".into(),
            staebe: "S1 65 65 14\nS2 215 385 14".into(),
            lager: "200 4800".into(),
            start: "500".into(),
            ziel: "4500".into(),
            abstand: "200 mm".into(),
            d: "10".into(),
            radius: "25".into(),
            stahl: "Test".into(),
            haken: "Testhaken".into(),
            zugabe: "120".into(),
            ..Default::default()
        };
        let f = a.bauen(&p).unwrap();
        assert_eq!(f.quelle.laenge(), 5000);
        let z = f.layout(&f.entwurf).unwrap();
        assert_eq!(z.achsen.len(), 21);
        let len = f.entwurf.laenge(&z).unwrap();
        assert!(
            (len - (2. * (220. + 390. - 100.) + 50. * std::f64::consts::PI + 120.)).abs() < 0.001
        );
        assert!(f.auszug().is_err());
        assert!(f.payload().unwrap_err().contains("Hakenführung"));
        a.geometrie = Some(crate::bogen::Haken {
            abstand: 70,
            links: [135, 25, 60],
            rechts: [135, 25, 60],
            seitlich: false,
            unten: false,
        });
        a.haken = "Doppelhaken".into();
        stand.fach.hinzufuegen(a.bauen(&p).unwrap()).unwrap();
        a.id = "T10".into();
        a.anfang = "0 1000".into();
        a.ende = "3000 5000".into();
        a.sperren = "D4 495 550".into();
        assert!(a.bauen(&p).unwrap().payload().is_err());
        a.sperren.clear();
        stand.fach.hinzufuegen(a.bauen(&p).unwrap()).unwrap();
        stand.fach.waehlen("T9");
        p.aktualisiere(&stand);
        let file = std::env::temp_dir().join(format!("{}.json", p.bezug.projekt_id));
        entwurf::speichern(&file, &p, &stand).unwrap();
        let (p, neu) = entwurf::lokal(&file).unwrap().unwrap();
        std::fs::remove_file(file).unwrap();
        assert_eq!(neu, stand);
        assert_eq!(p.teile.len(), 2);
        let csv = ausgabe::dokument(&p, &neu, true, true).unwrap();
        assert_eq!(csv.lines().count(), 47);
        let html = ausgabe::dokument(&p, &neu, false, false).unwrap();
        assert!(
            html.contains("Halle &lt;Nord&gt;") && html.contains("T9") && !html.contains("T10")
        );
    }
    #[test]
    fn geneigte_felder_und_planblatt() {
        let mut p = Plan::neu();
        let mut form = Formular::von(Fach::beispiel().feld.as_ref().unwrap());
        form.anfang = "0 0".into();
        form.ende = "4000 0".into();
        form.hoehe = "0 3000".into();
        form.geometrie = Some(crate::bogen::Haken {
            abstand: 70,
            links: [135, 25, 60],
            rechts: [135, 25, 60],
            seitlich: false,
            unten: false,
        });
        form.profile = "5000 400 650".into();
        form.lager.clear();
        form.start = "100".into();
        form.ziel = "2100".into();
        form.abstand = "200 mm".into();
        let mut f = form.bauen(&p).unwrap();
        let mut lager = f.eingabe.clone();
        lager.start = 2100;
        lager.end = 2900;
        lager.spacing = "100 mm".into();
        let mut rechts = f.eingabe.clone();
        rechts.start = 2900;
        rechts.end = 4900;
        f.eingabe.zones = vec![
            Zone {
                name: "Mitte".into(),
                support: true,
                distribution: lager,
            },
            Zone {
                name: "Ost".into(),
                support: false,
                distribution: rechts,
            },
        ];
        f.anwenden().unwrap();
        let z = f.layout(&f.entwurf).unwrap();
        assert_eq!(z.stellen.len(), 29);
        assert_eq!(f.quelle.schnitt(2500), [350, 600]);
        let payload = f.payload().unwrap();
        assert_eq!(payload["schedule"].as_array().unwrap().len(), 29);
        let mitte = payload["bars"]
            .as_array()
            .unwrap()
            .iter()
            .find(|b| b["axisMm"] == 2500)
            .unwrap();
        assert_eq!(mitte["anchorMm"], serde_json::json!([2000., 0., 1500.]));
        assert_eq!(mitte["locked"], true);
        let mut s = entwurf::Stand::default();
        s.blatt.land = "AT".into();
        s.blatt.abstand = "190".into();
        s.fach.hinzufuegen(f).unwrap();
        p.aktualisiere(&s);
        assert!(ausgabe::dokument(&p, &s, true, false).is_err());
        s.blatt.abstand = "200".into();
        let html = ausgabe::dokument(&p, &s, true, false).unwrap();
        assert!(
            html.contains("ÖNORM A 6220")
                && html.contains("B3 · Ost")
                && html.contains("S29 ·")
                && html.contains("B-12.02")
        );
        s.blatt.land = "DE".into();
        assert!(ausgabe::dokument(&p, &s, true, false)
            .unwrap()
            .contains("DIN EN ISO 3766"));
    }
    #[test]
    fn massstab_und_bogen() {
        let (p, mut s) = entwurf::lokal(std::path::Path::new("beispiele/Zweifeldtraeger.json"))
            .unwrap()
            .unwrap();
        let f = s.fach.feld.as_ref().unwrap();
        let z = f.layout(&f.entwurf).unwrap();
        let k = f.entwurf.kurve(z.rechteck).unwrap();
        let erwartet = 2. * (230. + 480. - 8. * 25. / 2.) - 70.
            + 2. * 60.
            + std::f64::consts::TAU * 25.
            + 1.5 * std::f64::consts::PI * 25.;
        assert!((k.laenge() - erwartet).abs() < 0.001);
        let html = ausgabe::dokument(&p, &s, true, false).unwrap();
        assert!(html.contains("Station 0–3380") && html.contains("Station 3380–5000"));
        assert!(html.matches("Kontrollmaß 100 mm").count() >= 3);
        assert!(html.contains("M 1:10") && html.contains("R25 +60"));
        let f = s.fach.feld.as_mut().unwrap();
        f.entwurf.haken = None;
        assert!(f.layout(&f.entwurf).unwrap_err().contains("Randbügel"));
        for zone in &mut f.entwurf.zones {
            zone.distribution.haken = None;
        }
        f.eingabe = f.entwurf.clone();
        assert!(ausgabe::dokument(&p, &s, true, false)
            .unwrap_err()
            .contains("Hakenführung"));
    }
}

// Dateidialog, Vorschau und Status sind flüchtig. Alle dauerhaft gespeicherten
// Eingaben, insbesondere ein ausdrücklich übernommener Lauf, bleiben relevant.
impl PartialEq for Formular {
    fn eq(&self, other: &Self) -> bool {
        if std::ptr::eq(self, other) {
            return true;
        }
        matches!((serde_json::to_vec(self),serde_json::to_vec(other)),(Ok(a),Ok(b)) if a==b)
    }
}
