use super::*;
use eframe::egui::{self, pos2, vec2, Align2, ComboBox, DragValue, FontId, Sense, Stroke, Ui};
mod zeichnung;

#[derive(Default)]
pub struct Sicht {
    id: String,
    fall: usize,
    feld: usize,
    gespeichert: Option<(String, R<Ergebnis>)>,
    meldung: String,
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
fn abmessung(ui: &mut Ui, b: &mut Abmessung) {
    zahl(ui, "Breite je Steifenblech [mm]", &mut b.breite_mm, 1.);
    zahl(ui, "Blechdicke [mm]", &mut b.dicke_mm, 0.2);
    zahl(ui, "Knicklänge / hw", &mut b.knickfaktor, 0.01);
}
fn rand(ui: &mut Ui, r: &mut Rand) {
    ui.horizontal_wrapped(|ui| {
        ui.selectable_value(&mut r.art, Art::Ohne, "Ohne Steife");
        ui.selectable_value(&mut r.art, Art::Paar, "Steifenpaar");
        ui.selectable_value(&mut r.art, Art::Doppel, "Zwei Steifenpaare");
    });
    zahl(
        ui,
        "Überstand ab Auflagerachse [mm]",
        &mut r.ueberstand_mm,
        1.,
    );
    if r.art == Art::Doppel {
        zahl(ui, "Abstand e der Steifenpaare [mm]", &mut r.abstand_mm, 1.);
    }
    if r.art != Art::Ohne {
        abmessung(ui, &mut r.blech);
    }
}
fn grundlagen(ui: &mut Ui, v: &mut Traeger, g: &Grundlagen) {
    ui.label(format!(
        "{} · {} · {} · {}",
        g.land, g.region, g.stahl, g.profil.form
    ));
    ui.small(format!(
        "L = {:.3} m · b × h = {:.1} × {:.1} mm · tw = {:.1} mm · tf = {:.1} mm",
        g.laenge_m, g.profil.b_mm, g.profil.h_mm, g.profil.steg_mm, g.profil.gurt_mm
    ));
    ui.small(format!(
        "fy = {:.1} MPa · fu = {:.1} MPa · γM0 = {:.3} · γM1 = {:.3} · η = {:.3}",
        g.fy, g.fu, g.gamma0, g.gamma1, g.eta
    ));
    ui.small(format!("Stabbemessung · {}", g.norm));
    ui.collapsing("Normgrundlage und Schubverzerrung",|ui|{
        ComboBox::from_id_salt("norm").selected_text(v.ausgabe.text()).show_ui(ui,|ui|{
            for w in [Ausgabe::DE2017,Ausgabe::DE2019,Ausgabe::AT2020] {
                if (w==Ausgabe::AT2020)==(g.land=="AT") {
                    ui.selectable_value(&mut v.ausgabe,w,w.text());
                }
            }
        });
        text(ui,"Einführung und Geltung im Projekt",&mut v.geltung);
        text(ui,"Fundstelle zu η, ρlim, 3.3, 5, 6, 7 und 9",&mut v.national);
        zahl(ui,"Steifigkeitsgrenze ρlim nach 2.2",&mut v.rho_lim,0.01);
        if g.land=="DE" {
            ui.small("Hochbau bis S460 · η = 1,2 und ρlim = 0,5. Ergänzende Interaktion nach NA.7.");
        }else{
            ui.small("Die österreichischen Festlegungen einschließlich weiterer Interaktionen am eingeführten Volltext prüfen. Abweichende Regeln gesondert nachweisen.");
        }
        zahl(ui,"Wirksame Länge Le [m]",&mut v.le_m,0.01);
        ComboBox::from_id_salt("lag").selected_text(v.ort.text()).show_ui(ui,|ui|{
            for w in [Bereich::Huelle,Bereich::Feld,Bereich::Stuetzmoment,Bereich::Endauflager,Bereich::Kragarm] {
                ui.selectable_value(&mut v.ort,w,w.text());
            }
        });
        text(ui,"Momentennullpunkte, Le und Geltung des Bereichs",&mut v.lag_beleg);
        ui.checkbox(&mut v.flanschbeitrag,"Schubbeitrag nicht ausgelasteter Gurte nach 5.4 ansetzen");
    });
    ui.collapsing("Endpfosten und Quersteifen",|ui|{
        ui.small("Die Auflagerachsen an A und B liegen an den Trägerenden. Ein zweites Steifenpaar steht jeweils weiter außen im Überstand.");
        for (i,r) in v.rand.iter_mut().enumerate() {
            ui.push_id(i,|ui|{
                ui.strong(if i==0 {"Anfang A"}else{"Ende B"});
                rand(ui,r);
            });
        }
        ui.separator();
        ui.strong("Zwischensteifen");
        let mut weg=None;
        for (i,q) in v.innen.iter_mut().enumerate() {
            ui.push_id(("steife",i),|ui|{
                ui.horizontal(|ui|{
                    ui.strong(format!("Paar {}",i+1));
                    if ui.small_button("Entfernen").clicked(){weg=Some(i);}
                });
                zahl(ui,"Achse ab A [m]",&mut q.x_m,0.005);
                abmessung(ui,&mut q.blech);
            });
        }
        if let Some(i)=weg {v.innen.remove(i);}
        ui.horizontal_wrapped(|ui|{
            if ui.button("Steifenpaar einfügen").clicked() {
                let x=v.innen.last().map_or(0.,|a|a.x_m);
                let b=v.innen.last().map_or_else(||v.rand[0].blech.clone(),|q|q.blech.clone());
                v.innen.push(Quersteife{x_m:(x+g.laenge_m)*0.5,blech:b});
            }
            if ui.button("A nach B übernehmen").clicked(){v.rand[1]=v.rand[0].clone();}
            if ui.button("Nach Station ordnen").clicked(){v.innen.sort_by(|x,y|x.x_m.total_cmp(&y.x_m));}
        });
        ui.checkbox(&mut v.beidseitig,"Beidseitige Steifen ohne Ausschnitte, zentrisch und spaltfrei an den Gurten, beide Enden seitlich gehalten");
    });
    if g.geschweisst || !v.innen.is_empty() || v.rand.iter().any(|r| r.art != Art::Ohne) {
        ui.collapsing("Durchlaufende Kehlnähte",|ui|{
            let w=&mut v.naht;
            if g.geschweisst {zahl(ui,"a je Gurt-Steg-Naht [mm]",&mut w.steg_mm,0.1);}
            if !v.innen.is_empty() || v.rand.iter().any(|r|r.art!=Art::Ohne) {
                zahl(ui,"a je Steifennaht [mm]",&mut w.steife_mm,0.1);
            }
            zahl(ui,"Mindestdicke [mm]",&mut w.minimum_mm,0.1);
            if g.land=="DE" {
                ui.checkbox(&mut w.de_2010,"DIN EN 1993-1-8/NA:2010-12 für die Nähte belegt");
            }
            zahl(ui,"βw",&mut w.beta_w,0.01);
            zahl(ui,"γM2",&mut w.gamma2,0.01);
            text(ui,"Nahtausführung und Werte nach EN 1993-1-8 mit NA",&mut w.beleg);
            ui.small("Zwei Längsnähte je Steg-Gurt-Verbindung und je Steifenblech. Schweißzusatz mindestens gleichwertig zum Grundwerkstoff.");
        });
    }
}
fn stellen(
    v: &mut Traeger,
    g: &Grundlagen,
    t: &Körper,
    s: &System,
    m: &Netz,
    l: &Lauf,
) -> R<usize> {
    let schritte = reihe(t, m, l, &[], g)?;
    let mut neu = vec![];
    for k in m.design.iter().filter(|x| x.kind == "ULS_STR") {
        let c = schritte
            .cases
            .iter()
            .find(|f| f.case == k.case)
            .ok_or("Kombination fehlt im Lauf.")?;
        for p in einleitung::kraefte(v, g, s, t, m, &c.samples, &k.factors)? {
            if !p.direkt
                && !v
                    .kontakt
                    .iter()
                    .chain(&neu)
                    .any(|a| (a.x_m - p.x_m).abs() < TOL)
            {
                neu.push(Druckplatte {
                    x_m: p.x_m,
                    ss_mm: v.lagerlaenge_mm,
                    folgt: true,
                });
            }
        }
    }
    let n = neu.len();
    v.kontakt.extend(neu);
    v.kontakt.sort_by(|a, b| a.x_m.total_cmp(&b.x_m));
    Ok(n)
}
fn einleitungen(
    ui: &mut Ui,
    v: &mut Traeger,
    g: &Grundlagen,
    t: &Körper,
    s: &System,
    fem: Option<(&Netz, &Lauf)>,
    hinweis: &mut String,
) {
    ui.collapsing("Örtliche Lasteinleitung",|ui|{
        ui.small(KRAFT);
        ui.small("Bei direkter Einleitung über eine Quersteife rechnet der Steifennachweis mit der Knotenkraft. Für freie Druckstellen gelten die folgenden Längen.");
        zahl(ui,"Regellänge ss [mm]",&mut v.lagerlaenge_mm,1.);
        if let Some((m,l))=fem {
            if ui.button("Druckstellen aus allen STR-Fällen ergänzen").clicked() {
                *hinweis=match stellen(v,g,t,s,m,l) {
                    Ok(n)=>format!("{n} neue Stellen. Vorhandene Längen bleiben erhalten."),Err(e)=>e,
                };
            }
            if !hinweis.is_empty(){ui.small(hinweis.as_str());}
        }
        let mut weg=None;
        for (i,p) in v.kontakt.iter_mut().enumerate() {
            ui.push_id(("last",i),|ui|{
                ui.horizontal_wrapped(|ui|{
                    ui.label(format!("Platte {}",i+1));
                    if ui.small_button("Entfernen").clicked(){weg=Some(i);}
                });
                zahl(ui,"x ab A [m]",&mut p.x_m,0.001);
                ui.checkbox(&mut p.folgt,"Kontakt folgt der Trägerneigung");
                if p.folgt {zahl(ui,"Starre Länge ss [mm]",&mut p.ss_mm,1.);}
                else {ui.small("ss = 0 mm nach 6.3(3)");}
            });
        }
        if let Some(i)=weg {v.kontakt.remove(i);}
        if ui.button("Einzelne Lastplatte ergänzen").clicked(){
            v.kontakt.push(Druckplatte{x_m:0.5*g.laenge_m,ss_mm:v.lagerlaenge_mm,folgt:true});
        }
        text(ui,"Druckkontakt und Lastverteilung in den Steg",&mut v.lage_beleg);
    });
    ui.checkbox(
        &mut v.rechteckig,
        "Homogener Träger mit rechteckigen, ungelochten Feldern ohne Längssteifen",
    );
    ui.checkbox(
        &mut v.gelenkig,
        "Gurte quer gehalten, gelenkige Stegfeldränder und globale Stabilität im Modell geprüft",
    );
    ui.checkbox(&mut v.lastpfad,"Knotensprünge sind zentrische Druckeinleitungen, übrige Linienlasten benötigen keine gesonderte örtliche Einleitung");
}

fn wert(ui: &mut Ui, name: &str, v: f64) {
    let farbe = if v > 1. {
        ui.visuals().error_fg_color
    } else {
        ui.visuals().text_color()
    };
    ui.colored_label(farbe, format!("{name}    {v:.4}"));
}
fn wirksam(ui: &mut Ui, q: &querschnitt::Blech) {
    ui.label(format!(
        "Klasse bei Druck {} · My {} · Mz {}",
        q.klasse_druck, q.klasse_my, q.klasse_mz
    ));
    ui.small(format!(
        "ε = {:.3} · κ = {:.4} · β = {:.4} · GZT-Faktor {:.4}",
        q.epsilon, q.kappa, q.beta, q.beta_ult
    ));
    for (name, p) in [
        ("Gurt bei Druck", &q.gurt_druck),
        ("Gurt bei Mz", &q.gurt_mz),
        ("Steg bei Druck", &q.steg_druck),
        ("Steg bei My", &q.steg_my),
    ] {
        ui.strong(name);
        ui.small(format!(
            "c/t = {:.2} · ψ = {:.4} · kσ = {:.3} · λp = {:.3} · ρ = {:.3} · ρc = {:.3}",
            p.c_mm / p.t_mm,
            p.psi,
            p.k_sigma,
            p.lambda,
            p.rho,
            p.rho_c
        ));
        ui.small(format!(
            "Druckbreite {:.2} mm · wirksam {:.2} mm · Randstreifen {:.2} und {:.2} mm",
            p.druckbreite_mm, p.wirksam_mm, p.rand1_mm, p.rand2_mm
        ));
    }
    ui.label(format!(
        "Aeff = {:.2} cm² · Wy,eff = {:.2} cm³ · Wz,eff = {:.2} cm³",
        q.a_eff_mm2 * 0.01,
        q.wy_mm3 * 0.001,
        q.wz_mm3 * 0.001
    ));
    ui.small(format!(
        "Nulllinie bei My z = {:.3} mm · bei Mz y = {:.3} mm · bei zentrischem Druck unverändert",
        q.z_my_mm, q.y_mz_mm
    ));
    ui.small(format!(
        "NEff,Rd = {:.2} kN · My,Rd = {:.2} kNm · Mz,Rd = {:.2} kNm",
        q.n_rd_kn, q.m_y_rd_knm, q.m_z_rd_knm
    ));
    ui.small(format!(
        "Druckgurt in den Steg nach 8.1 · hw/tw = {:.2} · Grenzwert {:.2}",
        q.hw_mm / q.steg_mm,
        q.steg_knicken_grenze
    ));
}
fn nachweise(ui: &mut Ui, v: &Traeger, r: &Ergebnis, fall: &mut usize, feld: &mut usize) {
    let krit = &r.kombinationen[r.massgebend];
    wert(ui, "Größter Prüfwert des Trägers", r.ausnutzung);
    ui.label(format!("{} · {}", krit.fall, krit.massgebend));
    for x in &r.offen {
        ui.colored_label(ui.visuals().warn_fg_color, x);
    }
    ui.collapsing("Wirksame Breiten und Querschnitt", |ui| {
        wirksam(ui, &r.blech)
    });
    *fall = (*fall).min(r.kombinationen.len() - 1);
    *feld = (*feld).min(r.felder.len() - 1);
    ComboBox::from_id_salt("kombi")
        .selected_text(&r.kombinationen[*fall].fall)
        .show_ui(ui, |ui| {
            for (i, c) in r.kombinationen.iter().enumerate() {
                ui.selectable_value(fall, i, format!("{} · {:.4}", c.fall, c.ausnutzung));
            }
        });
    let k = &r.kombinationen[*fall];
    ui.small(
        k.faktoren
            .iter()
            .map(|(n, f)| format!("{f} × {n}"))
            .collect::<Vec<_>>()
            .join(" + "),
    );
    for x in &k.offen {
        ui.colored_label(ui.visuals().warn_fg_color, x);
    }
    zeichnung::bild(ui, v, r, k, feld);
    ComboBox::from_id_salt("feld")
        .selected_text(format!("Feld {}", *feld + 1))
        .show_ui(ui, |ui| {
            for (i, f) in k.felder.iter().enumerate() {
                ui.selectable_value(
                    feld,
                    i,
                    format!("Feld {} · {:.4}", i + 1, f.intervallgrenze),
                );
            }
        });
    let f = &r.felder[*feld];
    let a = &k.felder[*feld];
    let p = &a.massgebend;
    ui.label(format!(
        "{:.3} bis {:.3} m · {} Randlagerung",
        f.von_m,
        f.bis_m,
        if f.starr { "starre" } else { "verformbare" }
    ));
    ui.small(format!(
        "hw/tw = {:.2} · Grenzwert {:.2} · kτ = {:.4} · τcr = {:.3} MPa · λw = {:.4} · χw = {:.4}",
        r.blech.hw_mm / r.blech.steg_mm,
        f.grenze_hw_tw,
        f.k_tau,
        f.tau_cr_mpa,
        f.lambda_w,
        f.chi_w
    ));
    ui.small(format!(
        "Maßgebender Schnitt bei {:.4} m · Element {} · {}",
        p.x_m,
        p.element,
        match p.ufer {
            "left" => "links",
            "right" => "rechts",
            _ => "im Element",
        }
    ));
    let [n, vy, vz, t, my, mz] = p.werte;
    ui.label(format!("N {n:.2} · Vy {vy:.2} · Vz {vz:.2} kN"));
    ui.label(format!("Mt {t:.2} · My {my:.2} · Mz {mz:.2} kNm"));
    ui.small(format!(
        "Mf,Rd {:.3} · Mpl,Rd {:.3} kNm · Vbw,Rd {:.3} · Vbf,Rd {:.3} · Vb,Rd {:.3} kN",
        p.mf_knm, p.mpl_knm, f.vbw_kn, p.vbf_kn, p.vb_kn
    ));
    ui.small(format!(
        "η₁ = {:.4} · η₃ = {:.4} · M/Mpl = {:.4} · V/Vbw = {:.4}",
        p.eta1, p.eta3, p.eta1_strich, p.eta3_strich
    ));
    ui.small(format!("{} · {:.4}", p.formel, p.interaktion));
    if let Some(w) = p.naht_rd_n_mm {
        ui.small(format!(
            "Schubfluss {:.2} N/mm · Nahtwiderstand {:.2} N/mm",
            p.schubfluss_n_mm, w
        ));
    }
    ui.collapsing("Maxima im gewählten Feld", |ui| {
        wert(ui, "4.6 · Druck und Biegung", a.eta1_max);
        wert(ui, "5.5 · Schubbeulen", a.eta3_max);
        wert(ui, "7.1 · Interaktion", a.interaktion_max);
        if r.grundlagen.geschweisst {
            wert(ui, "9.3.5 · Halsnähte", a.naht_max);
        }
        wert(ui, "Intervallobergrenze", a.intervallgrenze);
        ui.small(format!("{} ausgewertete Stellen", a.auswertungen));
        ui.small(SCHNITT);
    });
    ui.collapsing(
        format!("{} Knoten mit örtlichen Kräften", k.knoten.len()),
        |ui| {
            ui.small(KRAFT);
            for z in &k.knoten {
                ui.strong(format!("Knoten {} · x = {:.4} m", z.knoten, z.x_m));
                ui.small(format!(
                    "Vz links {:.2} · rechts {:.2} · Fz {:.2} kN",
                    z.links.map_or(0., |w| w[2]),
                    z.rechts.map_or(0., |w| w[2]),
                    z.fz_kn
                ));
                ui.small(format!(
                    "Einzeln {:.2?} kN · aus Anschluss oder Lager {:.2} kN · {}",
                    z.punktlasten_kn,
                    z.anschluss_kn,
                    if z.direkt {
                        "über Quersteife"
                    } else {
                        "über Gurt und Steg"
                    }
                ));
            }
        },
    );
    ui.collapsing(
        format!("{} örtliche Einleitungsnachweise", k.lasten.len()),
        |ui| {
            for p in &k.lasten {
                ui.strong(format!(
                    "{:.3} bis {:.3} m · {} · {:.3} kN",
                    p.von_m, p.bis_m, p.seite, p.f_ed_kn
                ));
                ui.small(p.detail());
                wert(ui, "6.6 · örtliche Last", p.eta2);
                wert(ui, "7.2 · Interaktion bezogen auf 1,4", p.eta72);
                if let Some(x) = p.na7 {
                    wert(ui, "DE · Gleichung NA.7", x);
                }
                if p.zugflansch {
                    wert(ui, "Druck am Zugflansch · Fließkriterium", p.vergleich);
                }
            }
        },
    );
    ui.collapsing(format!("{} Quersteifennachweise", k.steifen.len()), |ui| {
        for z in &k.steifen {
            ui.strong(format!("{} bei {:.3} m", z.art, z.x_m));
            ui.small(format!(
                "Fläche {:.2} cm² · Ist {:.2} cm⁴ · Imin {:.2} cm⁴",
                z.a_st_mm2 * 0.01,
                z.i_st_mm4 * 1e-4,
                z.i_min_mm4 * 1e-4
            ));
            ui.small(format!(
                "Druck {:.2} kN + Schubanteil {:.2} kN · ΔN {:.2} kN",
                z.last_kn, z.schub_kn, z.delta_n_kn
            ));
            ui.small(format!(
                "λ = {:.3} · χc = {:.3} · Nb,Rd {:.2} kN",
                z.lambda, z.chi_c, z.n_b_rd_kn
            ));
            if let (Some(d), Some(s)) = (z.auslenkung_mm, z.sigma_mpa) {
                ui.small(format!(
                    "w₀ {:.2} mm · zusätzliche Auslenkung {:.2} mm · Spannung {:.2} MPa",
                    z.w0_mm, d, s
                ));
            }
            wert(ui, "Knicken", z.knicken);
            wert(ui, "Drillknicken", z.drillen);
            wert(ui, "Druckkontakt", z.kontakt);
            wert(ui, "Steifennaht", z.naht);
            wert(ui, "Größter Prüfwert", z.ausnutzung);
        }
    });
    ui.strong("Fachliche Prüfung offen");
}

impl Sicht {
    pub fn zeigen(
        &mut self,
        ui: &mut Ui,
        s: &System,
        v: &mut Option<Eingabe>,
        stahl: &Liste,
        run: &str,
        fem: Option<(&Netz, &Lauf)>,
    ) {
        ui.heading("Blechträger");
        ui.label(NORM);
        ui.small(GRENZEN);
        if v.is_none() {
            self.gespeichert = None;
            if ui.button("Blechträger einrichten").clicked() {
                *v = Some(Eingabe::default());
            } else {
                return;
            }
        }
        let Some(liste) = v else {
            return;
        };
        let ids = stahl
            .keys()
            .chain(liste.traeger.keys())
            .cloned()
            .collect::<BTreeSet<_>>();
        if ids.is_empty() || liste.traeger.is_empty() {
            if ui.small_button("Leere Bemessung entfernen").clicked() {
                *v = None;
                return;
            }
        }
        if ids.is_empty() {
            ui.label("Unter Stahlbau zuerst ein bestätigtes I/H-Profil mit Material und nationalen Parametern anlegen.");
            return;
        }
        if !ids.contains(&self.id) {
            self.id = ids.first().unwrap().clone();
        }
        let alt = self.id.clone();
        ComboBox::from_id_salt("blech_traeger")
            .selected_text(&self.id)
            .show_ui(ui, |ui| {
                for id in &ids {
                    ui.selectable_value(&mut self.id, id.clone(), id);
                }
            });
        if alt != self.id {
            self.meldung.clear();
            self.gespeichert = None;
        }
        let id = self.id.clone();
        if liste.traeger.contains_key(&id) && ui.small_button("Zuordnung entfernen").clicked() {
            liste.traeger.remove(&id);
            self.gespeichert = None;
            self.meldung.clear();
            if liste.traeger.is_empty() {
                *v = None;
            }
            return;
        }
        let Some(t) = s.teile.iter().find(|t| t.id == id) else {
            ui.label("Der zugeordnete Stab fehlt.");
            return;
        };
        let Some(stab) = stahl.get(&id) else {
            ui.label("Die Stabbemessung fehlt.");
            return;
        };
        let g = match stab.blechwerte(s, t, run) {
            Ok(x) => x,
            Err(x) => {
                ui.colored_label(ui.visuals().warn_fg_color, x);
                return;
            }
        };
        if !liste.traeger.contains_key(&id) {
            if ui.button("Stahlstab übernehmen").clicked() {
                let de = g.land == "DE";
                liste.traeger.insert(
                    id.clone(),
                    Traeger {
                        le_m: g.laenge_m,
                        rho_lim: if de { 0.5 } else { 0. },
                        ..Default::default()
                    },
                );
            } else {
                return;
            }
        }
        let b = liste.traeger.get_mut(&id).unwrap();
        let vorher = b.stand(&g, &id);
        ui.push_id(("blech", &id), |ui| {
            grundlagen(ui, b, &g);
            einleitungen(ui, b, &g, t, s, fem, &mut self.meldung);
        });
        let key = b.stand(&g, &id);
        if vorher != key {
            b.bestaetigt.clear();
        }
        if self.gespeichert.as_ref().is_some_and(|(x, _)| x != &key) {
            self.gespeichert = None;
        }
        if let Err(x) = b.kontrollieren(&g) {
            ui.colored_label(ui.visuals().warn_fg_color, x);
            return;
        }
        let Some((m, l)) = fem else {
            ui.label("Gesamtes Gebäudemodell rechnen.");
            self.gespeichert = None;
            return;
        };
        if b.bestaetigt != key {
            if ui
                .button("Eingaben für diesen Stand bestätigen und rechnen")
                .clicked()
            {
                b.bestaetigt = key.clone();
            } else {
                return;
            }
        }
        if self.gespeichert.is_none() {
            let r = rechnen(b, stahl, s, t, run, m, l);
            self.fall = r.as_ref().map_or(0, |x| x.massgebend);
            self.feld = r
                .as_ref()
                .ok()
                .and_then(|r| {
                    r.kombinationen[self.fall]
                        .felder
                        .iter()
                        .enumerate()
                        .max_by(|a, b| a.1.intervallgrenze.total_cmp(&b.1.intervallgrenze))
                        .map(|a| a.0)
                })
                .unwrap_or_default();
            self.gespeichert = Some((key, r));
        }
        if let Some((_, r)) = &self.gespeichert {
            match r {
                Err(x) => {
                    ui.colored_label(ui.visuals().warn_fg_color, x);
                }
                Ok(r) => nachweise(ui, b, r, &mut self.fall, &mut self.feld),
            }
        }
    }
}
