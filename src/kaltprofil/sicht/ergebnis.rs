//! Ergebnisansicht des vorhandenen Fachrechners.
use super::*;
pub(super) fn zeigen(
    ui: &mut Ui,
    d: &modell::Ergebnis,
    seite: &mut usize,
    gzt: &mut usize,
    gzg: &mut usize,
    kurve: &mut usize,
) {
    ui.separator();
    ui.strong(format!("{} · {} · η = {}", d.fall, d.kriterium, fmt(d.eta)));
    if d.eta > 1. {
        ui.colored_label(ui.visuals().error_fg_color, "Grenzwert überschritten");
    }
    for text in &d.unvollstaendig {
        ui.colored_label(ui.visuals().error_fg_color, text);
    }
    for text in &d.offen {
        hinweis(ui, text);
    }
    ui.horizontal_wrapped(|ui| {
        for (j, name) in ["Tragfähigkeit", "Gebrauchstauglichkeit", "Querschnitt"]
            .iter()
            .enumerate()
        {
            ui.selectable_value(seite, j, *name);
        }
    });
    match *seite {
        0 => {
            egui::ComboBox::from_id_salt("kalt_uls")
                .selected_text(
                    d.tragfaehigkeit
                        .get(*gzt)
                        .map_or("Fall wählen", |v| v.fall.as_str()),
                )
                .show_ui(ui, |ui| {
                    for (i, q) in d.tragfaehigkeit.iter().enumerate() {
                        ui.selectable_value(gzt, i, format!("{} · η {}", q.fall, fmt(q.eta)));
                    }
                });
            let Some(q) = d.tragfaehigkeit.get(*gzt) else {
                return;
            };
            ui.label(format!(
                "{} · {} m · η = {}",
                q.kriterium,
                fmt(q.x_m),
                fmt(q.eta)
            ));
            let titel = [
                "Ausnutzung",
                "N (kN)",
                "Vy (kN)",
                "Vz (kN)",
                "Mt (kNm)",
                "My (kNm)",
                "Mz (kNm)",
            ];
            *kurve = (*kurve).min(titel.len() - 1);
            ui.horizontal_wrapped(|ui| {
                for (j, t) in titel.iter().enumerate() {
                    ui.selectable_value(kurve, j, *t);
                }
            });
            grafik::verlauf(
                ui,
                titel[*kurve],
                q.verlauf.iter().map(|x| {
                    (
                        x.x_m,
                        if *kurve == 0 {
                            x.eta
                        } else {
                            x.kraefte[*kurve - 1]
                        },
                    )
                }),
                (*kurve == 0).then_some(1.),
            );
            ui.collapsing("Maßgebende Schnittstellen", |ui| {
                for (k, &(i, eta)) in &q.maxima {
                    if let Some(x) = q.verlauf.get(i) {
                        ui.label(format!(
                            "{k} · {:.3} m · {} · η = {}",
                            x.x_m,
                            x.ufer,
                            fmt(eta)
                        ));
                    }
                }
            });
        }
        1 => {
            if d.gebrauch.is_empty() {
                ui.label("Keine Gebrauchskombination vorhanden.");
                return;
            }
            egui::ComboBox::from_id_salt("kalt_sls")
                .selected_text(
                    d.gebrauch
                        .get(*gzg)
                        .map_or("Fall wählen", |v| v.fall.as_str()),
                )
                .show_ui(ui, |ui| {
                    for (i, q) in d.gebrauch.iter().enumerate() {
                        ui.selectable_value(gzg, i, format!("{} · {}", q.art, q.fall));
                    }
                });
            let Some(q) = d.gebrauch.get(*gzg) else {
                return;
            };
            if !q.aktiv {
                hinweis(ui, "Kein Grenzwert für diesen Lastfall hinterlegt.");
            }
            for v in &q.grenzen {
                ui.label(format!(
                    "{} · {} / {} {} · η {} · {}",
                    v.kriterium,
                    fmt(v.wert),
                    fmt(v.grenze),
                    v.einheit,
                    fmt(v.eta),
                    v.regel
                ));
            }
            for (j, titel) in [(1, "Verschiebung y (mm)"), (2, "Verschiebung z (mm)")] {
                grafik::verlauf(ui, titel, q.verlauf.iter().map(|p| (p[0], p[j])), None);
            }
        }
        _ => {
            ui.label("Wirksamer Querschnitt bei Druck");
            grafik::profil(ui, &d.geometrie, Some(&d.wirksam.druck));
            ui.label(format!(
                "Torsionsträgheitsmoment der Mittellinie · {} mm⁴",
                fmt(d.geometrie.tor())
            ));
            for b in &d.wirksam.druck.teile {
                ui.label(format!(
                    "{} · Breite {} mm · ρ = {}",
                    b.teil.titel(),
                    fmt(b.bp),
                    fmt(b.rho)
                ));
            }
            ui.label(format!(
                "{} Iterationen · {} Stäbe im GZG-Modell",
                d.iterationen,
                d.steifigkeiten.len()
            ));
        }
    }
    ui.small("Offene Prüfungen im Rechenbericht beachten. Keine Bemessungsfreigabe.");
}
