use super::*;
use eframe::egui::{self, ComboBox, DragValue, Ui};
mod eingabe;
pub(super) mod lastfolge;
mod zeichnung;

#[derive(Default)]
pub struct Sicht {
    wahl: usize,
    phase: usize,
    schritt: usize,
    ufer: usize,
    wert: usize,
    streifen: [usize; 2],
    tabelle: String,
    gespeichert: Option<(String, R<Ergebnis>)>,
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(x).speed(schritt).max_decimals(7));
    });
}
fn anzahl(ui: &mut Ui, name: &str, x: &mut u64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(x).speed(1.).range(1..=1_000_000_000_000_u64));
    });
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.text_edit_singleline(x);
}

fn id(e: &Eingabe) -> String {
    for i in 1..=e.details.len() + 1 {
        let k = format!("F-{i:02}");
        if !e.details.iter().any(|d| d.id.trim() == k) {
            return k;
        }
    }
    String::new()
}
fn ufername(x: &str) -> &'static str {
    match x {
        "left" => "links",
        "right" => "rechts",
        _ => "im Element",
    }
}
fn kurve(ui: &mut Ui, r: &woehler::Schaden, v: &Verlauf, streifen: &mut usize) {
    ui.separator();
    zeichnung::kurve(ui, r, streifen);
    ui.label(format!(
        "{} · Cᵣₑd = {:.3} MPa · Cᵣd = {:.3} MPa",
        r.typ, r.c_red_mpa, r.c_rd_mpa
    ));
    if let Some(d) = r.d_rd_mpa {
        ui.small(format!(
            "Dauerfestigkeit Dᵣd = {d:.3} MPa · {}",
            if r.dauerfest {
                "gesamte Folge unter der Dauerfestigkeit"
            } else {
                "oberer Ast und gegebenenfalls erweiterte Kurve"
            }
        ));
    }
    ui.small(format!(
        "Schwelle Lᵣd = {:.3} MPa · größtes ΔEd = {:.3} MPa",
        r.l_rd_mpa, r.maximum_ed_mpa
    ));
    ui.small(r.formel);
    ui.label(format!(
        "{:.1} Spiele · {:.1} mit Schadensbeitrag",
        r.spiele, r.gezaehlt_wirksam
    ));
    ui.label(format!(
        "D = {:.6} + {:.6} = {:.6}",
        r.bisher, r.neu, r.gesamt
    ));
    ui.small(format!(
        "γFf Δ{}E,2 = {:.3} MPa · η = {:.5}",
        r.typ, r.e2_ed_mpa, r.eta_e2
    ));
    if r.spektrum.is_empty() {
        return;
    }
    *streifen = (*streifen).min(r.spektrum.len() - 1);
    ui.horizontal_wrapped(|ui| {
        if ui.small_button("Größter Anteil").clicked() {
            *streifen = r
                .spektrum
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.anteil.total_cmp(&b.1.anteil))
                .map_or(0, |x| x.0);
        }
        let mut i = *streifen + 1;
        ui.label("Streifen");
        ui.add(DragValue::new(&mut i).range(1..=r.spektrum.len()));
        *streifen = i - 1;
        ui.label(format!("von {}", r.spektrum.len()));
    });
    let x = &r.spektrum[*streifen];
    let a = &v.punkte[x.von];
    let b = &v.punkte[x.bis];
    ui.strong(format!(
        "{} · n = {:.1} · Σn = {:.1}",
        x.zweig, x.spiele, x.kumuliert
    ));
    ui.small(format!(
        "Unterwert {:+.4} MPa · P{} / {} · {}\nOberwert {:+.4} MPa · P{} / {} · {}",
        x.unter_mpa,
        a.phase + 1,
        a.schritt + 1,
        a.name,
        x.ober_mpa,
        b.phase + 1,
        b.schritt + 1,
        b.name
    ));
    ui.label(format!(
        "Δ = {:.4} MPa · wirksam {:.4} MPa · ΔEd = {:.4} MPa",
        x.delta_mpa, x.wirksam_mpa, x.bemessung_mpa
    ));
    if let (Some(m), Some(nr)) = (x.m, x.nr) {
        ui.label(format!("m = {m} · NR = {nr:.2} · n/NR = {:.6e}", x.anteil));
    } else {
        ui.small("Kein Anteil an der Miner-Summe.");
    }
    ui.collapsing("Kollektiv absteigend nach ΔEd", |ui| {
        egui::ScrollArea::vertical()
            .id_salt("m_streifen")
            .max_height(240.)
            .show_rows(ui, 20., r.spektrum.len(), |ui, range| {
                for j in range {
                    let z = &r.spektrum[j];
                    if ui
                        .selectable_label(
                            *streifen == j,
                            format!(
                                "{:.3} MPa · n {:.1} · D {:.4e}",
                                z.bemessung_mpa, z.spiele, z.anteil
                            ),
                        )
                        .clicked()
                    {
                        *streifen = j
                    }
                }
            });
    });
}

