use super::*;
const TEST: &str = "Synthetische Prüfannahme für den Rechenvergleich, keine Projektgeltung";
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-7 * (1. + b.abs()), "{a} ≠ {b}")
}
fn beispiel(at: bool) -> (crate::plan::Plan, System, holzbau::Liste, Eingabe) {
    let (p, s, h) = decke::beispiel(at);
    let mut v = Decke::neu(&s);
    v.staebe = h.keys().cloned().collect();
    v.modell = Modell::Balkenfeld;
    v.breite_m = 4.5;
    v.rand_gelenkig = true;
    v.lastbreite_m = 0.5;
    v.lokal_mm_kn = Some(0.);
    v.nutzung = "Wohnung · synthetischer Rechenvergleich".into();
    v.grundlage = TEST.into();
    v.massenbeleg = TEST.into();
    v.lagerbeleg = TEST.into();
    v.daempfung = if at { 0.03 } else { 0.01 };
    v.daempfungsbeleg = TEST.into();
    v.ortsbeleg = TEST.into();
    v.dynamikbeleg = TEST.into();
    v.schichten.push(Schicht {
        name: "Durchlaufende Querlage · synthetisch".into(),
        d_mm: 80.,
        e_quer_mpa: 10500.,
        e_laengs_mpa: None,
        wirksam: 0.8,
        masse_kg_m2: 40.,
        beleg: TEST.into(),
    });
    if at {
        v.at = Some(Oesterreich {
            klasse: Klasse::I,
            vereinbarung: TEST.into(),
            ausgabe: "Fachvergleich nach IHBV 2017, IV.2.2 · keine Normfreigabe".into(),
            estrich: Estrich::Nass,
            schwimmend: true,
            schuettung_kg_m2: 60.,
            aufbau: TEST.into(),
            person_n: 700.,
            projekt: None,
        });
    } else {
        v.de = Some(Deutsch {
            a_mm_kn: 1.,
            vereinbarung: TEST.into(),
        })
    }
    v.bestaetigt = v.schluessel("D1", &h, &s.bestaetigt);
    (
        p,
        s,
        h,
        Eingabe {
            felder: BTreeMap::from([("D1".into(), v)]),
        },
    )
}
#[test]
fn balkenfeld_knotenlast_und_schwingungen_im_gesamtmodell() {
    for at in [false, true] {
        let (p, s, h, v) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let e = rechnen("D1", &v.felder["D1"], &h, &s, &s.bestaetigt, &m, &l).unwrap();
        let z = e.feld.as_ref().unwrap();
        let g = if at { 1450. } else { 1280. };
        let hh = if at { 0.28_f64 } else { 0.32_f64 };
        let ei = 11.5e9 * 0.16 * hh.powi(3) / 12.;
        let f = PI / 72. * (ei * G / g).sqrt();
        nah(z.ei_n_m2, ei);
        nah(z.ei_quer_nm, 358400.);
        nah(z.masse_kg_m2, g / G / 0.75);
        nah(e.massen.global_kg, g * 36. / G);
        nah(z.frequenz_ohne_schub_hz, f);
        nah(e.fem.punktlast_mm_kn.wert, 1e6 * 216. / (48. * ei));
        assert!((e.fem.frequenz_hz / f - 1.).abs() < 0.0001);
        assert!(z.antwort.frequenz_hz > f);
        assert!(z.antwort.impuls_m_ns2.wert > 0.);
        assert!(z.antwort.punktlast_mm_kn.wert < e.fem.punktlast_mm_kn.wert);
        assert!(z.antwort.orthogonalitaet < 1e-8 && e.fem.gleichgewicht < 1e-8);
        assert!(e.balken.iter().all(|q| q
            .holz
            .gzg
            .iter()
            .any(|g| g.art == "Ende" && g.kriechen_mm.abs() > 0.)));
        if at {
            assert!(e.bemessung["b"].is_null());
            assert_eq!(e.bemessung["beschleunigung_erforderlich"], true);
            let f = e.bemessung["f_Bemessung_Hz"].as_f64().unwrap();
            let b = (6. / 1.1 * (358400. * 0.75 / ei).powf(0.25)).min(4.5);
            let masse = 3. * b * g / G / 0.75;
            nah(e.bemessung["M_modal_kg"].as_f64().unwrap(), masse);
            nah(
                e.bemessung["a_rms_m_s2"].as_f64().unwrap(),
                280. * (-0.4 * f).exp() / (0.06 * masse),
            );
            nah(
                e.bemessung["a_proHolz_2013_m_s2"].as_f64().unwrap(),
                280. * (-0.47 * f).exp() / (0.06 * masse),
            );
            assert!(e
                .vergleich
                .iter()
                .any(|q| q.titel == "Schwingbeschleunigung" && q.eta > 1.));
            let mut eigen = v.felder["D1"].clone();
            eigen.at.as_mut().unwrap().person_n = 650.;
            assert!(grenzen::pruefen(&eigen).is_err());
            let a = eigen.at.as_mut().unwrap();
            a.klasse = Klasse::Projekt;
            a.projekt = Some(AtGrenzen {
                min_hz: 4.7,
                grenze_hz: 8.,
                w_mm_kn: 0.65,
                a_rms_m_s2: 0.08,
                alpha_exponent: 0.51,
            });
            eigen.bestaetigt = eigen.schluessel("D1", &h, &s.bestaetigt);
            let projekt = rechnen("D1", &eigen, &h, &s, &s.bestaetigt, &m, &l).unwrap();
            nah(
                projekt.bemessung["a_rms_m_s2"].as_f64().unwrap(),
                260. * (-0.51 * f).exp() / (0.06 * masse),
            );
            assert!(
                projekt.bemessung["a_proHolz_2013_m_s2"].is_null()
                    && projekt.bemessung["a_IHBV_2022_m_s2"].is_null()
            );
        } else {
            nah(e.bemessung["b"].as_f64().unwrap(), 120.);
            let n = (((40. / f).powi(2) - 1.) * (4.5_f64 / 6.).powi(4) * ei / 0.75 / 358400.)
                .powf(0.25);
            nah(e.bemessung["n40_Gl_7_7"].as_f64().unwrap(), n);
            nah(
                e.bemessung["v_Gl_7_6"].as_f64().unwrap(),
                4. * (0.4 + 0.6 * n) / (36. * g / G + 200.),
            );
            nah(
                e.bemessung["v_Grenze"].as_f64().unwrap(),
                120_f64.powf(f * 0.01 - 1.),
            );
        }
        let bericht = ausgabe(&v, &h, &s, &s.bestaetigt, &m, &l);
        assert_eq!(bericht["designApproved"], false);
        assert_eq!(bericht["floors"][0]["result"]["stand"], e.stand);
        if let Some(dir) = std::env::var_os("STRUCT_HOLZDECKE_ORDNER") {
            let o = std::path::Path::new(&dir);
            let name = if at {
                "Holzdecke-AT.json"
            } else {
                "Holzdecke-DE.json"
            };
            assert!(o.is_absolute() && o.is_dir());
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            stand.holzbau = h;
            stand.holzdecke = Some(v);
            if !o.join(name).exists() {
                crate::entwurf::speichern(&o.join(name), &p, &stand).unwrap();
            }
            let geladen = crate::entwurf::lokal(&o.join(name)).unwrap();
            let gelesen = crate::entwurf::lesen(&o.join(name), &geladen).unwrap();
            assert_eq!(gelesen.holzdecke, stand.holzdecke);
            assert_eq!(gelesen.holzbau, stand.holzbau);
            let neu = crate::arbeit::erneut(&geladen, &gelesen).unwrap();
            assert_eq!(neu["timberFloorDesign"], bericht);
            println!(
                "{name} · f_FEM {:.5} Hz · f_Feld {:.5} Hz · w ≤ {:.6} mm/kN · Impuls ≤ {:.7} · {}",
                e.fem.frequenz_hz,
                z.antwort.frequenz_hz,
                z.antwort.punktlast_mm_kn.wert,
                z.antwort.impuls_m_ns2.wert,
                e.bemessung
            );
        }
    }
}

