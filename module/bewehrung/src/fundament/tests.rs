use super::*;

#[test]
fn fundamentreihen_ohne_betonanteil_und_unabhaengige_maximumsuche() {
    let (p, mut f) = beispiel();
    f.deckung = None;
    f.lasten[0].aktion[2] = -2400.;
    let mut r = Reihe {
        a_d: 0.3,
        phi: 10.,
        zahl: 10,
        buegelbreite: 110.,
        dorn: 40.,
        auslauf: 55.,
    };
    f.ringe.push(r.clone());
    r.a_d = 0.8;
    f.ringe.push(r.clone());
    r.a_d = 1.30;
    f.ringe.push(r);
    let e = f.rechnen(&f.signatur(&p)).unwrap();
    let b = e.faelle[0].stanzen.as_ref().unwrap();
    assert!(b.kritisch.eta > 1.0, "η {}", b.kritisch.eta);
    let d = b.d_mm;
    let vmin = 0.035 * (1. + (200. / d).sqrt()).powf(1.5) * 30.0_f64.sqrt();
    let vrd = vmin.max(0.10 * (1. + (200. / d).sqrt()) * (100. * 30. * b.rho).cbrt());
    let mut maximum = 0.0_f64;
    for i in 1..=20000 {
        let a = i as f64 / 20000. * (2. * d).min(825.);
        let fl = (350. * 350. + 1400. * a + PI * a * a) / 1e6;
        let v = 2400. * (1. - fl / 4.);
        let eta = 1.10 * v * 1000. / ((1400. + 2. * PI * a) * d * vrd * 2. * d / a);
        maximum = maximum.max(eta);
    }
    assert!(nah(maximum, b.kritisch.eta));
    assert!(nah(
        b.asw_12_mm2,
        b.kritisch.gewichtet_kn * 1000. / (250. + 0.25 * d)
    ));
    assert_eq!(b.reihen.len(), 3);
    assert!(nah(b.reihen[0].asw_erf, b.asw_12_mm2 / 2.));
    assert!(nah(b.reihen[1].asw_erf, b.asw_12_mm2 / 2.));
    assert!(b.reihen[2].asw_erf >= b.reihen[2].asw_min);
    assert_eq!(e.bewehrung.positionen.len(), 7);
    for (i, k) in e.bewehrung.ringe.iter().enumerate() {
        assert_eq!(k.schenkel.len(), 2 * f.ringe[i].zahl);
        for xy in k.schenkel.chunks_exact(2) {
            assert!(nah((xy[0][0] - xy[1][0]).hypot(xy[0][1] - xy[1][1]), 110.));
        }
    }
    f.ringe[1].a_d = 0.88;
    assert!(f
        .rechnen(&f.signatur(&p))
        .unwrap()
        .fehler
        .iter()
        .any(|m| m.contains("Radialabstand")));
}
#[test]
fn auftrieb_und_erde_je_einmal_sowie_weltlage() {
    let (p, mut f) = beispiel();
    f.winkel = 90.;
    f.ort = [4., 5., 3.];
    f.tiefe = 1200.;
    f.erde = 18.;
    f.wasser = 10.;
    f.satt = 20.;
    let l = &mut f.lasten[0];
    l.wasser_mm = 800.;
    l.faktoren = [1.35, 1.10, 1.00];
    let e = f.rechnen(&f.signatur(&p)).unwrap();
    let q = &e.faelle[0];
    assert!(nah(
        q.kontakt.n_kn,
        600. + 50. * 1.35 + 4. * (0.4 * 18. + 0.3 * 20.) * 1.10 - 32.
    ));
    assert!(nah(q.schnitte[0].v_anschnitt_kn, 247.5));
    let st = &e.bewehrung.staebe[0];
    assert!(nah(st.modell_m[0][0], 4. - st.lokal_mm[0][1] / 1000.));
    assert!(nah(st.modell_m[0][1], 5. + st.lokal_mm[0][0] / 1000.));
}

