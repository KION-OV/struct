//! Vollständige Modell- und Grenzwertwahl am bestätigten Holzstand.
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

fn land(ui: &mut Ui, v: &mut Decke) {
    if let Some(d) = v.de.as_mut() {
        ui.label(DE);
        zahl(
            ui,
            "Vereinbarte Nachgiebigkeit a [mm/kN]",
            &mut d.a_mm_kn,
            0.01,
        );
        if let Ok(b) = grenzen::b_wert(d.a_mm_kn) {
            ui.label(format!("Bild 7.2 · zugehöriger Beiwert b = {}", de(b)));
        }
        ui.horizontal_wrapped(|ui| {
            for (a, b) in [(0.5, 150), (1., 120), (2., 80), (4., 50)] {
                if ui.button(format!("{a} / {b}")).clicked() {
                    d.a_mm_kn = a
                }
            }
        });
        text(
            ui,
            "Vereinbarung und Begründung des Komfortniveaus",
            &mut d.vereinbarung,
        );
    }
    if let Some(a) = v.at.as_mut() {
        ui.label(AT);
        text(
            ui,
            "Verbindliche Ausgabe, Abschnitt und Übertragbarkeit",
            &mut a.ausgabe,
        );
        auswahl(
            ui,
            "Anforderung",
            &mut a.klasse,
            &[
                (Klasse::Offen, "Offen"),
                (Klasse::I, "I · Fachvergleich"),
                (Klasse::II, "II · Fachvergleich"),
                (Klasse::III, "III · ohne Komfortgrenzen"),
                (Klasse::Projekt, "Belegte Projektwerte"),
            ],
        );
        text(
            ui,
            "Nutzungskategorie und Vereinbarung",
            &mut a.vereinbarung,
        );
        auswahl(
            ui,
            "Estrich",
            &mut a.estrich,
            &[
                (Estrich::Offen, "Offen"),
                (Estrich::Nass, "Nassestrich"),
                (Estrich::Trocken, "Trockenestrich"),
                (Estrich::Andere, "Andere Konstruktion"),
            ],
        );
        ui.checkbox(&mut a.schwimmend, "Schwimmender Aufbau");
        zahl(
            ui,
            "Schüttung in den ständigen Lasten [kg/m²]",
            &mut a.schuettung_kg_m2,
            0.5,
        );
        text(
            ui,
            "Konstruktiver Aufbau und Nachweis der Eignung",
            &mut a.aufbau,
        );
        if a.klasse != Klasse::III {
            zahl(
                ui,
                "Gewichtskraft der gehenden Person [N]",
                &mut a.person_n,
                1.,
            );
            if ui.button("700 N aus proHolz (6.23) übernehmen").clicked() {
                a.person_n = 700.
            }
        }
        if a.klasse == Klasse::Projekt {
            let g = a.projekt.get_or_insert_with(Default::default);
            zahl(ui, "Mindestfrequenz [Hz]", &mut g.min_hz, 0.05);
            zahl(
                ui,
                "Frequenzgrenze ohne Beschleunigungsnachweis [Hz]",
                &mut g.grenze_hz,
                0.05,
            );
            zahl(ui, "Punktnachgiebigkeit [mm/kN]", &mut g.w_mm_kn, 0.01);
            zahl(
                ui,
                "Effektivwert der Beschleunigung [m/s²]",
                &mut g.a_rms_m_s2,
                0.001,
            );
            zahl(
                ui,
                "Exponent c für α = exp(−c f1)",
                &mut g.alpha_exponent,
                0.01,
            );
        } else if a.projekt.is_some() {
            if ui
                .button("Nicht verwendete Projektgrenzen entfernen")
                .clicked()
            {
                a.projekt = None
            }
        }
        if let Some(g) = a.werte() {
            ui.small(format!(
                "f min {} Hz · Grenze {} Hz · w ≤ {} mm/kN · a RMS ≤ {} m/s²",
                de(g.min_hz),
                de(g.grenze_hz),
                de(g.w_mm_kn),
                de(g.a_rms_m_s2)
            ));
        }
    }
}

