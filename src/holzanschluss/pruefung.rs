use super::*;

fn nah(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-7 * (1. + b.abs()), "{a} ≠ {b}")
}

use crate::norm::Ansatz;
fn beispiel(at: bool) -> (crate::plan::Plan, System, Eingabe) {
    use crate::system::{Lager, Last};
    let plan = crate::plan::Plan::neu();
    let mut s = crate::entwurf::Stand::neu(&plan).system;
    s.name = "Holzanschluss A und B · synthetischer Rechenvergleich".into();
    s.revision = "HZ1".into();
    s.teilung = 3;
    let t = Körper {
        id: "H1".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.16,
        h: 0.40,
        material: "C24 · Prüfkörper".into(),
        e_gpa: 11.,
        nu: Some(0.25),
        ..Default::default()
    };
    s.teile.push(t.clone());
    s.lager.push(Lager {
        fix: [true, true, true, true, false, false],
        ..Default::default()
    });
    s.lager.push(Lager {
        ort: [6., 0., 0.],
        fix: [false, true, true, false, false, false],
        ..Default::default()
    });
    for (name, q) in [("G", 2.), ("Q", 3.)] {
        s.lasten.push(Last {
            fall: name.into(),
            id: "H1".into(),
            v: [0., 0., -q],
            ..Default::default()
        });
    }
    let test = "Synthetische Prüfannahmen, keine bauaufsichtliche Geltung".to_string();
    s.norm = Some(Ansatz {
        country: if at { "AT" } else { "DE" }.into(),
        region: if at { "Tirol" } else { "Bayern" }.into(),
        generation: 1,
        probe: true,
        geltung: test.clone(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: test.clone(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    kategorie: "A".into(),
                    quelle: test.clone(),
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&plan);
    let mut v = Eingabe::neu(&s, "H1");
    v.geltung = test.clone();
    v.randbedingungen = true;
    v.lastpfad =
        "Zwei gleiche Holzlaschen. Rechnerische Auflagerachse mittig in der Stiftgruppe.".into();
    v.ueberstand_mm = 185.;
    v.aufbau = Aufbau::HolzZwei;
    v.haupt.beladen(false);
    v.haupt.nk = 1;
    v.haupt.querbeleg = "Einzelanschluss in der Achse, Querkraft nur auf der Feldseite.".into();
    if let Some(a) = v.at.as_mut() {
        a.beleg = test.clone();
        a.abstandsbeleg = test.clone();
        a.nachweisverfahren = test.clone();
        a.gamma_h = 1.27;
        a.gamma_v = 1.32;
        a.min_stifte = 2;
        a.min_fugen = 4;
        a.max_seil = 0.1;
        a.reihenfaktor = 0.98;
        a.abstand_mm = [65., 60., 90., 80., 65., 60.];
        v.haupt.kmod_at = [0.6, 0.7, 0.81, 0.9, 1., 1.1];
        v.haupt.quer_at_kn = Some(49.);
        v.haupt.querbeleg = test.clone();
    }
    v.lasche = Lasche {
        t_mm: 70.,
        rand_mm: [125., 125., 130., 130.],
        holz: v.haupt.clone(),
        beleg: test.clone(),
        ..Default::default()
    };
    v.stift = StiftDaten {
        art: Mittel::Passbolzen,
        d: 12.,
        fu: 400.,
        loch_holz_mm: 12.,
        loch_stahl_mm: 12.5,
        scheibe_mm: 36.,
        scheibenloch_mm: 13.,
        scheibendicke_mm: 4.,
        quelle: test.clone(),
        ..Default::default()
    };
    v.reihen = [130., 270.]
        .map(|v_mm| Reihe {
            u_mm: 125.,
            v_mm,
            anzahl: 2,
            a1_mm: 120.,
        })
        .to_vec();
    v.dauer.insert(
        "Q".into(),
        Dauer {
            kled: Zeit::Mittel,
            quelle: test,
        },
    );
    v.bestaetigt = v.schluessel(&s.bestaetigt, "H1-A");
    (plan, s, v)
}

#[test]
fn laschen_an_beiden_enden_de_und_at_mit_fem() {
    for at in [false, true] {
        let (p, s, v) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let mut liste = Liste::new();
        for ende in [Ende::A, Ende::B] {
            let mut v = v.clone();
            v.ende = ende;
            let name = format!("H1-{ende:?}");
            v.bestaetigt = v.schluessel(&s.bestaetigt, &name);
            let e = rechnen(&name, &v, &s.teile[0], &s.bestaetigt, &s, Some((&m, &l))).unwrap();
            assert!(e.gesperrt.is_empty(), "{:?}", e.faelle[0].sperren);
            assert!(e.massgebend.is_some());
            let a = e
                .faelle
                .iter()
                .max_by(|a, b| a.last.fv_kn.total_cmp(&b.last.fv_kn))
                .unwrap();
            nah(a.last.fv_kn, 21.6);
            nah(a.last.m_knm, 0.);
            nah(a.kmod, if at { 0.81 } else { 0.8 });
            assert_eq!(a.stifte.len(), 4);
            assert_eq!(a.quer.len(), 2);
            let h = &a.stifte[0];
            nah(h.kraft_kn[1], 5.4);
            nah(h.fuge.fh_mpa[0].unwrap(), 25.256 / 1.53);
            assert_eq!(h.fuge.modi.len(), 4);
            assert_eq!(h.fuge.massgebend, ["8.7 j"]);
            nah(h.fuge.rk_kn, 5.94309428276481);
            nah(
                a.maximal.unwrap(),
                if at {
                    0.755464359935854
                } else {
                    0.738251791280497
                },
            );
            if at {
                nah(h.reihenfaktor, 0.98);
                nah(a.quer[0].rd_kn.unwrap(), 49.);
                let mut fehlt = v.clone();
                fehlt.at.as_mut().unwrap().beleg.clear();
                assert!(fehlt.pruefen(&s.teile[0], &s).is_err());
            } else {
                let q = &a.quer[0];
                nah(q.he_mm, 270.);
                nah(q.ks, 1.12);
                nah(q.kr, 2. / (1. + (130. / 270_f64).powi(2)));
                nah(q.tef_mm, 144.);
                nah(
                    q.rd_kn.unwrap(),
                    1.12 * q.kr * (6.5 + 18. * 0.675_f64.powi(2)) * 57600_f64.powf(0.8) * 0.4 * 0.8
                        / 1300.,
                );
            }
            liste.insert(name, v);
        }
        let kopie: Liste = serde_json::from_slice(&serde_json::to_vec(&liste).unwrap()).unwrap();
        assert_eq!(kopie, liste);
        let aus = ausgabe(&kopie, &s, &s.bestaetigt, &m, &l);
        assert_eq!(aus["designApproved"], false);
        assert_eq!(aus["joints"][0]["result"]["stand"], v.bestaetigt);
        if let Some(dir) = std::env::var_os("STRUCT_HOLZANSCHLUSS_ORDNER") {
            let o = std::path::Path::new(&dir);
            let name = if at {
                "Holzanschluss-AT.json"
            } else {
                "Holzanschluss-DE.json"
            };
            assert!(o.is_absolute() && o.is_dir() && !o.join(name).exists());
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            let mut data = serde_json::to_value(stand).unwrap();
            data["holzanschluss"] = json!(liste);
            let gespeichert: crate::entwurf::Stand = serde_json::from_value(data).unwrap();
            crate::entwurf::speichern(&o.join(name), &p, &gespeichert).unwrap();
            let neu = crate::entwurf::lesen(&o.join(name), &p).unwrap();
            let bericht = crate::arbeit::erneut(&p, &neu).unwrap();
            assert_eq!(bericht["timberConnections"], aus);
        }
    }
}

fn hand(
    s: &System,
    v: &mut Eingabe,
    fu_kn: f64,
    fv_kn: f64,
    m_knm: f64,
    zug_kn: f64,
) -> R<Auswertung> {
    v.manuell = true;
    v.saetze = vec![Hand {
        name: "STR".into(),
        beleg: "Testansatz".into(),
        fu_kn,
        fv_kn,
        m_knm,
        zug_kn,
        kled: Zeit::Kurz,
    }];
    v.bestaetigt = v.schluessel(&s.bestaetigt, "X");
    rechnen("X", v, &s.teile[0], &s.bestaetigt, s, None)
}
#[test]
fn manuelle_gruppe_versatz_abstand_stand() {
    let (_, s, mut v) = beispiel(false);
    v.reihen[1].u_mm = 185.;
    let e = hand(&s, &mut v, -18., 4., 0.4, 0.).unwrap();
    let a = &e.faelle[0];
    assert!(a.sperren.is_empty(), "{:?}", a.sperren);
    let mut sum = [0.; 3];
    for (p, st) in e.bild.haupt.punkte_mm.iter().zip(&a.stifte) {
        sum[0] += st.kraft_kn[0];
        sum[1] += st.kraft_kn[1];
        sum[2] += (p[0] - 215.) * st.kraft_kn[1] - (p[1] - 200.) * st.kraft_kn[0];
    }
    nah(sum[0], -18.);
    nah(sum[1], 4.);
    nah(sum[2], 400.);
    v.reihen[0].u_mm = 39.;
    assert!(rechnen("X", &v, &s.teile[0], &s.bestaetigt, &s, None).is_err());
    let e = hand(&s, &mut v, -18., 4., 0.4, 0.).unwrap();
    assert!(e.massgebend.is_none());
    assert!(e.faelle[0].stifte.is_empty());
    assert!(e.faelle[0].anordnung[0].engste["Hirnholz links"].knapp());
}
#[test]
fn eingabeansicht_und_auswertung_bleiben_am_lauf() {
    use eframe::egui;
    let (p, s, v) = beispiel(false);
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    for [w, h] in [[1440., 900.], [1280., 720.], [720., 620.]] {
        let ctx = egui::Context::default();
        let mut sicht = Sicht::default();
        let mut liste = Liste::from([("H1-A".into(), v.clone())]);
        let input = egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(w, h),
            )),
            ..Default::default()
        };
        let result = ctx.run(input, |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                egui::ScrollArea::vertical().show(ui, |ui| {
                    sicht.zeigen(
                        ui,
                        &s,
                        &mut liste,
                        Some("H1"),
                        &s.bestaetigt,
                        Some((&m, &l)),
                    );
                });
            });
        });
        assert!(!result.shapes.is_empty());
        assert_eq!(liste["H1-A"], v);
    }
}

