use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz, Art as Lastart},
    plan::Plan,
    stahlbau,
    system::{Lager, Last},
};
const ID: &str = "BT-01";
const PROBE: &str = "Synthetische Rechenkontrolle. Keine Projektgeltung.";
fn nah(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-6 * (1. + y.abs()), "{x} statt {y}");
}

fn beispiel(de: bool) -> (Plan, Stand) {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    let land = if de { "DE" } else { "AT" };
    let region = if de { "Bayern" } else { "Tirol" };
    s.name = format!("Geschweißter Blechträger · {land} · Softwarevergleich");
    s.revision = "BT1".into();
    s.teilung = 6;
    let profil:stahlbau::Profil=serde_json::from_value(json!({
        "form":"Geschweisst","steg_mm":6.,"gurt_mm":if de {16.}else{10.},"radius_mm":0.,"innenradius_mm":0.
    })).unwrap();
    s.teile.push(Körper {
        id: ID.into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.3,
        h: 0.9,
        stahlprofil: Some(profil),
        material: "S355JR · synthetisch".into(),
        e_gpa: 210.,
        nu: Some(0.3),
        ..Default::default()
    });
    for b in [false, true] {
        s.lager.push(Lager {
            ort: [if b { 6. } else { 0. }, 0., 0.],
            fix: [!b, true, true, true, false, false],
            ..Default::default()
        });
    }
    s.annahmen=format!("Ständige Last mit 20 kN/m einschließlich Eigengewicht. Einzellasten und zentrischer Längsdruck. {PROBE}");
    s.lasten.push(Last {
        id: ID.into(),
        fall: "G".into(),
        v: [0., 0., -20.],
        manuelles_gewicht: true,
        ..Default::default()
    });
    let mut punkt = vec![
        (2., [0., 0., -90.]),
        (2.4, [0., 0., -60.]),
        (6., [-120., 0., 0.]),
    ];
    if !de {
        punkt.extend([(4., [0., 0., -35.]), (4., [0., 0., 35.])]);
    }
    for (x, v) in punkt {
        s.lasten.push(Last {
            id: ID.into(),
            fall: "G".into(),
            v,
            punkt: Some([x, 0., 0.]),
            ..Default::default()
        });
    }
    s.norm = Some(Ansatz {
        country: land.into(),
        region: region.into(),
        generation: 1,
        probe: true,
        geltung: PROBE.into(),
        basis: if de {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
        } else {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        }
        .into(),
        aktionen: BTreeMap::from([(
            "G".into(),
            Aktion {
                art: Lastart::G,
                kategorie: "ständig".into(),
                quelle: PROBE.into(),
                gamma: [1., 1.35],
                ..Default::default()
            },
        )]),
        ..Default::default()
    });
    for x in [1., 2., 2.4, 3., 4., 5.] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix: [false, true, false, true, false, false],
            ..Default::default()
        });
    }
    s.annahmen.push_str(" Beide Gurte ideal kontinuierlich seitlich gehalten, im Modell an den Knoten durch Festhalten von y und Torsion abgebildet.");
    s.pruefer = "Softwarevergleich".into();
    s.bestaetigt = s.stand(&p);
    let run = &s.bestaetigt;
    let basis = stahlbau::tests::einfeld_s355(land, region, run, ID);
    let mut bild = serde_json::to_value(basis).unwrap();
    bild["kippen"] = json!({"art":"Gehalten","laenge_m":6.,"k":1.,"kw":1.,"c1":0.,"c2":0.,"zg_mm":0.,
        "mcr_knm":0.,"beleg":"Synthetische beidseitige seitliche Halterung und Torsionsbindung an allen Knoten."});
    bild["stabilitaet"]=json!("Einfeldträger mit Gabelauflagern. Zusätzliche Punktlasten und Längsdruck, Kippen und globale Stabilität im realen Projekt gesondert untersuchen.");
    bild["bestaetigt"] = json!("");
    let basis: stahlbau::Eingabe = serde_json::from_value(bild.clone()).unwrap();
    bild["bestaetigt"] = json!(hash(&("EC3/Stab/1", run, ID, basis)));
    let basis: stahlbau::Eingabe = serde_json::from_value(bild).unwrap();
    let g = basis.blechwerte(s, &s.teile[0], run).unwrap();
    stand.stahlbau.insert(ID.into(), basis);
    let b = Abmessung {
        breite_mm: 110.,
        dicke_mm: 16.,
        knickfaktor: 1.,
    };
    let ende = Rand {
        art: if de { Art::Doppel } else { Art::Paar },
        ueberstand_mm: 150.,
        abstand_mm: 120.,
        blech: b.clone(),
    };
    let mut v = Traeger {
        ausgabe: if de { Ausgabe::DE2017 } else { Ausgabe::AT2020 },
        geltung: PROBE.into(),
        national: PROBE.into(),
        rho_lim: 0.5,
        le_m: 6.,
        ort: Bereich::Huelle,
        lag_beleg: PROBE.into(),
        rand: [ende.clone(), ende],
        innen: vec![Quersteife { x_m: 3., blech: b }],
        lagerlaenge_mm: 140.,
        kontakt: vec![],
        lage_beleg: PROBE.into(),
        naht: Naht {
            de_2010: de,
            steg_mm: 4.,
            steife_mm: 4.,
            beta_w: 0.9,
            gamma2: 1.25,
            minimum_mm: 3.5,
            beleg: PROBE.into(),
        },
        flanschbeitrag: true,
        rechteckig: true,
        gelenkig: true,
        lastpfad: true,
        beidseitig: true,
        bestaetigt: String::new(),
    };
    v.bestaetigt = v.stand(&g, ID);
    stand.blech = Some(Eingabe {
        traeger: BTreeMap::from([(ID.into(), v)]),
    });
    (p, stand)
}
fn ergebnis<'a>(p: &Plan, stand: &'a Stand) -> (&'a Traeger, Ergebnis) {
    let s = &stand.system;
    let m = s.netz(p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let v = &stand.blech.as_ref().unwrap().traeger[ID];
    let r = rechnen(v, &stand.stahlbau, s, &s.teile[0], &s.bestaetigt, &m, &l).unwrap();
    (v, r)
}
fn lastfall(r: &Ergebnis) -> &Kombination {
    r.kombinationen
        .iter()
        .find(|k| k.faktoren["G"] > 1.)
        .unwrap()
}

#[test]
fn blechtraeger_de_at_aus_dem_gesamtmodell() {
    for de in [true, false] {
        let (p, stand) = beispiel(de);
        let (v, r) = ergebnis(&p, &stand);
        let s = &stand.system;
        let c = lastfall(&r);
        assert!(c.felder.len() == 2 && c.steifen.len() == 3 && c.lasten.len() >= 3);
        nah(c.steifen[0].last_kn, 210.6);
        nah(c.steifen[2].last_kn, 153.9);
        let n = c.knoten.iter().find(|n| (n.x_m - 2.).abs() < TOL).unwrap();
        nah(n.fz_kn, -121.5);
        let a = n.links.unwrap();
        nah(a[0], -162.);
        nah(a[2], -156.6);
        nah(a[4], -367.2);
        nah(
            c.lasten.iter().find(|p| p.anzahl == 2).unwrap().f_ed_kn,
            202.5,
        );
        assert_eq!(r.blech.klasse_druck, 4);
        assert!(r.blech.a_eff_mm2 < r.blech.brutto_mm2);
        if de {
            nah(r.blech.steg_druck.lambda, 3.1304039614);
            nah(r.blech.steg_druck.rho, 0.29699730187);
            let f = &r.felder[0];
            nah(f.k_tau, 5.6748551111);
            nah(f.tau_cr_mpa, 51.46526696);
            nah(f.lambda_w, 1.99604650);
            nah(f.chi_w, 0.50815147);
            nah(f.vbw_kn, 493.10477181);
            let last = c.lasten.iter().find(|z| z.anzahl == 1).unwrap();
            nah(last.eta2, 121.5 / 254.12042668);
            assert!(last.na7.is_some());
        } else {
            assert!(r.blech.gurt_druck.rho < 1.);
            assert!(c.lasten.iter().all(|n| n.na7.is_none()));
            let paar = c.knoten.iter().find(|n| (n.x_m - 4.).abs() < TOL).unwrap();
            nah(paar.fz_kn, 0.);
            nah(paar.oben_kn, 47.25);
            nah(paar.unten_kn, 47.25);
            assert!(c.lasten.iter().any(|z| z.detail().contains("Typ b")));
        }
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let e = stand.blech.as_ref().unwrap();
        let daten = ausgabe(e, &stand.stahlbau, s, &s.bestaetigt, &m, &l);
        let mut ui_eingabe = stand.blech.clone();
        let mut sicht = Sicht::default();
        let ctx = eframe::egui::Context::default();
        let aus = ctx.run(Default::default(), |ctx| {
            eframe::egui::CentralPanel::default().show(ctx, |ui| {
                sicht.zeigen(
                    ui,
                    s,
                    &mut ui_eingabe,
                    &stand.stahlbau,
                    &s.bestaetigt,
                    Some((&m, &l)),
                );
            });
        });
        assert!(!aus.shapes.is_empty());
        assert_eq!(ui_eingabe, stand.blech);
        assert_eq!(daten["coverage"]["blockedCount"], 0);
        assert_eq!(daten["designApproved"], false);
        assert_eq!(daten["members"][0]["memberId"], ID);
        assert!(!r.offen.is_empty());
        assert_eq!(v.bestaetigt, v.stand(&r.grundlagen, ID));
        assert_eq!(
            stand,
            serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap()
        );
        println!(
            "{} · {} · Prüfwert {:.5} · {} · {} örtliche Stellen",
            r.grundlagen.land,
            c.fall,
            r.ausnutzung,
            c.massgebend,
            c.lasten.len()
        );
        if let Some(dir) = std::env::var_os("STRUCT_BLECH_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Blech-{}.json", r.grundlagen.land));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
        }
    }
}

