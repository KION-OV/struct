use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    fem,
    norm::Aktion,
    plan::Plan,
    stahlbau::Profil,
    system::{Lager, Last},
};

const ID: &str = "FAT-01";
const INFO: &str =
    "Synthetische Rechenkontrolle. Keine Projektgeltung oder national bestätigten Werte.";
fn nah(x: f64, y: f64) {
    assert!((x - y).abs() < 2e-7 * (1. + y.abs()), "{x} statt {y}")
}
fn block(name: &str, n: u64, f: f64) -> Phase {
    let mut b = Bild {
        name: name.into(),
        dynamik: 1.05,
        anteile: BTreeMap::new(),
    };
    b.anteile.insert("Q1".into(), f);
    b.anteile.insert("Q2".into(), f);
    let g = Bild {
        name: "Grundlast".into(),
        dynamik: 1.,
        anteile: BTreeMap::new(),
    };
    Phase {
        name: name.into(),
        anzahl: n,
        schritte: vec![g.clone(), b, g],
    }
}
fn programm(de: bool) -> Programm {
    Programm {
        land: if de { "DE" } else { "AT" }.into(),
        geltung: INFO.into(),
        national: if de { "DIN EN 1993-1-9/NA:2010-12 zu 3(7), Rechenkontrolle des Sonderfalls." } else { "ÖNORM B 1993-1-9:2017-03-15 nur als Ausgabenbezug. Kein geprüfter österreichischer Normwert." }.into(),
        regelabgleich:false,
        grundlage: if de { last::DE } else { last::AT }.into(),
        gamma_ff: 1.,
        einwirkung: format!("γFf = 1 für den Rechenvergleich. {INFO}"),
        jahre: 50.,
        anzahl: 200_000,
        folge: vec![
            block("Volllast", 2, 1.),
            block("Teillast", 6, 0.5),
            block("Leerhub", 40, 0.05),
        ],
        betrieb: format!(
            "4000 Betriebsprogramme je Jahr. Q1 und Q2 wirken im gleichen Takt. {INFO}"
        ),
        dynamik: format!(
            "Rechnerischer Stoßzuschlag von 5 % auf beide veränderlichen Einwirkungen. {INFO}"
        ),
        ausfuehrung: format!(
            "Ausführungsqualität nach EN 1090-2 für die Rechenaufgabe vorausgesetzt. {INFO}"
        ),
        vollstaendig: true,
    }
}
fn beispiel(de: bool) -> (Plan, Stand, Netz, Lauf) {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    let (land, region) = if de {
        ("DE", "Bayern")
    } else {
        ("AT", "Tirol")
    };
    s.name = format!("Stahlermüdung · {land} · Softwarevergleich");
    s.revision = "FAT1".into();
    s.teilung = 4;
    s.annahmen=format!("Statisch bestimmter Einfeldträger mit beidseitigen Gabelauflagern. G enthält Eigengewicht. Q1 und Q2 sind synthetische Streckenlasten. {INFO}");
    let profil = if de {
        Profil::heb200()
    } else {
        serde_json::from_value(json!({"form":"Geschweisst","steg_mm":9.,"gurt_mm":15.,"radius_mm":0.,"innenradius_mm":0.})).unwrap()
    };
    s.teile.push(Körper {
        id: ID.into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [2., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: if de { 0.2 } else { 0.18 },
        h: if de { 0.2 } else { 0.22 },
        stahlprofil: Some(profil),
        material: "S355JR · synthetisch".into(),
        e_gpa: 210.,
        nu: Some(0.3),
        ..Default::default()
    });
    for b in [false, true] {
        s.lager.push(Lager {
            ort: [if b { 2. } else { 0. }, 0., 0.],
            fix: [!b, true, true, true, false, false],
            ..Default::default()
        })
    }
    for (name, q) in [("G", 3.), ("Q1", if de { 280. } else { 160. }), ("Q2", 80.)] {
        s.lasten.push(Last {
            id: ID.into(),
            fall: name.into(),
            v: [0., 0., -q],
            manuelles_gewicht: name == "G",
            ..Default::default()
        })
    }
    let q = Aktion {
        art: Art::Q,
        kategorie: "A".into(),
        quelle: INFO.into(),
        gamma: [0., 1.5],
        psi: Some([0.7, 0.5, 0.3]),
        gruppe: "Betrieb".into(),
        muster: Muster::Zusammen,
        alpha: 1.,
        ..Default::default()
    };
    s.norm = Some(Ansatz {
        country: land.into(),
        region: region.into(),
        generation: 1,
        probe: true,
        geltung: INFO.into(),
        basis: if de {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        } else {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: INFO.into(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            ("Q1".into(), q.clone()),
            ("Q2".into(), q),
        ]),
        ..Default::default()
    });
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let d = Detail {
        id: if de {
            "Steg des Walzprofils"
        } else {
            "Halskehlen am unteren Gurt"
        }
        .into(),
        stab: ID.into(),
        x_m: 0.5,
        y_mm: 0.,
        z_mm: if de { -60. } else { -95. },
        werkstoff: format!("S355JR bis 16 mm nach EN 10025-2. {INFO}"),
        fy_mpa: 355.,
        bis_mm: 16.,
        kerbe: Kerbe {
            fall: if de {
                detail::Fall::Walzprofil
            } else {
                detail::Fall::Hals
            },
            a_mm: if de { 0. } else { 5. },
            quelle: if de {
                "Tabelle 8.1 Nr. 2, 6 und 7. Gerader Steg im Walzprofil."
            } else {
                "Tabelle 8.5 Nr. 8. Zwei durchgehende Halskehlnähte."
            }
            .into(),
            qualitaet: format!("Fehlerfreie Ausführung im Beispiel vorausgesetzt. {INFO}"),
            konzentration: "Gerader Verlauf ohne zusätzliche Kerbe im Rechenbeispiel.".into(),
            ..Default::default()
        },
        konzept: Konzept::OhneVorankuendigung,
        folge: Folge::Hoch,
        gamma_mf: 1.35,
        sonderfall:
            "Unzugänglicher Träger im geschlossenen Kasten, keine regelmäßige Inspektion möglich."
                .into(),
        inspektion:
            "Im Softwarevergleich wird keine Inspektion angerechnet. Bauteil nicht zugänglich."
                .into(),
        zuverlaessigkeit: format!("EN 1993-1-9 Tabelle 3.1 als Rechenwert. {INFO}"),
        vorschaden: "Neubau ohne frühere Beanspruchung.".into(),
        ..Default::default()
    };
    let mut details = vec![d];
    if !de {
        let mut d = details[0].clone();
        d.id = "Untergurt in Feldmitte".into();
        d.x_m = 1.;
        d.kerbe.fall = detail::Fall::LaengsKehl;
        d.kerbe.quelle = "Tabelle 8.2 Nr. 2. Mechanisierte Kehlnähte ohne Ansatzstellen.".into();
        details.push(d);
    }
    let mut e = Eingabe {
        programm: programm(de),
        details,
    };
    for i in 0..e.details.len() {
        let b = grundlagen(&e, &e.details[i], s, &s.bestaetigt, &m, &l).unwrap();
        e.details[i].bestaetigt = e.details[i].stand(&e.programm, &b);
    }
    stand.stahlermuedung = Some(e);
    (p, stand, m, l)
}
fn ergebnis(stand: &Stand, m: &Netz, l: &Lauf, i: usize) -> R<Ergebnis> {
    let s = &stand.system;
    let e = stand.stahlermuedung.as_ref().unwrap();
    let d = &e.details[i];
    let b = grundlagen(e, d, s, &s.bestaetigt, m, l)?;
    auswerten(&e.programm, d, b)
}

#[test]
fn rainflow_referenz_uebergaenge_und_grenzen() {
    // Publizierte Referenzfolge in MathWorks „rainflow“, Fatigue Analysis.
    let mut p = programm(true);
    p.anzahl = 1;
    p.folge = vec![Phase {
        name: "Zählvergleich".into(),
        anzahl: 1,
        schritte: vec![Bild::default(); 9],
    }];
    let x = [-2., 1., -3., 5., -1., 3., -4., 4., -2.];
    let z = rainflow::zaehlen(&p, &x).unwrap();
    assert_eq!(
        z,
        BTreeMap::from([
            ((0, 1), 1),
            ((2, 1), 1),
            ((2, 3), 1),
            ((4, 5), 2),
            ((6, 3), 1),
            ((6, 7), 1),
            ((8, 7), 1)
        ])
    );
    let raw="Phase;Wiederholungen;Schritt;Dynamik;Q1\nA;12;Tief;1;0\nA;12;Hoch;1,1;1\nA;12;Ab;1;0,2\nB;5;Auf;1;1\nB;5;Ende;1;0";
    p.folge = sicht::lastfolge::import(raw, &["Q1".into()]).unwrap();
    p.anzahl = 5;
    let werte = [-3., 4., -2., 5., -4.];
    let mut ausgeschrieben = vec![];
    for _ in 0..5 {
        for _ in 0..12 {
            ausgeschrieben.extend(&werte[..3])
        }
        for _ in 0..5 {
            ausgeschrieben.extend(&werte[3..])
        }
    }
    let basis = woehler::kanal(&p, &werte, 0, 50., 1.35, 0., false).unwrap();
    p.anzahl = 1;
    p.folge = vec![Phase {
        anzahl: 1,
        schritte: vec![Bild::default(); ausgeschrieben.len()],
        ..Default::default()
    }];
    let lang = woehler::kanal(&p, &ausgeschrieben, 0, 50., 1.35, 0., false).unwrap();
    let vereinige = |z: &woehler::Schaden| {
        let mut map = BTreeMap::new();
        for r in &z.spektrum {
            *map.entry((r.unter_mpa as i32, r.ober_mpa as i32))
                .or_insert(0u64) += (r.spiele * 2.) as u64
        }
        map
    };
    assert_eq!(vereinige(&basis), vereinige(&lang));
    p.folge = vec![block("Einzelspiel", 1_000_000_000, 1.)];
    let r = woehler::kanal(&p, &[-70., 20., -70.], 0, 100., 1., 0., true).unwrap();
    nah(r.maximum_ed_mpa, 62.);
    nah(r.spiele, 1e9);
    assert!(r.dauerfest);
    nah(r.neu, 0.);
    let r = woehler::kanal(&p, &[-70., 20., -70.], 0, 100., 1., 0.1, true).unwrap();
    nah(r.neu, 1e9 / 5e6 * (62. / (100. * 0.4f64.cbrt())).powi(5));
    let r = woehler::kanal(&p, &[-20., 20., -20.], 1, 100., 1., 0., true).unwrap();
    nah(r.maximum_ed_mpa, 40.);
    nah(r.neu, 0.);
    assert!(sicht::lastfolge::import(raw, &["Q2".into()]).is_err());
}

#[test]
fn projektstand_de_at_und_ausgabe() {
    for de in [true, false] {
        let (p, stand, m, l) = beispiel(de);
        let s = &stand.system;
        let e = stand.stahlermuedung.as_ref().unwrap();
        let r = ergebnis(&stand, &m, &l, 0).unwrap();
        assert_eq!(r.orte.len(), 2);
        // Unabhängige Integration. Flansche, Steg und vier Zwickel
        // als Quadrat minus Viertelkreis mit eigenem Hebelarm.
        let pi = std::f64::consts::PI;
        let (iy, s1, breite, q, z) = if de {
            let r0 = 18_f64;
            let z0 = 67_f64;
            let it = 2. / 3. * (200. * (100f64.powi(3) - 85f64.powi(3)) + 9. * 85f64.powi(3))
                + 4. * (z0 * z0 * r0 * r0 * (1. - pi / 4.)
                    + z0 * r0.powi(3) / 3.
                    + r0.powi(4) * (1. / 3. - pi / 16.));
            let sz = 3000. * 92.5
                + 4.5 * (85. * 85. - 60. * 60.)
                + 2. * (z0 * r0 * r0 * (1. - pi / 4.) + r0.powi(3) / 6.);
            (it, sz, 9., 360., 60.)
        } else {
            let it = (180. * 220f64.powi(3) - 171. * 190f64.powi(3)) / 12.;
            (it, 2700. * 102.5, 10., 240., 95.)
        };
        nah(r.bezug.schnitt.iy_mm4, iy);
        let ds = 0.375 * q * 1.05 * 1e6 * z / iy;
        let dt = 0.5 * q * 1.05 * 1000. * s1 / (iy * breite);
        let xt = dt * 1.35 / if de { 100. } else { 80. };
        let dt_soll = 0.2 * xt.powi(5)
            + if xt / 2. > 0.02_f64.powf(0.2) {
                0.6 * (xt / 2.).powi(5)
            } else {
                0.
            };
        let xs = ds * 1.35 / 160.;
        let ds_soll = if de {
            0.2 * xs.powi(3) + 0.24 * (xs / 2. / 0.4f64.cbrt()).powi(5)
        } else {
            0.
        };
        for ort in &r.orte {
            let w = &ort.verlauf;
            nah(w.punkte[1].kraft[2], -0.5 * (3. + 1.05 * q));
            nah(w.punkte[1].kraft[4], -0.375 * (3. + 1.05 * q));
            nah(
                w.punkte[1].spannung_mpa[1] - w.punkte[0].spannung_mpa[1],
                -dt,
            );
            nah(w.haeufig_max[1] - w.haeufig_min[1], dt / 2.1);
            let tau = ort.schub.as_ref().unwrap();
            nah(tau.spiele, 9_600_000.);
            nah(tau.neu, dt_soll);
            if de {
                let sigma = ort.normal.as_ref().unwrap();
                nah(sigma.spiele, 9_600_000.);
                nah(
                    w.punkte[1].spannung_mpa[0] - w.punkte[0].spannung_mpa[0],
                    ds,
                );
                nah(sigma.neu, ds_soll);
                assert!(sigma.spektrum.iter().any(|z| z.m == Some(5)));
                assert!(sigma.spektrum.iter().any(|z| z.nr.is_none()));
                nah(sigma.eta_e2.powi(3) + tau.eta_e2.powi(5), ort.schaden);
            }
            nah(ort.schaden, ds_soll + dt_soll);
        }
        println!("Prüfwert {} · Iy {iy:.5} · Δσ {ds:.6} · Δτ {dt:.6} · Dσ {ds_soll:.9} · Dτ {dt_soll:.9} · D {:.9} · η {:.9}",r.bezug.land,r.orte[0].schaden,r.ausnutzung);
        if !de {
            let mitte = ergebnis(&stand, &m, &l, 1).unwrap();
            let x = 0.5 * q * 1.05 * 1e6 * z / iy;
            let k = x * 1.35 / 125.;
            let erwartet = 0.2 * k.powi(3) + 0.6 * (k / 2.).powi(3);
            nah(mitte.orte[0].schaden, erwartet);
            println!("Prüfwert AT Untergurt · Δσ {x:.6} · D {erwartet:.9}");
        }
        let data = ausgabe(e, s, &s.bestaetigt, &m, &l);
        assert_eq!(data["coverage"]["blockedCount"], 0);
        assert_eq!(data["coverage"]["calculated"], e.details.len());
        assert_eq!(data["designApproved"], false);
        assert_eq!(data["members"][0]["memberId"], ID);
        let mut ui_eingabe = stand.stahlermuedung.clone();
        let mut sicht = Sicht::default();
        let ctx = eframe::egui::Context::default();
        let a = ctx.run(Default::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                sicht.zeigen(ui, s, &mut ui_eingabe, &s.bestaetigt, Some((&m, &l)));
            });
        });
        assert!(!a.shapes.is_empty());
        assert_eq!(ui_eingabe, stand.stahlermuedung);
        let st: Stand = serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap();
        assert_eq!(stand, st);
        let m2 = st.system.netz(&p).unwrap();
        let l2 = fem::rechnen(&m2, false).unwrap();
        nah(ergebnis(&st, &m2, &l2, 0).unwrap().ausnutzung, r.ausnutzung);
        if let Some(dir) = std::env::var_os("STRUCT_STAHLERMUEDUNG_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Stahlermuedung-{}.json", r.bezug.land));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
            let lokal = entwurf::lokal(&dst).expect("Eigenständiger lokaler Stand");
            let aus_datei = entwurf::lesen(&dst, &lokal).unwrap();
            assert_eq!(aus_datei.system.stand(&lokal), aus_datei.system.bestaetigt);
            let m3 = aus_datei.system.netz(&lokal).unwrap();
            let l3 = fem::rechnen(&m3, false).unwrap();
            for i in 0..e.details.len() {
                nah(
                    ergebnis(&aus_datei, &m3, &l3, i).unwrap().ausnutzung,
                    ergebnis(&stand, &m, &l, i).unwrap().ausnutzung,
                );
            }
        }
    }
}

