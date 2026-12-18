use super::*;
use crate::{
    entwurf::Stand,
    fem,
    norm::{Aktion, Ansatz, Art as Lastart},
    plan::Plan,
    system::{Lager, Last},
};
fn probe(at: bool) -> (Plan, System, Eingabe) {
    let land = if at { "AT" } else { "DE" }.to_owned();
    let region = if at { "Tirol" } else { "Bayern" }.to_owned();
    let id = format!("struct-local-ec4-{land}");
    let p = Plan::lokaler_stand(crate::plan::Bezug {
        digest: hash(&id),
        projekt_id: id,
        revision: "Lokal".into(),
        beispiel: false,
    });
    let mut s = System {
        name: format!("Verbund · synthetischer Test {land}"),
        revision: "EC4-01".into(),
        teilung: 4,
        pruefer: "Softwaretest".into(),
        annahmen: "Gleichlast auf Einfeldträger. Stahlprofil für die FEM, Phasen getrennt in EC4."
            .into(),
        ..Default::default()
    };
    let id = "VT-01".to_string();
    s.teile.push(Körper {
        id: id.clone(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.15,
        h: 0.3,
        stahlprofil: Some(crate::stahlbau::Profil::ipe300()),
        material: "S235 · synthetisch".into(),
        e_gpa: 210.,
        nu: Some(0.3),
        wichte: Some(78.5),
        ..Default::default()
    });
    for j in [false, true] {
        s.lager.push(Lager {
            ort: [if j { 6. } else { 0. }, 0., 0.],
            fix: [!j, true, true, true, false, false],
            ..Default::default()
        });
    }
    let mut anteile = BTreeMap::new();
    for (i, (art, k, x)) in [
        (Art::Stahl, "G", 0.),
        (Art::Platte, "G", 6.),
        (Art::Ausbau, "G", 1.5),
        (Art::Nutzlast, "Q", 5.),
    ]
    .into_iter()
    .enumerate()
    {
        let a = Last {
            id: id.clone(),
            fall: k.into(),
            v: if i == 0 { [0.; 3] } else { [0., 0., -x] },
            eigengewicht: i == 0,
            ..Default::default()
        };
        anteile.insert(
            i,
            Anteil {
                zeile: hash(&a),
                art,
                lang: (i == 3).then_some(0.3),
            },
        );
        s.lasten.push(a);
    }
    let info = "Synthetischer Softwarevergleich, keine Projektgeltung oder nationalen Vorgaben"
        .to_string();
    s.norm = Some(Ansatz {
        country: land.clone(),
        region: region.clone(),
        generation: 1,
        probe: true,
        geltung: info.clone(),
        basis: if at {
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
        } else {
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12"
        }
        .into(),
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Lastart::G,
                    gamma: [1., 1.35],
                    quelle: info.clone(),
                    kategorie: "ständig".into(),
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Lastart::Q,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    quelle: info.clone(),
                    kategorie: "A".into(),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.bestaetigt = s.stand(&p);
    let t = Traeger {
        id,
        material: info.clone(),
        platte: info.clone(),
        bau: info.clone(),
        duebel: info.clone(),
        gzg: info.clone(),
        lasten: info.clone(),
        h: 120.,
        links: 1000.,
        rechts: 1000.,
        lastbreite: 2.,
        stahlwichte: 78.5,
        betonwichte: 25.,
        frisch: 25.,
        schalung: Some(0.5),
        montage: Some(1.),
        gamma_g: 1.35,
        gamma_q: 1.5,
        gestuetzt: at,
        fy: 235.,
        fck: 30.,
        ecm: 33000.,
        fyk: 500.,
        gm: 1.,
        gc: 1.5,
        gs: 1.15,
        acc: 0.85,
        d: 16.,
        hoehe: 90.,
        kopf: 26.,
        dicke: 8.,
        fu: 450.,
        gv_stahl: 1.25,
        gv_beton: if at { 1.25 } else { 1.5 },
        reihen: 2,
        abstand: 60.,
        je_haelfte: if at { 10 } else { 14 },
        rand: 105.,
        deckung: 20.,
        unten: 26.,
        quer_d: 12.,
        quer_s: 75.,
        as_oben: 600.,
        as_biegung: Some(200.),
        v_anteil: Some(0.1),
        cot: 1.2,
        nu: 0.6,
        rho_min: 0.001,
        kriechen: Some(2.),
        schwinden: Some(0.08),
        zulaessig: [20., 24., 22., 20.],
        ueberhoehung: Some(0.),
        stahl_limit: 200.,
        beton_limit: 16.,
        fct: 2.9,
        anteile,
        national: true,
        gehalten: true,
        details: true,
        nutzung: true,
        stand: String::new(),
    };
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: info.clone(),
        parameter: info,
        probe: true,
        traeger: vec![t],
    };
    e.traeger[0].stand = e.traeger[0].key(&e, &s.bestaetigt);
    (p, s, e)
}
#[test]
fn lasten_und_steifigkeit() {
    let (p, s, mut e) = probe(false);
    let mut m = s.netz(&p).unwrap();
    let l = fem::rechnen(&m, false).unwrap();
    let ctx = eframe::egui::Context::default();
    crate::design::style(&ctx);
    let mut sicht = Sicht::default();
    let mut eingabe = Some(e.clone());
    for (w, h) in [(720., 620.), (1280., 720.), (1440., 900.)] {
        use eframe::egui::*;
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ScrollArea::vertical().show(ui, |ui| {
                        sicht.zeigen(ui, &s, &mut eingabe, &s.bestaetigt, Some((&m, &l)))
                    });
                });
            },
        );
    }
    assert_eq!(eingabe, Some(e.clone()));
    let check = |m: &Netz, e: &Eingabe| e.traeger[0].rechnen(e, &s, &s.bestaetigt, Some((m, &l)));
    assert!(check(&m, &e).is_ok());
    e.traeger[0].anteile.get_mut(&2).unwrap().art = Art::Platte;
    assert!(check(&m, &e).is_err());
    e.traeger[0].anteile.get_mut(&2).unwrap().art = Art::Ausbau;
    e.traeger[0].kriechen = Some(1.);
    assert_eq!(check(&m, &e).unwrap()["reviewCurrent"], false);
    m.querschnitte.get_mut("VT-01").unwrap()[1] *= 2.;
    assert!(check(&m, &e).is_err());
}
#[test]
fn verbundfeld() {
    let mut dateien = vec![];
    for at in [false, true] {
        let (p, s, e) = probe(at);
        let e: Eingabe = serde_json::from_slice(&serde_json::to_vec(&e).unwrap()).unwrap();
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let r = ausgabe(&e, &s, &s.bestaetigt, &m, &l);
        let v = &r["members"][0];
        assert_eq!(
            v["criteriaMet"], true,
            "{:?} · {:?} · {:?}",
            v["blocked"], v["issues"], v["slabShear"]
        );
        let nah =
            |x: &Value, val: f64| assert!((x.as_f64().unwrap() - val).abs() < 1e-6, "{x} ≠ {val}");
        let a = 2. * 150. * 10.7 + 278.6 * 7.1 + (4. - std::f64::consts::PI) * 225.;
        let q = (a * 78.5e-6 + 7.5) * 1.35 + 7.5;
        let row = v["cases"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| {
                c["source"]["combination"]["factors"]["G"] == 1.35
                    && c["source"]["combination"]["factors"]["Q"] == 1.5
            })
            .unwrap();
        nah(&row["MEd"], q * 4.5);
        nah(&row["VEd"], q * 3.);
        nah(&v["width"]["mid"], 1560.);
        nah(
            &v["studs"]["concrete"],
            0.29 * 256. * 990000_f64.sqrt() / if at { 1250. } else { 1500. },
        );
        assert_eq!(v["studs"]["degree"].as_f64().unwrap() < 1., at);
        let x = a * 235. / (1560. * 0.85 * 17.);
        nah(&v["plastic"]["MFull"], a * 235. * (270. - x / 2.) / 1e6);
        let mut stand = Stand::neu(&p);
        stand.system = s.clone();
        stand.verbund = Some(e.clone());
        let bericht = crate::arbeit::erneut(&p, &stand).unwrap();
        assert_eq!(bericht["compositeDesign"], r);
        assert!(bericht.get("steelDesign").is_none());
        let mut vergleich = stand.clone();
        vergleich
            .stahlbau
            .insert("VT-01".into(), Default::default());
        let extra = crate::arbeit::erneut(&p, &vergleich).unwrap();
        assert_eq!(extra["steelDesign"]["coverage"]["blockedCount"], 1);
        assert_eq!(extra["compositeDesign"], r);
        if std::env::var_os("STRUCT_VERBUND_ORDNER").is_some() {
            let data = serde_json::to_value(&stand).unwrap();
            let entwurf = json!({"format":"kionov.fach/1","modul":crate::profil::ID,"quelle":p.bezug,"entwurf":data});
            for (end, v) in [("", entwurf), ("-Bericht", bericht)] {
                dateien.push((format!("Verbund-{}{end}.json", e.land), v));
            }
        }
    }
    if let Some(dir) = std::env::var_os("STRUCT_VERBUND_ORDNER") {
        use std::io::Write;
        let o = std::path::Path::new(&dir);
        assert!(o.is_absolute() && o.is_dir());
        for (name, v) in dateien {
            let path = o.join(name);
            let bytes = serde_json::to_vec_pretty(&v).unwrap();
            if !path.exists() {
                std::fs::File::create_new(&path)
                    .unwrap()
                    .write_all(&bytes)
                    .unwrap();
            }
            assert_eq!(
                std::fs::read(path).unwrap(),
                bytes,
                "Vorhandene Datei weicht ab, keine Überschreibung"
            );
        }
    }
}
