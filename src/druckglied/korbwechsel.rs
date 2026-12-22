//! Rücklauf eines bestätigten Bewehrungsplans der Stütze. Alle Einwirkungen und
//! Nachweise stammen weiter aus dem aktuell geöffneten STRUCT-System.
use super::*;
use crate::{plan::Plan, system::hash};
use serde_json::{json, Value};
use std::{io::Read, path::Path};

const GRENZE: u64 = 64 * 1024 * 1024;
const SCHEMA: &str = "kionov.rebar-column-cages/1";

pub(super) fn einrueckung<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<f64>, D::Error> {
    let x = f64::deserialize(d)?;
    if x > 0. && x <= 300. {
        Ok(Some(x))
    } else {
        Err(serde::de::Error::custom(
            "Einrückung größer null und höchstens 300 mm angeben oder Feld weglassen.",
        ))
    }
}
impl Korb {
    pub(super) fn rand(&self) -> f64 {
        self.c + self.buegel + self.d * 0.5 + self.innen.unwrap_or_default()
    }
    fn beschreibung(&self) -> String {
        format!("{} × {} Randstäbe, Ø {} · Bügel Ø {} im Abstand {} / {} · Deckung {} · Einrückung {} · Randabstand zur Stabachse {} mm",
            self.ny,self.nz,deutsch(self.d),deutsch(self.buegel),deutsch(self.s),deutsch(self.s_ende),deutsch(self.c),
            deutsch(self.innen.unwrap_or_default()),deutsch(self.rand()))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct Beleg {
    plan: String,
    korb: String,
    ursprung: String,
    ziel: String,
}
pub(crate) type Belege = BTreeMap<String, Beleg>;
pub(crate) fn rueckgabe(d: &mut Value, belege: &Belege) {
    if let Some(rows) = d["members"].as_array_mut() {
        for item in rows {
            if let Some(beleg) = item["memberId"].as_str().and_then(|k| belege.get(k)) {
                if item["result"]["stand"] == beleg.ziel
                    && item["input"]["bestaetigt"] == beleg.ziel
                {
                    item["rebarReturn"] = json!(beleg);
                }
            }
        }
    }
}

#[derive(Clone, Copy)]
pub(super) struct Kontext<'a> {
    pub p: &'a Plan,
    pub modell: Option<&'a str>,
    pub t: &'a Körper,
    pub s: &'a System,
    pub run: &'a str,
    pub fem: Option<(&'a Netz, &'a Lauf)>,
}
struct Vergleich {
    eingabe: Eingabe,
    beleg: Beleg,
    alt: Nachweis,
    neu: Nachweis,
    offen: usize,
}
fn pruefen(ok: bool, fehler: &str) -> R<()> {
    if ok {
        Ok(())
    } else {
        Err(fehler.to_owned())
    }
}
fn kennung(x: &Value) -> R<&str> {
    x.as_str()
        .filter(|s| {
            s.strip_prefix("sha256:")
                .is_some_and(|h| h.len() == 64 && h.bytes().all(|b| b.is_ascii_hexdigit()))
        })
        .ok_or_else(|| "Prüfwert fehlt oder ist unvollständig.".into())
}
fn nahe(x: f64, y: f64) -> bool {
    (x - y).abs() <= 1e-8 + 1e-10 * x.abs().max(y.abs())
}
// Ergebnisvergleich mit Rundungstoleranz nur für Fließkommazahlen.
// Eingaben, Bezug, Anzahl und Reihenfolge werden separat exakt geprüft.
fn gleich(a: &Value, b: &Value) -> bool {
    match (a, b) {
        (Value::Array(a), Value::Array(b)) => {
            a.len() == b.len() && a.iter().zip(b).all(|(a, b)| gleich(a, b))
        }
        (Value::Object(a), Value::Object(b)) => {
            a.len() == b.len()
                && a.iter()
                    .all(|(k, x)| b.get(k).is_some_and(|y| gleich(x, y)))
        }
        (Value::Number(x), Value::Number(y)) if x.is_f64() && y.is_f64() => {
            x.as_f64().zip(y.as_f64()).is_some_and(|(x, y)| nahe(x, y))
        }
        _ => a == b,
    }
}
fn laden(pfad: &str) -> R<Value> {
    let pfad = Path::new(pfad.trim().trim_matches('"'));
    pruefen(
        pfad.extension()
            .is_some_and(|v| v.eq_ignore_ascii_case("json")),
        "Einen Stützenplan im JSON-Format wählen.",
    )?;
    let f = std::fs::File::open(pfad)
        .map_err(|e| format!("Stützenplan kann nicht geöffnet werden. {e}"))?;
    let meta = f.metadata().map_err(|e| e.to_string())?;
    pruefen(
        meta.is_file() && meta.len() <= GRENZE,
        "Eine JSON-Datei bis 64 MiB wählen.",
    )?;
    let mut bytes = Vec::new();
    f.take(GRENZE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    pruefen(bytes.len() as u64 <= GRENZE, "Der Stützenplan ist zu groß.")?;
    serde_json::from_slice(&bytes).map_err(|e| format!("Ungültiger Stützenplan. {e}"))
}
fn in_mm(p: [f64; 3]) -> R<[i32; 3]> {
    let q = p.map(|x| (1000. * x).round() as i32);
    pruefen(
        p.into_iter().zip(q).all(|(x, y)| nahe(x * 1000., y as f64)),
        "Die Bewehrungsplanung benötigt Achs- und Versatzkoordinaten in ganzen Millimetern.",
    )?;
    Ok(q)
}

impl Kontext<'_> {
    fn lasten(&self, werte: &Value, alt: &Nachweis, m: &Netz, l: &Lauf) -> R<()> {
        let liste = werte
            .as_array()
            .ok_or("Zusammengehörige STR-Schnittgrößen fehlen.")?;
        let idx = m
            .staebe
            .iter()
            .enumerate()
            .filter_map(|(i, b)| (b.4 == self.t.id).then_some(i))
            .collect::<Vec<_>>();
        let schnitte = stabschnitt::auswerten(self.t, m, l, &idx)?;
        let mut i = 0;
        for fall in &alt.faelle {
            let f = schnitte
                .cases
                .iter()
                .find(|c| c.case == fall.fall)
                .ok_or("STR-Fall im Tragwerk fehlt.")?;
            for s in &f.samples {
                let [n, vy, vz, mt, my, mz] = s.values;
                let seite = match s.side {
                    "left" => "links (x−)",
                    "right" => "rechts (x+) ",
                    _ => "innen",
                };
                let wert = json!({"name":f.case,"x":s.x_m*1000.,"seite":format!("{seite} E{}",s.element_index),"n":-n,"vy":vy,"vz":vz,"mt":mt,"my":my,"mz":mz});
                pruefen(
                    liste.get(i).is_some_and(|x| gleich(x, &wert)),
                    &format!(
                        "{} · Schnittgrößen, Seite oder Station {} weichen vom STRUCT-Lauf ab.",
                        f.case,
                        i + 1
                    ),
                )?;
                i += 1;
            }
        }
        pruefen(
            i == liste.len() && i > 0,
            "Die Anzahl der übergebenen Schnitte weicht ab.",
        )
    }

    fn vergleichen(&self, v: &Eingabe, mut doc: Value) -> R<Vergleich> {
        let Self {
            p,
            modell,
            t,
            s,
            run,
            fem,
        } = *self;
        let (m, l) = fem.ok_or("Unter Netz und Lauf das gesamte Modell neu rechnen.")?;
        let modell = modell
            .filter(|x| klar(x))
            .ok_or("Zuerst den PLAN-Auftrag mit Modellkennung verknüpfen.")?;
        pruefen(
            !p.lokal() && p.pfad.is_some() && !p.bezug.beispiel && p.index(&t.id).is_some(),
            "Für den Rücklauf eine Stütze aus der gemeinsamen PLAN-Datei wählen.",
        )?;
        p.aktuell()?;
        pruefen(
            s.bestaetigt == run
                && s.stand(p) == run
                && v.bestaetigt == v.schluessel(run, &t.id)
                && !v.manuell,
            "Aktuellen FEM-Lauf und automatische Stützenbemessung bestätigen.",
        )?;
        pruefen(
            doc["schema"] == SCHEMA && doc["designApproved"] == false,
            "Stützenplan im Bereich Bewehrung als JSON exportieren.",
        )?;
        let wert = doc
            .as_object_mut()
            .and_then(|d| d.remove("returnHash"))
            .ok_or("Prüfwert fehlt. Stützenplan im Bereich Bewehrung erneut als JSON ausgeben.")?;
        let plan = kennung(&wert)?;
        pruefen(
            plan == hash(&doc),
            "Der Stützenplan wurde nach der Ausgabe verändert. Im Bereich Bewehrung erneut exportieren.",
        )?;
        let eingang = &doc["input"];
        pruefen(
            doc["source"] == json!(&p.bezug)
                && eingang["plan"] == doc["source"]
                && eingang["modell"] == json!(p.modell),
            "Projekt, Revision, PLAN-Datei oder Modellkennung passen nicht.",
        )?;
        let liste = eingang["liste"].as_array().ok_or("Stützenliste fehlt.")?;
        let ergebnisse = doc["results"].as_array().ok_or("Ergebnisliste fehlt.")?;
        pruefen(
            (1..=128).contains(&liste.len()) && liste.len() == ergebnisse.len(),
            "Unvollständige Stützenliste.",
        )?;
        let mut ids = std::collections::BTreeSet::new();
        let mut wahl = None;
        for (x, z) in liste.iter().zip(ergebnisse) {
            let id = x["daten"]["id"]
                .as_str()
                .filter(|x| klar(x))
                .ok_or("Stützenkennung fehlt.")?;
            pruefen(
                ids.insert(id.trim()),
                "Mehrfache Stützenkennung im Bewehrungsplan.",
            )?;
            if id == t.id {
                wahl = Some((x, z))
            }
        }
        let (x, z) = wahl.ok_or_else(|| format!("{} fehlt im Stützenplan.", t.id))?;
        let korb = kennung(&x["stand"])?;
        pruefen(
            z["stand"] == korb
                && z["fehler"].as_array().is_some_and(Vec::is_empty)
                && x["pruefung"].as_str().is_some_and(klar),
            "Korb und Ausgabe müssen fehlerfrei, bestätigt und aktuell sein.",
        )?;
        let offen = z["offen"]
            .as_array()
            .ok_or("Angaben zu offenen Prüfungen fehlen.")?
            .len();
        let r = &x["referenz"];
        let b = &p.bezug;
        let snap = crate::planauftrag::snapshot(&b.projekt_id, modell, &b.revision, &b.digest);
        pruefen(
            r["run"] == run
                && r["modell"] == modell
                && r["snapshot"] == snap
                && r["daten"]["id"] == t.id,
            "Die Bemessung stammt nicht aus demselben STRUCT-Lauf für dieses PLAN-Modell.",
        )?;
        kennung(&r["stand"])?;
        kennung(&r["datei"])?;
        let [a, e] = t.punkte.ok_or("Stützenachse fehlt.")?;
        let achse = [in_mm(a)?, in_mm(e)?];
        let versatz = in_mm(t.versatz.unwrap_or_default())?;
        let mut quelle = json!({"members":[{"memberId":t.id}]});
        crate::planpunkt::ergaenzen(&mut quelle, p, std::slice::from_ref(t), run)?;
        pruefen(
            achse[0][..2] == achse[1][..2]
                && achse[0][2] < achse[1][2]
                && r["achse"] == json!(achse)
                && r["versatz"] == json!(versatz)
                && gleich(&r["basis"], &json!(stabschnitt::achsen([0., 0., 1.])))
                && r["anker"] == quelle["members"][0]["planAnchor"],
            "Achse, Versatz, Orientierung oder PLAN-Punkt weicht ab.",
        )?;
        let ursprung = &r["daten"];
        pruefen(
            ursprung["modell"] == json!(v)
                && ursprung["b"].as_f64().is_some_and(|b| nahe(b, 1000. * t.b))
                && ursprung["h"].as_f64().is_some_and(|h| nahe(h, 1000. * t.h))
                && ursprung["l"]
                    .as_f64()
                    .is_some_and(|x| nahe(x, 1000. * (e[2] - a[2]))),
            "Die Ausgangsbemessung oder der Querschnitt wurde inzwischen geändert.",
        )?;
        let mut geaendert = x["daten"].clone();
        let vorgeschlagen = geaendert["modell"]["korb"].clone();
        pruefen(
            geaendert["modell"].is_object() && vorgeschlagen.is_object(),
            "Korbdaten fehlen.",
        )?;
        geaendert["modell"]["korb"] = ursprung["modell"]["korb"].clone();
        pruefen(geaendert==*ursprung,"Nur den Bewehrungskorb im Bereich Bewehrung ändern. Lasten und Bemessungsvorgaben gehören zum STRUCT-Lauf.")?;
        let mut k: Korb = serde_json::from_value(vorgeschlagen.clone())
            .map_err(|e| format!("Korbdaten prüfen. {e}"))?;
        pruefen(
            vorgeschlagen == json!(&k) && k.innen == v.korb.innen,
            "Abweichende Ausgangslage des Korbs.",
        )?;
        let detail = &x["detail"];
        pruefen(
            detail["schloss"].as_f64() == Some(0.)
                && ["oben", "unten"]
                    .iter()
                    .all(|&ort| detail[ort]["art"] == "Gerade Verankerung"),
            "Schlossstäbe und Stöße brauchen einen gesonderten Nachweis der betroffenen Bereiche.",
        )?;
        let innen = detail["innen"]
            .as_f64()
            .filter(|v| legal(*v, 0., 300.))
            .ok_or("Einrückung in mm prüfen.")?;
        k.innen = (innen > 0.).then_some(innen);
        pruefen(
            k != v.korb,
            "Die verlegte Bewehrung entspricht bereits der Bemessung.",
        )?;
        let alt = rechnen(v, t, run, s, fem)?;
        pruefen(
            gleich(&json!(&alt), &r["ergebnis"]),
            "Ursprüngliche Stützenergebnisse weichen vom erneuten STRUCT-Lauf ab.",
        )?;
        self.lasten(&ursprung["faelle"], &alt, m, l)?;
        let mut eingabe = v.clone();
        eingabe.korb = k;
        eingabe.bestaetigt.clear();
        let ziel = eingabe.schluessel(run, &t.id);
        let neu = berechnen(&eingabe, t, s, fem, ziel.clone())?;
        pruefen(!neu.faelle.is_empty()&&neu.faelle.len()==alt.faelle.len()&&neu.faelle.iter().zip(&alt.faelle).all(|(x,y)|x.fall==y.fall),
            "Der geänderte Korb kann nicht in allen bisherigen STR-Kombinationen nachgerechnet werden.")?;
        let beleg = Beleg {
            plan: plan.into(),
            korb: korb.into(),
            ursprung: v.bestaetigt.clone(),
            ziel,
        };
        Ok(Vergleich {
            eingabe,
            beleg,
            alt,
            neu,
            offen,
        })
    }
}

#[derive(Default)]
pub(super) struct Dialog {
    intern: bool,
    pfad: String,
    vorschau: Option<Vergleich>,
    meldung: Option<R<String>>,
}
impl Vergleich {
    fn uebernehmen(self, id: &str, v: &mut Eingabe, belege: &mut Belege) {
        *v = self.eingabe;
        belege.insert(id.to_owned(), self.beleg);
    }
    fn anzeigen(&self, ui: &mut Ui, v: &Eingabe) {
        ui.strong("Vorschau · neue Rechnung ohne Bestätigung");
        ui.label(format!("Bisher · {}", v.korb.beschreibung()));
        ui.label(format!("Verlegt · {}", self.eingabe.korb.beschreibung()));
        let ga = &self.alt.geometrie;
        let gn = &self.neu.geometrie;
        ui.label(format!(
            "{} → {} Stäbe · As {} → {} mm² · Lichtmaß {} → {} mm",
            ga.staebe_ab_ecke_mm.len(),
            gn.staebe_ab_ecke_mm.len(),
            deutsch(ga.stahl_mm2),
            deutsch(gn.stahl_mm2),
            deutsch(ga.min_licht_mm),
            deutsch(gn.min_licht_mm)
        ));
        for (a, n) in self.alt.faelle.iter().zip(&self.neu.faelle) {
            ui.separator();
            ui.strong(format!("{} · NEd {} kN", n.fall, deutsch(n.n_ed_kn)));
            for (name, alt, neu) in [("y", &a.y, &n.y), ("z", &a.z, &n.z)] {
                ui.label(format!(
                    "{name} · d {} → {} mm · MRd {} → {} kNm",
                    deutsch(alt.d_mm),
                    deutsch(neu.d_mm),
                    deutsch(alt.m_rd_knm),
                    deutsch(neu.m_rd_knm)
                ));
            }
            ui.label(format!(
                "N–My–Mz · obere Grenze {} → {} · {}",
                deutsch(a.obere_grenze),
                deutsch(n.obere_grenze),
                n.status
            ));
        }
        for h in &self.neu.offen {
            ui.colored_label(ui.visuals().warn_fg_color, h);
        }
        ui.small(format!("{} offene Hinweise im Bewehrungsplan. Bügelschluss, Verankerung und Querkräfte gesondert prüfen.",self.offen));
        ui.collapsing("Prüfwerte", |ui| {
            ui.label(format!("Stützenplan · {}", self.beleg.plan));
            ui.label(format!("Korb · {}", self.beleg.korb));
        });
    }
}
impl Dialog {
    pub(super) fn anzeigen(
        &mut self,
        ui: &mut Ui,
        v: &mut Eingabe,
        belege: &mut Belege,
        intern: Option<&crate::module::Eisen>,
        k: Kontext<'_>,
    ) -> bool {
        let id = &k.t.id;
        let mut geaendert = false;
        if let Some(b) = belege.get(id).filter(|b| b.ziel == v.schluessel(k.run, id)) {
            ui.small(format!(
                "Korb aus der Bewehrungsplanung · {}. Die Detailprüfung erfolgt im Bereich Bewehrung.",
                b.korb
            ));
        } else {
            belege.remove(id);
        }
        if self.vorschau.as_ref().is_some_and(|a| {
            a.beleg.ursprung != v.schluessel(k.run, id)
                || k.fem.is_none()
                || v.bestaetigt != a.beleg.ursprung
        }) {
            self.vorschau = None;
            self.meldung = Some(Err(
                "Bemessung gewechselt oder geändert. Den Korb erneut vergleichen.".into(),
            ));
        }
        let aus_akte = || -> R<Value> {
            let b = intern.ok_or("Bewehrungsentwurf fehlt.")?;
            if !b.aktuell(k.s, k.p, bewehrung::Bereich::Stuetzen) {
                return Err("Stützenkorb mit dem aktuellen Lauf abgleichen.".into());
            }
            b.daten.korbplan(&b.plan(k.p)?)
        };
        egui::CollapsingHeader::new("Stützenkorb aus der Bewehrungsplanung").id_salt(("korbwechsel",id)).show(ui,|ui|{
            ui.label("Die verlegten Lagen werden mit denselben Schnittgrößen aus dem bestätigten Lauf verglichen.");
            if ui.add_enabled(intern.is_some(),egui::Button::new("Korb aus diesem Projekt vergleichen")).clicked(){
                self.intern=true;
                match aus_akte().and_then(|d|k.vergleichen(v,d)){
                    Ok(a)=>{self.vorschau=Some(a);self.meldung=None;}
                    Err(e)=>{self.vorschau=None;self.meldung=Some(Err(e));}
                }
            }
            ui.small("Oder einen bisherigen Stützenplan als JSON wählen.");
            #[cfg(windows)]
            if ui.button("Stützenplan auswählen").clicked(){
                if let Some(datei)=rfd::FileDialog::new().add_filter("Stützenplan", &["json"]).pick_file(){
                    self.pfad=datei.display().to_string();
                    self.vorschau=None;
                    self.meldung=None;
                }
            }
            if ui.add(egui::TextEdit::singleline(&mut self.pfad).desired_width(f32::INFINITY).hint_text("Stützenplan.json")).changed(){
                self.vorschau=None;
                self.meldung=None;
            }
            if ui.button("Stablage und Tragfähigkeit vergleichen").clicked(){
                self.intern=false;
                match laden(&self.pfad).and_then(|d|k.vergleichen(v,d)){
                    Ok(a)=>{self.vorschau=Some(a);self.meldung=None;}
                    Err(e)=>{self.vorschau=None;self.meldung=Some(Err(e));}
                }
            }
            if let Some(a)=&self.vorschau{
                a.anzeigen(ui,v);
                let mut anwenden=false;
                let mut abbrechen=false;
                ui.horizontal_wrapped(|ui|{
                    anwenden=ui.button("Korb in die Bemessung übernehmen").clicked();
                    abbrechen=ui.button("Abbrechen").clicked();
                });
                if anwenden{
                    let vergleich=&a.beleg;
                    let neu=if self.intern{aus_akte()}else{laden(&self.pfad)};
                    self.meldung=Some(neu.and_then(|d|k.vergleichen(v,d)).and_then(|neu|{
                        pruefen(*vergleich==neu.beleg,"Der Plan oder Entwurf hat sich seit der Vorschau geändert. Erneut vergleichen.")?;
                        neu.uebernehmen(id,v,belege);
                        geaendert=true;
                        Ok("Korb übernommen. Annahmen prüfen und erneut bestätigen. Anschließend die Bewehrung mit der aktualisierten Bemessung abgleichen.".into())
                    }));
                    self.vorschau=None;
                }else if abbrechen{
                    self.vorschau=None;
                    self.meldung=None;
                }
            }
            match &self.meldung{
                Some(Ok(text))=>{ui.label(text);}
                Some(Err(fehler))=>{ui.colored_label(ui.visuals().error_fg_color,fehler);}
                _=>{}
            }
        });
        geaendert
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{arbeit, entwurf};
    use std::{fs, io::Write, sync::atomic::AtomicBool};
    #[test]
    fn alte_und_eingerueckte_lage() {
        let mut k = Korb {
            c: 35.,
            d: 20.,
            buegel: 8.,
            ..Default::default()
        };
        assert!(json!(&k).get("innen").is_none());
        assert_eq!(k.rand(), 53.);
        for falsch in [
            json!(null),
            json!(-1),
            json!(0.),
            json!(300.001),
            json!("5"),
        ] {
            let mut j = json!(&k);
            j["innen"] = falsch;
            assert!(serde_json::from_value::<Korb>(j).is_err());
        }
        k.innen = Some(1.7573593128807152);
        assert!(nahe(k.rand(), 54.757359312880715));
        assert_eq!(serde_json::from_value::<Korb>(json!(&k)).unwrap(), k);
    }
    #[test]
    fn ruecklauf_aus_rebar() {
        let Some(root) = std::env::var_os("STRUCT_KORB_ABGLEICH") else {
            return;
        };
        let root = Path::new(&root);
        assert!(root.is_absolute());
        for form in ["", "Linie", "Kreis"] {
            for land in ["DE", "AT"] {
                let d = root.join(form).join(land);
                let p = Plan::oeffnen(&d.join("Stuetze.kplan"), &AtomicBool::new(false)).unwrap();
                let mut stand = entwurf::lesen(&d.join("Tragwerk.json"), &p).unwrap();
                let s = &stand.system;
                let id = "S1";
                let v = &stand.stuetzen[id];
                let t = s.teile.iter().find(|t| t.id == id).unwrap();
                let m = s.netz(&p).unwrap();
                let l = crate::fem::rechnen(&m, false).unwrap();
                let k = Kontext {
                    p: &p,
                    modell: p.modell.as_deref(),
                    t,
                    s,
                    run: &s.bestaetigt,
                    fem: Some((&m, &l)),
                };
                let doc = laden(d.join("REBAR").join("Rueckgabe.json").to_str().unwrap()).unwrap();
                let a = k
                    .vergleichen(v, doc.clone())
                    .unwrap_or_else(|e| panic!("{form} {land} · {e}"));
                assert_eq!(a.eingabe.korb.s, 125.);
                assert_eq!(a.eingabe.korb.innen, Some(1.7573593128807152));
                assert!(a.eingabe.bestaetigt.is_empty());
                assert_eq!(a.neu.geometrie.staebe_ab_ecke_mm.len(), 8);
                assert!(nahe(
                    a.neu.geometrie.staebe_ab_ecke_mm[0].y,
                    54.757359312880715
                ));
                assert!(nahe(
                    a.neu.geometrie.staebe_ab_ecke_mm[0].z,
                    54.757359312880715
                ));
                for (u, n) in a.alt.faelle.iter().zip(&a.neu.faelle) {
                    assert_eq!(u.n_ed_kn, n.n_ed_kn);
                    assert!(n.y.d_mm < u.y.d_mm && n.z.d_mm < u.z.d_mm);
                    assert!(n.y.m_rd_knm < u.y.m_rd_knm && n.z.m_rd_knm < u.z.m_rd_knm);
                }
                let mut kaputt = doc.clone();
                kaputt["input"]["liste"][0]["detail"]["innen"] = json!(7.);
                assert!(k.vergleichen(v, kaputt).is_err());
                if form.is_empty() && land == "DE" {
                    for (zeiger, wert) in [
                        ("/input/liste/0/referenz/run", json!("fremder Lauf")),
                        ("/input/liste/0/referenz/achse/0/0", json!(9155)),
                        ("/input/liste/0/detail/schloss", json!(8.)),
                        (
                            "/input/liste/0/detail/oben/art",
                            json!("Übergreifung am Anschluss"),
                        ),
                        ("/input/liste/0/daten/modell/fck", json!(60.)),
                        ("/input/liste/0/daten/modell/korb/d", json!(0.)),
                        ("/results/0/fehler", json!(["Deckung"])),
                        (
                            "/input/liste/0/referenz/ergebnis/faelle/0/n_ed_kn",
                            json!(42.),
                        ),
                    ] {
                        let mut q = doc.clone();
                        *q.pointer_mut(zeiger).unwrap() = wert;
                        q.as_object_mut().unwrap().remove("returnHash");
                        q["returnHash"] = json!(hash(&q));
                        assert!(k.vergleichen(v, q).is_err(), "{zeiger}");
                    }
                }
                let ziel = a.beleg.ziel.clone();
                let rechnerisch = json!(&a.neu);
                let neu = stand.stuetzen.get_mut(id).unwrap();
                a.uebernehmen(id, neu, &mut stand.ruecklaeufe);
                assert!(rechnen(neu, t, k.run, s, k.fem).is_err());
                // Ausschließlich der synthetische Test bestätigt die neue Bemessung.
                neu.bestaetigt = neu.schluessel(k.run, id);
                assert_eq!(neu.bestaetigt, ziel);
                assert!(k.vergleichen(neu, doc).is_err());
                let ordner = d.join("Abgleich");
                fs::create_dir_all(&ordner).unwrap();
                let file = ordner.join("Tragwerk.json");
                if !file.exists() {
                    entwurf::speichern(&file, &p, &stand).unwrap()
                }
                let gelesen = entwurf::lesen(&file, &p).unwrap();
                assert_eq!(gelesen, stand);
                let bericht = arbeit::erneut(&p, &gelesen).unwrap();
                let member = &bericht["columnDesign"]["members"][0];
                assert_eq!(member["rebarReturn"]["ziel"], ziel);
                assert_eq!(member["input"]["bestaetigt"], ziel);
                assert!(gleich(&member["result"], &rechnerisch));
                assert_eq!(bericht["columnDesign"]["designApproved"], false);
                // Frühere Vergleichsdateien ohne Zusatzrechnung bleiben lesbar.
                let pfad = ordner.join("Bericht.json");
                if pfad.exists() {
                    let alt: Value = serde_json::from_slice(&fs::read(&pfad).unwrap()).unwrap();
                    let mut neu = bericht["columnDesign"].clone();
                    if alt["columnDesign"]["members"][0]
                        .get("biaxialSection")
                        .is_none()
                    {
                        neu["members"][0]
                            .as_object_mut()
                            .unwrap()
                            .remove("biaxialSection");
                    }
                    assert!(gleich(&alt["columnDesign"], &neu));
                } else {
                    let mut out = fs::OpenOptions::new()
                        .create_new(true)
                        .write(true)
                        .open(pfad)
                        .unwrap();
                    out.write_all(&serde_json::to_vec_pretty(&bericht).unwrap())
                        .unwrap();
                }
            }
        }
    }
}