#[test]
fn johansen_holz_stahl_und_zwischenblech() {
    let (_, s, mut v) = beispiel(false);
    v.aufbau = Aufbau::HolzEin;
    let a = hand(&s, &mut v, -20., 0., 0., 0.).unwrap();
    let f = &a.faelle[0].stifte[0].fuge;
    nah(a.stift.my_rk_nmm, 76745.42328694);
    // Ein Schnitt, C24, t1=70, t2=160 mm, d=12 mm, fu=400 N/mm².
    let referenz = [
        21.21504,
        48.49152,
        16.28871686964,
        8.53498297806,
        17.47199190195,
        7.84353770376,
    ];
    assert_eq!(f.modi.len(), referenz.len());
    for (m, wert) in f.modi.iter().zip(referenz) {
        nah(m.rk_kn, wert)
    }
    let duenn = 7.84353770376;
    let dick = 11.09243739765;
    for aufbau in [Aufbau::BlechEin, Aufbau::BlechAussen] {
        v.aufbau = aufbau;
        for (t, r) in [(6., duenn), (9., (duenn + dick) / 2.), (12., dick)] {
            v.lasche.t_mm = t;
            let e = hand(&s, &mut v, -20., 0., 0., 0.).unwrap();
            let a = &e.faelle[0];
            assert!(a.sperren.is_empty(), "{:?}", a.sperren);
            let f = &a.stifte[0].fuge;
            nah(f.rk_kn, r);
            assert_eq!(f.massgebend.len(), if t == 9. { 2 } else { 1 });
            let b = a.block.as_ref().unwrap();
            nah(b.l_t_mm, 128.);
            nah(b.l_v_mm, 454.);
            nah(b.netto_t_mm2, 20480.);
            nah(b.rd_kn, 1.5 * 20480. * 14.5 * 0.9 / 1300.);
            let nef = 2_f64.powf(0.9) * (120. / 156_f64).powf(0.25);
            nah(
                a.stifte[0].rd_kn,
                r * 0.9 / 1.3 * aufbau.fugen() as f64 * nef / 2.,
            );
        }
    }
    v.aufbau = Aufbau::BlechInnen;
    v.lasche.schlitz_mm = 16.;
    v.stift.art = Mittel::Stabduebel;
    let r = hand(&s, &mut v, -20., 0., 0., 0.).unwrap();
    nah(r.bild.haupt.t_mm, 72.);
    let f = &r.faelle[0].stifte[0].fuge;
    assert_eq!(f.modi.len(), 3);
    nah(f.modi[0].rk_kn, 21.821184);
    nah(f.modi[2].rk_kn, dick);
    nah(r.faelle[0].block.as_ref().unwrap().kraft_kn, 10.);
    v.aufbau = Aufbau::BlechEin;
    assert!(hand(&s, &mut v, -20., 0., 0., 0.).is_err());
}