#[test]
fn uebergaben_und_ruecklesen() {
    let Some(wurzel) = std::env::var_os("REBAR_FUNDAMENT_ORDNER") else {
        return;
    };
    for land in ["DE", "AT"] {
        let dir = Path::new(&wurzel).join(land);
        let p = Plan::oeffnen(
            &dir.join("Platte.kplan"),
            &std::sync::atomic::AtomicBool::new(false),
        )
        .unwrap();
        let path = dir.join("Bericht.json");
        let mut v = eingang::datei(&path, &p).unwrap();
        assert!(!v.fundamente.is_empty());
        for f in &mut v.fundamente {
            assert_eq!(f.land, land);
            vervollstaendigen(f, &p);
            let e = f.rechnen(&f.signatur(&p)).unwrap();
            assert!(e.fehler.is_empty(), "{land} · {:?}", e.fehler);
            assert!(
                e.offen.iter().all(|m| m.contains("Synthetische STRUCT")),
                "{land} · {:?}",
                e.offen
            );
            assert!(e.faelle.iter().any(|q| q.stanzen.is_some()));
            assert!(!e
                .faelle
                .iter()
                .any(|q| q.art == "ULS_GEO" || q.art == "ULS_EQU"));
            let emax = e
                .faelle
                .iter()
                .filter_map(|q| q.stanzen.as_ref())
                .map(|q| q.kritisch.eta)
                .fold(0., f64::max);
            println!(
                "{land} · {} Kombinationen · {} Stäbe · {:.3} kg · η Stanzen {:.4} · {} offen",
                f.lasten.len(),
                e.bewehrung.staebe.len(),
                e.bewehrung.masse_kg,
                emax,
                e.offen.len()
            );
            let mut defekt = f.clone();
            defekt.lasten[0].aktion[2] -= 1.;
            assert!(defekt.pruefen().is_err());
            let mut manuell = f.clone();
            manuell.trennen();
            assert!(
                !manuell.ohne_gewicht && manuell.pruefer.is_empty() && manuell.stand.is_empty()
            );
            assert!(manuell.pruefen().is_err());
            manuell.ohne_gewicht = true;
            for l in &mut manuell.lasten {
                l.beleg = HINWEIS.into();
            }
            let e = manuell.rechnen(&manuell.signatur(&p)).unwrap();
            assert_eq!(
                e.offen.iter().any(|m| m.contains("Synthetische STRUCT")),
                f.herkunft.as_ref().unwrap().synthetisch
            );
        }
        let doc: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        for (pfad, falsch) in [
            (
                "/foundationDesign/planReference/snapshotHash",
                serde_json::json!("Fremd"),
            ),
            ("/foundationDesign/run", serde_json::json!("Fremdlauf")),
            ("/foundationDesign/units", serde_json::json!("N, mm")),
            (
                "/foundationDesign/foundations/0/cases/0/atBaseExcludesFootingCoverWater",
                serde_json::json!(false),
            ),
            (
                "/foundationDesign/foundations/0/cases/0/factors/0",
                serde_json::json!(1.35),
            ),
            (
                "/foundationDesign/foundations/0/cases/0/contributions/0/factor",
                serde_json::json!(1.35),
            ),
            (
                "/foundationDesign/foundations/0/cases/0/netCompressionKN",
                serde_json::json!(1.),
            ),
            (
                "/foundationDesign/foundations/0/cases/0/atBaseLocal/2",
                serde_json::json!(-1500.),
            ),
            (
                "/foundationDesign/foundations/0/cases/0/kind",
                serde_json::json!("ULS_GEO"),
            ),
        ] {
            let mut defekt = doc.clone();
            let r = if defekt.pointer("/result/payload").is_some() {
                defekt.pointer_mut("/result/payload").unwrap()
            } else {
                &mut defekt
            };
            *r.pointer_mut(pfad).unwrap() = falsch;
            assert!(
                eingang::lesen(&serde_json::to_vec(&defekt).unwrap(), &p).is_err(),
                "{pfad}"
            );
        }
        if std::env::var_os("REBAR_FUNDAMENT_NUR_PRUEFEN").is_some() {
            continue;
        }
        let aus = dir.join("REBAR");
        std::fs::create_dir_all(&aus).unwrap();
        let entwurf = crate::entwurf::Stand {
            fundament: Some(v.clone()),
            ..Default::default()
        };
        let datei = aus.join("Bewehrung.json");
        if !datei.exists() {
            crate::entwurf::speichern(&datei, &p, &entwurf).unwrap();
        }
        assert_eq!(crate::entwurf::lesen(&datei, &p).unwrap(), entwurf);
        let json = aus.join("Fundamentplan.json");
        let html = aus.join("Fundamentplan.html");
        for datei in [&json, &html] {
            if !datei.exists() {
                ausgeben(datei, &p, &v).unwrap();
            }
        }
        let erneut = eingang::datei(&json, &p).unwrap();
        assert_eq!(erneut, v);
        let text = std::fs::read_to_string(&html).unwrap();
        assert!(
            text.contains("Durchstanzen")
                && text.contains("Verankerung")
                && text.contains("</html>")
        );
        assert!(!text.contains("NaN") && !text.contains("inf MPa"));
        let e = erneut.rechnen(&erneut.starten(&p).unwrap()).unwrap();
        let gespeichert: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&json).unwrap()).unwrap();
        for (i, q) in e.iter().enumerate() {
            assert_eq!(
                gespeichert["foundations"][i]["result"],
                serde_json::to_value(q).unwrap()
            );
        }
    }
}
#[test]
fn egui_schaltet_ohne_eingabeverlust() {
    let (p, f) = beispiel();
    let mut v = Some(Eingabe {
        fundamente: vec![f],
        ..Eingabe::neu(&p)
    });
    let original = v.clone();
    let ctx = egui::Context::default();
    let mut sicht = Sicht::default();
    for x in [1440., 1280., 760.] {
        for seite in 0..=6 {
            sicht.pruefseite(seite, &p, v.as_ref().unwrap());
            let input = egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(x, 720.),
                )),
                ..Default::default()
            };
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    egui::ScrollArea::vertical().show(ui, |ui| sicht.zeigen(ui, &p, &mut v));
                });
            });
            assert_eq!(original, v);
        }
    }
}
const HINWEIS: &str =
    "Synthetische Prüfwerte für die Schnittstellenkontrolle. Keine Projektannahme.";
