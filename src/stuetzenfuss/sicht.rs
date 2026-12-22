use super::*;
use eframe::egui::{self, ComboBox, DragValue, Ui};
mod zeichnung;

#[derive(Default)]
pub struct Sicht {
    id: String,
    fall: usize,
    anker: usize,
    gespeichert: Option<(String, R<Ergebnis>)>,
}
fn zahl(ui: &mut Ui, name: &str, x: &mut f64, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        ui.add(DragValue::new(x).speed(schritt).max_decimals(5));
    });
}
fn text(ui: &mut Ui, name: &str, x: &mut String) {
    ui.label(name);
    ui.text_edit_singleline(x);
}
fn paar(ui: &mut Ui, name: &str, x: &mut Ort, schritt: f64) {
    ui.horizontal_wrapped(|ui| {
        ui.label(name);
        for (i, p) in x.iter_mut().enumerate() {
            ui.label(["u", "v"][i]);
            ui.add(DragValue::new(p).speed(schritt).max_decimals(3));
        }
    });
}
fn werkstoff(ui: &mut Ui, v: &mut Stahl) {
    ui.horizontal_wrapped(|ui| {
        for s in ["S235", "S275", "S355", "S460"] {
            ui.selectable_value(&mut v.sorte, s.into(), s);
        }
    });
    zahl(ui, "Streckgrenze fy [MPa]", &mut v.fy_mpa, 1.);
    zahl(ui, "Zugfestigkeit fu [MPa]", &mut v.fu_mpa, 1.);
    zahl(ui, "Werte gültig bis [mm]", &mut v.bis_mm, 1.);
    text(
        ui,
        "Erzeugnisnorm, Ausgabe und Dickenbereich",
        &mut v.zeugnis,
    );
}
impl Fuss {
    pub(super) fn vorschlag(t: &Körper, land: &str) -> Self {
        let de = land == "DE";
        let s = Stahl {
            sorte: ["S235", "S275", "S355", "S460"]
                .into_iter()
                .find(|x| t.material.contains(x))
                .unwrap_or_default()
                .into(),
            ..Default::default()
        };
        let abstand = t.b * 700.;
        let hoehe = t.h * 1000. + 110.;
        let profil = t
            .stahlprofil
            .as_ref()
            .and_then(|x| x.brandwerte(t.b, t.h, 235.).ok());
        Self {
            land: land.into(),
            profil: s,
            b_mm: t.b * 1000. + 140.,
            l_mm: hoehe + 120.,
            t_mm: 50.,
            a_gurt_mm: 6.,
            a_steg_mm: profil.map_or(5., |x| 5_f64.min((x.steg_mm / 2_f64.sqrt()).floor())),
            raster_mm: [abstand, hoehe],
            loch_mm: 22.,
            werte: Parameter {
                gamma_m0: if de { 1. } else { 0. },
                gamma_m2: if de { 1.25 } else { 0. },
                gamma_c_anker: if de { 1.5 } else { 0. },
                alpha_cc: if de { 0.85 } else { 0. },
                gamma_c: if de { 1.5 } else { 0. },
                gamma_s: if de { 1.15 } else { 0. },
                gamma_ms_n: 1.4,
                gamma_ms_v: 1.5,
                ..Default::default()
            },
            beton: Beton {
                seiten_mm: [
                    t.b * 500. + 300.,
                    t.b * 500. + 300.,
                    hoehe / 2. + 300.,
                    hoehe / 2. + 300.,
                ],
                h_mm: 500.,
                fck_mpa: 30.,
                c_nom_mm: 35.,
                ec_mpa: 30000.,
                tiefe_bettung_mm: 250.,
                t_moertel_mm: 8.,
                f_moertel_mpa: 40.,
                fyk_bewehrung_mpa: 500.,
                ..Default::default()
            },
            ..Default::default()
        }
    }
}
fn parameter(ui: &mut Ui, v: &mut Fuss) {
    if v.land == "DE" {
        ui.small("Erste Generation · DIN EN 1992-4 mit NA 2019-04. DIN EN 1993-1-8 mit NA 2020-11 ist ein früherer Stand. Anwendbarkeit am Projektort prüfen.");
    } else {
        ui.small("Erste Generation · ÖNORM EN 1992-4 und ÖNORM B 1992-4:2021-08-15, ÖNORM B 1993-1-8:2015-11-01. Österreichische Beiwerte und Anwendbarkeit mit Fundstelle belegen.");
    }
    text(
        ui,
        "Geltung im Bundesland und Bemessungssituation",
        &mut v.gelten,
    );
    let p = &mut v.werte;
    ui.strong("Beton und Bewehrung");
    zahl(ui, "αcc", &mut p.alpha_cc, 0.01);
    zahl(ui, "γC", &mut p.gamma_c, 0.01);
    zahl(ui, "γS für Bewehrung", &mut p.gamma_s, 0.01);
    text(
        ui,
        "EC2-1-1 mit Nationalem Anhang und Abschnitt",
        &mut p.ec2,
    );
    ui.strong("Stahl und Schweißung");
    zahl(ui, "γM0", &mut p.gamma_m0, 0.01);
    zahl(ui, "γM2", &mut p.gamma_m2, 0.01);
    zahl(
        ui,
        "βw · größere Untergrenze der Stahlpaarung",
        &mut p.beta_w,
        0.01,
    );
    zahl(
        ui,
        "Erforderliche Mindestkehlnaht [mm]",
        &mut p.min_a_mm,
        0.1,
    );
    text(
        ui,
        "EC3-1-8 mit nationaler Ausgabe und Abschnitten für Fußplatte und Nähte",
        &mut p.ec3,
    );
    ui.strong("Verankerung");
    zahl(
        ui,
        "γc für Ankerbeton vor γinst",
        &mut p.gamma_c_anker,
        0.01,
    );
    zahl(ui, "γMs für Ankerzug", &mut p.gamma_ms_n, 0.01);
    zahl(
        ui,
        "γMs für Ankerquerlast und Biegung",
        &mut p.gamma_ms_v,
        0.01,
    );
    text(
        ui,
        "EC2-4 mit nationaler Festlegung und Bezug zur ETA",
        &mut p.verankerung,
    );
}
fn beton_eingabe(ui: &mut Ui, b: &mut Beton, kopf: bool) {
    ui.label("Gerissener, bewehrter Normalbeton ohne Fasern");
    ui.horizontal_wrapped(|ui| {
        for f in [20., 25., 30., 35., 40., 45., 50.] {
            ui.selectable_value(&mut b.fck_mpa, f, format!("C{f}"));
        }
    });
    zahl(ui, "Dicke h [mm]", &mut b.h_mm, 5.);
    zahl(ui, "Nennbetondeckung [mm]", &mut b.c_nom_mm, 1.);
    ui.label("Sockelränder ab Plattenmitte [mm]");
    for (name, c) in ["−u", "+u", "−v", "+v"].into_iter().zip(&mut b.seiten_mm) {
        zahl(ui, name, c, 5.);
    }
    ui.separator();
    zahl(
        ui,
        "Mörteldicke [mm] · 0 bei Direktkontakt",
        &mut b.t_moertel_mm,
        0.5,
    );
    zahl(
        ui,
        "Druckfestigkeit des Mörtels [MPa]",
        &mut b.f_moertel_mpa,
        1.,
    );
    ui.checkbox(
        &mut b.rau,
        "Raue Betonoberfläche und vollflächige Unterfütterung",
    );
    zahl(ui, "Betonmodul Ec [MPa]", &mut b.ec_mpa, 100.);
    zahl(
        ui,
        "Rechnerische Bettungstiefe [mm]",
        &mut b.tiefe_bettung_mm,
        5.,
    );
    ui.small("Bettung Ec / Tiefe und Ankersteifigkeit 210 000 As / (hef + Mörtel + Platte). Beide Ansätze für die tatsächliche Montage belegen.");
    text(
        ui,
        "Untergrund, Bewehrung, Mörtel und Bettung",
        &mut b.beleg,
    );
    if kopf {
        ui.strong("Spaltzug nach ETA-02/0006");
        zahl(ui, "Streckgrenze fyk [MPa]", &mut b.fyk_bewehrung_mpa, 10.);
        paar(
            ui,
            "Wirksame Bewehrung je Richtung [mm²]",
            &mut b.spalt_mm2,
            5.,
        );
        zahl(
            ui,
            "Nachgewiesene Rissbreite wk [mm]",
            &mut b.rissbreite_mm,
            0.01,
        );
        text(
            ui,
            "Bewehrungsplan und Rissbreitennachweis",
            &mut b.spalt_beleg,
        );
    }
}
fn fremd(ui: &mut Ui, a: &mut Anker) {
    ui.small("Nur drehmomentkontrollierte Spreizanker ohne Kopf oder Verbundwirkung. Sämtliche Leistungen für das konkrete Produkt im gerissenen Beton bei gegebener Klemmdicke und Einbindetiefe erfassen.");
    text(ui, "Handelsname und Größe", &mut a.name);
    text(ui, "ETA-Nummer, Stand und Tabellen", &mut a.beleg);
    for (name, x) in [
        ("fck für diese ETA-Auswertung [MPa]", &mut a.fck_mpa),
        ("Klemmdicke inklusive Mörtel [mm]", &mut a.fix_mm),
        ("Loch im Anbauteil [mm]", &mut a.df_mm),
        ("Gewinde d = dnom [mm]", &mut a.d_mm),
        ("Spannungsquerschnitt As [mm²]", &mut a.as_mm2),
        ("Streckgrenze fyk [MPa]", &mut a.fyk_mpa),
        ("Zugfestigkeit fuk [MPa]", &mut a.fuk_mpa),
        ("Scheibe Ø [mm]", &mut a.scheibe_mm),
        ("Scheibendicke [mm]", &mut a.scheibe_t_mm),
        ("Mutterhöhe [mm]", &mut a.mutter_mm),
        ("Einbindetiefe hef [mm]", &mut a.hef_mm),
        ("Wirksame Länge lf [mm]", &mut a.lf_mm),
        ("Gesamttiefe hnom [mm]", &mut a.hnom_mm),
        ("Bolzenüberstand ab Beton [mm]", &mut a.ueberstand_mm),
        ("Montagemoment [Nm]", &mut a.max_nm),
        ("Mindestdicke hmin [mm]", &mut a.hmin_mm),
        ("Minimaler Randabstand [mm]", &mut a.cmin_mm),
        ("Minimaler Achsabstand [mm]", &mut a.smin_mm),
        ("ccr,N [mm]", &mut a.ccr_n_mm),
        ("ccr,sp für hmin [mm]", &mut a.ccr_sp_mm),
        ("Stahl NRk,s [kN]", &mut a.nrks_kn),
        ("Stahl V⁰Rk,s [kN]", &mut a.vrks0_kn),
        ("Biegung M⁰Rk,s [Nm]", &mut a.mrks0_nm),
        ("Herausziehen NRk,p [kN]", &mut a.nrkp_kn),
        (
            "Spalten N⁰Rk,sp [kN], 0 für untere Abschätzung",
            &mut a.nrksp0_kn,
        ),
    ] {
        zahl(ui, name, x, 0.1)
    }
    for (name, x) in [
        ("kcr,N", &mut a.kcr_n),
        ("k₇", &mut a.k7),
        ("k₈", &mut a.k8),
        ("γinst bei Zug", &mut a.gamma_inst),
        ("γMs,N laut ETA", &mut a.gamma_ms_n),
        ("γMs,V laut ETA", &mut a.gamma_ms_v),
    ] {
        zahl(ui, name, x, 0.01);
    }
}

