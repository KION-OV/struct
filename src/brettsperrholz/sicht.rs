//! Bearbeitung des Aufbaus, der Einwirkungsklassen und der Fachbestätigung.
use super::*;
use eframe::egui::{self, DragValue, Ui};

fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(x).speed(schritt).max_decimals(6));
    });
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(x)
            .char_limit(950)
            .desired_width(ui.available_width()),
    );
}
fn wahl<T: Copy + PartialEq>(ui: &mut Ui, name: &str, x: &mut T, werte: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        let t = werte
            .iter()
            .find(|(k, _)| x == k)
            .map_or("Offen", |(_, v)| *v);
        egui::ComboBox::from_id_salt(ui.next_auto_id())
            .selected_text(t)
            .show_ui(ui, |ui| {
                for &(k, v) in werte {
                    ui.selectable_value(x, k, v);
                }
            });
    });
}
fn regeln(ui: &mut Ui, s: &System, v: &mut Eingabe) {
    let Some(n) = &s.norm else {
        ui.colored_label(ui.visuals().warn_fg_color,"Im Gesamtmodell Einwirkungen und Land klassifizieren. Die mechanischen Plattenwerte lassen sich schon eingeben.");
        return;
    };
    if n.country != v.land || n.region != v.region || n.probe != v.probe {
        if ui
            .button("Land und Region aktualisieren und nationale Angaben zurücksetzen")
            .clicked()
        {
            let mut neu = Eingabe::neu(s);
            neu.platten = std::mem::take(&mut v.platten);
            for p in neu.platten.values_mut() {
                p.stand.clear();
                p.at = (neu.land == "AT").then(National::default);
                p.gzg = Grenzen::default();
                p.detail.clear();
            }
            *v = neu;
        }
        return;
    }
    ui.label(format!("{} · {} · {}", v.land, v.region, v.norm));
    if v.probe {
        ui.colored_label(
            ui.visuals().warn_fg_color,
            "Synthetische Prüfannahmen ohne Projektgeltung",
        );
    }
    ui.collapsing("Geltung und Dauer der Grundlasten", |ui| {
        text(
            ui,
            "Bauaufsichtliche Geltung, Normausgabe und Verwendung der ETA",
            &mut v.geltung,
        );
        if ui
            .button("Lastliste mit dem Gesamtmodell abgleichen")
            .clicked()
        {
            let mut neu = Eingabe::neu(s);
            for (k, z) in &mut neu.dauer {
                if let Some(alt) = v.dauer.get(k) {
                    if (alt.klasse == Dauer::Staendig) == (z.klasse == Dauer::Staendig) {
                        *z = alt.clone();
                    }
                }
            }
            v.dauer = neu.dauer;
        }
        for (k, last) in &mut v.dauer {
            ui.push_id(k, |ui| {
                ui.strong(k);
                if let Some(a) = n.aktionen.get(k) {
                    ui.small(format!("{} · {}", a.kategorie, a.quelle));
                }
                let mut optionen = vec![
                    (Dauer::Offen, "Offen"),
                    (Dauer::Staendig, "Ständig"),
                    (Dauer::Lang, "Lang"),
                    (Dauer::Mittel, "Mittel"),
                    (Dauer::Kurz, "Kurz"),
                ];
                if v.land == "DE" {
                    optionen.push((Dauer::Wind, "Wind · Mittel kurz / sehr kurz"));
                }
                optionen.push((Dauer::SehrKurz, "Sehr kurz"));
                wahl(ui, "Dauer", &mut last.klasse, &optionen);
                text(ui, "Abschnitt und Zuordnung", &mut last.beleg);
            });
        }
    });
}
fn schichten(ui: &mut Ui, a: &mut Aufbau) {
    ui.strong("Schichtaufbau");
    ui.horizontal_wrapped(|ui| {
        egui::ComboBox::from_id_salt("clt-dl")
            .selected_text(
                a.katalog()
                    .map_or_else(|| "Eigener Aufbau".into(), |(id, _)| laminat::typname(id)),
            )
            .show_ui(ui, |ui| {
                for &(slug, folge, _) in laminat::TYPEN {
                    let name = format!("{} · {:?}", laminat::typname(slug), folge);
                    if ui
                        .selectable_label(a.katalog().is_some_and(|(x, _)| x == slug), name)
                        .clicked()
                    {
                        a.typ(slug);
                    }
                }
            });
        if ui.button("Brettlage hinzufügen").clicked() && a.lagen.len() < 18 {
            let quer = a.lagen.last().is_some_and(|q| !q.quer);
            a.lagen.push(Lage {
                dicke_mm: 20.,
                quer,
            });
        }
        if ui.button("Von −z nach +z spiegeln").clicked() {
            let n = a.lagen.len();
            for i in 0..n / 2 {
                a.lagen[n - i - 1] = a.lagen[i];
            }
        }
    });
    wahl(
        ui,
        "Leistungserklärung",
        &mut a.werk_w,
        &[
            (false, "K · 2026 · bis 2,98 m"),
            (true, "W · 2026 · bis 3,50 m"),
        ],
    );
    wahl(
        ui,
        "Format",
        &mut a.querformat,
        &[(false, "DL · lange Seite x"), (true, "DQ · lange Seite y")],
    );
    zahl(
        ui,
        "Winkel von FEM-x zur Decklage um +z in Grad",
        &mut a.winkel_grad,
        0.5,
    );
    text(
        ui,
        "Produkt, Werk, Liefernachweis, Bretter und Klebefugen",
        &mut a.produktbeleg,
    );
    let mut aktion = None;
    for (i, l) in a.lagen.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(format!("{}", i + 1));
                ui.add(DragValue::new(&mut l.dicke_mm).speed(0.5).suffix(" mm"));
                ui.selectable_value(&mut l.quer, false, "x");
                ui.selectable_value(&mut l.quer, true, "y");
                if i > 0 && ui.small_button("↑").clicked() {
                    aktion = Some((i, true));
                }
                if ui.small_button("Entfernen").clicked() {
                    aktion = Some((i, false));
                }
            });
        });
    }
    if let Some((i, hoch)) = aktion {
        if hoch {
            a.lagen.swap(i - 1, i);
        } else {
            a.lagen.remove(i);
        }
    }
    bild::querschnitt(ui, a);
    ui.small("x folgt der Decklage. Die erste Lage liegt bei −z. Die Schalenachsen ergeben sich aus dem Außenrand.");
    wahl(
        ui,
        "Schubansatz",
        &mut a.schub,
        &[
            (Modell::Katalog, "KLHdesigner · GA und GA2"),
            (Modell::Eta60, "ETA · global 60 MPa"),
            (Modell::Belegt, "Belegte Werte"),
        ],
    );
    if a.schub != Modell::Katalog {
        if a.schub == Modell::Belegt {
            zahl(ui, "Korrigiertes GA x in kN/m", &mut a.schub_kn_m[0], 10.);
            zahl(ui, "Korrigiertes GA y in kN/m", &mut a.schub_kn_m[1], 10.);
        }
        zahl(ui, "GA2 Scheibenschub in kN/m", &mut a.schub_kn_m[2], 10.);
        text(ui, "Beleg für den genauen Schichtaufbau", &mut a.schubbeleg);
    }
    zahl(
        ui,
        "Anteil der Volldrillsteifigkeit bis 0,50",
        &mut a.drillanteil,
        0.005,
    );
    ui.small("Technische Drillkrümmung. ETA Anhang 4, 2.1.6 begrenzt die Drillsteifigkeit auf 50 %. Positive Steifigkeit für den FEM-Lauf erforderlich.");
}
fn steifigkeit(ui: &mut Ui, q: &Schnitt) {
    ui.strong(format!(
        "{} Lagen · {:.1} mm · {} Kreuzfugen",
        q.lagen.len(),
        q.hoehe_mm,
        q.kreuzfugen
    ));
    ui.collapsing("Nettoquerschnitt und Steifigkeiten je Meter", |ui| {
        let k = &q.kennwerte_je_m;
        for j in 0..2 {
            ui.strong(format!(
                "Richtung {} · {} tragende Lagen",
                ["x", "y"][j],
                q.n[j]
            ));
            ui.label(format!(
                "h_eff {:.2} mm · A {:.2} cm² · I {:.2} cm⁴ · W {:.2} cm³",
                q.h_eff_mm[j],
                q.a_mm[j] * 10.,
                q.i_mm3[j] * 0.1,
                q.w_mm2[j]
            ));
            ui.label(format!(
                "EA {:.0} kN · EI {:.2} kNm² · GA {:.0} kN",
                k.ea_kn[j], k.ei_kn_m2[j], k.ga_kn[j]
            ));
            ui.label(format!(
                "M_Rk {:.2} kNm · V_Rk Rollschub {} · V_Rk Lamelle {:.2} kN",
                k.m_rk_knm[j],
                k.v_roll_rk_kn[j].map_or_else(|| "entfällt".into(), |x| format!("{x:.2} kN")),
                k.v_lamelle_rk_kn[j]
            ));
        }
        ui.label(format!(
            "D66 {:.3} kNm² · GA2 {:.0} kN",
            k.d66_kn_m2, k.ga2_kn
        ));
        ui.small("Charakteristische Querschnittswerte vor ksys, kv, kmod und γM.");
        if q.modellquelle.starts_with("https://www.klhdesigner.at/") {
            ui.hyperlink_to("Datenblatt zum Plattentyp", &q.modellquelle);
        } else {
            ui.small(&q.modellquelle);
        }
        ui.collapsing("Lokale 8 × 8-Matrix in kN und m", |ui| {
            egui::ScrollArea::horizontal()
                .id_salt("clt-matrix")
                .show(ui, |ui| {
                    for zeile in &q.matrix {
                        ui.monospace(
                            zeile
                                .iter()
                                .map(|x| format!("{x:>12.3}"))
                                .collect::<Vec<_>>()
                                .join(" "),
                        );
                    }
                });
        });
    });
}
fn bemessung(ui: &mut Ui, p: &mut Platte, de: bool) {
    ui.strong("Bemessungsgrundlage");
    text(ui, "Plattenbezeichnung", &mut p.name);
    wahl(
        ui,
        "Trockener Einbau",
        &mut p.nk,
        &[
            (0, "Offen"),
            (1, "Nutzungsklasse 1"),
            (2, "Nutzungsklasse 2"),
        ],
    );
    if de {
        if let Ok(a) = p.national(true) {
            ui.small(format!(
                "γM {:.2} · kmod {:?} · kdef {:.2} · {}",
                a.gamma_m, a.kmod, a.kdef, a.quelle
            ));
        }
    } else if let Some(a) = &mut p.at {
        ui.collapsing("Österreichische Projektwerte", |ui| {
            ui.label(AT);
            text(
                ui,
                "Quelle und Abschnitte zu BSP, γM, kmod und kdef",
                &mut a.quelle,
            );
            zahl(ui, "γM", &mut a.gamma_m, 0.01);
            for (name, k) in ["ständig", "lang", "mittel", "kurz", "sehr kurz"]
                .into_iter()
                .zip(&mut a.kmod)
            {
                zahl(ui, &format!("kmod {name}"), k, 0.01);
            }
            zahl(ui, "kdef", &mut a.kdef, 0.01);
            ui.checkbox(
                &mut a.eta_anwendbar,
                "Anwendbarkeit der ETA in dieser Bemessungssituation geprüft",
            );
        });
    }
    text(ui, "Eigengewicht, Wichte und weitere Massen", &mut p.masse);
    ui.collapsing("Auflager und Tragfähigkeit",|ui|{
        ui.small("Wirksame Breite senkrecht zur Kraftrichtung. Bei 0 bis 200 mm gilt ksys = 0,90. Darüber wird keine Erhöhung über 1,00 angesetzt.");
        for j in 0..2{
            let name=["x","y"][j];
            zahl(ui,&format!("Mitwirkende Breite für {name} in mm"),&mut p.breite_mm[j],2.);
            zahl(ui,&format!("Reduktion kv für {name} bis 1,00"),&mut p.kv[j],0.01);
        }
        text(ui,"Belege für Auflager, Breiten, kv und lokale Einleitungen",&mut p.detail);
        ui.small("Freie Ränder, Ausklinkungen und Punktlager erfordern örtliche Nachweise gemäß ETA 3.12 bis 3.13.");
    });
    ui.collapsing("Gebrauchstauglichkeit und Feldteilung",|ui|{
        text(ui,"Beleg für Verformungsgrenzen und maßgebende Kombination",&mut p.gzg.quelle);
        wahl(ui,"Netto ohne Überhöhung",&mut p.gzg.netto,&[(Netto::Offen,"Offen"),(Netto::Quasi,"Quasi-ständig"),(Netto::Charakteristisch,"Charakteristisch")]);
        if de&&ui.button("Grenzen analog DIN-NA Tabelle NA.13, Zeile 1 einsetzen").clicked(){
            p.gzg.l_durch_n=[[300.,200.,300.];2];
            p.gzg.netto=Netto::Quasi;
        }
        ui.small("Die Auswahl für beidseitig gelagerte Biegestäbe ist projektbezogen auf die Platte zu übertragen. L/n als Nenner eingeben.");
        for j in 0..2{
            ui.push_id(j,|ui|{
                ui.strong(format!("Richtung {}",["x","y"][j]));
                for (i,k)in ["Anfang","Ende","Netto"].into_iter().enumerate(){zahl(ui,&format!("{k} · n"),&mut p.gzg.l_durch_n[j][i],1.);}
                ui.small("Zwischenlinien liegen innerhalb der Platte auf durchgehenden Knotenreihen. Abstände ab kleinstem x bzw. y in m.");
                let linien=&mut p.gzg.zwischenauflager_m[j];
                let mut weg=None;
                for(i,z)in linien.iter_mut().enumerate(){
                    ui.horizontal_wrapped(|ui|{
                        ui.add(DragValue::new(z).speed(0.01).suffix(" m"));
                        if ui.small_button("Entfernen").clicked(){weg=Some(i);}
                    });
                }
                if let Some(i)=weg{linien.remove(i);}
                if ui.button("Zwischenlinie hinzufügen").clicked(){linien.push(0.);}
            });
        }
    });
}
fn f(v: &Value) -> f64 {
    v.as_f64().unwrap_or_default()
}
fn ben(v: &Value) -> &str {
    v.as_str().unwrap_or("–")
}
fn ort(ui: &mut Ui, u: &Value) {
    let pt = &u["xy_m"];
    ui.small(format!(
        "Element {} · Knoten {} · x {:.3} m · y {:.3} m",
        u["element"].as_u64().unwrap_or(0) + 1,
        u["knoten"],
        f(&pt[0]),
        f(&pt[1])
    ));
    let q = &u["schnitt"];
    ui.monospace(format!(
        "N  {:.3} / {:.3} / {:.3} kN/m",
        f(&q[0]),
        f(&q[1]),
        f(&q[2])
    ));
    ui.monospace(format!(
        "M  {:.3} / {:.3} / {:.3} kNm/m",
        f(&q[3]),
        f(&q[4]),
        f(&q[5])
    ));
    ui.monospace(format!("Q  {:.3} / {:.3} kN/m", f(&q[6]), f(&q[7])));
}
fn ergebnis_uls(ui: &mut Ui, r: &Value) {
    ui.strong(format!("{} · η {:.3}", ben(&r["massgebend"]), f(&r["eta"])));
    ui.label(format!(
        "Dauer {} · kmod {:.3} · γM {:.3}",
        ben(&r["kled"]),
        f(&r["kmod"]),
        f(&r["gamma_m"])
    ));
    for j in 0..2 {
        let d = &r["richtungen"][j];
        ui.push_id(j, |ui| {
            ui.collapsing(
                format!(
                    "Richtung {} · {} · η {:.3}",
                    ["x", "y"][j],
                    ben(&d["massgebend"]),
                    f(&d["eta"])
                ),
                |ui| {
                    ui.label(format!(
                        "ksys Platte {:.2} · Scheibe {:.2}",
                        f(&d["ksys_platte"]),
                        f(&d["ksys_scheibe"])
                    ));
                    ui.small(
                        "Spannungen in N/mm². Richtungsprobe in kN/m. Interaktion dimensionslos.",
                    );
                    for (k, name) in [
                        ("zug", "Zug"),
                        ("druck", "Druck"),
                        ("biegung", "Biegung"),
                        ("laengs_interaktion", "N und M"),
                        ("lamellenschub", "Lamellenschub"),
                        ("rollschub", "Rollschub"),
                        (
                            "scheibenschub_richtungsprobe",
                            "Scheibenschub · Richtungsprobe",
                        ),
                    ] {
                        let z = &d[k];
                        if z.is_null() {
                            ui.label(format!("{name} entfällt"));
                            continue;
                        }
                        ui.collapsing(format!("{name} · η {:.3}", f(&z["eta"])), |ui| {
                            ui.label(format!(
                                "Ist {:.5} · Grenze {:.5}",
                                f(&z["wert"]),
                                f(&z["grenze"])
                            ));
                            if z["lage"] != 0 {
                                ui.small(format!("Lage {} · z {:.2} mm", z["lage"], f(&z["z_mm"])));
                            }
                            ort(ui, &z["ort"]);
                        });
                    }
                    ui.strong("Spannungen am maßgebenden Ort");
                    ort(ui, &d["bestimmend"]);
                    if let Some(rows) = d["lagen_am_lesepunkt"].as_array() {
                        for z in rows {
                            let u = &z["sigma_gesamt"];
                            let sigma = if u.is_array() {
                                format!("σ {:.3} bis {:.3}", f(&u[0]), f(&u[1]))
                            } else {
                                "Querlage".into()
                            };
                            ui.label(format!(
                                "Lage {} · {sigma} · {} {:.4}",
                                z["lage"],
                                ben(&z["schubart"]),
                                f(&z["tau_v"])
                            ));
                        }
                    }
                },
            );
        });
    }
    let h = &r["schubfluss_n_mm"];
    ui.collapsing(
        format!("Schubfluss je Kreuzfuge · η {:.3}", f(&h["eta"])),
        |ui| {
            ui.label(format!(
                "{:.3} / {:.3} N/mm",
                f(&h["wert"]),
                f(&h["grenze"])
            ));
            ort(ui, &h["ort"]);
        },
    );
    ui.collapsing("Größtes Drillmoment · ETA 3.8", |ui| {
        ort(ui, &r["max_drillmoment_knm_m"])
    });
}
fn ergebnis_sls(ui: &mut Ui, r: &Value) {
    ui.strong(format!(
        "Quasi-ständig {} · kdef {:.2}",
        r["quasi"].as_str().unwrap_or("Nullfall"),
        f(&r["kdef"])
    ));
    let sp = &r["netzspitze_mm"];
    ui.label(format!(
        "Knotenspitzen in mm · Anfang {:.3} · quasi {:.3} · Ende {:.3}",
        f(&sp[0]),
        f(&sp[1]),
        f(&sp[2])
    ));
    if let Some(felder) = r["felder"].as_array() {
        for g in felder {
            let name = if g["achse"] == 0 { "x" } else { "y" };
            let w = &g["von_bis_m"];
            ui.collapsing(
                format!(
                    "{name} · {:.3} bis {:.3} m · {} Messpunkte",
                    f(&w[0]),
                    f(&w[1]),
                    g["anzahl"]
                ),
                |ui| {
                    for (i, art) in ["Anfang", "Ende", "Netto"].into_iter().enumerate() {
                        let v = &g["werte"][i];
                        ui.strong(format!(
                            "{art} · η {:.3} · {:.3} / {:.3} mm",
                            f(&v["eta"]),
                            f(&v["wert_mm"]),
                            f(&v["grenze_mm"])
                        ));
                        ui.small(format!(
                            "Knoten {} · absolut {:.3} · Sehne {:.3} · Differenz {:.3} mm",
                            v["messung"]["knoten"],
                            f(&v["knoten_mm"]),
                            f(&v["bezug_mm"]),
                            f(&v["anfang_mm"])
                        ));
                        ui.small(format!(
                            "Quasi {:.3} · Kriechen {:.3} mm",
                            f(&v["quasi_mm"]),
                            f(&v["kriechen_mm"])
                        ));
                    }
                },
            );
        }
    }
}
#[derive(Default)]
pub struct Sicht {
    id: String,
    fall: usize,
    element: Option<usize>,
    huelle: bool,
    cache: Option<(String, R<Value>)>,
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &mut System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Fem,
    ) {
        ui.heading("Brettsperrholz · EC5");
        ui.label(SCOPE);
        ui.horizontal_wrapped(|ui| {
            ui.hyperlink_to(ETA, ETA_LINK);
            ui.hyperlink_to("Leistungserklärungen", DOP_LINK);
        });
        if v.is_none() && ui.button("Plattenbemessung anlegen").clicked() {
            let mut eingabe = Eingabe::neu(s);
            for k in s.schichtplatten.keys() {
                eingabe.platten.insert(k.clone(), Platte::neu(s, k));
            }
            *v = Some(eingabe);
        }
        let Some(e) = v else {
            self.cache = None;
            return;
        };
        regeln(ui, s, e);
        let mut ids: BTreeSet<_> = s
            .teile
            .iter()
            .filter(|t| t.flaeche && t.rolle == Rolle::Tragend && t.bogen.is_none() && !t.gesperrt)
            .map(|t| t.id.clone())
            .collect();
        ids.extend(e.platten.keys().cloned());
        ids.extend(s.schichtplatten.keys().cloned());
        if !ids.contains(&self.id) {
            self.id = e
                .platten
                .keys()
                .next()
                .or_else(|| ids.first())
                .cloned()
                .unwrap_or_default();
        }
        let alt = self.id.clone();
        ui.horizontal_wrapped(|ui| {
            egui::ComboBox::from_id_salt("clt-schale")
                .selected_text(if self.id.is_empty() {
                    "Schale wählen"
                } else {
                    &self.id
                })
                .show_ui(ui, |ui| {
                    for id in ids {
                        let status = if s.schichtplatten.contains_key(&id) {
                            " · im Modell"
                        } else if e.platten.contains_key(&id) {
                            " · Entwurf"
                        } else {
                            ""
                        };
                        ui.selectable_value(&mut self.id, id.clone(), format!("{id}{status}"));
                    }
                });
            if !self.id.is_empty()
                && !e.platten.contains_key(&self.id)
                && ui.button("Schale bearbeiten").clicked()
            {
                e.platten.insert(self.id.clone(), Platte::neu(s, &self.id));
            }
        });
        if self.id != alt {
            self.cache = None;
            self.element = None;
            self.fall = 0;
        }
        let id = self.id.as_str();
        if let Some(t) = s.teile.iter().find(|t| t.id == id) {
            ui.label(format!(
                "{} · {} · h = {:.2} mm",
                t.geschoss,
                t.material,
                1000. * t.b
            ));
        }
        if s.schichtplatten.contains_key(id) {
            ui.collapsing("Zuordnung zum Gesamtmodell",|ui|{
                ui.small("Beim Entfernen werden die Materialmoduln gelöscht. Anschließend ist das System vor einem neuen Lauf zu prüfen.");
                if ui.button("Schichtplatte aus dem System lösen").clicked(){
                    s.schichtplatten.remove(id);
                    if let Some(t)=s.teile.iter_mut().find(|t|t.id==id){t.e_gpa=0.;t.nu=None;}
                    s.bestaetigt.clear();
                    self.cache=None;
                }
            });
        }
        if e.platten.is_empty()
            && s.schichtplatten.is_empty()
            && ui.button("Leere Plattenbemessung entfernen").clicked()
        {
            *v = None;
            return;
        }
        let Some(p) = e.platten.get_mut(id) else {
            ui.small("Eine ebene tragende PLAN-Schale auswählen. Die Zuordnung wird je Bauteil gespeichert.");
            return;
        };
        let de = e.land == "DE";
        ui.push_id(("clt", id), |ui| {
            egui::CollapsingHeader::new("Schichten, Orientierung und Schub")
                .default_open(s.schichtplatten.get(id) != Some(&p.aufbau))
                .show(ui, |ui| schichten(ui, &mut p.aufbau));
            match p.aufbau.schnitt() {
                Ok(q) => steifigkeit(ui, &q),
                Err(err) => {
                    ui.colored_label(ui.visuals().warn_fg_color, err);
                }
            }
        });
        let material = teil(s, id).and_then(|t| p.aufbau.abgleich(t));
        let bereit = material
            .as_ref()
            .is_ok_and(|(_, _, key)| key == &p.aufbau.geometrie)
            && s.schichtplatten.get(id) == Some(&p.aufbau)
            && s.teile
                .iter()
                .any(|t| t.id == id && t.e_gpa == 12. && t.nu == Some(0.));
        if !bereit {
            self.cache = None;
            ui.small("Die Übernahme setzt E0 auf 12 GPa und ν auf 0, aktiviert die vollständige orthotrope Matrix und verwirft den bisherigen Rechenstand.");
            match &material {
                Ok(_) => {
                    if ui
                        .button("Aufbau ins Gesamtmodell übernehmen und Rechenstand zurücksetzen")
                        .clicked()
                    {
                        if let Err(e) = p.uebernehmen(s, id) {
                            ui.colored_label(ui.visuals().error_fg_color, e);
                        }
                        return;
                    }
                }
                Err(e) => {
                    ui.colored_label(ui.visuals().warn_fg_color, e);
                }
            }
        } else {
            ui.small("Aufbau im Gesamtmodell. Änderungen an Schichten und Achsen erfordern einen neuen Systemlauf.");
        }
        ui.push_id(("clt-daten", id), |ui| bemessung(ui, p, de));
        if !s.schichtplatten.contains_key(id)
            && ui.button("Platte aus der Bemessung entfernen").clicked()
        {
            e.platten.remove(id);
            self.cache = None;
            return;
        }
        let p = &e.platten[id];
        let key = p.key(id, e, run);
        if let Err(err) = p.basis(id, e, s, run) {
            ui.colored_label(ui.visuals().warn_fg_color, err);
            self.cache = None;
            return;
        }
        let Some((m, l)) = fem else {
            ui.label("Bestätigten Gesamtlauf öffnen oder neu rechnen.");
            self.cache = None;
            return;
        };
        if !bereit {
            return;
        }
        if key != p.stand {
            self.cache = None;
            if ui
                .button("Fachangaben für diesen Rechenstand bestätigen")
                .clicked()
            {
                e.platten.get_mut(id).unwrap().stand = key;
            }
            return;
        }
        if self.cache.as_ref().is_none_or(|(k, _)| k != &key) {
            self.cache = Some((key, p.berechnen(id, e, s, run, fem)));
            self.element = None;
            self.fall = 0;
        }
        let Some((_, daten)) = &self.cache else {
            return;
        };
        let r = match daten {
            Ok(r) => r,
            Err(e) => {
                ui.colored_label(ui.visuals().error_fg_color, e);
                return;
            }
        };
        ui.separator();
        let eta = f(&r["eta"]);
        let c = if eta > 1. {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().text_color()
        };
        ui.colored_label(c, format!("η {eta:.3} · {}", ben(&r["governing"])));
        if let Some(gruende) = r["open"].as_array() {
            for g in gruende {
                ui.colored_label(ui.visuals().warn_fg_color, ben(g));
            }
        }
        let Some(rows) = r["cases"].as_array() else {
            return;
        };
        if rows.is_empty() {
            return;
        }
        self.fall = self.fall.min(rows.len() - 1);
        egui::ComboBox::from_id_salt("clt-komb")
            .selected_text(ben(&rows[self.fall]["combination"]["case"]))
            .show_ui(ui, |ui| {
                for (i, z) in rows.iter().enumerate() {
                    ui.selectable_value(&mut self.fall, i, ben(&z["combination"]["case"]));
                }
            });
        let z = &rows[self.fall];
        ui.label(format!(
            "EN 1990 · {} · {}",
            ben(&z["formel"]),
            z["combination"]["factors"]
        ));
        if z["uls"].is_object() {
            ergebnis_uls(ui, &z["uls"]);
        } else if z["sls"].is_object() {
            ergebnis_sls(ui, &z["sls"]);
        } else {
            ui.label(format!(
                "Spitzenverschiebungen x, y, z in mm · {}",
                z["peakDisplacementMm"]
            ));
        }
        if z["uls"].is_object() {
            ui.checkbox(
                &mut self.huelle,
                "Alle STR-Kombinationen in der Elementkarte",
            );
        }
        let huelle = self.huelle || !z["uls"].is_object();
        if huelle {
            ui.strong("GZT · Hüllwerte aus allen STR-Kombinationen");
        } else {
            ui.strong("GZT · Elementausnutzung dieser Kombination");
        }
        if let (Ok(t), Ok((q, _, _))) = (teil(s, id), material) {
            if let Ok(g) = netz::Feld::neu(t, &p.aufbau, &q, m) {
                let werte = if huelle {
                    &r["elementEnvelope"]
                } else {
                    &z["uls"]["element_eta"]
                };
                bild::karte(ui, &g, werte, p, &mut self.element);
                if let Some(d) = g.dreiecke.iter().find(|d| Some(d.index) == self.element) {
                    if let Some(i) = m
                        .faelle
                        .iter()
                        .position(|u| u == ben(&z["combination"]["case"]))
                    {
                        if let Ok(ecken) = g.ecken(d, m, &l.faelle[i], &q) {
                            ui.strong(format!("Element {} · gewählte Kombination", d.index + 1));
                            for (k, u) in d.knoten.into_iter().zip(ecken) {
                                let o = tragwerk::Ort {
                                    element: d.index,
                                    knoten: k,
                                    xy_m: g.knoten_m[&k],
                                    schnitt: laminat::kraefte(u, p.aufbau.winkel_grad),
                                };
                                ort(ui, &json!(o));
                            }
                        }
                    }
                }
            }
        }
        ui.small("Die Eingabebestätigung gilt nur für den bezeichneten Rechenstand. Keine Bemessungsfreigabe.");
    }
}
