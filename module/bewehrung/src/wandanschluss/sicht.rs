use super::*;
use egui::{DragValue, Ui};
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, s: f64) {
    ui.label(name);
    ui.add(DragValue::new(x).speed(s).max_decimals(5));
}
fn beleg(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.add(egui::TextEdit::singleline(x).desired_width(ui.available_width()));
}
fn national(ui: &mut Ui, n: &mut National) {
    ui.strong("AT · Projektwerte nach ÖNORM B 1992-1-1:2018-01-01");
    beleg(ui, "Ausgabe, Abschnitt und Geltung", &mut n.beleg);
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "αct", &mut n.alpha_ct, 0.01);
        zahl(ui, "Verbundbeiwert", &mut n.verbund, 0.01);
        zahl(ui, "η1 horizontal", &mut n.eta[0], 0.01);
        zahl(ui, "η1 vertikal", &mut n.eta[1], 0.01);
        zahl(ui, "α5", &mut n.alpha5, 0.01);
        zahl(ui, "α6", &mut n.alpha6, 0.01);
        zahl(ui, "Dmin / Ø", &mut n.rolle, 0.1);
        zahl(ui, "Hakenende / Ø", &mut n.ende_faktor, 0.1);
        zahl(ui, "Mindestende in mm", &mut n.ende_min, 1.);
        zahl(ui, "As quer / As U", &mut n.querbedarf, 0.01);
    });
}
fn profil(ui: &mut Ui, q: &mut Profil) {
    ui.strong("Gerade Verankerung ab Bemessungsschnitt");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Zug in MPa", &mut q.spannung_zug, 1.);
        zahl(ui, "Druck in MPa", &mut q.spannung_druck, 1.);
        zahl(ui, "Schnitt ab Betonrand in mm", &mut q.schnitt_mm, 1.);
        zahl(ui, "Versatz zur Kante in mm", &mut q.versatz_mm, 1.);
    });
    ui.small("Je Lage wird mindestens der größte Spannungsbetrag des jeweiligen Vorzeichens aus der GZT-Schalenrechnung angesetzt.");
    ui.strong("Steckbügel mit geraden Enden in mm");
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Ø", &mut q.u_mm, 0.5);
        zahl(ui, "Rolle D", &mut q.rolle_mm, 1.);
        zahl(ui, "Achse ab Wandseite", &mut q.achse_mm, 1.);
        zahl(ui, "Stegachse ab Stirnseite", &mut q.stirn_mm, 1.);
        zahl(ui, "Gerader Schenkel", &mut q.schenkel_mm, 1.);
        zahl(ui, "Suchraum ±", &mut q.suchraum_mm, 1.);
        zahl(ui, "Untergrenze ab", &mut q.referenz_mm, 1.);
        zahl(ui, "Kraft je Schenkel in kN", &mut q.kraft_kn, 0.1);
    });
    ui.small("Die Schenkel liegen parallel zur jeweiligen Grundbewehrung. Die angegebene Kraft gilt für die zusätzliche Randverbindung. Sie ersetzt die gerade Verankerung der Grundstäbe nicht.");
}
fn ecken(ui: &mut Ui, q: &mut Diagonal) {
    ui.horizontal_wrapped(|ui| {
        zahl(ui, "Ø", &mut q.d_mm, 0.5);
        zahl(ui, "Gesamtlänge", &mut q.laenge_mm, 5.);
        zahl(ui, "Abstand auf Winkelhalbierender", &mut q.stirn_mm, 1.);
        zahl(ui, "±z ab Mitte", &mut q.z_mm, 1.);
        zahl(ui, "Kraft je Stab in kN", &mut q.kraft_kn, 0.1);
    });
    beleg(ui, "Eckzug und Verankerung ab Riss", &mut q.beleg);
}
fn rand(ui: &mut Ui, r: &mut Rand) {
    ui.horizontal_wrapped(|ui| {
        for n in ["Frei", "Gestützt", "Separates Detail"] {
            ui.selectable_value(&mut r.art, n.into(), n);
        }
    });
    beleg(ui, "Lastabtrag und Randbedingung", &mut r.beleg);
    if r.art == "Frei" {
        ui.horizontal_wrapped(|ui| {
            zahl(ui, "Max. Abstand in mm", &mut r.teilung_mm, 1.);
            zahl(ui, "Eckstahl je Seite in mm²", &mut r.as_mm2, 1.);
            zahl(ui, "Zusätzlicher Längsstab Ø", &mut r.laengs_mm, 0.5);
            zahl(ui, "Abstand ab Kante in mm", &mut r.laengs_abstand_mm, 1.);
        });
        ui.small("Ø 0 verwendet ausschließlich die bereits vorhandenen parallelen Randstäbe. Der Bügel muss die geforderte Stahlfläche auf beiden Seiten umfassen.");
    }
}
fn laden(p: &Plan, b: &Bezug<'_>, pfad: &std::path::Path) -> R<Anlage> {
    let groesse = std::fs::metadata(pfad).map_err(|e| e.to_string())?.len();
    gilt(
        groesse < 32 * 1024 * 1024,
        "Detailbericht größer als 32 MiB.",
    )?;
    let datei = std::fs::read(pfad).map_err(|e| e.to_string())?;
    let mut doc: serde_json::Value = serde_json::from_slice(&datei).map_err(|e| e.to_string())?;
    gilt(
        doc["schema"] == "kionov.rebar-ties/1"
            && doc["designApproved"] == false
            && doc["units"] == "mm / kg / kN / MPa",
        "REBAR-Detailbericht aus Zugband auswählen.",
    )?;
    let nachweis: crate::zugband::Eingabe =
        serde_json::from_value(doc["input"].take()).map_err(|e| e.to_string())?;
    let modelle = nachweis.wandmodelle(p, b)?;
    Ok(Anlage {
        nachweis,
        bindung: b.schluessel(),
        modelle,
    })
}
pub(crate) fn zeigen(ui: &mut Ui, d: &mut Option<Eingabe>, b: &Bezug<'_>, p: &Plan) {
    ui.separator();
    ui.heading("Wandanschlüsse");
    let mut aktiv = d.is_some();
    if ui
        .checkbox(
            &mut aktiv,
            "Enden, Steckbügel, Eckstäbe und S-Haken ausarbeiten",
        )
        .changed()
    {
        *d = aktiv.then(|| Eingabe::neu(b));
    }
    let Some(v) = d else { return };
    ui.label(format!("{} · {} · {}", v.norm, v.region, b.name));
    ui.small("Die Deckungen der äußeren Anschlüsse können kleiner als die Achslagen des Grundrasters sein. Die gewünschte Einrückung der Grundstäbe im Querschnitt festlegen. Randstahl für die Öffnungen zuerst anordnen.");
    ui.horizontal_wrapped(|ui| {
        for (i, t) in ["Deckung −n", "Deckung +n", "Rand und Öffnungen"]
            .iter()
            .enumerate()
        {
            zahl(ui, t, &mut v.deckung_mm[i], 0.5);
        }
    });
    beleg(
        ui,
        "Normausgabe, Geltung und verwendete Abschnitte",
        &mut v.beleg,
    );
    beleg(
        ui,
        "Einzelstäbe, Stahlgüte und Biegeeignung",
        &mut v.werkstoff,
    );
    beleg(
        ui,
        "Verlegeplan, Stand und Montagereihenfolge",
        &mut v.verlegeplan,
    );
    beleg(ui, "Betonierlage, Verdichtung und Verbund", &mut v.betonage);
    beleg(
        ui,
        "Kraftannahmen, Schnitte und Versatzmaß",
        &mut v.kraftquelle,
    );
    if let Some(n) = &mut v.national {
        national(ui, n);
    } else {
        ui.checkbox(&mut v.zug_quer, "Spaltgefährdender Querzug · α5 = 1,5");
        ui.small("DE · Stehend betonierte Wand. Horizontal werden mäßige und vertikal gute Verbundbedingungen verwendet.");
    }
    for i in 0..2 {
        ui.collapsing(
            [
                "Horizontale Stäbe und senkrechte Ränder",
                "Vertikale Stäbe und waagrechte Ränder",
            ][i],
            |ui| profil(ui, &mut v.profile[i]),
        );
    }
    ui.collapsing("Querhaken an den oben gewählten Positionen",|ui|{
        let q=&mut v.quer;
        ui.horizontal_wrapped(|ui|{
            zahl(ui,"Rolle D in mm",&mut q.rolle_mm,1.);
            zahl(ui,"Gerades Ende in mm",&mut q.ende_mm,1.);
            zahl(ui,"Kraft je Haken in kN",&mut q.kraft_kn,0.1);
            zahl(ui,"Entlang des Stabes ± mm",&mut q.verschieben_mm,1.);
        });
        beleg(ui,"180°-S-Haken und Einbau",&mut q.beleg);
        ui.small("Der Suchraum 0 fixiert die Positionen. Zulässige Verschiebungen bleiben auf demselben Stabpaar. Ausgeführt werden die im Ergebnis gezeigten Positionen.");
    });
    if b.kontur.len() > 1 {
        let mut aktiv = v.ecke.is_some();
        if ui
            .checkbox(&mut aktiv, "Beidseitige Eckdiagonalen an Öffnungen")
            .changed()
        {
            v.ecke = aktiv.then(Diagonal::default);
        }
        if let Some(q) = &mut v.ecke {
            ecken(ui, q);
        }
    }
    let mut kopie = None;
    for r in &mut v.raender {
        ui.collapsing(format!("{} · {}", text(r.ring, r.nr), r.art), |ui| {
            rand(ui, r);
            if ui
                .button("Auf weitere leere Kanten derselben Kontur übertragen")
                .clicked()
            {
                kopie = Some(r.clone());
            }
        });
    }
    if let Some(q) = kopie {
        for r in v
            .raender
            .iter_mut()
            .filter(|r| r.art.is_empty() && r.ring == q.ring)
        {
            let nr = r.nr;
            *r = q.clone();
            r.nr = nr;
        }
    }
    ui.strong("D-Bereiche");
    let id = ui.make_persistent_id("zugbandbezug");
    if ui.button("Zugbandbericht aus REBAR zuordnen").clicked() {
        if let Some(pfad) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        {
            let status = match laden(p, b, &pfad) {
                Ok(q) => {
                    v.d_bereiche = Some(q);
                    String::new()
                }
                Err(m) => m,
            };
            ui.data_mut(|d| d.insert_temp(id, status));
        }
    }
    if let Some(m) = ui
        .data(|d| d.get_temp::<String>(id))
        .filter(|m| !m.is_empty())
    {
        ui.colored_label(ui.visuals().error_fg_color, m);
    }
    if let Some(q) = &v.d_bereiche {
        for t in &q.modelle {
            ui.label(t);
        }
        if ui.button("Zugbandbezug entfernen").clicked() {
            v.d_bereiche = None;
        }
    }
}
fn biegung(ui: &mut Ui, e: &Ergebnis) {
    let buegel = e
        .staebe
        .iter()
        .filter(|s| s.form == "Steckbügel")
        .collect::<Vec<_>>();
    let haken = e
        .staebe
        .iter()
        .filter(|s| s.form == "S-Haken")
        .collect::<Vec<_>>();
    let anzahl = buegel.len() + haken.len();
    if anzahl == 0 {
        return;
    }
    let key = ui.make_persistent_id("wandanschluss_stelle");
    let mut nr = ui
        .data(|d| d.get_temp::<usize>(key))
        .unwrap_or(1)
        .clamp(1, anzahl);
    ui.horizontal_wrapped(|ui| {
        if !haken.is_empty() && ui.button("Erster S-Haken").clicked() {
            nr = 1;
        }
        if !buegel.is_empty() && ui.button("Erster Steckbügel").clicked() {
            nr = haken.len() + 1;
        }
        ui.add(egui::Slider::new(&mut nr, 1..=anzahl).text("Stab"));
    });
    ui.data_mut(|d| d.insert_temp(key, nr));
    let (s, q) = if nr <= haken.len() {
        (haken[nr - 1], e.quer.get(nr - 1))
    } else {
        (buegel[nr - haken.len() - 1], None)
    };
    ui.strong(format!(
        "Pos. {} · {} · Ø {} · D {} mm · L {} mm",
        s.pos,
        s.form,
        z(s.d),
        z(s.rolle_mm.unwrap_or_default()),
        z(s.mm)
    ));
    let grenze = |i: usize| {
        s.lokal_mm
            .iter()
            .map(|p| p[i])
            .fold([f64::INFINITY, f64::NEG_INFINITY], |[a, b], p| {
                [a.min(p), b.max(p)]
            })
    };
    let [x0, x1] = grenze(0);
    let [y0, y1] = grenze(1);
    let [z0, z1] = grenze(2);
    let (j, l, r) = if x1 - x0 > y1 - y0 {
        (0, x0, x1)
    } else {
        (1, y0, y1)
    };
    let breite = ui.available_width().min(660.).max(40.);
    let (feld, _) = ui.allocate_exact_size(egui::vec2(breite, 192.), egui::Sense::hover());
    if ui.is_rect_visible(feld) {
        let k = ((breite as f64 - 18.) / (r - l + s.d)).min(161. / (z1 - z0 + s.d));
        let punkt = |p: Ort| {
            feld.center()
                + egui::vec2(
                    ((p[j] - (l + r) * 0.5) * k) as f32,
                    (((z0 + z1) * 0.5 - p[2]) * k) as f32,
                )
        };
        let mal = ui.painter_at(feld);
        let c = egui::Color32::from_rgb(0, 116, 112);
        let d = (s.d * k) as f32;
        mal.add(egui::Shape::line(
            s.lokal_mm.iter().copied().map(punkt).collect(),
            egui::Stroke::new(d.max(1.0), c),
        ));
        if let Some(q) = q {
            for (p, d) in q.tragstaebe {
                mal.circle_filled(
                    punkt(p),
                    (d * k * 0.5) as f32,
                    egui::Color32::from_rgb(206, 112, 23),
                );
            }
        }
    }
    ui.small(format!(
        "Stabebene {} / n · Oberseite der Skizze entspricht +n",
        ["x", "y"][j]
    ));
    if let Some(q) = q {
        ui.label(format!(
            "Haken {} · Tragstäbe Pos. {} / {} · Achse x {} und y {} mm · um {} mm verschoben",
            q.nr,
            q.umfasst[0],
            q.umfasst[1],
            z(q.ist_mm[0]),
            z(q.ist_mm[1]),
            z(q.versatz_mm)
        ));
        ui.label(format!(
            "Rolle mindestens {} mm · Zugkraft {} kN · Grenzkraft {} kN",
            z(q.rolle_min_mm),
            z(e.haken_kraft_kn),
            z(q.tragkraft_kn)
        ));
    } else {
        let j = 2 * (nr - haken.len() - 1);
        for q in e.stoss.iter().skip(j).take(2) {
            ui.label(format!("{} · bei {} mm · {}n · Grundstab {} · Übergreifung {} / {} mm · licht {} mm · Nachbar {} mm · {} Querstäbe",text(q.ring,q.kante),z(q.achse_mm),["−","+"][q.seite],q.grund_nr,z(q.vorhanden_mm),z(q.erforderlich_mm),z(q.licht_mm),q.nachbar_mm.map(z).unwrap_or_else(||"–".into()),q.querstaebe));
        }
    }
}
pub(crate) fn anzeigen(ui: &mut Ui, e: &Ergebnis) {
    ui.heading("Wandanschlüsse");
    ui.label(format!(
        "{} Verankerungen · {} Übergreifungen · {} S-Haken · {} Positionen · {} kg",
        e.enden.len(),
        e.stoss.len(),
        e.quer.len(),
        e.positionen.len(),
        z(e.kg)
    ));
    for t in &e.fehler {
        ui.colored_label(ui.visuals().error_fg_color, t);
    }
    for t in &e.offen {
        ui.label(t);
    }
    for r in &e.raender {
        ui.label(format!(
            "{} · {} · {} U-Bügel · s max. {} / {} mm · Eckstahl {} / {} mm²",
            text(r.ring, r.kante),
            r.art,
            r.buegel,
            z(r.max_ist_mm),
            z(r.teilung_mm),
            z(r.mindestflaeche_mm2[0]),
            z(r.mindestflaeche_mm2[1])
        ));
    }
    ui.collapsing("Grundstäbe und Übergreifungen", |ui| {
        for (i, n) in LAGEN.iter().enumerate() {
            let a = e.enden.iter().filter(|a| a.lage == i).collect::<Vec<_>>();
            if let Some(q) = a
                .iter()
                .min_by(|a, b| a.nutzbar_mm.total_cmp(&b.nutzbar_mm))
            {
                ui.label(format!(
                    "{n} · {} Enden · kleinste Länge {} mm · lbd Zug / Druck {} / {} mm",
                    a.len(),
                    z(q.nutzbar_mm),
                    z(q.zug.lbd),
                    z(q.druck.lbd)
                ));
            }
        }
        for q in &e.horizontal {
            ui.label(format!(
                "{} · {} · horizontal {} / {} mm²/m",
                q.name,
                LAGEN[2 * q.seite],
                z(q.vorhanden),
                z(q.erforderlich)
            ));
        }
    });
    ui.collapsing("Einzelne S-Haken und Steckbügel ansehen", |ui| {
        biegung(ui, e)
    });
    ui.collapsing("Biegeliste", |ui| {
        for q in &e.positionen {
            ui.label(format!(
                "Pos. {} · {} × {} Ø {} · {} mm · {} kg · {}",
                q.pos,
                q.anzahl,
                q.form,
                z(q.d_mm),
                z(q.laenge_mm),
                z(q.kg),
                q.bezug
            ));
        }
    });
}
