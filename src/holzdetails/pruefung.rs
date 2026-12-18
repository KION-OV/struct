use super::*;
const TEST: &str = "Synthetische Eingabe zum Softwarevergleich, keine Projektgeltung";
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-7 * (1. + b.abs()), "{a} ≠ {b}")
}
fn produkt(art: Art) -> Verstaerkung {
    Verstaerkung {
        art,
        produkt: "Synthetischer Vergleich".into(),
        beleg: TEST.into(),
        n: 2,
        dr_mm: 12.,
        betonstahl_dn_mm: None,
        gleichverteilung_beleg: String::new(),
        loch_mm: 14.,
        a1c_mm: 40.,
        a2_mm: 70.,
        as_mm2: 80.,
        stahl_fd: 230.,
        wirksam: 0.9,
        auszug_nd_mm: 38.,
        gewindeabzug_mm: 15.,
        lr_mm: 75.,
        tr_mm: 15.,
        h1_mm: 90.,
        platte_ft_d: 10.,
        kleber_faktor: 0.45,
        kleber_beleg: TEST.into(),
    }
}
fn projekt(loch: bool) -> Projekt {
    Projekt {
        quelle: TEST.into(),
        cv: 0.25,
        cm_pro_m: if loch { 0.04 } else { 0. },
        rd_kn: 12.,
        widerstandsbeleg: TEST.into(),
        lv_min_mm: 700.,
        lz_min_mm: 1100.,
        la_min_mm: 450.,
        gurt_min_mm: 210.,
        a_max_mm: 200.,
        hd_max_mm: 150.,
        r_min_mm: 20.,
    }
}
fn beispiel(at: bool) -> (crate::plan::Plan, System, holzbau::Liste, Eingabe) {
    let (plan, s, h) = detail::beispiel(at);
    let holz = BTreeMap::from([("H1".into(), h)]);
    let b = basis("H1", &holz, &s, &s.bestaetigt).unwrap();
    let mut v = Stab {
        ueberstand_mm: [80., 80.],
        ft90_k: 0.5,
        zugbeleg: TEST.into(),
        kraftpfad: true,
        detailbeleg: TEST.into(),
        ..Default::default()
    };
    for (i, k) in v.enden.iter_mut().enumerate() {
        *k = Some(Kerbe {
            kontakt: um(i == 0, "A", "B").into(),
            x_mm: 150.,
            hef_mm: 480.,
            i: 0.,
            gegenseite: i == 1,
            na62: !at && i == 1,
            kerbfaktor: 2.,
            kerbbeleg: TEST.into(),
            verstaerkung: if i == 0 && !at {
                produkt(Art::Schraube)
            } else {
                Verstaerkung::default()
            },
            projekt: None,
        });
    }
    for i in [0, 1] {
        v.oeffnungen.push(Loch {
            mitte_m: if i == 0 { 1.5 } else { 4.5 },
            form: if i == 0 { Form::Rund } else { Form::Rechteck },
            a_mm: if i == 0 { 0. } else { 180. },
            hd_mm: if i == 0 { 80. } else { 120. },
            unten_mm: if i == 0 { 260. } else { 240. },
            radius_mm: if i == 0 { 0. } else { 20. },
            rund_reduktion: i == 0 && !at,
            ohne_planquerzug: true,
            verstaerkung: if i == 0 {
                Verstaerkung::default()
            } else {
                produkt(if at { Art::Extern } else { Art::Platte })
            },
            projekt: at.then(|| projekt(true)),
            k_sigma: 1.55,
            k_tau: 2.,
            randbeleg: TEST.into(),
        })
    }
    v.quer.push(Quer {
        station_m: 3.,
        breite_mm: 200.,
        he_mm: 200.,
        nach_oben: false,
        kraftbeleg: TEST.into(),
        verstaerkung: produkt(if at { Art::Extern } else { Art::Klebestab }),
        projekt: at.then(|| projekt(false)),
    });
    v.bestaetigt = v.schluessel(&s.bestaetigt, "H1", &b);
    (
        plan,
        s,
        holz,
        Eingabe {
            staebe: BTreeMap::from([("H1".into(), v)]),
        },
    )
}
#[test]
fn beide_enden_oeffnungen_und_querlast_im_tragwerk() {
    for at in [false, true] {
        let (p, s, h, v) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let g = rechnen("H1", &v.staebe["H1"], &h, &s, &s.bestaetigt, &m, &l).unwrap();
        assert_eq!(g.kombinationen.len(), 4);
        let fall = g
            .kombinationen
            .iter()
            .max_by(|a, b| a.last.lager_kn["A"].total_cmp(&b.last.lager_kn["A"]))
            .unwrap();
        assert_eq!(fall.details.len(), 5);
        nah(fall.last.kmod, 0.8);
        assert!(g.kombinationen.iter().any(|k| k.last.kmod == 0.6));
        for id in ["A", "B"] {
            nah(fall.last.lager_kn[id], 24.6)
        }
        let [a, b, rund, eck, q] = fall.details.as_slice() else {
            panic!()
        };
        nah(a.geometrie["kv"].as_f64().unwrap(), 0.47709278394470184);
        nah(
            b.geometrie["kv"].as_f64().unwrap(),
            if at { 1. } else { 1.171875 },
        );
        nah(q.geometrie["Fz_Sprung_kN"].as_f64().unwrap(), -6.);
        for (i, x) in [1.46_f64, 1.54].into_iter().enumerate() {
            let rand = &rund.geometrie["randkraefte"][i];
            let v = 24.6 - 7.2 * x;
            let m = 24.6 * x - 3.6 * x * x;
            nah(rand["schnitt"]["werte"][2].as_f64().unwrap(), -v);
            nah(rand["schnitt"]["werte"][4].as_f64().unwrap(), -m);
            if at {
                nah(rand["Ft90_d_kN"].as_f64().unwrap(), v * 0.25 + m * 0.04)
            } else {
                let r = 56. / 600.;
                nah(rand["F_V_kN"].as_f64().unwrap(), v * r * (3. - r * r) / 4.);
                nah(rand["F_M_kN"].as_f64().unwrap(), m * 8. / 272.);
            }
        }
        if !at {
            let ft = 1.3 * 24.6 * 0.104;
            nah(a.vergleich["Ausziehen"].ed, ft);
            nah(a.vergleich["Ausziehen"].rd, 1.8 * 105. * 0.038);
            nah(
                q.vergleich["Einklebung"].ed,
                6. * (20. / 27.) * 1000. / (3.6 * PI * 12. * 200.),
            );
            nah(q.vergleich["Einklebung"].rd, 1.8);
            nah(eck.vergleich["Klebfuge Platte"].rd, 0.3375);
            nah(
                rund.vergleich["Querzug links"].rd,
                0.5 * (300. + 0.353 * 80.) * 180. * 0.75_f64.sqrt() * 0.5 * 0.8 / 1.3 / 1000.,
            );
        } else {
            nah(q.vergleich["Querzugverstärkung"].ed, 1.5);
            assert!(!eck.vergleich.contains_key("Klebfuge Platte"));
        }
        let kopie: Eingabe = serde_json::from_slice(&serde_json::to_vec(&v).unwrap()).unwrap();
        assert_eq!(kopie, v);
        let aus = ausgabe(&kopie, &h, &s, &s.bestaetigt, &m, &l);
        assert_eq!(aus["designApproved"], false);
        assert_eq!(aus["members"][0]["result"]["stand"], g.stand);
        if let Some(dir) = std::env::var_os("STRUCT_HOLZDETAILS_ORDNER") {
            let o = std::path::Path::new(&dir);
            let name = if at {
                "Holzdetails-AT.json"
            } else {
                "Holzdetails-DE.json"
            };
            assert!(o.is_absolute() && o.is_dir() && !o.join(name).exists());
            let mut stand = crate::entwurf::Stand::neu(&p);
            stand.system = s.clone();
            let mut data = serde_json::to_value(stand).unwrap();
            data["holzbau"] = json!(h);
            data["holzdetails"] = json!(v);
            let gespeichert: crate::entwurf::Stand = serde_json::from_value(data).unwrap();
            crate::entwurf::speichern(&o.join(name), &p, &gespeichert).unwrap();
            let neu = crate::entwurf::lesen(&o.join(name), &p).unwrap();
            let bericht = crate::arbeit::erneut(&p, &neu).unwrap();
            assert_eq!(bericht["timberDetails"], aus);
        }
    }
}