fn vervollstaendigen(f: &mut Fundament, p: &Plan) {
    f.norm = if f.de() { DIN } else { OEN }.into();
    f.pruefer = HINWEIS.into();
    f.normbeleg = HINWEIS.into();
    f.boden = HINWEIS.into();
    f.verfahren = HINWEIS.into();
    f.beleg_verankerung = HINWEIS.into();
    f.risse = HINWEIS.into();
    f.horizontal = HINWEIS.into();
    f.c = [350.; 2];
    f.deck = [50.; 6];
    f.wlim = 0.30;
    f.kriechen = 2.;
    f.fck = 30.;
    f.fyk = 500.;
    f.dg = 16.;
    f.dichte = 7850.;
    f.lagen = std::array::from_fn(|i| Lage {
        phi: if i < 2 { 14. } else { 12. },
        teilung: 150.,
    });
    if !f.de() {
        // Ausschließlich synthetische, unabhängig deklarierte Projektwerte.
        f.at = Some(National {
            gamma_c: 1.5,
            gamma_s: 1.15,
            acc: 0.92,
            act_b: 1.,
            verbund_unten: 250.,
            mindestdicke: 160.,
            phi_min: 10.,
            abstand: 200.,
            k1: 1.,
            k2: 5.,
            as_min: 0.0013,
            as_fct: 0.26,
            as_max: 0.04,
            quer_min: 0.2,
            xi: 0.45,
            c_schub: 0.12,
            c_stanz: 0.11,
            v600: 0.035,
            v800: 0.035,
            rho_max: 0.02,
            beta_min: 1.16,
            k_stanz: [0.6; 2],
            vmax: 1.48,
            vmax_rand: 4.5,
            entlastung: 1.,
            fyd_eff: 325.,
            phi_d: 0.05,
            out: 1.5,
            erste: 0.3,
            zweite: 0.8,
            weitere: 0.5,
            anteil_weitere: 0.35,
            asw_min: 0.06,
            tangential: 1.5,
            riss_k3: 3.4,
            riss_k14: 0.17,
            kt: 0.4,
            char_c: 0.6,
            char_s: 0.8,
            qp_c: 0.45,
            lb_min_phi: 10.,
            lb_min_mm: 100.,
            lb_min_faktor: 0.3,
            anker_min_fyd: false,
            faktor_querzug: 1.5,
            zwei_reihen: true,
            beleg: HINWEIS.into(),
        });
    }
    let g = f.verlegen().unwrap().deckung(f).unwrap();
    f.deckung = Some(g.beispiel(&f.land, &f.region, &f.id));
    f.stand = f.signatur(p);
}
fn beispiel() -> (Plan, Fundament) {
    let p = Plan::beispiel();
    let mut f = Fundament {
        id: "F-1".into(),
        land: "DE".into(),
        region: "Bayern".into(),
        b: [2000.; 2],
        h: 500.,
        tiefe: 500.,
        beton: 25.,
        ohne_gewicht: true,
        ..Default::default()
    };
    for art in ART {
        f.lasten.push(Last {
            name: art.into(),
            art: art.into(),
            beleg: HINWEIS.into(),
            aktion: [
                0.,
                0.,
                if art == "ULS_STR" { -600. } else { -400. },
                0.,
                0.,
                0.,
            ],
            faktoren: [1.; 3],
            ..Default::default()
        });
    }
    vervollstaendigen(&mut f, &p);
    (p, f)
}
#[test]
fn zentrierte_stuetze_durchgerechneter_handfall() {
    let (p, f) = beispiel();
    let e = f.rechnen(&f.signatur(&p)).unwrap();
    assert!(e.fehler.is_empty(), "{:?}", e.fehler);
    assert!(e.offen.is_empty(), "{:?}", e.offen);
    let g = &e.faelle[0];
    assert!(nah(g.kontakt.n_kn, 650.));
    assert!(g.kontakt.ecken_kpa.iter().all(|&x| nah(x, 162.5)));
    let q = &g.schnitte[0];
    assert!(nah(q.m_anschnitt_knm, 150. * 2. * 0.825_f64.powi(2) / 2.));
    assert!(nah(q.v_anschnitt_kn, 150. * 2. * 0.825));
    let a = q.lagen[0].anker.as_ref().unwrap();
    assert!(nah(a.reaktion_kn_m, 150. * 0.25));
    assert!(nah(a.ze_mm, 825. - 125. + 0.15 * 350.));
    assert!(nah(a.frei_mm, 200.));
    let st = g.stanzen.as_ref().unwrap();
    assert!(nah(st.kritisch.beta, 1.10));
    assert!(nah(st.kritisch.boden_kn, 150. * st.kritisch.flaeche_m2));
    assert!(st.kritisch.a_mm > 0. && st.kritisch.a_mm < 825.);
    assert_eq!(e.bewehrung.positionen.len(), 4);
    assert_eq!(
        e.bewehrung
            .positionen
            .iter()
            .map(|q| q.anzahl)
            .sum::<usize>(),
        e.bewehrung.staebe.len()
    );
    assert_eq!(e.deckung.as_ref().unwrap().seiten.len(), 6);
}
#[test]
fn kontakt_mit_klaffender_fuge_und_biaxialer_drehung() {
    let (_, mut f) = beispiel();
    f.lasten[0].aktion[4] = 325.;
    let s = kontakt::Sohle::neu(&f, &f.lasten[0]).unwrap();
    assert!(nah(s.flaeche_m2, 3.0));
    assert!(nah(s.ecken_kpa[0], 0.0) && nah(s.ecken_kpa[1], 650. * 2. / 3.));
    assert!(nah(s.spannung([-0.5, 0.]), 0.));
    let waagrecht = s.ring([0., 0.], [0.35, 0.35], 0.60).unwrap();
    let mut lot = f.clone();
    lot.lasten[0].aktion[4] = 0.;
    lot.lasten[0].aktion[3] = -325.;
    let senkrecht = kontakt::Sohle::neu(&lot, &lot.lasten[0])
        .unwrap()
        .ring([0., 0.], [0.35, 0.35], 0.60)
        .unwrap();
    assert!(
        nah(waagrecht[0], senkrecht[0])
            && nah(waagrecht[1], senkrecht[2])
            && nah(waagrecht[2], senkrecht[1])
    );
    f.lasten[0].aktion[3] = -195.;
    let s = kontakt::Sohle::neu(&f, &f.lasten[0]).unwrap();
    let t = s.rechteck([-1., -1.], [1., 1.]);
    assert!(nah(t[0], 600.) && nah(t[1], 325.) && nah(t[2], 195.));
    let r = s.ring([0., 0.], [0.35, 0.35], 0.60).unwrap();
    assert!(r[0] > 0. && r[0] < 600.);
    f.lasten[0].aktion[4] = 650.;
    assert!(kontakt::Sohle::neu(&f, &f.lasten[0]).is_err());
}
#[test]
fn umdeuten_und_doppelte_gewichtung_sind_unzulaessig() {
    let (p, mut f) = beispiel();
    f.lasten[0].art = "ULS_GEO".into();
    assert!(f.rechnen(&f.signatur(&p)).is_err());
    f.lasten[0].art = "ULS_STR".into();
    f.lasten[1].faktoren[0] = 1.35;
    assert!(f.rechnen(&f.signatur(&p)).is_err());
    f.lasten[1].faktoren = [1.; 3];
    f.ohne_gewicht = false;
    assert!(f.rechnen(&f.signatur(&p)).is_err());
}
