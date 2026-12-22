//! Begrenzte Vergleiche an vorgegebenen Trägern. Quellen und Ausschlüsse in docs/Normpruefung.md.
use crate::{
    fach::{Feld, Layout, Vorgabe},
    planblatt::Blatt,
};
use eframe::egui::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Default, Serialize, Deserialize, PartialEq, Clone, Debug)]
#[serde(default, deny_unknown_fields)]
pub struct Profil {
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub ec2: std::collections::BTreeMap<String, crate::bemessung::Eingabe>,
    pub abschnitte: Vec<crate::abschnitt::Abschnitt>,
    pub aktiv: bool,
    pub verlegemass: String,
    pub quelle: String,
    pub groesstkorn: String,
    pub mehrlagig: Option<bool>,
    pub ausnutzung: String,
    pub cmin: String,
    pub vorhalt: String,
    pub sicherung: String,
    pub fugen: String,
    pub betonieren: String,
    pub verbindung: String,
    pub qualitaet: String,
    pub schluss: String,
    pub laengs: String,
    pub aenderung: String,
    pub masse: String,
}
#[derive(Default, Serialize)]
pub struct Bericht {
    pub offen: BTreeSet<String>,
    pub fehler: BTreeSet<String>,
    pub vergleich: BTreeSet<String>,
}
impl Bericht {
    pub(crate) fn fehlt(&mut self, s: &str) {
        self.offen.insert(s.into());
    }
    pub(crate) fn notiz(&mut self, s: String) {
        self.vergleich.insert(s);
    }
    pub(crate) fn fehler(&mut self, s: String) {
        self.fehler.insert(s);
    }
    pub(crate) fn zahl(&mut self, s: &str, name: &str, null: bool) -> Option<f64> {
        if s.trim().is_empty() {
            self.fehlt(name);
            return None;
        }
        let n = s
            .trim()
            .replace(',', ".")
            .parse::<f64>()
            .ok()
            .filter(|x| x.is_finite() && (*x > 0. || null && *x == 0.) && *x <= 100000.);
        if n.is_none() {
            self.fehler(format!("{name} · Zahl prüfen."))
        }
        n
    }
    pub fn status(&self) -> String {
        format!(
            "{} Abweichungen · {} offene Punkte · keine Freigabe",
            self.fehler.len(),
            self.offen.len()
        )
    }
    pub fn zeilen(&self) -> Vec<String> {
        let mut out = vec![];
        for (typ, werte) in [
            ("Abweichung", &self.fehler),
            ("Offen", &self.offen),
            ("Vergleich", &self.vergleich),
        ] {
            for s in werte {
                out.push(format!("{typ} · {s}"))
            }
        }
        out
    }
}
pub fn schluessel(f: &Feld) -> String {
    let q = &f.quelle;
    serde_json::to_string(&(
        &q.plan.member_id,
        &q.plan.object_version,
        &q.structure.design_revision,
        &q.request.revision_id,
    ))
    .unwrap()
}
fn rolle(de: bool, d: i32) -> i32 {
    if (de && d < 20) || (!de && d <= 16) {
        4 * d
    } else {
        7 * d
    }
}
fn licht(de: bool, d: i32, dg: f64, mehr: bool) -> f64 {
    let (k1, k2) = if de {
        (1., if dg > 16. { 5. } else { 0. })
    } else {
        (1.4, if mehr { 10. } else { 0. })
    };
    (k1 * d as f64).max(dg + k2).max(20.)
}
// Nur Vergleich mit der vom Fachplaner genannten höchsten Ausnutzung des gesamten Trägers.
fn de_abstand(h: i32, eta: f64, hoch: bool) -> (f64, i32) {
    let faktor = if eta <= 0.3 {
        0.7
    } else if eta <= 0.6 {
        0.5
    } else {
        0.25
    };
    let laengs = (h as f64 * faktor).min(if hoch || eta > 0.6 { 200. } else { 300. });
    let quer = h.min(match (hoch, eta <= 0.3) {
        (false, true) => 800,
        (true, false) => 400,
        _ => 600,
    });
    (laengs, quer)
}
impl Profil {
    pub fn daten(&self) -> [(&'static str, &str); 14] {
        [
            ("Prüfquelle und Stand", &self.quelle),
            ("Größtkorn dg [mm]", &self.groesstkorn),
            ("cmin [mm]", &self.cmin),
            ("Δcdev [mm]", &self.vorhalt),
            ("Lagesicherung / Unterstützungen", &self.sicherung),
            ("Fugen", &self.fugen),
            ("Rüttelgassen / Betonieröffnungen", &self.betonieren),
            ("Schweißstellen / Verbinder", &self.verbindung),
            ("Qualität / Betonanforderungen", &self.qualitaet),
            ("Bügelschluss / Zug- oder Druckzone", &self.schluss),
            ("Längsstahl / Detailverweis", &self.laengs),
            ("Änderung / betroffene Pläne", &self.aenderung),
            ("Stahlmasse je Ø [kg/m]", &self.masse),
            ("Verlegemaß cv [mm]", &self.verlegemass),
        ]
    }
    pub fn kg(&self, d: i32) -> Option<f64> {
        let mut values = self
            .masse
            .split_whitespace()
            .filter_map(|s| s.split_once('='))
            .filter(|(k, _)| k.parse::<i32>().ok() == Some(d));
        let value = values.next()?.1.replace(',', ".").parse::<f64>().ok()?;
        (value.is_finite() && value > 0. && value <= 100. && values.next().is_none())
            .then_some(value)
    }
    pub fn ui(&mut self, ui: &mut Ui, land: &str) {
        let de = land == "DE";
        ui.label(if de{"Vergleich mit DIN EN 1992-1-1/NA:2013-04 · 8.2, 8.1DE, 8.5DE, NA.9.1/2"}else{"AT · EC2 der ersten Generation · Literaturwerte, mit projektgültiger ÖNORM und nationaler Ergänzung abgleichen"});
        ui.label("Einzelstäbe ohne Bündel oder Übergreifungsbereich, ungeschweißte zweischenklige Balkenbügel ohne Torsion. Keine Prüfung der Tragfähigkeit oder der Lage des Bügelschlusses.");
        ui.label(if de{"Lichte Weite ≥ max(Ø, dg + Zuschlag, 20 mm). Zuschlag 5 mm über 16 mm Korn, sonst 0. Rolle 4 Ø unter 20 mm, sonst 7 Ø."}else{"Längsstäbe ≥ max(1,4 Ø, dg + Zuschlag, 20 mm). Zuschlag 0 / 10 mm für ein- / mehrlagig. Rolle 4 Ø bis 16 mm, sonst 7 Ø."});
        ui.checkbox(&mut self.aktiv,"EC2 der ersten Generation · Geltung dieser Vergleichswerte und Randbedingungen für diesen Träger geprüft");
        if de {
            ui.label("Optional für NA.9.1/2 · höchste Ausnutzung VEd / VRd,max aller Abschnitte als Verhältnis 0 bis 1. Keine Ermittlung aus Lasten.");
            ui.text_edit_singleline(&mut self.ausnutzung);
        } else {
            ui.horizontal_wrapped(|ui| {
                ui.label("Längsbewehrung");
                ui.selectable_value(&mut self.mehrlagig, None, "Offen");
                ui.selectable_value(&mut self.mehrlagig, Some(false), "Einlagig");
                ui.selectable_value(&mut self.mehrlagig, Some(true), "Mehrlagig");
            });
        }
        ui.label("Verlegemaß cv einheitlich oder sechs Werte für links, rechts, oben, unten, Anfang, Ende. Maße in mm. Nicht zutreffende Details begründen. Masse aus dem Projekt je Durchmesser als Ø=kg/m, mit Leerzeichen trennen.");
        crate::abschnitt::ui(&mut self.abschnitte, ui, de);
        let labels = self.daten().map(|(k, _)| k);
        for (label, val) in labels.into_iter().zip([
            &mut self.quelle,
            &mut self.groesstkorn,
            &mut self.cmin,
            &mut self.vorhalt,
            &mut self.sicherung,
            &mut self.fugen,
            &mut self.betonieren,
            &mut self.verbindung,
            &mut self.qualitaet,
            &mut self.schluss,
            &mut self.laengs,
            &mut self.aenderung,
            &mut self.masse,
            &mut self.verlegemass,
        ]) {
            ui.horizontal_wrapped(|ui| {
                ui.add_sized([240., 22.], Label::new(label).halign(Align::Min));
                ui.add(
                    TextEdit::singleline(val)
                        .hint_text("offen")
                        .desired_width(228.)
                        .char_limit(180),
                );
            });
        }
    }
}
impl Blatt {
    pub fn profil(&self, f: &Feld) -> Profil {
        self.profile
            .get(&schluessel(f))
            .cloned()
            .unwrap_or_default()
    }
    pub fn bericht(&self, f: &Feld, v: &Vorgabe, z: &Layout) -> Bericht {
        let mut b = Bericht::default();
        let p = self.profil(f);
        for (key, s) in self.daten().into_iter().chain(p.daten()) {
            if s.trim().is_empty() && key != "Hinweise" {
                b.fehlt(key)
            }
        }
        if !self.massstab.trim().is_empty()
            && !self
                .massstab
                .trim()
                .parse::<u16>()
                .is_ok_and(|n| (1..=500).contains(&n))
        {
            b.fehler("Maßstabsnenner von 1 bis 500 eingeben.".into())
        }
        if self.massstab.trim().is_empty() {
            b.fehlt("Maßstab")
        }
        if !f.freigegeben() || f.quelle.fixture_only {
            b.fehlt("Freigegebenes STRUCT-Ergebnis")
        }
        b.fehlt("Fachprüfung von Bügelschluss, Querstab im Haken, Umlenkpressung, Verankerung und Stößen");
        if let Some(l) = &f.lauf {
            b.notiz(l.text());
            b.fehlt("STRUCT-Analyse · Bemessungsfreigabe separat prüfen");
        }
        if !f.kontext.is_empty() {
            b.notiz(format!("Manueller Geometrieabgleich · {}", f.kontext));
        }
        for text in f.krafttext(v) {
            b.notiz(text)
        }
        let geo = f.deckung(v, z);
        b.fehler.extend(geo.fehler);
        b.offen.extend(geo.offen);
        b.vergleich.extend(geo.werte);
        f.laengspruefung(&mut b);
        if let Some(e) = p.ec2.get(&self.land).filter(|e| e.aktiv) {
            e.pruefen(self, f, v, z, &mut b)
        } else {
            b.fehlt("EC2 · Querschnittsbemessung für dieses Projektland nicht aktiviert")
        }
        if f.laengs
            .as_ref()
            .is_some_and(|l| l.verbund.land != self.land)
        {
            b.fehler
                .insert("Verbund · Regelgebiet mit dem Planblatt abgleichen.".into());
        }
        if let Some(basis) = f.lauf.as_ref().and_then(|l| l.design.as_ref()) {
            if basis.country != self.land || basis.region.trim() != self.bundesland.trim() {
                b.fehler("STRUCT · Land und Region im Planblatt stimmen nicht mit den Einwirkungskombinationen überein.".into())
            }
        }
        if let Some(msg) = f.schlussfehler(v, z) {
            b.fehlt(&msg)
        }
        b.fehler.extend(z.konflikte.iter().cloned());
        b.fehler.extend(self.projektwerte(f, v, z));
        let de = self.land == "DE";
        let bereiche = crate::abschnitt::vergleichen(&p.abschnitte, f, v, z, &mut b, de);
        let aktiv = p.aktiv
            && (de || self.land == "AT")
            && !p.quelle.trim().is_empty()
            && !self.grundlage.trim().is_empty()
            && !self.bundesland.trim().is_empty();
        if aktiv {
            b.notiz(if de{"Referenz · DIN EN 1992-1-1/NA:2013-04 · Einzelstäbe und ungeschweißte zweischenklige Balkenbügel ohne Torsion"}else{"Referenz · AT-Projektvergleich nach bestätigten Literaturwerten der ersten EC2-Generation · keine Prüfung der Ausgabe 2026"}.into())
        }
        if !aktiv {
            b.fehlt("Ländervergleich inaktiv · Land, Bundesland, Ausgabe, Prüfquelle und Anwendungsbereich bestätigen")
        }
        let t = &f.quelle.plan;
        let mut formen = BTreeSet::new();
        for (&x, &(i, _)) in &z.stellen {
            if !formen.insert(i) {
                continue;
            }
            let (name, _, a) = f.bereich(v, i);
            let d = a.diameter;
            if p.kg(d).is_none() {
                b.fehlt(&format!("Eindeutige Masse für Ø {d} in kg/m"))
            }
            if a.haken.is_none() || a.radius.is_none() {
                b.fehlt(&format!("{name} · Hakenführung und Eckradius"))
            }
            if a.anchorage.is_none() {
                b.fehlt(&format!("{name} · Verankerung je Ende"))
            }
            if !aktiv {
                continue;
            }
            let min = rolle(de, d);
            b.notiz(format!(
                "{name} · Ø {d} · Mindestrolle {min} mm · {}",
                if de { "8.1DE a" } else { "AT-Projektvergleich" }
            ));
            let mut rollen = vec![("Ecke", a.radius)];
            if let Some(h) = &a.haken {
                for (seite, [winkel, r, l]) in [(h.namen()[0], h.links), (h.namen()[1], h.rechts)] {
                    rollen.push((seite, Some(r)));
                    if de {
                        let soll = if winkel >= 150 {
                            (5 * d).max(50)
                        } else {
                            (10 * d).max(70)
                        };
                        b.notiz(format!("{name} · Haken {seite} {winkel}° · gerades Ende {l} / gefordert ≥ {soll} mm"));
                        if l < soll {
                            b.fehler(format!(
                                "{name} · Haken {seite} {l} < {soll} mm · Bild 8.5DE"
                            ))
                        }
                    } else {
                        b.fehlt("Hakenlänge und Schließdetail nach AT-Vorgabe prüfen")
                    }
                }
            }
            for (ort, r) in rollen {
                if let Some(r) = r {
                    let ist = 2_i64 * r as i64 - d as i64;
                    if ist < min as i64 {
                        b.fehler(format!(
                            "{name} ab {x} mm · Biegerolle {ort} Ø {ist} < {min} mm"
                        ))
                    }
                }
            }
        }
        let cv = p
            .verlegemass
            .split_whitespace()
            .map(|s| s.replace(',', ".").parse::<f64>())
            .collect::<Result<Vec<_>, _>>();
        if !p.verlegemass.trim().is_empty() {
            match cv {
                Ok(w) if matches!(w.len(), 1 | 6) && w.iter().all(|n| n.is_finite() && *n > 0.) => {
                    for (i, (seite, d)) in ["links", "rechts", "oben", "unten", "Anfang", "Ende"]
                        .into_iter()
                        .zip(t.cover_mm)
                        .enumerate()
                    {
                        let mass = w[i % w.len()];
                        if (mass - d as f64).abs() > 1e-8 {
                            b.fehler(format!("Verlegemaß {seite} {mass} mm stimmt nicht mit Modellvorgabe {d} mm überein."))
                        }
                    }
                }
                _ => {
                    b.fehler("Verlegemaß cv · ein oder sechs positive Werte in mm angeben.".into())
                }
            }
        }
        if !aktiv {
            return b;
        }
        let dg = b.zahl(&p.groesstkorn, "Größtkorn", false);
        let cmin = b.zahl(&p.cmin, "Mindestdeckung", false);
        let delta = b.zahl(&p.vorhalt, "Vorhaltemaß", true);
        if let (Some(c), Some(dc)) = (cmin, delta) {
            let soll = c + dc;
            b.notiz(format!(
                "c_nom = c_min + Δc_dev = {soll:.2} mm · Vergleich mit sechs Deckungsvorgaben"
            ));
            for (seite, ist) in ["links", "rechts", "oben", "unten", "Anfang", "Ende"]
                .into_iter()
                .zip(t.cover_mm)
            {
                if ist as f64 + 1e-8 < soll {
                    b.fehler(format!("Deckung {seite} {ist} < {soll:.2} mm"))
                }
            }
        }
        if !de && p.mehrlagig.is_none() {
            b.fehlt("Lagen der Längsbewehrung")
        }
        if let (Some(k), Some(mehr)) = (dg, if de { Some(false) } else { p.mehrlagig }) {
            for (i, (id, x, y, d)) in f.quelle.structure.longitudinal_mm.iter().enumerate() {
                for (id2, u, w, e) in &f.quelle.structure.longitudinal_mm[..i] {
                    if !f.parallel(id, id2) {
                        continue;
                    }
                    let ist = ((*x - *u) as f64).hypot((*y - *w) as f64) - (*d + *e) as f64 / 2.;
                    let soll = licht(de, *d.max(e), k, mehr);
                    b.notiz(format!(
                        "Längsstäbe Ø {} · lichte Weite ≥ {soll:.2} mm",
                        d.max(e)
                    ));
                    if ist + 1e-8 < soll {
                        b.fehler(format!("{id} ↔ {id2} · licht {ist:.2} < {soll:.2} mm"))
                    }
                }
            }
        }
        if !de {
            b.fehlt("AT · Längs- und Querabstände der Bügel mit Bemessung abgleichen");
            return b;
        }
        let eta = if p.ausnutzung.trim().is_empty() {
            None
        } else {
            b.zahl(&p.ausnutzung, "VEd / VRd,max", true)
        };
        if eta.is_some_and(|x| x > 1.) {
            b.fehler("Querkraftausnutzung > 1 · Bemessungsstand prüfen.".into())
        }
        let grade = self.beton.replace(' ', "").to_uppercase();
        let hoch = match grade.as_str() {
            "C12/15" | "C16/20" | "C20/25" | "C25/30" | "C30/37" | "C35/45" | "C40/50"
            | "C45/55" | "C50/60" => Some(false),
            "C55/67" | "C60/75" | "C70/85" | "C80/95" | "C90/105" => Some(true),
            _ => {
                b.fehlt("NA.9.1/2 · Normalbetonklasse im Format C…/…");
                None
            }
        };
        let fall = |a, x| {
            crate::abschnitt::ausnutzung(&bereiche, a, x, eta)
                .filter(|n| *n <= 1.)
                .zip(hoch)
        };
        let mut prev = None;
        let mut quer_min = (f64::INFINITY, String::new());
        let mut kritisch = (f64::INFINITY, String::new());
        for (&x, &(i, r)) in &z.stellen {
            let d = f.bereich(v, i).2.diameter;
            let h = f.quelle.schnitt(x)[1];
            if crate::abschnitt::ausnutzung(&bereiche, x, x, eta).is_none() {
                b.fehlt("VEd / VRd,max fehlt an mindestens einer Bügelachse")
            }
            if let Some((e, hoch)) = fall(x, x) {
                let quer = de_abstand(h, e, hoch).1;
                let diff = quer as f64 - (r[2] - r[0]) as f64;
                if diff < quer_min.0 {
                    quer_min=(diff,format!("NA.9.2 · kleinste Reserve bei {x} mm · Querabstand {} / Vergleich {quer} mm",r[2]-r[0]))
                }
                if r[2] - r[0] > quer as f32 {
                    b.fehler(format!(
                        "NA.9.2 · bei {x} mm · Schenkelabstand {} > {quer} mm",
                        r[2] - r[0]
                    ))
                }
            }
            if let Some((a, d0, h0)) = prev {
                let ab = x - a;
                if let Some(k) = dg {
                    let soll = licht(true, d.max(d0), k, false);
                    let ist = ab as f64 - (d + d0) as f64 / 2.;
                    b.notiz(format!(
                        "8.2 · parallele Bügel Ø {} · lichte Weite ≥ {soll:.2} mm",
                        d.max(d0)
                    ));
                    if ist + 1e-8 < soll {
                        b.fehler(format!(
                            "8.2 · Bügel {a}–{x} · licht {ist:.2} < {soll:.2} mm"
                        ))
                    }
                }
                if eta.is_none() && !crate::abschnitt::vollstaendig(&bereiche, a, x) {
                    b.fehlt("VEd / VRd,max deckt nicht alle Achsintervalle ab")
                }
                if let Some((e, hoch)) = fall(a, x) {
                    let klein = t
                        .sections_mm
                        .iter()
                        .filter(|s| s[0] > a && s[0] < x)
                        .map(|s| s[2])
                        .fold(h.min(h0), i32::min);
                    let grenze = de_abstand(klein, e, hoch).0;
                    if grenze - (ab as f64) < kritisch.0 {
                        kritisch=(grenze-ab as f64,format!("NA.9.1 · kleinste Reserve bei {a}–{x} mm · Abstand {ab} / Vergleich {grenze:.2} mm"))
                    }
                    if ab as f64 > grenze + 1e-8 {
                        if klein < 200 && e <= 0.3 && ab <= 150 {
                            b.fehlt(&format!(
                                "NA.9.1 Fußnote b · VEd ≤ VRd,c für {a}–{x} mm prüfen"
                            ))
                        } else {
                            b.fehler(format!(
                                "NA.9.1 · {a}–{x} mm · Abstand {ab} > {grenze:.2} mm"
                            ))
                        }
                    }
                }
            }
            prev = Some((x, d, h))
        }
        if !quer_min.1.is_empty() {
            b.notiz(quer_min.1)
        }
        if !kritisch.1.is_empty() {
            b.notiz(kritisch.1)
        }
        b
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn laender_und_grenzen() {
        assert_eq!(
            (rolle(true, 16), rolle(true, 18), rolle(true, 20)),
            (64, 72, 140)
        );
        assert_eq!((rolle(false, 16), rolle(false, 18)), (64, 126));
        assert_eq!(
            (licht(true, 14, 16., false), licht(true, 14, 17., false)),
            (20., 22.)
        );
        assert_eq!(
            (licht(false, 20, 16., false), licht(false, 10, 22., true)),
            (28., 32.)
        );
        assert_eq!(de_abstand(500, 0.3, false), (300., 500));
        assert_eq!(de_abstand(500, 0.6, true), (200., 400));
        assert_eq!(de_abstand(500, 0.61, false), (125., 500));
        let (plan, mut s) =
            crate::entwurf::lokal(std::path::Path::new("beispiele/Zweifeldtraeger.json"))
                .unwrap()
                .unwrap();
        let f = s.fach.feld.as_ref().unwrap();
        let z = f.layout(&f.entwurf).unwrap();
        let key = schluessel(f);
        let mut p = s.blatt.profil(f);
        assert_eq!(p.kg(10), Some(0.617));
        assert_eq!(p.abschnitte.len(), 3);
        assert!(s
            .blatt
            .bericht(f, &f.entwurf, &z)
            .vergleich
            .iter()
            .any(|e| e.contains("15.708")));
        p.abschnitte[1].asw = "15,8".into();
        s.blatt.profile.insert(key.clone(), p.clone());
        assert!(s
            .blatt
            .sperre(f, &f.entwurf)
            .unwrap_err()
            .contains("unter Vorgabe"));
        p.abschnitte[1].asw = "15".into();
        p.aktiv = true;
        p.mehrlagig = Some(false);
        s.blatt.profile.insert(key.clone(), p.clone());
        let b = s.blatt.bericht(f, &f.entwurf, &z);
        let saved = std::env::temp_dir().join(format!("REBAR-Profil-{}.json", std::process::id()));
        crate::entwurf::speichern(&saved, &plan, &s).unwrap();
        assert_eq!(crate::entwurf::lokal(&saved).unwrap().unwrap().1, s);
        std::fs::remove_file(saved).unwrap();
        assert!(b.fehler.is_empty(), "{:?}", b.fehler);
        assert!(b.offen.iter().any(|e| e.starts_with("AT ·")));
        let html = crate::ausgabe::dokument(&plan, &s, true, false).unwrap();
        assert!(
            html.contains("Stahlliste · Gesamtstückzahl")
                && html.contains("Verlegeanweisung · Bügel")
                && html.contains("0.617")
        );
        let csv = crate::ausgabe::dokument(&plan, &s, true, true).unwrap();
        assert_eq!(csv.lines().count(), z.stellen.len() + 1);
        assert!(csv
            .lines()
            .all(|l| l.split(';').count() == csv.lines().next().unwrap().split(';').count()));
        s.blatt.land = "DE".into();
        p.ausnutzung = "0,75".into();
        p.vorhalt = "11".into();
        s.blatt.profile.insert(key, p);
        let b = s.blatt.bericht(f, &f.entwurf, &z);
        for art in ["Deckung", "NA.9.1", "Bild 8.5DE"] {
            assert!(b.fehler.iter().any(|s| s.contains(art)), "{art}")
        }
        assert!(s.blatt.sperre(f, &f.entwurf).is_err());
        assert!(crate::ausgabe::dokument(&plan, &s, true, false).is_err());
        let file =
            std::env::temp_dir().join(format!("REBAR-Protokoll-{}.html", std::process::id()));
        crate::ausgabe::protokoll(&file, &plan, &s).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("NA.9.1"));
        std::fs::remove_file(file).unwrap();
    }
}