fn produkt_eingabe(ui: &mut Ui, v: &mut Fuss) {
    ui.horizontal_wrapped(|ui| {
        if ui
            .selectable_label(
                matches!(v.produkt, Produkt::Hpm(_)),
                "Einbetonierter Kopfbolzen",
            )
            .clicked()
            && !matches!(v.produkt, Produkt::Hpm(_))
        {
            v.produkt = Produkt::Hpm(20);
            v.loch_mm = 22.;
        }
        if ui
            .selectable_label(
                matches!(v.produkt, Produkt::Spreiz(_)),
                "Spreizanker mit eigener ETA",
            )
            .clicked()
            && !matches!(v.produkt, Produkt::Spreiz(_))
        {
            v.produkt = Produkt::Spreiz(Box::default());
        }
    });
    let d = match &mut v.produkt {
        Produkt::Hpm(d) => {
            ui.strong(produkt::HPM);
            ui.small("Allgemeine Montage nach Bild 1 in trockenen Innenräumen, Bewehrungsstahl B500B, Standardscheibe. Höchstwert des Montagemoments beachten.");
            ui.horizontal_wrapped(|ui| {
                for x in [16, 20, 24, 30, 39] {
                    if ui.selectable_value(d, x, format!("{x} L")).changed() {
                        v.loch_mm = x as f64 + if x > 24 { 3. } else { 2. };
                    }
                }
            });
            Some(*d)
        }
        Produkt::Spreiz(x) => {
            fremd(ui, x);
            None
        }
    };
    if let Some(a) = d.and_then(|d| Anker::hpm(d, v).ok()) {
        ui.label(format!(
            "hef {:.0} · hnom {:.0} · hmin {:.0} · cmin {:.0} · smin {:.0} mm",
            a.hef_mm, a.hnom_mm, a.hmin_mm, a.cmin_mm, a.smin_mm
        ));
        ui.label(format!(
            "Überstand {:.0} mm · höchstens {:.0} Nm · As {:.0} mm² · Ah {:.0} mm²",
            a.ueberstand_mm, a.max_nm, a.as_mm2, a.kopf_mm2
        ));
        ui.label(format!(
            "NRk,s {:.1} · NRk,p {:.1} · V⁰Rk,s {:.1} kN · M⁰Rk,s {:.0} Nm",
            a.nrks_kn, a.nrkp_kn, a.vrks0_kn, a.mrks0_nm
        ));
    }
}
fn eingaben(ui: &mut Ui, v: &mut Fuss) {
    ui.collapsing("Fußplatte, Ankerbild und Nähte",|ui|{
        zahl(ui,"Breite u [mm]",&mut v.b_mm,1.);
        zahl(ui,"Länge v [mm]",&mut v.l_mm,1.);
        zahl(ui,"Plattendicke [mm]",&mut v.t_mm,1.);
        zahl(ui,"Gurtnaht a [mm]",&mut v.a_gurt_mm,0.1);
        zahl(ui,"Stegnaht a [mm]",&mut v.a_steg_mm,0.1);
        paar(ui,"Achsabstände [mm]",&mut v.raster_mm,1.);
        zahl(ui,"Normales Rundloch d₀ [mm]",&mut v.loch_mm,0.5);
        ui.small("Zwei Reihen außerhalb der Flansche mit je zwei Ankern. Acht gerade Kehlnähte, je ein Endabzug a. Die Stützenmitte ist die Plattenmitte.");
    });
    ui.collapsing("Stützenstahl", |ui| werkstoff(ui, &mut v.profil));
    ui.collapsing("Plattenstahl", |ui| werkstoff(ui, &mut v.platte));
    ui.collapsing("Beton, Mörtel und Spaltzug", |ui| {
        beton_eingabe(ui, &mut v.beton, matches!(v.produkt, Produkt::Hpm(_)))
    });
    ui.collapsing("Produkt und Einbindetiefe", |ui| produkt_eingabe(ui, v));
    ui.collapsing("Landeswerte und Normausgaben", |ui| parameter(ui, v));
    ui.collapsing("Ausführung und Steifigkeit",|ui|{
        text(ui,"Detailplan, Fugen, Einwirkungen und Bezugsebenen",&mut v.bestandsplan);
        text(ui,"Montage nach ETA, Umgebung, Achs- und Randabstände einschließlich aller Nebenbedingungen",&mut v.montage);
        text(ui,"Steifigkeit, Kontakt, Verankerung und Abstützeffekte nach EN 1992-4 Abschnitt 6.2.1",&mut v.steifigkeit);
        ui.checkbox(&mut v.steif_bestaetigt,"Lineare Dehnungsverteilung und vernachlässigbare Plattenverformung belegt. Keine zusätzlichen Abstützkräfte im angesetzten Lastbereich.");
        ui.checkbox(&mut v.randbedingungen,"Eine Stütze, vier gleiche Anker, vollflächig untergossen oder plan aufliegend. Keine weiteren Ankergruppen oder Fugen im Einflussbereich. Montage, Ränder und Material nach ETA geprüft. Keine Reibung oder Rückhängebewehrung angesetzt.");
    });
}
fn prozent(ui: &mut Ui, bez: &str, x: f64) {
    let farbe = if x > 1. {
        ui.visuals().error_fg_color
    } else {
        ui.visuals().text_color()
    };
    ui.colored_label(farbe, format!("{bez} · {:.2} %", 100. * x));
}
fn nachweise(ui: &mut Ui, v: &Fuss, r: &Ergebnis, fall: &mut usize, anker: &mut usize) {
    ui.separator();
    ui.strong("GZT · Fachprüfung offen");
    if r.faelle.iter().any(|k| !k.offen.is_empty()) {
        ui.colored_label(ui.visuals().warn_fg_color,"Teilnachweise. Das Maximum umfasst nur die berechenbaren Vergleiche. Offene Punkte am Ende beachten.");
    }
    let oben = &r.faelle[r.index];
    prozent(
        ui,
        &format!("Maßgebend {} · {}", oben.wirkung.fall, oben.massgebend),
        r.ausnutzung,
    );
    ComboBox::from_id_salt("sf_fall")
        .selected_text(&r.faelle[*fall].wirkung.fall)
        .show_ui(ui, |ui| {
            for (i, k) in r.faelle.iter().enumerate() {
                ui.selectable_value(
                    fall,
                    i,
                    format!("{} · {:.1} %", k.wirkung.fall, 100. * k.ausnutzung),
                );
            }
        });
    let f = &r.faelle[*fall];
    let w = &f.wirkung;
    let k = &f.kontakt;
    let p = &r.aufbau;
    let b = &f.verankerung;
    let h = &f.stahl;
    prozent(ui, &f.massgebend, f.ausnutzung);
    let status = if k.druck_kn < TOL {
        if k.zug_kn > TOL {
            "Vollständig abgehoben"
        } else {
            "Keine Normallast"
        }
    } else if k.druckflaeche_mm2 < k.flaeche_mm2 * (1. - 1e-8) {
        "Teilkontakt"
    } else {
        "Volle wirksame Druckfläche"
    };
    ui.strong(format!(
        "{status} · pmax {:.2} / {:.2} MPa",
        k.max_mpa, p.fjd_mpa
    ));
    ui.label(format!(
        "Druck {:.2} kN · Zug {:.2} kN · Abheben bis {:.3} mm",
        k.druck_kn, k.zug_kn, k.abheben_mm
    ));
    zeichnung::bild(ui, v, r, f, anker);
    ui.horizontal_wrapped(|ui| {
        for i in 0..4 {
            ui.selectable_value(anker, i, format!("Anker {}", i + 1));
        }
    });
    let a = &k.anker[*anker];
    ui.label(format!(
        "u {:+.1} · v {:+.1} mm · Zug {:.2} kN · Querlast {:.2} kN",
        a.ort_mm[0],
        a.ort_mm[1],
        a.zug_kn,
        ort(a.quer_kn)
    ));
    ui.small(format!(
        "Vu {:+.2} · Vv {:+.2} kN · Weg {:+.4} mm, positiv bei Druck",
        a.quer_kn[0], a.quer_kn[1], a.weg_mm
    ));
    for text in &f.offen {
        ui.colored_label(ui.visuals().warn_fg_color, text);
    }
    ui.collapsing("Kombination, Auflagerreaktion und Vorzeichen", |ui| {
        ui.label(KONVENTION);
        ui.label(format!("Faktoren {:?}", w.faktoren));
        for (text, [a, b, c, d, e, f]) in [
            ("Reaktion global", w.reaktion),
            ("Lokale Last oben", w.oben),
            ("Lokale Last unten", k.last_unten),
        ] {
            ui.label(format!(
                "{text} · {a:+.3} / {b:+.3} / {c:+.3} kN · {d:+.3} / {e:+.3} / {f:+.3} kNm"
            ));
        }
        ui.small(format!(
            "Rest im Gebäudemodell {:.2e}. Nicht als STR ausgewertet {:?}",
            w.fem_rest, r.bezug.ausgelassen
        ));
    });
    ui.collapsing("Kontaktgleichgewicht", |ui| {
        ui.label(format!(
            "fcd {:.3} · βj {:.3} · fjd {:.3} MPa · c {:.1} mm",
            p.fcd_mpa, p.beta_j, p.fjd_mpa, p.c_mm
        ));
        ui.label(format!(
            "Aeff {:.0} · aktiv {:.0} mm² · Lochabzug mit umschreibenden Quadraten",
            k.flaeche_mm2, k.druckflaeche_mm2
        ));
        ui.label(format!(
            "Bettung {:.2} N/mm³ · Zugfeder {:.2} kN/mm",
            k.lager_n_mm3, k.anker_kn_mm
        ));
        ui.label(format!(
            "Druckpunkt {:?} · Zugpunkt {:?} mm",
            k.mitte_mm.map(|p| p.map(|x| (x * 10.).round() / 10.)),
            k.zugmitte_mm.map(|p| p.map(|x| (x * 10.).round() / 10.))
        ));
        ui.label(format!(
            "{} Iterationen · Restkraft {:.1e} kN · Momente {:.1e} / {:.1e} kNm",
            k.iterationen, k.rest_kn_knm[0], k.rest_kn_knm[1], k.rest_kn_knm[2]
        ));
    });
    if let Some(c) = &h.paar {
        ui.collapsing("Stützenkomponenten nach 6.2.8",|ui|{
            if k.mit_steg&&w.oben[0]>=0.{
                ui.label("Reine Druckkraft · beide Gurte und Steg ohne Überdeckung");
            }else{
                ui.label(format!("{} · Seite −v {:+.2} kN · Seite +v {:+.2} kN",c.lage,c.kraft_kn[0],c.kraft_kn[1]));
                ui.small("Druck positiv. Kräftepaar für N und Mu nach Tabelle 6.7, getrennt von den elastischen Ankerlasten.");
                ui.label(format!("zC {:.1} · zT {:.1} mm · FC,Rd {:.2} · FT,Rd {:.2} kN",c.zc_mm,c.zt_mm,c.fc_kn,c.ft_kn));
                ui.label(format!("Stegzug · beff {:.1} mm · ω {:.3} · FT,wc,Rd {:.2} kN",c.beff_mm,c.omega,c.ft_wc_kn));
                if let Some(m)=c.mj_rd_knm{ui.label(format!("|Mu| {:.2} · Grenze auf der N/Mu-Lastgeraden {:.2} kNm",c.moment_knm.abs(),m));}
            }
            ui.small(format!("Spannungsanteil schwache Achse {:.2} MPa · Schubhülle {:.2} MPa",c.sigma_quer_mpa,c.tau_mpa));
        });
    }
    ui.collapsing("T-Stummel, Platte und Nahtgruppe", |ui| {
        ui.label(format!(
            "mx {:.1} · n {:.1} · ℓeff,1 {:.1} · ℓeff,2 {:.1} mm",
            p.mx_mm, p.n_mm, p.leff1_mm, p.leff2_mm
        ));
        ui.label(format!(
            "Lb {:.1} · Lb* {:.1} mm · {}",
            p.lb_mm,
            p.lb_stern_mm,
            if p.lb_mm > p.lb_stern_mm {
                "ohne Abstützung"
            } else {
                "Abstützung möglich"
            }
        ));
        ui.label(format!(
            "Modi 1 / 2 / 3 · {:.2} / {:.2} / {:.2} kN · 1–2 {:.2} kN",
            p.ft1_kn, p.ft2_kn, p.ft3_kn, p.ft12_kn
        ));
        ui.label(format!(
            "Reihenzug {:.2} / {:.2} kN · FT,Rd {:.2} kN",
            h.reihen_kn[0], h.reihen_kn[1], p.ft_kn
        ));
        ui.label(format!(
            "Elastische Streifen · {:.2} + {:.2} MPa · δPlatte {:.4} mm · {:.1} % des Ankerwegs",
            h.sigma_druck_mpa,
            h.sigma_zug_mpa,
            h.plattenweg_mm,
            100. * h.verh_weg
        ));
        ui.label(format!(
            "Nahtgruppe Aw {:.0} mm² · fvw,d {:.2} MPa · Naht {} maßgebend",
            p.aw_mm2, p.fvw_mpa, h.naht_nummer
        ));
        ui.small(format!(
            "Punkt ({:.1}, {:.1}) mm · Spannungen {:.2} / {:.2} / {:.2} MPa",
            h.nahtpunkt_mm[0], h.nahtpunkt_mm[1], h.naht_mpa[0], h.naht_mpa[1], h.naht_mpa[2]
        ));
    });
    ui.collapsing("Betonausbruch und Interaktion",|ui|{
        ui.label(&r.anker.name);
        ui.label(format!("γMc,N {:.2} · γMc,V {:.2} · Hebel {:.1} mm",b.gamma_mc_n,b.gamma_mc_v,b.hebel_mm));
        ui.label(b.spaltregel);
        if let Some(as_req)=b.spalt_erf_mm2{ui.label(format!("Erforderliche Spaltbewehrung je Richtung {as_req:.1} mm²"));}
        for g in &b.gruppen{
            ui.label(format!("{} {:?}{} · {:.2} / {:.2} kN",g.art,g.nummern,if g.virtuell{" · virtueller Rand"}else{""},g.ed_kn,g.rd_kn));
            ui.small(format!("A/A₀ {:.3} · ψs {:.3} · ψre {:.3} · ψec {:.3} · RK {:.2} kN",g.a_mm2/g.a0_mm2,g.psi_s,g.psi_re,g.psi_ec,g.rk_kn));
        }
        for g in &b.kanten{
            ui.label(format!("{} {} · Anker {:?} · {:.2} / {:.2} kN",g.art,g.seite,g.nummern,g.ed_kn,g.rd_kn));
            ui.small(format!("c₁ {:.0} · c₂ {:.0} mm · A/A₀ {:.3} · ψs {:.3} · ψh {:.3} · ψec {:.3} · ψα {:.3} · ψg {:.3}",g.c1_mm,g.c2_mm,g.a_mm2/g.a0_mm2,g.psi_s,g.psi_h,g.psi_ec,g.psi_alpha,g.psi_g));
        }
        if let Some(eta)=b.interaktion{
            prozent(ui,&format!("ηN {:.3} und ηV {:.3} · (7.55)",b.eta_n,b.eta_v),eta);
        }else{ui.colored_label(ui.visuals().warn_fg_color,"Betoninteraktion gesperrt. Die Ankerlasten oder Widerstände sind unvollständig.");}
    });
    ui.collapsing(format!("Alle {} Vergleiche", f.pruefungen.len()), |ui| {
        let mut liste = f.pruefungen.iter().collect::<Vec<_>>();
        liste.sort_by(|x, y| y.eta.total_cmp(&x.eta));
        for e in liste {
            prozent(ui, &e.teil, e.eta);
            ui.small(format!(
                "{:.3} / {:.3} {} · {}",
                e.ed, e.rd, e.einheit, e.abschnitt
            ));
        }
    });
    ui.collapsing("Offene Prüfungen aller Fälle", |ui| {
        for text in &r.offen {
            ui.label(text);
        }
    });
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
        ui.heading("Stützenfuß");
        ui.label(NORM);
        ui.small(GRENZEN);
        if v.is_none() {
            self.gespeichert = None;
            if ui.button("Stützenfuß einrichten").clicked() {
                *v = Some(Eingabe::default())
            } else {
                return;
            }
        }
        let Some(liste) = v else { return };
        let ids = s
            .teile
            .iter()
            .filter(|t| {
                !t.flaeche
                    && t.stahlprofil.is_some()
                    && t.punkte.is_some_and(|[a, b]| {
                        (a[0] - b[0]).abs() < TOL && (a[1] - b[1]).abs() < TOL
                    })
            })
            .map(|t| t.id.clone())
            .chain(liste.stuetzen.keys().cloned())
            .collect::<BTreeSet<_>>();
        if liste.stuetzen.is_empty() && ui.small_button("Leere Bemessung entfernen").clicked() {
            *v = None;
            return;
        }
        let Some(erste) = ids.first() else {
            ui.label("Am Modell eine senkrechte Stahlstütze mit I/H-Profil und eigenem Fußlager anlegen.");
            return;
        };
        if !ids.contains(&self.id) {
            self.id = erste.clone()
        }
        ComboBox::from_id_salt("sf_stuetze")
            .selected_text(&self.id)
            .show_ui(ui, |ui| {
                for id in &ids {
                    ui.selectable_value(&mut self.id, id.clone(), id);
                }
            });
        let id = self.id.clone();
        if liste.stuetzen.contains_key(&id) && ui.small_button("Zuordnung entfernen").clicked() {
            self.gespeichert = None;
            liste.stuetzen.remove(&id);
            if liste.stuetzen.is_empty() {
                *v = None
            }
            return;
        }
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            ui.label("Zugeordneter Stab fehlt.");
            return;
        };
        let land = s.norm.as_ref().map_or("", |x| x.country.as_str());
        if !liste.stuetzen.contains_key(&id) {
            ui.small("Die Startmaße dienen der Geometrieeingabe. Werkstoffe, Anker, Beton, Geltung und Nachweise am Projekt festlegen.");
            if ui.button("Stütze mit Startmaßen übernehmen").clicked() {
                liste.stuetzen.insert(id.clone(), Fuss::vorschlag(t, land));
            } else {
                return;
            }
        }
        let f = liste.stuetzen.get_mut(&id).unwrap();
        ui.label(format!(
            "{id} · {:.0} × {:.0} mm · {} · {land}",
            t.b * 1000.,
            t.h * 1000.,
            t.material
        ));
        if land != f.land {
            ui.label("Einwirkungsland geändert. Nationale Eingaben neu anlegen.");
            if matches!(land, "DE" | "AT")
                && ui
                    .button("Land übernehmen und nationale Werte zurücksetzen")
                    .clicked()
            {
                f.land = land.into();
                f.werte = Fuss::vorschlag(t, land).werte;
                f.gelten.clear();
                f.bestaetigt.clear();
            }
        }
        let vor = hash(f);
        ui.push_id(&id, |ui| eingaben(ui, f));
        if vor != hash(f) {
            f.bestaetigt.clear();
            self.gespeichert = None;
        }
        let Some((m, l)) = fem else {
            self.gespeichert = None;
            ui.label("Gesamtmodell mit klassifizierten Lastkombinationen rechnen.");
            return;
        };
        let b = match modell::uebernehmen(t, s, run, m, l) {
            Ok(b) => b,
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
        ui.small(format!(
            "Lager {} am Ende {} · {} STR-Fälle · {} / {}",
            b.knoten,
            b.ende,
            b.wirkungen.len(),
            b.region,
            b.land
        ));
        if let Err(x) = modell::pruefen(f, &b) {
            self.gespeichert = None;
            ui.colored_label(ui.visuals().warn_fg_color, x);
            return;
        }
        let key = f.stand(&b);
        if f.bestaetigt != key {
            self.gespeichert = None;
            ui.label(KONVENTION);
            if ui
                .button("Zuordnung und Eingaben für diesen Lauf bestätigen")
                .clicked()
            {
                f.bestaetigt = key.clone()
            } else {
                return;
            }
        }
        if self.gespeichert.as_ref().is_none_or(|(k, _)| *k != key) {
            let r = rechnen(f, s, t, run, m, l);
            self.fall = r.as_ref().map_or(0, |x| x.index);
            self.anker = 0;
            self.gespeichert = Some((key, r));
        }
        if let Some((_, r)) = &self.gespeichert {
            match r {
                Ok(x) => nachweise(ui, f, x, &mut self.fall, &mut self.anker),
                Err(x) => {
                    ui.colored_label(ui.visuals().warn_fg_color, x);
                }
            }
        }
    }
}

impl Sicht {
    pub(crate) fn sprung(&mut self, id: &str) {
        self.id = id.into();
        self.fall = 0;
        self.anker = 0
    }
}