#[test]
fn einzelbalken_schub_und_modalnorm() {
    let (p, s, h, e) = beispiel(false);
    let mut v = e.felder["D1"].clone();
    v.staebe = BTreeSet::from(["H1".into()]);
    v.modell = Modell::Getrennt;
    v.schichten.clear();
    v.rand_gelenkig = false;
    v.lastbreite_m = 0.;
    v.breite_m = 0.75;
    v.bestaetigt = v.schluessel("D1", &h, &s.bestaetigt);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let z = rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l).unwrap();
    let q = z.feld.as_ref().unwrap();
    let ga = 650e6 * 0.16 * 0.32 * 5. / 6.;
    nah(
        q.antwort.punktlast_mm_kn.wert,
        z.fem.punktlast_mm_kn.wert + 1e6 * 6. / (4. * ga),
    );
    nah(
        q.antwort.frequenz_hz,
        q.frequenz_ohne_schub_hz / (1. + PI.powi(2) * q.ei_n_m2 / (ga * 36.)).sqrt(),
    );
    nah(
        q.antwort.moden[0].maximale_ordinate,
        (2. * G / (6. * 1280.)).sqrt(),
    );
    assert_eq!(q.antwort.anzahl_bis_40, 2);
    // Sin²(t)+sin²(2t) hat bei sin²(t)=5/8 den Wert 25/16.
    let vmax = 25. / 16. * 2. * G / (6. * 1280.);
    assert!(
        q.antwort.impuls_m_ns2.wert >= vmax - 1e-10 && q.antwort.impuls_m_ns2.wert < vmax * 1.001
    );
    v.modell = Modell::System;
    v.bestaetigt = v.schluessel("D1", &h, &s.bestaetigt);
    let z = rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l).unwrap();
    assert!(z.feld.is_none());
    assert!(z.offen.iter().any(|e| e.contains("Netzkonvergenz")));
    let mut grenze = z;
    grenze.vergleich.clear();
    grenze.fem.frequenz_hz = 8.;
    grenzen::bemessen(&v, &mut grenze).unwrap();
    assert_eq!(grenze.bemessung["sonderpruefung"], true);
    assert!(grenze.vergleich.is_empty());
    grenze.fem.frequenz_hz = 41.;
    grenzen::bemessen(&v, &mut grenze).unwrap();
    assert!(grenze.bemessung["n40_Gl_7_7"].is_null());
    assert!(grenze.offen.iter().any(|e| e.contains("Radikand")));
}