#[test]
fn grenzen_und_zeitstand_sperren() {
    let (p, s, h, v) = beispiel(false);
    let b = basis("H1", &h, &s, &s.bestaetigt).unwrap();
    let stab = &v.staebe["H1"];
    let falsch = |edit: fn(&mut Stab)| {
        let mut t = stab.clone();
        edit(&mut t);
        assert!(t.pruefen(&b).is_err());
    };
    falsch(|x| x.oeffnungen[0].mitte_m = 0.1);
    falsch(|x| x.oeffnungen[1].mitte_m = 1.99);
    falsch(|x| x.oeffnungen[1].radius_mm = 14.9);
    falsch(|x| x.oeffnungen[0].hd_mm = 90.1);
    let mut grenze = stab.clone();
    grenze.oeffnungen[1].verstaerkung.lr_mm = 216.;
    grenze.pruefen(&b).unwrap();
    falsch(|x| x.oeffnungen[1].verstaerkung.lr_mm = 216.1);
    falsch(|x| x.enden[0].as_mut().unwrap().x_mm = 59.);
    falsch(|x| x.enden[0].as_mut().unwrap().i = 2.);
    falsch(|x| x.enden[0].as_mut().unwrap().verstaerkung.a2_mm = 30.);
    falsch(|x| x.quer[0].verstaerkung.stahl_fd = 0.);
    falsch(|x| x.quer[0].verstaerkung.kleber_beleg.clear());
    falsch(|x| x.quer[0].verstaerkung.betonstahl_dn_mm = Some(5.9));
    falsch(|x| x.quer[0].he_mm = 119.9);
    let mut mindest = stab.clone();
    mindest.quer[0].he_mm = 120.;
    mindest.pruefen(&b).unwrap();
    let mut nk3 = b.clone();
    nk3.nk = 3;
    assert!(stab.pruefen(&nk3).is_err());
    let mut vh = stab.clone();
    vh.oeffnungen[0].unten_mm += 1.;
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let err = rechnen("H1", &vh, &h, &s, &s.bestaetigt, &m, &l).unwrap_err();
    assert!(err.contains("bestätigen"));
    vh.quer[0].station_m = 3.1234;
    vh.bestaetigt = vh.schluessel(&s.bestaetigt, "H1", &b);
    assert!(rechnen("H1", &vh, &h, &s, &s.bestaetigt, &m, &l)
        .unwrap_err()
        .contains("FEM-Knoten"));
    let (_, s, h, v) = beispiel(true);
    let b = basis("H1", &h, &s, &s.bestaetigt).unwrap();
    let mut x = v.staebe["H1"].clone();
    x.oeffnungen[0].projekt = None;
    assert!(x.pruefen(&b).is_err());
    x.oeffnungen[0].projekt = Some(projekt(true));
    x.enden[1].as_mut().unwrap().na62 = true;
    assert!(x.pruefen(&b).is_err());
}