#[test]
fn seilwirkung_und_einzelbolzen() {
    let (_, s, mut v) = beispiel(false);
    v.aufbau = Aufbau::HolzEin;
    v.stift.art = Mittel::Bolzen;
    v.stift.bolzen_geeignet = true;
    v.stift.seil = true;
    v.stift.zug_rk_kn = 25.;
    let e = hand(&s, &mut v, -4., 0., 0., 0.).unwrap();
    let f = &e.faelle[0].stifte[0].fuge;
    let zug = PI / 4. * (36. * 36. - 13. * 13.) * 7.5e-3;
    nah(e.stift.fax_rk_kn, zug);
    nah(f.modi[0].seil_kn, 0.);
    nah(f.modi[5].seil_kn, zug / 4.);
    v.stift.scheibe_mm = 60.;
    v.reihen.truncate(1);
    v.reihen[0].anzahl = 1;
    let e = hand(&s, &mut v, -4., 0., 0., 0.).unwrap();
    let k = &e.faelle[0].stifte[0];
    nah(k.fuge.modi[5].seil_kn, k.fuge.modi[5].johansen_kn / 4.);
    nah(k.rd_kn, 0.5 * k.fuge.rk_kn * 0.9 / 1.3);
    let e = hand(&s, &mut v, -4., 0., 0.1, 0.).unwrap();
    assert!(e.massgebend.is_none());
    v.reihen[0].anzahl = 2;
    assert!(hand(&s, &mut v, -4., 0., 0., 0.).is_err());
}