#[test]
fn konsistenz_der_massen_lager_und_grenzen() {
    for (a, b) in [(0.5, 150.), (1., 120.), (2., 80.), (4., 50.)] {
        nah(grenzen::b_wert(a).unwrap(), b)
    }
    assert!(grenzen::b_wert(4.1).is_err());
    let (p, s, h, e) = beispiel(false);
    let mut v = e.felder["D1"].clone();
    let m = s.netz(&p).unwrap();
    let mut l = fem::rechnen(&m, false).unwrap();
    v.breite_m = 4.2;
    assert!(rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l)
        .unwrap_err()
        .contains("bestätigen"));
    v.bestaetigt = v.schluessel("D1", &h, &s.bestaetigt);
    assert!(rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l)
        .unwrap_err()
        .contains("Gleichmäßige"));
    v = e.felder["D1"].clone();
    v.schichten[0].e_laengs_mpa = Some(5250.);
    v.bestaetigt = v.schluessel("D1", &h, &s.bestaetigt);
    let raster = rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l)
        .unwrap()
        .feld
        .unwrap();
    nah(raster.ei_n_m2, raster.balken_ei_nm2 + 0.75 * 179200.);
    let mut system = rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l).unwrap();
    let id = system.balken[1].knoten[1];
    *system.fem.nachgiebigkeiten_mm_kn.get_mut(&id).unwrap() *= 0.5;
    assert!(
        raster::rechnen(&v, &system.balken, &m, &system.fem, &system.massen)
            .unwrap_err()
            .contains("Nachgiebigkeit")
    );
    system.massen.knoten_kg.remove(&id);
    assert!(system::dynamik(&m, &l, &system.balken, &system.massen)
        .unwrap_err()
        .contains("ohne ständige Masse"));
    v = e.felder["D1"].clone();
    let i = m.faelle.iter().position(|k| k == "G").unwrap();
    l.faelle[i].last[2] += 1.;
    assert!(rechnen("D1", &v, &h, &s, &s.bestaetigt, &m, &l)
        .unwrap_err()
        .contains("Lastsumme"));
    let (_, s, h, e) = beispiel(true);
    let mut falsch = e.felder["D1"].clone();
    falsch.de = v.de;
    assert!(falsch.pruefen(&h, &s, &s.bestaetigt).is_err());
    assert!(system::eigenwerte(vec![vec![1., 1.], vec![0., 1.]]).is_err());
}

#[test]
fn ansicht_erhaelt_eingaben() {
    use eframe::egui;
    let (p, s, h, e) = beispiel(false);
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let mut sicht = Sicht::default();
    let mut v = Some(e.clone());
    let ctx = egui::Context::default();
    let out = ctx.run(egui::RawInput::default(), |ctx| {
        egui::CentralPanel::default().show(ctx, |ui| {
            sicht.zeigen(ui, &s, &mut v, &h, &s.bestaetigt, Some((&m, &l)));
        });
    });
    assert!(!out.shapes.is_empty());
    assert_eq!(v, Some(e));
}