#[test]
fn interaktion_aussteifung_und_last_am_freien_ende() {
    let (p, stand) = beispiel(true);
    let (v, r) = ergebnis(&p, &stand);
    let g = &r.grundlagen;
    let q = &r.blech;
    let f = &r.felder[0];
    let c = feld::Kontext { v, g, q, f };
    let mut probe = Probe {
        x_m: 1.,
        side: "inside",
        element_index: 1,
        values: [-500., 0., 450., 0., 1480., 0.],
    };
    let a = c.schnitt(&probe, false);
    assert!(a.eta3_strich > 0.5 && a.mf_knm < 1480. && a.vbf_kn == 0.);
    nah(
        a.interaktion,
        1480. / a.mpl_knm + (1. - a.mf_knm / a.mpl_knm) * (900. / f.vbw_kn - 1.).powi(2),
    );
    probe.values = [-1000., 0., 450., 0., 0., 0.];
    let a = c.schnitt(&probe, false);
    assert!(a.ganzer_steg_druck);
    nah(a.interaktion, a.eta1 + (900. / f.vbw_kn - 1.).powi(2));
    probe.values = [0., 0., 490., 0., 100., 0.];
    assert!(c.schnitt(&probe, false).vbf_kn > 0.);
    let mut neu = v.clone();
    neu.rand[0].art = Art::Ohne;
    neu.innen[0].blech.breite_mm = 10.;
    neu.innen[0].blech.dicke_mm = 6.;
    neu.bestaetigt = neu.stand(g, ID);
    let s = &stand.system;
    let m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let r = rechnen(&neu, &stand.stahlbau, s, &s.teile[0], &s.bestaetigt, &m, &l).unwrap();
    let k = lastfall(&r);
    assert!(k.lasten.iter().any(|n| n.detail().starts_with("Typ c")));
    assert!(k.steifen[0].steifigkeit > 1. && k.ausnutzung > 1.);
    assert!(k.offen.iter().any(|x| x.contains("Quersteife")));
}

#[test]
fn fehlende_und_veraltete_zuordnungen_bleiben_offen() {
    let (p, stand) = beispiel(false);
    let (v, r) = ergebnis(&p, &stand);
    let s = &stand.system;
    let t = &s.teile[0];
    let mut m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let mut neu = v.clone();
    neu.innen[0].x_m += 0.1;
    assert!(rechnen(&neu, &stand.stahlbau, s, t, &s.bestaetigt, &m, &l).is_err());
    neu.ausgabe = Ausgabe::DE2019;
    assert!(neu.kontrollieren(&r.grundlagen).is_err());
    let mut neu = v.clone();
    neu.naht.beta_w = 0.8;
    assert!(neu.kontrollieren(&r.grundlagen).is_err());
    let mut neu = v.clone();
    neu.kontakt.push(Druckplatte {
        x_m: 1.234,
        ss_mm: 80.,
        folgt: true,
    });
    neu.bestaetigt = neu.stand(&r.grundlagen, ID);
    assert!(rechnen(&neu, &stand.stahlbau, s, t, &s.bestaetigt, &m, &l).is_err());
    m.design[0].factors.clear();
    assert!(rechnen(v, &stand.stahlbau, s, t, &s.bestaetigt, &m, &l).is_err());
}