#[test]
fn schrauben_zug_und_scherung_ohne_doppelansatz() {
    let (_, s, mut v) = beispiel(false);
    v.aufbau = Aufbau::HolzEin;
    v.lasche.t_mm = 100.;
    v.stift = StiftDaten {
        quelle: "Testprodukt EN 14592".into(),
        art: Mittel::Schraube,
        d: 8.,
        zug_rk_kn: 18.,
        seil: true,
        schraube: Schraube {
            kern_mm: 5.4,
            eindringung_mm: 90.,
            gewinde_mm: 72.,
            glatter_anteil_mm: 10.,
            gleich_d: true,
            vorgebohrt: true,
            selbstbohrend: true,
            fuehrung_mm: 5.3,
            bohrbeleg: "Versuch am synthetischen Testprodukt".into(),
            quer_blech_rd_kn: None,
            block_axial_rd_kn: None,
            blockbeleg: String::new(),
            my_rk_nmm: 18900.,
            kopf_mm: 16.,
            fhead: 12.,
            rho_a: 350.,
            kopfabriss_rk_kn: 20.,
            stahl_rd_kn: 13.,
            zug: true,
        },
        ..Default::default()
    };
    let e = hand(&s, &mut v, -2., 0., 0., 2.).unwrap();
    let a = &e.faelle[0];
    assert!(a.sperren.is_empty(), "{:?}", a.sperren);
    nah(e.stift.d_eff_mm, 5.94);
    let ax = 4_f64.powf(0.9) * 3.072 * 0.9 / 1.3;
    nah(a.zug_rd_kn, ax);
    let k = &a.stifte[0];
    nah(k.eta, (2. / ax).powi(2) + (0.5 / k.rd_kn).powi(2));
    assert!(k.fuge.modi.iter().all(|m| m.seil_kn == 0.));
    let e = hand(&s, &mut v, -2., 0., 0., 0.).unwrap();
    assert!(e.faelle[0].stifte[0].fuge.modi[5].seil_kn > 0.);
    v.stift.schraube.fuehrung_mm = 5.5;
    assert!(hand(&s, &mut v, -2., 0., 0., 0.).is_err());
}

