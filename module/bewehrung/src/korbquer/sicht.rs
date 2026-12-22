use super::*;
use eframe::egui::{self, Ui};
fn text(ui: &mut Ui, l: &str, t: &mut String) {
    ui.horizontal_wrapped(|ui| {
        ui.label(l);
        ui.add(
            egui::TextEdit::singleline(t)
                .desired_width(255.)
                .char_limit(1024)
                .hint_text("Beleg ergänzen"),
        );
    });
}
fn zahl(ui: &mut Ui, l: &str, x: &mut f64) {
    ui.label(l);
    ui.add(egui::DragValue::new(x).speed(0.1).max_decimals(6));
}
pub(in crate::stuetzenkorb) fn eingabe(ui: &mut Ui, s: &mut Stuetze) {
    let mut aktiv = s.quer.is_some();
    if ui
        .checkbox(
            &mut aktiv,
            "Vertiefte Prüfung · Querkraft, Torsion, Halterung und Anschlüsse",
        )
        .changed()
    {
        s.quer = aktiv.then(|| Eingabe {
            profil: s.daten.modell.regel.clone(),
            ..Default::default()
        })
    }
    let Some(q) = &mut s.quer else { return };
    let d = &s.daten;
    ui.label("Rechteckquerschnitt · senkrechte Bügel · alle gleichzeitigen STR-Schnitte. Kräfte in kN, Spannungen in MPa, Maße in mm.");
    text(ui, "Nationale Norm und Ausgabe", &mut q.profil);
    text(
        ui,
        "Abschnitte, Anwendungsbereich und Beiwerte",
        &mut q.beleg,
    );
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "cot θ", &mut q.cot);
        if d.modell.land == "AT" {
            zahl(ui, "cot θ max", &mut q.cot_max);
            zahl(ui, "ν Torsion", &mut q.nu_t);
            zahl(ui, "tef", &mut q.tef)
        }
    });
    ui.label("Die Grundzugspannung muss N, My, Mz, Imperfektionen und Theorie II. Ordnung für alle Längsstäbe und Kombinationen abdecken.");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "σs,Zug vor V und T", &mut q.sigma_zug);
        zahl(ui, "Haltekraft je Bogen", &mut q.halter_kn)
    });
    text(
        ui,
        "Quelle und Rechenstand für Stahlspannung und Haltekraft",
        &mut q.laengs,
    );
    ui.checkbox(
        &mut q.ring,
        "Außenbügel als geschweißten geschlossenen Sonderring verlegen",
    );
    if q.ring {
        ui.label("Naht nach dem Biegen, abwechselnd Seite z− / z+. Außen ohne Haken, separate Schlossstäbe entfernen. Hakenende gilt für Rückhänger.");
        ui.horizontal_wrapped(|ui| zahl(ui, "Nahtwiderstand je Ring", &mut q.naht_kn));
    } else {
        ui.label("135° mit getrennter Öffnung · jeder Haken muss einen anliegenden Längsstab umfassen. Kein geschlossener Torsionsfluss.");
    }
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Rolle min", &mut q.rolle_min);
        zahl(ui, "Hakenende min", &mut q.haken_min)
    });
    text(ui, "Detail, Schließform und Zulässigkeit", &mut q.schluss);
    for (i, a) in q.enden.iter_mut().enumerate() {
        ui.push_id(i, |ui| {
            ui.strong(["Fuß · Anschlusskörper", "Kopf · Anschlusskörper"][i]);
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "b", &mut a.breite);
                zahl(ui, "h", &mut a.hoehe);
                zahl(ui, "Versatz Mitte y", &mut a.versatz[0]);
                zahl(ui, "z", &mut a.versatz[1]);
                zahl(ui, "Deckung min", &mut a.stirn)
            });
            ui.horizontal_wrapped(|ui| {
                zahl(ui, "fctd", &mut a.fctd);
                zahl(ui, "η1", &mut a.eta1);
                zahl(ui, "Faktor Querzug", &mut a.quer);
                zahl(ui, "Rückhalt je Stab kN", &mut a.querhalt_kn)
            });
            text(ui, "Anschluss, Verbund und Rückhaltnachweis", &mut a.beleg);
        });
    }
}
