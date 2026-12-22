//! Eingaben, Lagerzuordnung und Ergebnissicht im STRUCT-Bereich.
use super::*;
use eframe::egui::{self, DragValue, Ui};
fn de(v: f64) -> String {
    format!("{:.3}", if v.abs() < 0.0005 { 0. } else { v }).replace('.', ",")
}
fn text(ui: &mut Ui, name: &str, v: &mut String) {
    ui.label(name);
    ui.add(
        egui::TextEdit::singleline(v)
            .char_limit(360)
            .desired_width(ui.available_width()),
    );
}
fn zahl(ui: &mut Ui, name: &str, v: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(v).speed(schritt).max_decimals(7));
    });
}
fn auswahl<T: Copy + PartialEq>(ui: &mut Ui, name: &str, v: &mut T, optionen: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        let text = optionen
            .iter()
            .find(|(k, _)| *k == *v)
            .map_or("Offen", |(_, t)| *t);
        egui::ComboBox::from_id_salt(ui.next_auto_id())
            .selected_text(text)
            .show_ui(ui, |ui| {
                for &(k, t) in optionen {
                    ui.selectable_value(v, k, t);
                }
            });
    });
}

fn projekt(ui: &mut Ui, p: &mut Option<Projekt>, loch: Option<Form>) {
    let x = p.get_or_insert_with(Projekt::default);
    ui.strong("Projektmodell für Österreich");
    ui.label(if loch.is_some() {
        "Ft,90 = cV |Vz| + cM |My| je Rand"
    } else {
        "Ft,90 = cV |F|"
    });
    text(
        ui,
        "Grundlage mit Ausgabestand, Abschnitt und Geltung",
        &mut x.quelle,
    );
    zahl(ui, "cV", &mut x.cv, 0.001);
    if let Some(form) = loch {
        zahl(ui, "cM [1/m]", &mut x.cm_pro_m, 0.001);
        ui.small("Mindest- und Höchstmaße nach dem Projektbeleg in mm");
        zahl(ui, "Licht zum Trägerende min.", &mut x.lv_min_mm, 1.);
        zahl(ui, "Licht zwischen Öffnungen min.", &mut x.lz_min_mm, 1.);
        zahl(ui, "Abstand zur Lagerachse min.", &mut x.la_min_mm, 1.);
        zahl(ui, "Restgurt oben und unten min.", &mut x.gurt_min_mm, 1.);
        zahl(ui, "Breite max.", &mut x.a_max_mm, 1.);
        zahl(ui, "Höhe max.", &mut x.hd_max_mm, 1.);
        if form == Form::Rechteck {
            zahl(ui, "Eckradius min.", &mut x.r_min_mm, 0.5)
        }
    }
    zahl(
        ui,
        "Kleinster Bemessungswiderstand je gefährdetem Bereich [kN]",
        &mut x.rd_kn,
        0.1,
    );
    text(
        ui,
        "Herleitung für alle Lastdauern, Grenzen und Widerstand",
        &mut x.widerstandsbeleg,
    );
}
fn verstaerkung(
    ui: &mut Ui,
    b: &Basis,
    v: &mut Verstaerkung,
    p: &mut Option<Projekt>,
    loch: Option<Form>,
) {
    ui.separator();
    let mut art = v.art;
    if b.de() {
        auswahl(
            ui,
            "Querzugverstärkung",
            &mut art,
            &[
                (Art::Keine, "Keine"),
                (Art::Klebestab, "Eingeklebte Stäbe"),
                (Art::Schraube, "Vollgewindeschrauben"),
                (Art::Platte, "Aufgeklebte Platten"),
            ],
        );
    } else {
        auswahl(
            ui,
            "Querzugverstärkung",
            &mut art,
            &[(Art::Keine, "Keine"), (Art::Extern, "Projektlösung")],
        );
    }
    if v.art != art {
        *v = Verstaerkung {
            art,
            ..Default::default()
        }
    }
    if !b.de() && (loch.is_some() || v.aktiv()) {
        projekt(ui, p, loch);
    } else if p.is_some()
        && ui
            .button("Nicht verwendetes Projektmodell entfernen")
            .clicked()
    {
        *p = None
    }
    if !v.aktiv() {
        return;
    }
    text(ui, "Produkt und Ausführung", &mut v.produkt);
    text(
        ui,
        "Nachweis für Tragfähigkeit, Einbau, Abstände und Nutzungsklasse",
        &mut v.beleg,
    );
    match v.art {
        Art::Klebestab | Art::Schraube => {
            ui.label("Je Seite eine Reihe über die Trägerbreite. Stäbe mittig verteilt, Ausführung über die ganze Höhe.");
            ui.horizontal_wrapped(|ui| {
                ui.label("Stäbe je Reihe");
                ui.add(DragValue::new(&mut v.n).range(1..=512));
            });
            zahl(ui, "Außendurchmesser dr [mm]", &mut v.dr_mm, 0.1);
            if v.art == Art::Klebestab {
                let mut gerippt = v.betonstahl_dn_mm.is_some();
                if ui
                    .checkbox(&mut gerippt, "Gerippter Betonstahl nach DIN 488-1")
                    .changed()
                {
                    v.betonstahl_dn_mm = gerippt.then_some(0.);
                }
                if let Some(dn) = &mut v.betonstahl_dn_mm {
                    zahl(ui, "Nenndurchmesser des Betonstahls [mm]", dn, 0.1);
                } else {
                    ui.small("Metrischer Gewindebolzen nach DIN 976-1 · d = dr");
                }
                text(
                    ui,
                    "Beleg für gleichmäßige Beanspruchung bei maßgebender Klebfuge",
                    &mut v.gleichverteilung_beleg,
                );
            }
            zahl(ui, "Abzug je Stab im Holz [mm]", &mut v.loch_mm, 0.1);
            zahl(ui, "Achse ab Detailrand a1,c [mm]", &mut v.a1c_mm, 0.5);
            if v.n > 1 {
                zahl(ui, "Achsabstand quer a2 [mm]", &mut v.a2_mm, 0.5)
            }
            let rand = 0.5 * (b.b - v.a2_mm * v.n.saturating_sub(1) as f64);
            ui.small(format!(
                "Seitlicher Randabstand {} mm · Restbreite {} mm",
                de(rand),
                de(v.restbreite(b))
            ));
            zahl(ui, "Spannungsquerschnitt As [mm²]", &mut v.as_mm2, 0.5);
            zahl(
                ui,
                if v.art == Art::Klebestab {
                    "Bemessungswert der Streckgrenze fy,d [N/mm²]"
                } else {
                    "Stahlzugfestigkeit fd [N/mm²]"
                },
                &mut v.stahl_fd,
                0.5,
            );
            zahl(ui, "Gruppenwirksamkeit > 0 bis 1", &mut v.wirksam, 0.01);
            if v.art == Art::Schraube {
                zahl(
                    ui,
                    "Ausziehwiderstand je wirksamem mm [N/mm]",
                    &mut v.auszug_nd_mm,
                    0.5,
                );
                zahl(
                    ui,
                    "Größter Abzug von lad für unwirksames Gewinde [mm]",
                    &mut v.gewindeabzug_mm,
                    0.1,
                );
            }
        }
        Art::Platte => {
            ui.label("Beidseitig symmetrische, verklebte Platten");
            ui.small("Sperrholz, Furnierschichtholz oder Bretter nach NA.6.8.1 mit Eignungsnachweis für das Produkt und die Ausführung nach NA.11.");
            zahl(
                ui,
                if loch.is_some() {
                    "Überstand ar [mm]"
                } else {
                    "Plattenbreite lr [mm]"
                },
                &mut v.lr_mm,
                0.5,
            );
            zahl(ui, "Plattendicke tr [mm]", &mut v.tr_mm, 0.1);
            if loch.is_some() {
                zahl(
                    ui,
                    "Höhe über und unter der Öffnung h1 [mm]",
                    &mut v.h1_mm,
                    0.5,
                )
            }
            zahl(
                ui,
                "Zugfestigkeit in Kraftrichtung ft,d [N/mm²]",
                &mut v.platte_ft_d,
                0.1,
            );
        }
        Art::Extern => zahl(
            ui,
            "Erforderlicher Überstand ab Detailkante [mm]",
            &mut v.lr_mm,
            0.5,
        ),
        Art::Keine => (),
    }
    if matches!(v.art, Art::Platte | Art::Klebestab) {
        ui.small("Für alle Lastdauern und die Nutzungsklasse den kleinsten belegten Umrechnungsfaktor ansetzen.");
        zahl(
            ui,
            "Klebfuge fd / fk nach Tabelle NA.12",
            &mut v.kleber_faktor,
            0.005,
        );
        text(ui, "Klebstoffeignung und Umrechnung", &mut v.kleber_beleg);
    }
}
fn kerbe(ui: &mut Ui, b: &Basis, i: usize, k: &mut Kerbe) {
    let p = if i == 0 {
        b.auflager.first()
    } else {
        b.auflager.last()
    };
    if let Some(p) = p {
        ui.label(format!(
            "Kontakt {} · x = {} m · Druck von {} · Länge {} mm",
            p.name,
            de(p.x_mm * 0.001),
            um(p.von_unten, "unten", "oben"),
            de(p.laenge_mm)
        ));
        if p.name != k.kontakt && ui.button("Diesem Kontakt zuordnen").clicked() {
            k.kontakt = p.name.clone()
        }
    }
    ui.checkbox(
        &mut k.gegenseite,
        "Ausklinkung auf der Gegenseite des Lagers",
    );
    zahl(ui, "Resthöhe hef [mm]", &mut k.hef_mm, 1.);
    zahl(ui, "Lagerachse bis Ecke x [mm]", &mut k.x_mm, 0.5);
    zahl(
        ui,
        "Neigung i bei 1 : i, rechtwinklig bei 0",
        &mut k.i,
        0.05,
    );
    if k.i > 0. {
        ui.small(format!(
            "Faseranschnitt {}° · Voute {} mm",
            de((1. / k.i).atan().to_degrees()),
            de(k.i * (b.h - k.hef_mm))
        ));
    }
    if b.de() && k.gegenseite || k.na62 {
        ui.checkbox(&mut k.na62, "DIN-NA (NA.62) bei x < hef verwenden");
    }
    ui.small("Bei Biegezug in der Kerbe und i < 10 ist ein belegter örtlicher Ansatz erforderlich. Bei 0 bleibt der Punkt offen.");
    zahl(
        ui,
        "Kerbfaktor auf die Biegezugspannung",
        &mut k.kerbfaktor,
        0.01,
    );
    if k.kerbfaktor != 0. {
        text(ui, "Nachweis der Spannungskonzentration", &mut k.kerbbeleg)
    }
    verstaerkung(ui, b, &mut k.verstaerkung, &mut k.projekt, None);
}
fn loch(ui: &mut Ui, b: &Basis, h: &mut Loch) {
    auswahl(
        ui,
        "Form",
        &mut h.form,
        &[(Form::Rund, "Rund"), (Form::Rechteck, "Rechteck")],
    );
    zahl(ui, "Mitte ab A [m]", &mut h.mitte_m, 0.001);
    if h.form == Form::Rechteck {
        zahl(ui, "Länge a [mm]", &mut h.a_mm, 1.);
        zahl(ui, "Eckradius [mm]", &mut h.radius_mm, 0.5);
    }
    zahl(
        ui,
        um(h.form == Form::Rund, "Durchmesser [mm]", "Höhe hd [mm]"),
        &mut h.hd_mm,
        1.,
    );
    zahl(ui, "Unterer Restgurt [mm]", &mut h.unten_mm, 1.);
    if ui.button("Auf halbe Trägerhöhe setzen").clicked() {
        h.unten_mm = (b.h - h.hd_mm) / 2.
    }
    let [l, r] = h.rand();
    ui.label(format!(
        "Oberer Restgurt {} mm · Ränder {} / {} m",
        de(b.h - h.hd_mm - h.unten_mm),
        de(l * 0.001),
        de(r * 0.001)
    ));
    if b.de() && h.form == Form::Rund || h.rund_reduktion {
        ui.checkbox(&mut h.rund_reduktion, "Bei NA.67 mit 0,7 hd rechnen");
    }
    if b.de() && !h.verstaerkung.aktiv() {
        ui.checkbox(
            &mut h.ohne_planquerzug,
            "An dieser Stelle liegt kein planmäßiger Querzug vor",
        );
    }
    ui.small("Örtliche Zuschläge auf die Netto-Nennspannungen aus Biegung und Schub. Bei 0 bleibt der ergänzende Nachweis offen.");
    zahl(
        ui,
        "Faktor Biegung einschließlich Gurtwirkung",
        &mut h.k_sigma,
        0.01,
    );
    zahl(
        ui,
        "Faktor Schub einschließlich Spannungsspitzen",
        &mut h.k_tau,
        0.01,
    );
    if h.k_sigma != 0. || h.k_tau != 0. {
        text(
            ui,
            "Herleitung für beide Gurte und alle Ränder",
            &mut h.randbeleg,
        )
    }
    verstaerkung(ui, b, &mut h.verstaerkung, &mut h.projekt, Some(h.form));
}
fn quer(ui: &mut Ui, b: &Basis, q: &mut Quer) {
    zahl(ui, "FEM-Knoten ab A [m]", &mut q.station_m, 0.001);
    ui.checkbox(&mut q.nach_oben, "Kraft wirkt nach oben (+z)");
    zahl(
        ui,
        "Breite der Anschlussgruppe in x [mm]",
        &mut q.breite_mm,
        1.,
    );
    zahl(
        ui,
        "he ab belastetem Rand bis zum fernsten Verbindungsmittel [mm]",
        &mut q.he_mm,
        1.,
    );
    text(
        ui,
        "Beleg für den eindeutigen Kraftsprung und die beidseitige Anordnung",
        &mut q.kraftbeleg,
    );
    verstaerkung(ui, b, &mut q.verstaerkung, &mut q.projekt, None);
}
fn eingabe(ui: &mut Ui, b: &Basis, v: &mut Stab) {
    ui.label(format!(
        "{} · {} · {} · NK {} · {} × {} mm · {} m",
        b.land,
        b.region,
        b.klasse,
        b.nk,
        de(b.b),
        de(b.h),
        de(b.l * 0.001)
    ));
    ui.small(&b.regelwerk);
    ui.label(if b.de() { DE } else { AT });
    zahl(
        ui,
        "Unbelastetes Holz vor A [mm]",
        &mut v.ueberstand_mm[0],
        1.,
    );
    zahl(
        ui,
        "Unbelastetes Holz nach B [mm]",
        &mut v.ueberstand_mm[1],
        1.,
    );
    if v.braucht_zug(b) || v.ft90_k > 0. {
        zahl(ui, "Zugfestigkeit ft,90,k [N/mm²]", &mut v.ft90_k, 0.01);
        text(ui, "Fundstelle für die Querzugfestigkeit", &mut v.zugbeleg);
    }
    for i in 0..2 {
        let name = um(i == 0, "A", "B");
        ui.push_id(("ende", i), |ui| {
            let mut an = v.enden[i].is_some();
            if ui
                .checkbox(&mut an, format!("Ausklinkung am Ende {name}"))
                .changed()
            {
                let p = if i == 0 {
                    b.auflager.first()
                } else {
                    b.auflager.last()
                };
                v.enden[i] = an.then(|| Kerbe {
                    kontakt: p.map_or(String::new(), |a| a.name.clone()),
                    ..Default::default()
                });
            }
            if let Some(k) = v.enden[i].as_mut() {
                egui::CollapsingHeader::new(format!("Abmessungen am Ende {name}"))
                    .default_open(true)
                    .show(ui, |ui| kerbe(ui, b, i, k));
            }
        });
    }
    ui.separator();
    let mut weg = None;
    let mut kopie = None;
    for (i, h) in v.oeffnungen.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("Öffnung {} · {} m", i + 1, de(h.mitte_m)))
            .id_salt(("loch", i))
            .default_open(true)
            .show(ui, |ui| {
                loch(ui, b, h);
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Öffnung kopieren").clicked() {
                        kopie = Some(h.clone())
                    }
                    if ui.button("Öffnung entfernen").clicked() {
                        weg = Some(i)
                    }
                });
            });
    }
    if let Some(i) = weg {
        v.oeffnungen.remove(i);
    }
    if let Some(h) = kopie {
        v.oeffnungen.push(h)
    }
    if ui.button("Öffnung hinzufügen").clicked() {
        v.oeffnungen.push(Loch {
            mitte_m: b.l * 0.0005,
            ..Default::default()
        })
    }
    let mut weg = None;
    for (i, q) in v.quer.iter_mut().enumerate() {
        egui::CollapsingHeader::new(format!("Queranschluss {} · {} m", i + 1, de(q.station_m)))
            .id_salt(("quer", i))
            .default_open(true)
            .show(ui, |ui| {
                quer(ui, b, q);
                if ui.button("Queranschluss entfernen").clicked() {
                    weg = Some(i)
                }
            });
    }
    if let Some(i) = weg {
        v.quer.remove(i);
    }
    if ui.button("Queranschluss hinzufügen").clicked() {
        v.quer.push(Quer {
            station_m: b.l * 0.0005,
            ..Default::default()
        })
    }
    ui.separator();
    text(
        ui,
        "Detailgrundlage, nationale Ergänzungen und Eignung des Bruttomodells",
        &mut v.detailbeleg,
    );
    ui.checkbox(&mut v.kraftpfad,"Lokale Achsen, sämtliche z-Auflager und Kraftpfade sind geprüft. Das Bruttomodell ist für die Schnittgrößen geeignet.");
}