#[test]
fn querzug_wechselrichtung_und_aussermittiger_knoten() {
    let (p, s, mut v) = beispiel(false);
    v.ueberstand_mm = 155.;
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    v.bestaetigt = v.schluessel(&s.bestaetigt, "X");
    let e = rechnen("X", &v, &s.teile[0], &s.bestaetigt, &s, Some((&m, &l))).unwrap();
    for a in &e.faelle {
        nah(a.last.m_knm, -0.03 * a.last.fv_kn);
    }
    v.reihen[0].anzahl = 1;
    v.reihen[1].anzahl = 1;
    let e = hand(&s, &mut v, 0., 10., 0., 0.).unwrap();
    let q = &e.faelle[0].quer[0];
    nah(
        q.rd_kn.unwrap(),
        14. * 160. * (270. / 0.325_f64).sqrt() * 0.9 / 1300.,
    );
    v.saetze[0].kled = Zeit::Mittel;
    v.saetze[0].fu_kn = -14.;
    v.saetze[0].fv_kn = 0.;
    let mut zweite = v.saetze[0].clone();
    zweite.name = "Druck".into();
    zweite.fu_kn = 9.;
    v.saetze.push(zweite);
    v.bestaetigt = v.schluessel(&s.bestaetigt, "X");
    let e = rechnen("X", &v, &s.teile[0], &s.bestaetigt, &s, None).unwrap();
    assert_eq!(e.faelle.len(), 4);
    nah(e.faelle[2].last.fu_kn, 16.);
    nah(e.faelle[3].last.fu_kn, -18.5);
}

#[test]
fn nettoquerschnitt_und_ausserhalb_des_anwendungsbereichs() {
    let (p, s, mut v) = beispiel(false);
    let e = hand(&s, &mut v, -20., 0., 0., 0.).unwrap();
    let a = &e.faelle[0];
    assert_eq!(a.netto.len(), 2);
    nah(a.netto[0].flaeche_mm2, 160. * 376.);
    nah(a.netto[1].flaeche_mm2, 70. * 376.);
    nah(a.netto[1].kraft_kn, 10.);
    nah(a.netto[1].faktor, 2. / 3.);
    v.reihen[1].u_mm = 185.;
    let e = hand(&s, &mut v, -20., 0., 0., 0.).unwrap();
    nah(e.faelle[0].netto[0].flaeche_mm2, 160. * 388.);
    v.stift.art = Mittel::Stabduebel;
    let e = hand(&s, &mut v, -20., 0., 0., 0.).unwrap();
    nah(e.faelle[0].netto[1].faktor, 0.4);
    v.haupt.nachbar_mm = Some(190.);
    let e = hand(&s, &mut v, -20., 2., 0., 0.).unwrap();
    assert!(e.massgebend.is_none());
    v.haupt.nachbar_mm = None;
    v.manuell = false;
    v.ebene = Ebene::XY;
    v.reihen = [60., 100.]
        .map(|v_mm| Reihe {
            u_mm: 125.,
            v_mm,
            anzahl: 2,
            a1_mm: 120.,
        })
        .to_vec();
    v.bestaetigt = v.schluessel(&s.bestaetigt, "X");
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let e = rechnen("X", &v, &s.teile[0], &s.bestaetigt, &s, Some((&m, &l))).unwrap();
    assert!(e.massgebend.is_none());
    assert!(e
        .faelle
        .iter()
        .all(|a| a.last.sperre.is_some() && a.stifte.is_empty()));
}