fn bericht(
    ui: &mut Ui,
    p: &Programm,
    d: &Detail,
    s: &System,
    r: &Ergebnis,
    ufer: &mut usize,
    wert: &mut usize,
    streifen: &mut [usize; 2],
) {
    ui.separator();
    let mass = &r.orte[r.massgebend];
    let farbe = if r.ausnutzung > 1. {
        ui.visuals().error_fg_color
    } else {
        ui.visuals().text_color()
    };
    ui.colored_label(
        farbe,
        format!(
            "Maßgebend · {} · {} · η = {:.5}",
            ufername(mass.ufer),
            mass.massgebend,
            r.ausnutzung
        ),
    );
    ui.small("Rechnerischer Vergleich. Die fachliche Prüfung ist offen.");
    ui.horizontal_wrapped(|ui| {
        for (i, w) in r.orte.iter().enumerate() {
            ui.selectable_value(
                ufer,
                i,
                format!("{} · Element {}", ufername(w.ufer), w.element),
            );
        }
    });
    *ufer = (*ufer).min(r.orte.len() - 1);
    let ort = &r.orte[*ufer];
    ui.label(format!("Dσ + Dτ = {:.6}", ort.schaden));
    if let Some(jahre) = ort.restjahre_rechnerisch {
        ui.small(format!("Lineare Fortschreibung nach dem betrachteten Zeitraum bei unverändertem Kollektiv bis D = 1 rechnerisch {jahre:.2} Jahre. Keine Prognose oder Grundlage für längere Inspektionsintervalle."));
    }
    for g in &ort.grenzen {
        ui.group(|ui| {
            let text = format!("{} · η = {:.5}", g.bezeichnung, g.eta);
            if g.eta > 1. {
                ui.colored_label(ui.visuals().error_fg_color, text);
            } else {
                ui.label(text);
            }
            ui.small(format!(
                "{:.5} / {:.5} {} · {}",
                g.wert, g.grenze, g.einheit, g.regel
            ));
        });
    }
    zeichnung::verlauf(ui, p, &ort.verlauf, wert);
    ui.collapsing(
        "Häufige Einwirkungen · Spannungen vor Sicherheitsbeiwerten",
        |ui| {
            for (name, [a, b]) in &ort.verlauf.haeufig {
                ui.label(format!("{name} · σ {a:+.4} · τ {b:+.4} MPa"));
            }
        },
    );
    for (j, k) in [ort.normal.as_ref(), ort.schub.as_ref()]
        .into_iter()
        .enumerate()
    {
        if let Some(k) = k {
            ui.push_id(j, |ui| kurve(ui, k, &ort.verlauf, &mut streifen[j]));
        }
    }
    ui.separator();
    ui.strong("Offene Prüfungen");
    for x in &r.offen {
        ui.label(x);
    }
    if ui.button("Detailbericht als JSON kopieren").clicked() {
        let wert = json!({"schema":SCHEMA,"method":NORM,"axes":KONVENTION,"program":p,"input":d,"memberId":d.stab,"detailId":d.id,
            "run":r.bezug.run,"scope":GRENZEN,"counting":MASS,"sources":last::quellen(s),"result":r,"review":"Offen","designApproved":false});
        if let Ok(x) = serde_json::to_string_pretty(&wert) {
            ui.ctx().copy_text(x)
        }
    }
}

impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Stahlermüdung");
        ui.label(NORM);
        ui.small(GRENZEN);
        if v.is_none() {
            self.gespeichert = None;
            if ui.button("Betriebsprogramm anlegen").clicked() {
                *v = Some(Eingabe {
                    programm: lastfolge::anfang(s),
                    details: vec![],
                })
            } else {
                return;
            }
        }
        let Some(e) = v else { return };
        if e.details.is_empty()
            && ui
                .small_button("Bemessung ohne Details entfernen")
                .clicked()
        {
            *v = None;
            return;
        }
        let land = s.norm.as_ref().map_or("", |x| x.country.as_str());
        if land != "DE" && land != "AT" {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Lastfälle für Deutschland oder Österreich in den Einwirkungen klassifizieren.",
            );
        } else if land != e.programm.land {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Das Projektland hat sich geändert. Nationale Eingaben erneut prüfen.",
            );
            if ui
                .button("Projektland übernehmen und nationale Angaben zurücksetzen")
                .clicked()
            {
                let neu = lastfolge::anfang(s);
                e.programm.land = neu.land;
                e.programm.grundlage = neu.grundlage;
                e.programm.geltung.clear();
                e.programm.national.clear();
                e.programm.regelabgleich = false;
                e.programm.ausfuehrung.clear();
                e.programm.einwirkung.clear();
                e.programm.gamma_ff = 0.;
                e.programm.vollstaendig = false;
                for d in &mut e.details {
                    d.bestaetigt.clear();
                    d.gamma_mf = 0.;
                    d.zuverlaessigkeit.clear();
                    d.inspektion.clear();
                    d.sonderfall.clear();
                }
                self.gespeichert = None;
            }
        }
        let vor = hash(&e.programm);
        let war_vollstaendig = e.programm.vollstaendig;
        egui::CollapsingHeader::new("Betriebsprogramm für alle Details")
            .default_open(e.details.is_empty())
            .show(ui, |ui| {
                lastfolge::zeigen(
                    ui,
                    s,
                    &mut e.programm,
                    &mut self.phase,
                    &mut self.schritt,
                    &mut self.tabelle,
                );
            });
        if vor != hash(&e.programm) {
            if war_vollstaendig {
                e.programm.vollstaendig = false
            }
            for d in &mut e.details {
                d.bestaetigt.clear();
            }
            self.gespeichert = None;
        }
        let anzahl = e
            .details
            .iter()
            .filter(|d| !d.bestaetigt.is_empty())
            .count();
        ui.separator();
        ui.strong(format!(
            "{} Details · {anzahl} mit gespeicherter Zuordnung",
            e.details.len()
        ));
        self.wahl = self.wahl.min(e.details.len().saturating_sub(1));
        if let Some(d) = e.details.get(self.wahl) {
            ComboBox::from_id_salt("m_detail")
                .selected_text(format!("{} · {}", d.id, d.stab))
                .show_ui(ui, |ui| {
                    for (i, d) in e.details.iter().enumerate() {
                        ui.selectable_value(
                            &mut self.wahl,
                            i,
                            format!("{} · {} · {:.3} m", d.id, d.stab, d.x_m),
                        );
                    }
                });
        }
        ui.horizontal_wrapped(|ui| {
            if ui.button("+ Rissort").clicked() {
                let stab = s
                    .teile
                    .iter()
                    .find(|t| !t.flaeche && t.stahlprofil.is_some())
                    .map(|t| t.id.clone())
                    .unwrap_or_default();
                self.wahl = e.details.len();
                e.details.push(Detail {
                    id: id(e),
                    stab,
                    ..Default::default()
                });
            }
            if !e.details.is_empty() && ui.small_button("Kopieren").clicked() {
                let mut d = e.details[self.wahl].clone();
                d.id = id(e);
                d.bestaetigt.clear();
                self.wahl = e.details.len();
                e.details.push(d)
            }
            if !e.details.is_empty() && ui.small_button("Detail löschen").clicked() {
                e.details.remove(self.wahl);
                self.wahl = self.wahl.min(e.details.len().saturating_sub(1));
                self.gespeichert = None;
            }
        });
        let Some(d) = e.details.get_mut(self.wahl) else {
            return;
        };
        let vor = hash(d);
        ui.push_id(("m_ort", self.wahl), |ui| eingabe::zeigen(ui, d, s, land));
        if vor != hash(d) {
            d.bestaetigt.clear();
            self.gespeichert = None;
        }
        let Some((m, l)) = fem else {
            self.gespeichert = None;
            ui.label("Gesamtmodell mit Basisfällen und häufigen Kombinationen rechnen.");
            return;
        };
        let b = match grundlagen(e, &e.details[self.wahl], s, run, m, l) {
            Ok(x) => x,
            Err(x) => {
                self.gespeichert = None;
                ui.colored_label(ui.visuals().warn_fg_color, x);
                return;
            }
        };
        if b.probe {
            ui.colored_label(
                ui.visuals().warn_fg_color,
                "Synthetische Rechenkontrolle. Keine Projektgeltung.",
            );
        }
        let d = &mut e.details[self.wahl];
        let q = &b.schnitt;
        ui.label(format!(
            "{} · {} / {} · {} Schnittufer",
            q.profil,
            b.land,
            b.region,
            b.stationen.len()
        ));
        ui.small(q.formel);
        for j in 0..2 {
            if q.klasse[j] > 0 {
                ui.label(format!(
                    "Δ{}C = {} MPa · kₛ {:.4} · kf {:.3}",
                    ["σ", "τ"][j],
                    q.klasse[j],
                    q.ks[j],
                    q.kf[j]
                ));
            }
        }
        let key = d.stand(&e.programm, &b);
        if d.bestaetigt != key {
            self.gespeichert = None;
            if ui
                .button("Prüfort und Betriebsprogramm für diesen Lauf bestätigen")
                .clicked()
            {
                d.bestaetigt = key.clone()
            } else {
                return;
            }
        }
        if self.gespeichert.as_ref().is_none_or(|(k, _)| *k != key) {
            let r = auswerten(&e.programm, d, b);
            self.ufer = r.as_ref().map_or(0, |v| v.massgebend);
            self.wert = 0;
            self.streifen = [0; 2];
            self.gespeichert = Some((key, r));
        }
        if let Some((_, r)) = &self.gespeichert {
            match r {
                Ok(x) => bericht(
                    ui,
                    &e.programm,
                    d,
                    s,
                    x,
                    &mut self.ufer,
                    &mut self.wert,
                    &mut self.streifen,
                ),
                Err(x) => {
                    ui.colored_label(ui.visuals().warn_fg_color, x);
                }
            }
        }
    }
}