fn eingabe(ui: &mut Ui, s: &System, v: &mut Decke, holz: &holzbau::Liste, run: &str) {
    if let Some(n) = &s.norm {
        ui.label(format!(
            "{} · {} · EC5 Generation {}",
            n.country, n.region, n.generation
        ));
        if (v.land != n.country || v.region != n.region)
            && ui
                .button("Länderwahl neu zuordnen und nationale Angaben zurücksetzen")
                .clicked()
        {
            let neu = Decke::neu(s);
            v.land = neu.land;
            v.region = neu.region;
            v.at = neu.at;
            v.de = neu.de;
        }
    }
    ui.strong("Beteiligte Holzstäbe");
    let mut weg = None;
    for id in v
        .staebe
        .iter()
        .filter(|id| !holz.contains_key(*id) || !s.teile.iter().any(|t| t.id == id.as_str()))
    {
        if ui
            .button(format!("Verwaisten Stab {id} entfernen"))
            .clicked()
        {
            weg = Some(id.clone())
        }
    }
    if let Some(id) = weg {
        v.staebe.remove(&id);
    }
    for (id, h) in holz {
        let Some(t) = s.teile.iter().find(|t| t.id == *id) else {
            continue;
        };
        let aktiv = decke::bezug(h, t, s, run);
        let mut an = v.staebe.contains(id);
        if ui
            .checkbox(
                &mut an,
                format!(
                    "{} · {} · {} × {} mm",
                    id,
                    t.geschoss,
                    de(t.b * 1000.),
                    de(t.h * 1000.)
                ),
            )
            .changed()
        {
            if an {
                v.staebe.insert(id.clone());
            } else {
                v.staebe.remove(id);
            }
        }
        if an {
            match aktiv {
                Ok(q) => {
                    ui.small(format!(
                        "{} · {} m · EI {} kNm² · κGA {} kN",
                        q.klasse,
                        de(q.laenge_m),
                        de(q.ei_nm2 * 0.001),
                        de(q.kga_n * 0.001)
                    ));
                }
                Err(e) => {
                    ui.colored_label(ui.visuals().warn_fg_color, e);
                }
            }
        }
    }
    ui.separator();
    auswahl(
        ui,
        "Modell",
        &mut v.modell,
        &[
            (Modell::Offen, "Auswählen"),
            (Modell::System, "Gekoppeltes Gesamtmodell"),
            (Modell::Balkenfeld, "Einfeld mit Querschicht"),
            (Modell::Getrennt, "Einfeld ohne Querverteilung"),
        ],
    );
    if v.modell == Modell::System {
        ui.small("Massen aller verbundenen vertikal beweglichen Knoten. Die Querwirkung entsteht aus den realen Modellverbindungen.");
    } else if v.modell != Modell::Offen {
        ui.small("Vorausgesetzt sind gleichartige, einfach gelagerte Balken in gleichmäßigem Abstand. Die beiden Randstreifen sind jeweils einen halben Achsabstand breit.");
        zahl(
            ui,
            "Gesamtbreite b quer zu den Balken [m]",
            &mut v.breite_m,
            0.01,
        );
        if !v.staebe.is_empty() {
            ui.small(format!(
                "Achsabstand {} m",
                de(v.breite_m / v.staebe.len() as f64)
            ));
        }
    }
    if v.modell == Modell::Balkenfeld {
        ui.checkbox(
            &mut v.rand_gelenkig,
            "Alle vier Ränder sind gelenkig gelagert",
        );
        zahl(
            ui,
            "Wirksame Breite für örtliche Lastverteilung längs [m]",
            &mut v.lastbreite_m,
            0.005,
        );
        ui.strong("Mittragende Querschichten");
        ui.small("Die Massen müssen bereits in G enthalten sein. Jede Schicht wirkt mit eigener Biegestarrheit, ohne angesetzten Verbundhebelarm.");
        let mut weg = None;
        for (i, q) in v.schichten.iter_mut().enumerate() {
            egui::CollapsingHeader::new(format!("Schicht {}", i + 1))
                .default_open(true)
                .show(ui, |ui| {
                    text(ui, "Schicht und Orientierung", &mut q.name);
                    zahl(ui, "Dicke [mm]", &mut q.d_mm, 0.5);
                    zahl(
                        ui,
                        "Wirksames E quer zu den Balken [N/mm²]",
                        &mut q.e_quer_mpa,
                        10.,
                    );
                    let mut laengs = q.e_laengs_mpa.is_some();
                    if ui
                        .checkbox(
                            &mut laengs,
                            "Biegesteifigkeit der Schicht zusätzlich in Längsrichtung belegt",
                        )
                        .changed()
                    {
                        q.e_laengs_mpa = laengs.then_some(0.);
                    }
                    if let Some(e) = &mut q.e_laengs_mpa {
                        zahl(ui, "E parallel zu den Balken [N/mm²]", e, 10.)
                    }
                    zahl(ui, "Mitwirkung > 0 bis 1", &mut q.wirksam, 0.005);
                    zahl(
                        ui,
                        "Enthaltene Flächenmasse [kg/m²]",
                        &mut q.masse_kg_m2,
                        0.1,
                    );
                    text(
                        ui,
                        "Materialquelle, Stöße, Befestigung und wirksame Steifigkeit",
                        &mut q.beleg,
                    );
                    if ui.button("Schicht entfernen").clicked() {
                        weg = Some(i)
                    }
                });
        }
        if let Some(i) = weg {
            v.schichten.remove(i);
        }
        if ui.button("Querschicht hinzufügen").clicked() {
            v.schichten.push(Schicht::default())
        }
    } else if (!v.schichten.is_empty() || v.rand_gelenkig || v.lastbreite_m != 0.)
        && ui.button("Ergänzende Querschichten entfernen").clicked()
    {
        v.schichten.clear();
        v.rand_gelenkig = false;
        v.lastbreite_m = 0.;
    }
    let mut zusatz = v.lokal_mm_kn.is_some();
    if ui
        .checkbox(&mut zusatz, "Weitere lokale Nachgiebigkeit belegt")
        .changed()
    {
        v.lokal_mm_kn = zusatz.then_some(0.)
    }
    if let Some(w) = &mut v.lokal_mm_kn {
        zahl(ui, "Zusatzverformung unter 1 kN [mm]", w, 0.005)
    }
    if zusatz || v.modell == Modell::Balkenfeld {
        text(
            ui,
            "Örtliche Lastverteilung, Breite, Zuschläge und Belag",
            &mut v.ortsbeleg,
        )
    }
    zahl(ui, "Modale Dämpfung ζ als Anteil", &mut v.daempfung, 0.0005);
    if v.land == "DE" && ui.button("1 % nach EC5 7.3.1 (3) ansetzen").clicked() {
        v.daempfung = 0.01;
        v.daempfungsbeleg = "DIN EN 1995-1-1 7.3.1 (3) · kein genauerer Wert verfügbar".into();
    }
    text(ui, "Nachweis für die Dämpfung", &mut v.daempfungsbeleg);
    text(ui, "Nutzung und erwartete Anregung", &mut v.nutzung);
    text(
        ui,
        "Bemessungsgrundlage und Geltung im Projekt",
        &mut v.grundlage,
    );
    text(
        ui,
        "Ständige Massen, Eigengewichte und Schichten",
        &mut v.massenbeleg,
    );
    text(ui, "Lagerung und tatsächliche Lastpfade", &mut v.lagerbeleg);
    text(
        ui,
        "Netz, vertikale Moden und Eignung der Näherung",
        &mut v.dynamikbeleg,
    );
    ui.separator();
    land(ui, v);
}
fn ergebnis(ui: &mut Ui, g: &Ergebnis, index: &mut usize, global: &mut bool, m: &Netz) {
    ui.separator();
    ui.heading("Gebrauchstauglichkeit");
    ui.label(g.regel);
    if g.feld.is_some() {
        ui.checkbox(
            global,
            "Ungekoppeltes Balkenmodell aus der Gebäude-FEM anzeigen",
        );
    } else {
        *global = true
    }
    bild::zeichnen(ui, g, index, *global, m);
    if let Some(q) = &g.feld {
        ui.small(format!(
            "L × b = {} × {} m · {} kg/m²",
            de(q.laenge_m),
            de(q.breite_m),
            de(q.masse_kg_m2)
        ));
        ui.small(format!(
            "EI längs {} kNm²/m · EI quer {} kNm²/m",
            de(q.ei_laengs_nm / 1000.),
            de(q.ei_quer_nm / 1000.)
        ));
        ui.small(format!(
            "Lokaler Höchstanteil {} mm/kN · Abstand zur unteren Schranke {:.5} mm/kN",
            de(q.lokal_max_mm_kn),
            q.toleranz_punkt_mm_kn
        ));
    }
    if let Some(f) = g.bemessung["f_Bemessung_Hz"].as_f64() {
        ui.strong(format!("Beurteilungsfrequenz {} Hz", de(f)));
    }
    if let (Some(a), Some(b)) = (
        g.bemessung["a_IHBV_2022_m_s2"].as_f64(),
        g.bemessung["a_proHolz_2013_m_s2"].as_f64(),
    ) {
        ui.label(format!(
            "Beschleunigung · IHBV 2022 {:.4} m/s² · proHolz 2013 {:.4} m/s²",
            a, b
        ));
    }
    for q in &g.vergleich {
        let farbe = if q.eta > 1. {
            ui.visuals().error_fg_color
        } else {
            ui.visuals().text_color()
        };
        ui.colored_label(farbe, format!("{} · η {}", q.titel, de(q.eta)));
        ui.small(format!(
            "Ist {:.5} · Grenze {:.5} {} · {}",
            q.ist, q.grenze, q.einheit, q.regel
        ));
    }
    for e in &g.ueberschritten {
        ui.colored_label(ui.visuals().error_fg_color, e);
    }
    for e in &g.offen {
        ui.colored_label(ui.visuals().warn_fg_color, e);
    }
    ui.collapsing("Last- und Massenbilanz", |ui| {
        ui.label(format!(
            "Gesamtgewicht als Masse {} kg · gekoppelt {} kg · davon in z gehalten {} kg",
            de(g.massen.global_kg),
            de(g.massen.gekoppelt_kg),
            de(g.massen.gehalten_kg)
        ));
        for (f, w) in &g.massen.quelle_kn {
            ui.label(format!("{f} · {} kN", de(*w)));
        }
        ui.small(format!(
            "Ohne Massenanteil · {}",
            g.massen.ausgeschlossene_faelle.join(", ")
        ));
        ui.small(format!(
            "Größte Bilanzabweichung {:.2e} kN",
            g.massen.max_abweichung_kn
        ));
    });
    ui.collapsing("Ansatz und Zwischenwerte", |ui| {
        ui.monospace(serde_json::to_string_pretty(&g.bemessung).unwrap_or_default());
    });
    for u in &g.balken {
        ui.collapsing(format!("{} · Gebrauchslastfälle", u.holz.bezug.id), |ui| {
            ui.label(format!(
                "{} · G {} kN/m · kdef {}",
                u.holz.bezug.klasse,
                de(u.qg_n_m / 1000.),
                de(u.holz.bezug.kdef)
            ));
            for z in &u.holz.gzg {
                ui.label(format!(
                    "{} · {} · x {} m · η {}",
                    z.fall,
                    z.art,
                    de(z.x_m),
                    de(z.eta)
                ));
                ui.small(format!(
                    "{} mm / {} mm · Schub {} mm · Kriechen {} mm · Überhöhung {} mm",
                    de(z.w_mm),
                    de(z.grenze_mm),
                    de(z.schub_mm),
                    de(z.kriechen_mm),
                    de(z.vorform_mm)
                ));
                if let Some(q) = &z.quasi {
                    ui.small(format!("Quasi-ständig · {q}"));
                }
            }
        });
    }
}
#[derive(Default)]
pub struct Sicht {
    name: String,
    neu: String,
    cache: Option<(String, R<Ergebnis>)>,
    global: bool,
    index: usize,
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
        ui.heading("Holzdecken");
        ui.label("Schwingungen und Verformungen im Gesamtmodell");
        ui.small(UMFANG);
        if holz.is_empty() {
            ui.label("Zuerst die Balken der Decke in Holzbau zuordnen und bestätigen.");
        }
        text(ui, "Neue Decke", &mut self.neu);
        let id = self.neu.trim().to_owned();
        if ui
            .add_enabled(
                !id.is_empty() && !v.as_ref().is_some_and(|x| x.felder.contains_key(&id)),
                egui::Button::new("Decke anlegen"),
            )
            .clicked()
        {
            v.get_or_insert_with(Eingabe::default)
                .felder
                .insert(id.clone(), Decke::neu(s));
            self.name = id;
            self.neu.clear();
            self.cache = None;
            self.global = false;
            self.index = 0;
        }
        let Some(liste) = v else { return };
        if !liste.felder.contains_key(&self.name) {
            let Some(name) = liste.felder.keys().next() else {
                return;
            };
            self.name = name.clone();
        }
        egui::ComboBox::from_id_salt("ec5-decke")
            .selected_text(&self.name)
            .show_ui(ui, |ui| {
                for name in liste.felder.keys() {
                    if ui
                        .selectable_value(&mut self.name, name.clone(), name)
                        .changed()
                    {
                        self.global = false;
                        self.index = 0;
                        self.cache = None;
                    }
                }
            });
        if ui.button("Diese Decke entfernen").clicked() {
            liste.felder.remove(&self.name);
            self.cache = None;
            if liste.felder.is_empty() {
                *v = None
            }
            return;
        }
        let Some(feld) = liste.felder.get_mut(&self.name) else {
            return;
        };
        ui.push_id(("decke", &self.name), |ui| eingabe(ui, s, feld, holz, run));
        let key = feld.schluessel(&self.name, holz, run);
        if feld.bestaetigt != key {
            self.cache = None;
            feld.bestaetigt.clear();
        }
        if let Err(e) = feld.pruefen(holz, s, run) {
            ui.colored_label(ui.visuals().warn_fg_color, e);
            return;
        }
        if key != feld.bestaetigt {
            if ui
                .button("Decke für diesen Holz- und Systemstand bestätigen")
                .clicked()
            {
                feld.bestaetigt = key.clone()
            } else {
                return;
            }
        }
        let Some((m, l)) = fem else {
            self.cache = None;
            ui.label("Zuerst unter Netz und Lauf das Gesamtmodell rechnen.");
            return;
        };
        if self.cache.as_ref().is_none_or(|(k, _)| *k != key) {
            let result = rechnen(&self.name, feld, holz, s, run, m, l);
            self.cache = Some((key, result));
            self.index = 0;
            self.global = false;
        }
        if let Some((_, result)) = &self.cache {
            match result {
                Err(e) => {
                    ui.colored_label(ui.visuals().error_fg_color, e);
                }
                Ok(g) => {
                    ui.push_id(("decke-ergebnis", &self.name), |ui| {
                        ergebnis(ui, g, &mut self.index, &mut self.global, m)
                    });
                }
            }
        }
    }
}