fn ergebnis(ui: &mut Ui, g: &Ergebnis, index: &mut usize) {
    ui.separator();
    ui.heading(format!("Größte Detailausnutzung η = {}", de(g.maximal)));
    ui.label(&g.massgebend);
    for e in &g.ueberschritten {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    for e in &g.offen {
        ui.colored_label(ui.visuals().warn_fg_color, e);
    }
    ui.small("Einzelprüfungen im STR-Grenzzustand. Keine Freigabe des Bauteils.");
    *index = (*index).min(g.kombinationen.len() - 1);
    egui::ComboBox::from_id_salt("detail-last")
        .selected_text(&g.kombinationen[*index].last.fall)
        .show_ui(ui, |ui| {
            for (i, k) in g.kombinationen.iter().enumerate() {
                ui.selectable_value(index, i, &k.last.fall);
            }
        });
    let k = &g.kombinationen[*index];
    let f = &k.last;
    let faktoren = f
        .faktoren
        .iter()
        .map(|(name, x)| format!("{} × {name}", de(*x)))
        .collect::<Vec<_>>()
        .join(" + ");
    ui.label(faktoren);
    ui.label(format!(
        "{} · {} · kmod {} · γM {} · kcr {}",
        f.kled,
        f.bestimmend.join(", "),
        de(f.kmod),
        de(g.basis.gamma),
        de(g.basis.kcr)
    ));
    ui.small(format!(
        "Bemessungswerte in N/mm² · fm {} · ft {} · fc {} · fv {} · ft,90 {}",
        de(f.fm),
        de(f.ft),
        de(f.fc),
        de(f.fv),
        k.ft90_d.map_or_else(|| "–".to_owned(), de)
    ));
    ui.label(format!(
        "Bruttostab · {} · η = {}",
        f.brutto_massgebend,
        de(f.brutto_eta)
    ));
    for d in &k.details {
        ui.push_id(&d.name, |ui| {
            ui.separator();
            ui.strong(&d.name);
            ui.small(format!(
                "x = {} bis {} m",
                de(d.bereich_mm[0] * 0.001),
                de(d.bereich_mm[1] * 0.001)
            ));
            if let Some(kv) = d.geometrie["kv"].as_f64() {
                ui.label(format!(
                    "kv = {} · Kontakt {} · {} kN",
                    de(kv),
                    d.geometrie["kontakt"].as_str().unwrap_or("–"),
                    de(d.geometrie["lagerkraft_kN"].as_f64().unwrap_or_default())
                ));
            }
            if let Some(teil) = d.geometrie["randkraefte"].as_array() {
                for a in teil {
                    if let (Some(x), Some(y)) = (a["F_V_kN"].as_f64(), a["F_M_kN"].as_f64()) {
                        ui.label(format!(
                            "Ft,90 {} · {} + {} = {} kN",
                            a["seite"].as_str().unwrap_or(""),
                            de(x),
                            de(y),
                            de(x + y)
                        ));
                    }
                }
            }
            if let Some(z) = d.geometrie["querzug"]["Ft90_d_kN"].as_f64() {
                ui.label(format!("Aufzunehmender Querzug {} kN", de(z)));
            }
            for (name, z) in &d.vergleich {
                let farbe = if z.eta > 1. {
                    ui.visuals().error_fg_color
                } else {
                    ui.visuals().text_color()
                };
                let titel = egui::RichText::new(format!("{name} · η {}", de(z.eta))).color(farbe);
                egui::CollapsingHeader::new(titel)
                    .id_salt(name)
                    .show(ui, |ui| {
                        ui.label(&z.regel);
                        ui.label(format!("Ed {} / Rd {} · {}", de(z.ed), de(z.rd), z.einheit));
                        ui.label(format!(
                            "Bei x = {} m · Element {} · {}",
                            de(z.ort.x_mm * 0.001),
                            z.ort.element,
                            z.ort.ufer
                        ));
                        let [n, vy, vz, t, my, mz] = z.ort.werte.map(de);
                        ui.small(format!("kN · N {n} · Vy {vy} · Vz {vz}"));
                        ui.small(format!("kNm · Mt {t} · My {my} · Mz {mz}"));
                        ui.monospace(serde_json::to_string_pretty(&z.ansatz).unwrap_or_default());
                    });
            }
            ui.collapsing("Geometrie und Rechenwerte", |ui| {
                ui.monospace(serde_json::to_string_pretty(&d.geometrie).unwrap_or_default());
            });
        });
    }
}
#[derive(Default)]
pub struct Sicht {
    id: String,
    cache: Option<(String, R<Ergebnis>)>,
    auswahl: usize,
    kombination: usize,
}
impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        holz: &holzbau::Liste,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Holzdetails");
        ui.label("Ausklinkungen, Durchbrüche und Querzugverstärkungen");
        ui.small(UMFANG);
        let ids = holz
            .keys()
            .filter(|id| s.teile.iter().any(|t| t.id == id.as_str()))
            .map(String::as_str)
            .collect::<Vec<_>>();
        let mut entfernen = None;
        if let Some(x) = v.as_ref() {
            for name in x.staebe.keys().filter(|id| !ids.contains(&id.as_str())) {
                if ui
                    .button(format!("{name} · Verwaiste Detailangaben entfernen"))
                    .clicked()
                {
                    entfernen = Some(name.clone())
                }
            }
        }
        if let (Some(name), Some(x)) = (entfernen, v.as_mut()) {
            x.staebe.remove(&name);
            if x.staebe.is_empty() {
                *v = None
            }
            self.cache = None;
        }
        if ids.is_empty() {
            ui.label("Zuerst einen Träger in Holzbau einrichten und seine Annahmen bestätigen.");
            return;
        }
        if !ids.contains(&self.id.as_str()) {
            self.id = ids
                .iter()
                .copied()
                .find(|id| v.as_ref().is_some_and(|x| x.staebe.contains_key(*id)))
                .unwrap_or(ids[0])
                .into();
        }
        egui::ComboBox::from_id_salt("detail-stab")
            .selected_text(&self.id)
            .show_ui(ui, |ui| {
                for id in ids {
                    if ui.selectable_value(&mut self.id, id.into(), id).changed() {
                        self.auswahl = 0;
                        self.cache = None;
                    }
                }
            });
        if v.as_ref().is_some_and(|x| x.staebe.contains_key(&self.id))
            && ui
                .button("Alle Detailangaben an diesem Stab entfernen")
                .clicked()
        {
            if let Some(x) = v.as_mut() {
                x.staebe.remove(&self.id);
                if x.staebe.is_empty() {
                    *v = None
                }
            }
            self.cache = None;
            return;
        }
        let b = match basis(&self.id, holz, s, run) {
            Ok(x) => x,
            Err(e) => {
                ui.colored_label(ui.visuals().warn_fg_color, e);
                self.cache = None;
                return;
            }
        };
        if !v.as_ref().is_some_and(|x| x.staebe.contains_key(&self.id)) {
            if ui
                .button("Detailnachweise für diesen Holzträger anlegen")
                .clicked()
            {
                v.get_or_insert_with(Eingabe::default)
                    .staebe
                    .insert(self.id.clone(), Stab::default());
                self.auswahl = 0;
                self.cache = None;
            }
            return;
        }
        let Some(stab) = v.as_mut().and_then(|v| v.staebe.get_mut(&self.id)) else {
            return;
        };
        ui.push_id(("detail", self.id.as_str()), |ui| eingabe(ui, &b, stab));
        let key = stab.schluessel(run, &self.id, &b);
        if key != stab.bestaetigt {
            stab.bestaetigt.clear();
            self.cache = None
        }
        if let Err(e) = stab.pruefen(&b) {
            ui.colored_label(ui.visuals().warn_fg_color, e);
            return;
        }
        ui.push_id(("bild", self.id.as_str()), |ui| {
            zeichnung::zeichnen(ui, &b, stab, &mut self.auswahl)
        });
        if key != stab.bestaetigt {
            if ui
                .button("Details für diesen Holz- und Systemstand bestätigen")
                .clicked()
            {
                stab.bestaetigt = key.clone()
            } else {
                return;
            }
        }
        let Some((m, l)) = fem else {
            self.cache = None;
            ui.label("Unter Netz und Lauf das Gesamtmodell rechnen.");
            return;
        };
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let res = rechnen(&self.id, stab, holz, s, run, m, l);
            self.kombination = res.as_ref().map_or(0, |g| {
                g.kombinationen
                    .iter()
                    .enumerate()
                    .max_by(|(_, a), (_, b)| {
                        let eta = |k: &Kombination| {
                            k.details
                                .iter()
                                .flat_map(|d| d.vergleich.values())
                                .map(|x| x.eta)
                                .fold(0., f64::max)
                        };
                        eta(a).total_cmp(&eta(b))
                    })
                    .map_or(0, |(i, _)| i)
            });
            self.cache = Some((key, res));
        }
        if let Some((_, res)) = &self.cache {
            match res {
                Ok(g) => {
                    ui.push_id(("holzdetail-ergebnis", self.id.as_str()), |ui| {
                        ergebnis(ui, g, &mut self.kombination)
                    })
                    .inner
                }
                Err(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
            }
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, id: &str) {
        self.id = id.into();
        self.cache = None;
        self.auswahl = 0;
        self.kombination = 0
    }
}