#[test]
fn klebung_und_echte_schnittspitze() {
    for (l, f) in [
        (250., 4.),
        (400., 3.25),
        (500., 2.75),
        (800., 2.3),
        (1000., 2.),
    ] {
        nah(verstaerkung::klebefuge(l).unwrap(), f)
    }
    assert!(verstaerkung::klebefuge(1001.).is_err());
    let (p, s, h, v) = beispiel(false);
    let b = basis("H1", &h, &s, &s.bestaetigt).unwrap();
    let m = s.netz(&p).unwrap();
    let l = crate::fem::rechnen(&m, false).unwrap();
    let mut x = v.staebe["H1"].clone();
    x.enden[0].as_mut().unwrap().verstaerkung = Verstaerkung::default();
    x.enden[0].as_mut().unwrap().i = 3.;
    x.bestaetigt = x.schluessel(&s.bestaetigt, "H1", &b);
    let g = rechnen("H1", &x, &h, &s, &s.bestaetigt, &m, &l).unwrap();
    let f = &g.kombinationen[0].last;
    let z = &g.kombinationen[0].details[0].vergleich["N und Biegung an der Voute"];
    let km = 1. / (1. + (24_f64 / 3. / 0.75 / 3.5).powi(2) + (24_f64 / 9. / 0.5).powi(2)).sqrt();
    nah(z.ansatz["k_m_alpha"].as_f64().unwrap(), km);
    let seg = [Segment::aus(
        0.,
        2.,
        0,
        [0., 0., -3., 0., 0., 0.],
        [0., 0., 5., 0., 2., 0.],
    )
    .unwrap()];
    let mut d = Detail::neu("Gurt".into(), [0., 1500.], Value::Null);
    schnitt::bereich(
        &mut d,
        &b,
        f,
        &seg,
        [0., 1500.],
        schnitt::Netto::rechteck(180., 480., 0.),
        schnitt::Rand::Bohrung,
    )
    .unwrap();
    let z = &d.vergleich["N und Biegung in der Stabreihe"];
    nah(z.ort.x_mm, 750.);
    nah(z.ort.werte[4], -1.125);
    nah(z.ort.werte[2], 0.);
}

#[test]
fn eingabe_und_zeichnung_behalten_den_bestaetigten_stand() {
    use eframe::egui;
    for at in [false, true] {
        let (p, s, h, v) = beispiel(at);
        let m = s.netz(&p).unwrap();
        let l = crate::fem::rechnen(&m, false).unwrap();
        let mut stand = Some(v.clone());
        let mut sicht = Sicht::default();
        let ctx = egui::Context::default();
        let frame = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                sicht.zeigen(ui, &s, &mut stand, &h, &s.bestaetigt, Some((&m, &l)));
            });
        });
        assert!(!frame.shapes.is_empty());
        assert_eq!(stand, Some(v));
    }
}