#[test]
fn regelstand_klassengrenzen_und_abweichungen() {
    let (_, st, mut m, l) = beispiel(true);
    let s = &st.system;
    let e = st.stahlermuedung.as_ref().unwrap();
    let sperrt = |a: &Eingabe| {
        let v = ausgabe(a, s, &s.bestaetigt, &m, &l);
        assert_eq!(v["coverage"]["blockedCount"], 1);
        assert!(v["members"][0].get("utilization").is_none());
    };
    let mut neu = e.clone();
    neu.details[0].z_mm = 15.;
    sperrt(&neu);
    neu = e.clone();
    neu.programm.folge[0].anzahl += 1;
    sperrt(&neu);
    neu = e.clone();
    neu.details[0].sonderfall.clear();
    sperrt(&neu);
    neu = e.clone();
    neu.programm.folge[0].schritte[1].anteile.remove("Q1");
    sperrt(&neu);
    neu = e.clone();
    neu.programm.folge[0].schritte[1]
        .anteile
        .insert("G".into(), 1.);
    sperrt(&neu);
    neu = e.clone();
    neu.details[0].gamma_mf = 1.15;
    sperrt(&neu);
    let t = &s.teile[0];
    let mut blech = t.clone();
    blech.b = 0.1;
    blech.h = 0.01;
    blech.stahlprofil = Some(
        serde_json::from_value(
            json!({"form":"Voll","steg_mm":0.,"gurt_mm":0.,"radius_mm":0.,"innenradius_mm":0.}),
        )
        .unwrap(),
    );
    let mut k = e.details[0].clone();
    k.y_mm = 25.;
    k.z_mm = 0.;
    k.kerbe.fall = detail::Fall::Walzblech;
    k.kerbe.schub_y = true;
    let q = detail::pruefen(&k, &blech).unwrap();
    nah(q.einfluss[1][1], 1.125);
    k.kerbe.fall = detail::Fall::QuerBlech;
    k.bis_mm = 40.;
    blech.h = 0.04;
    nah(
        detail::pruefen(&k, &blech).unwrap().ks[0],
        (25. / 40_f64).powf(0.2),
    );
    k.kerbe.fall = detail::Fall::SchraubeZug;
    k.kerbe.d_mm = 48.;
    k.kerbe.modell = INFO.into();
    k.kerbe.matrix[0][0] = 0.5;
    nah(
        detail::pruefen(&k, &blech).unwrap().ks[0],
        (30. / 48_f64).powf(0.25),
    );
    let mut d = e.details[0].clone();
    d.kerbe.wetterfest = true;
    assert_eq!(detail::pruefen(&d, t).unwrap().klasse, [140, 100]);
    d.kerbe.wetterfest = false;
    d.kerbe.fall = detail::Fall::Rippe;
    d.kerbe.dicke_mm = 8.;
    d.kerbe.hoehe_mm = 30.;
    for (x, k) in [
        (50., 80),
        (50.1, 71),
        (80., 71),
        (80.1, 63),
        (100., 63),
        (101., 56),
    ] {
        d.kerbe.laenge_mm = x;
        assert_eq!(detail::pruefen(&d, t).unwrap().klasse, [k, 0]);
    }
    let mut b = grundlagen(e, &e.details[0], s, &s.bestaetigt, &m, &l).unwrap();
    b.stationen[0].basis.get_mut("Q1").unwrap()[3] = 1.;
    assert!(last::verlauf(&e.programm, &b.schnitt, &b.stationen[0]).is_err());
    m.design[0].factors.clear();
    assert!(ergebnis(&st, &m, &l, 0).is_err());
}
