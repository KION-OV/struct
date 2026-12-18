//! PLAN-Mittelfläche mit Öffnung, Ecklagern und zwei synthetischen Regelständen.
use super::*;
use crate::{
    arbeit,
    bilanz::Rolle,
    entwurf,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{Lager, Last},
};
use rusqlite::params;
use serde_json::json;
use std::sync::atomic::AtomicBool;

fn fundament(p: &Plan, ab: &entwurf::Stand, land: &str, region: &str) -> entwurf::Stand {
    use crate::gruendung::{ArtFall, Bezug, Eingabe, Fall, Fundament};
    let mut neu = ab.clone();
    let s = &mut neu.system;
    let ort = s.lager[0].ort;
    s.lasten.push(Last {
        id: "P-01".into(),
        fall: "G".into(),
        punkt: Some(ort),
        v: [0., 0., -380.],
        ..Default::default()
    });
    s.name = format!("Platte mit Einzelfundament · {land} · synthetischer Rechenfall");
    s.annahmen="Synthetische Platte mit zusätzlicher Stützenlast von 380 kN am ersten Lager. Eigengewicht der Gründung und Erdauflast erst an der Sohle.".into();
    s.bestaetigt = s.stand(p);
    let netz = s.netz(p).unwrap();
    let i = *netz.lager.iter().find(|&&i| netz.punkte[i] == ort).unwrap();
    let mut f=Fundament{id:"F-01".into(),ort:[ort[0],ort[1],ort[2]-0.5],bx:2.,by:2.,dicke:0.5,tiefe:0.75,beton:25.,erde:18.,satt:20.,wasser:10.,
        gutachten:"Synthetischer Beispielboden. Kein Baugrundgutachten.".into(),
        annahmen:"Trockene Situation. Nur Oberbaukräfte aus dem Lager, Fundamentgewicht und Erdauflast werden an der Sohle ergänzt.".into(),
        knoten:BTreeMap::from([(i,ort)]),bindung:s.bestaetigt.clone(),oberbau_allein:true,..Default::default()};
    for k in &netz.design {
        let art = match k.kind {
            "ULS_STR" => ArtFall::Str,
            "SLS_CHAR" => ArtFall::Charakteristisch,
            "SLS_FREQ" => ArtFall::Haeufig,
            "SLS_QP" => ArtFall::Quasi,
            _ => continue,
        };
        let gb = if art == ArtFall::Str {
            k.factors["G"]
        } else {
            1.
        };
        f.faelle.push(Fall{
            name:format!("Sohle {}",k.case),fall:k.case.clone(),art,bezug:Bezug::Lauf,
            situation:"Synthetisch · ständige Situation".into(),quelle:"FEM aus Prüfstand P-01, G enthält keine Gründungslasten. Bodenwerte reine Rechengrößen.".into(),
            trocken:true,g_beton:gb,g_erde:gb,g_wasser:1.,kontakt_min:1.,ks:45000.,s_limit:20.,neigung_limit:0.003,
            ..Default::default()
        });
    }
    let mut e = Eingabe {
        land: land.into(),
        region: region.into(),
        ausgabe: if land == "DE" {
            "DIN EN 1997-1/NA:2010-12 + DIN 1054:2021-04"
        } else {
            "ÖNORM B 1997-1-1:2021-06-01 + ÖNORM B 1997-1-2:2021-08-15"
        }
        .into(),
        geltung: "Synthetischer Vergleich. Kein Projektansatz.".into(),
        fundamente: vec![f],
    };
    e.fundamente[0].stand = e.fundamente[0].schluessel(&e, &s.bestaetigt);
    neu.gruendung = Some(e);
    neu
}

fn bettungsfall(p: &Plan, ab: &entwurf::Stand, file: &Path, land: &str) {
    use crate::{bettung::Bettung, streckenlast::Linie};
    let mut neu = ab.clone();
    let s = &mut neu.system;
    s.annahmen="Softwarevergleich · Öffnung 1 m² in 20 m² Platte, vertikale Flächenbettung und horizontale Eckführung".into();
    s.lager.truncate(2);
    for a in &mut s.lager {
        a.fix[2] = false
    }
    let t = s.teile.iter_mut().find(|t| t.id == "P-01").unwrap();
    let z = t.kontur[0][2];
    t.bettung = Some(Bettung {
        ks: 10.,
        nur_druck: false,
        quelle: "Synthetische konstante Bettung zur Gleichgewichtskontrolle".into(),
        grenze_kpa: Some(10.),
        setzung_mm: Some(1.),
    });
    let linie = |y| Linie {
        a: [0., y, z],
        b: [5., y, z],
        faktor_b: 0.5,
    };
    s.bestaetigt = s.stand(p);
    let rech = arbeit::erneut(p, &neu).unwrap();
    let platte = &rech["plateBedding"]["plates"][0];
    assert_eq!(platte["exceeded"], false);
    assert!((platte["areaM2"].as_f64().unwrap() - 19.).abs() < 1e-8);
    let get = |art: &str| {
        platte["cases"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|a| a["family"] == art)
            .max_by(|a, b| {
                a["reactionKN"]
                    .as_f64()
                    .unwrap()
                    .total_cmp(&b["reactionKN"].as_f64().unwrap())
            })
            .unwrap()
    };
    let ch = get("SLS_CHAR");
    let qp = get("SLS_QP");
    for i in [0, 1] {
        assert!((ch["pressureKPa"][i].as_f64().unwrap() - 8.).abs() < 1e-6);
        assert!((qp["settlementMm"][i].as_f64().unwrap() - 0.66).abs() < 1e-6);
    }
    assert!((ch["reactionKN"].as_f64().unwrap() - 152.).abs() < 1e-6);
    // Der Schacht ist eine echte Lücke, keine Auflagerfläche.
    let mut falsch = neu.system.clone();
    falsch.lager[0].fix[2] = true;
    assert!(falsch.netz(p).err().unwrap().contains("Überlagerung"));
    let mut falsch = neu.system.clone();
    falsch.lasten.push(Last {
        fall: "Q".into(),
        id: "P-01".into(),
        v: [0., 0., -2.],
        linie: Some(linie(2.)),
        ..Default::default()
    });
    assert!(falsch.netz(p).err().unwrap().contains("Öffnung"));
    let s = &mut neu.system;
    s.lasten.push(Last {
        fall: "G".into(),
        id: "P-01".into(),
        v: [0., 0., -4.],
        linie: Some(linie(1.)),
        ..Default::default()
    });
    s.bestaetigt = s.stand(p);
    let bericht = arbeit::erneut(p, &neu).unwrap();
    let faelle = bericht["plateBedding"]["plates"][0]["cases"]
        .as_array()
        .unwrap();
    let fall = faelle
        .iter()
        .filter(|f| f["family"] == "SLS_CHAR")
        .max_by(|a, b| {
            a["reactionKN"]
                .as_f64()
                .unwrap()
                .total_cmp(&b["reactionKN"].as_f64().unwrap())
        })
        .unwrap();
    assert!((fall["reactionKN"].as_f64().unwrap() - 167.).abs() < 1e-6);
    if let Some(ziel) = std::env::var_os("STRUCT_BETTUNG_ORDNER") {
        let dir = Path::new(&ziel).join(land);
        assert!(dir.is_absolute() && !dir.exists());
        fs::create_dir_all(&dir).unwrap();
        fs::copy(file, dir.join("Platte.kplan")).unwrap();
        entwurf::speichern(&dir.join("Tragwerk.json"), p, &neu).unwrap();
        assert_eq!(entwurf::lesen(&dir.join("Tragwerk.json"), p).unwrap(), neu);
        fs::write(
            dir.join("Bericht.json"),
            serde_json::to_vec(&bericht).unwrap(),
        )
        .unwrap();
    }
    let s = &mut neu.system;
    s.teile
        .iter_mut()
        .find(|t| t.id == "P-01")
        .unwrap()
        .bettung
        .as_mut()
        .unwrap()
        .nur_druck = true;
    assert!(s.netz(p).err().unwrap().contains("Lastschritte"));
    s.iteration = Some(crate::system::Iteration {
        schritte: 2,
        ..Default::default()
    });
    s.bestaetigt = s.stand(p);
    let ink = arbeit::erneut(p, &neu).unwrap();
    for (a, b) in ink["plateBedding"]["plates"][0]["cases"]
        .as_array()
        .unwrap()
        .iter()
        .zip(faelle)
    {
        assert!(
            (a["reactionKN"].as_f64().unwrap() - b["reactionKN"].as_f64().unwrap()).abs() < 1e-5
        );
    }
}

fn referenz(path: &Path) {
    let ring = |x1: f64, y1: f64, x2: f64, y2: f64| json!([{"x":x1,"y":y1},{"x":x2,"y":y1},{"x":x2,"y":y2},{"x":x1,"y":y2}]);
    let platte = json!({"outline":ring(0.,0.,5.,4.),"slab":0.2,"finish":0.,"top":0.,"screed":0.});
    let project=serde_json::to_vec(&json!({
        "lengthUnit":"m","modelId":"Feld","levels":[[]],"other":[{"kind":"SLAB","token":"P-01","slot":"decke/1"},
            {"kind":"BUILDINGSTOREY","token":"EG","slot":"storey/0"},{"kind":"SLAB","token":"B","slot":"slab/0"},
            {"kind":"ROOF","token":"R","slot":"roof"},{"kind":"SLAB","token":"D","slot":"roof-slab"}],
        "book":{"meta":{"project":"Platte P-01 · synthetischer Softwaretest","uid":"STRUCT-REBAR-PLATTE","revision":"R1"},
                "house":{"levels":[{"clear":4.,"plate":platte,"plan":{"items":[]}}],"roof":platte,"active":0,"datum":{"ground":0,"offset":0.}},
                "decken":{"liste":{"1":{"id":1,"ebene":0,"unterkante":2.88,
                    "typ":{"schichten":[{"rolle":"tragschicht","stoff":"C30/37","dicke":0.24}]},
                    "kontur":ring(0.,0.,5.,4.),"oeffnungen":[{"id":11,"name":"Schacht","kontur":ring(2.,1.5,3.,2.5)}]}}}}
    })).unwrap();
    let img = Image {
        project,
        rows: BTreeMap::new(),
    };
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for sql in SCHEMA {
        db.execute_batch(sql).unwrap();
    }
    db.execute("INSERT INTO project VALUES(1,?1)", params![img.project])
        .unwrap();
    let content = img.content();
    db.execute(
        "INSERT INTO revisions VALUES(1,'',?1,?2,0,0,0)",
        params![content, digest(1, "", &content, 0, 0, 0)],
    )
    .unwrap();
}
#[test]
fn schale_mit_oeffnung() {
    let root = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    fs::create_dir(&root).unwrap();
    let file = root.join("Platte.kplan");
    referenz(&file);
    let p = Plan::oeffnen(&file, &AtomicBool::new(false)).unwrap();
    for (land, region, basis) in [
        (
            "DE",
            "Bayern",
            "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05",
        ),
        (
            "AT",
            "Tirol",
            "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01",
        ),
    ] {
        let mut stand = entwurf::Stand::neu(&p);
        stand.markierung = Some("P-01".into());
        let s = &mut stand.system;
        assert_eq!(s.teile.len(), 3);
        for t in s.teile.iter_mut().filter(|v| v.id != "P-01") {
            t.rolle = Rolle::Nichttragend;
            t.offen.clear();
            t.grund="Hüllgeometrie des isolierten Kontrollbeispiels. Das Tragmodell umfasst ausschließlich P-01.".into();
        }
        let t = s.teile.iter_mut().find(|t| t.id == "P-01").unwrap();
        assert_eq!(t.id, "P-01");
        assert!(t.flaeche);
        assert_eq!(t.kontur.len(), 4);
        assert_eq!(t.aussparungen.len(), 1);
        assert_eq!(t.b, 0.24);
        t.rolle = Rolle::Tragend;
        t.gelenke = Some([false; 2]);
        t.versatz = Some([0.; 3]);
        t.e_gpa = 33.;
        t.nu = Some(0.2);
        t.wichte = Some(25.);
        t.grund = "Synthetische Platte aus der PLAN-Tragschicht mit durchgehender Öffnung".into();
        t.offen.clear();
        let z = t.kontur[0][2];
        s.annahmen="Softwareprüfung · freier Plattenrand · vier vertikale Ecklager · Eigengewicht aus PLAN-Querschnitt und angenommener Wichte".into();
        s.teilung = 3;
        for (i, [x, y]) in [[0., 0.], [5., 0.], [5., 4.], [0., 4.]]
            .into_iter()
            .enumerate()
        {
            s.lager.push(Lager {
                ort: [x, y, z],
                fix: [i == 0, i <= 1, true, false, false, false],
                ..Default::default()
            });
        }
        let quelle="Synthetische Prüfung P-01 · EN 1990 §6.4.3 / §6.5.3 · keine bestätigten nationalen Werte".to_string();
        s.lasten = vec![
            Last {
                id: "P-01".into(),
                fall: "G".into(),
                eigengewicht: true,
                ..Default::default()
            },
            Last {
                id: "P-01".into(),
                fall: "Q".into(),
                v: [0., 0., -2.],
                ..Default::default()
            },
        ];
        s.norm = Some(Ansatz {
            country: land.into(),
            region: region.into(),
            generation: 1,
            basis: basis.into(),
            geltung: "Softwaretest · Hochbau 6.10 · keine bauaufsichtliche Geltung".into(),
            probe: true,
            aktionen: BTreeMap::from([
                (
                    "G".into(),
                    Aktion {
                        art: Art::G,
                        kategorie: "Eigengewicht Beton".into(),
                        quelle: quelle.clone(),
                        gamma: [1., 1.35],
                        ..Default::default()
                    },
                ),
                (
                    "Q".into(),
                    Aktion {
                        art: Art::Q,
                        kategorie: "Nutzung A · Test".into(),
                        quelle,
                        gamma: [0., 1.5],
                        psi: Some([0.7, 0.5, 0.3]),
                        alpha: 1.,
                        ..Default::default()
                    },
                ),
            ]),
            ..Default::default()
        });
        s.pruefer = "Softwaretest".into();
        s.bestaetigt = s.stand(&p);
        let path = root.join(format!("{land}.json"));
        entwurf::speichern(&path, &p, &stand).unwrap();
        let ab = entwurf::lesen(&path, &p).unwrap();
        bettungsfall(&p, &ab, &file, land);
        let report = arbeit::erneut(&p, &ab).unwrap();
        let m = &report["surfaceMembers"]["members"][0];
        assert_eq!(m["memberId"], "P-01");
        assert_eq!(m["modelId"], "Feld");
        assert_eq!(m["ringsM"].as_array().unwrap().len(), 2);
        assert_eq!(
            m["faceIndices"].as_array().unwrap().len(),
            report["faces"].as_array().unwrap().len()
        );
        for (id, wert) in [("G", 6.), ("Q", 2.)] {
            let i = report["cases"]
                .as_array()
                .unwrap()
                .iter()
                .position(|v| v == id)
                .unwrap();
            let kraft = report["results"][i]["lager"]
                .as_array()
                .unwrap()
                .iter()
                .map(|q| q[2].as_f64().unwrap())
                .sum::<f64>();
            assert!((kraft - wert * 19.).abs() < 1e-6);
        }
        let mut mit_brand = ab.clone();
        let basis = fundament(&p, &ab, land, region);
        let bericht = arbeit::erneut(&p, &basis).unwrap();
        let mut auszug = bericht.clone();
        auszug["system"]["name"] = json!("P-01 <script>Test</script>");
        let html = root.join(format!("{land}-F1.html"));
        crate::pruefbericht::speichern(&html, &auszug).unwrap();
        assert!(crate::pruefbericht::speichern(&html, &auszug).is_err());
        let text = fs::read_to_string(&html).unwrap();
        for wort in [
            "P-01 &lt;script&gt;Test",
            "Sohlenwasser",
            "F-01",
            "ULS_STR",
            "Auflagerreaktionen",
            "Schalenmitten",
            "Betragsspitze",
        ] {
            assert!(text.contains(wort), "{wort}");
        }
        assert!(!text.contains("<script>"));
        fs::remove_file(html).unwrap();
        let fd = &bericht["foundationDesign"];
        assert_eq!(fd["planReference"]["snapshotHash"], m["snapshotHash"]);
        assert_eq!(fd["planReference"]["run"], bericht["run"]);
        let ff = &fd["foundations"][0];
        assert!(ff["block"].is_null(), "{ff}");
        let faelle = ff["cases"].as_array().unwrap();
        assert!(faelle.iter().any(|q| q["kind"] == "ULS_STR"));
        for fall in faelle {
            assert!(fall["block"].is_null(), "{fall}");
            assert_eq!(fall["atBaseExcludesFootingCoverWater"], true);
            assert!(fall["sourceCombination"].is_string());
            if fall["kind"] == "ULS_STR" {
                assert!(
                    fall["settlement"].is_null()
                        && fall["bearing"].is_null()
                        && fall["equilibrium"].is_null()
                );
            }
            let zusatz = fall["factors"][0].as_f64().unwrap() * 50.
                + fall["factors"][1].as_f64().unwrap() * 18.;
            let druck = zusatz - fall["atBaseLocal"][2].as_f64().unwrap();
            assert!((druck - fall["netCompressionKN"].as_f64().unwrap()).abs() < 1e-6);
            assert!((druck / 4. - fall["contact"]["maximum_kpa"].as_f64().unwrap()).abs() < 1e-4);
        }
        if let Some(ziel) = std::env::var_os("STRUCT_FUNDAMENT_ORDNER") {
            let dir = Path::new(&ziel).join(land);
            fs::create_dir_all(&dir).unwrap();
            assert!(dir.is_absolute() && !dir.join("Platte.kplan").exists());
            fs::copy(&file, dir.join("Platte.kplan")).unwrap();
            entwurf::speichern(&dir.join("Tragwerk.json"), &p, &basis).unwrap();
            assert_eq!(
                entwurf::lesen(&dir.join("Tragwerk.json"), &p).unwrap(),
                basis
            );
            fs::write(
                dir.join("Bericht.json"),
                serde_json::to_vec(&bericht).unwrap(),
            )
            .unwrap();
        }
        let b = &mut mit_brand.system;
        b.lasten.push(Last {
            fall: "Brand".to_string(),
            thermisch: true,
            ..Default::default()
        });
        assert!(b.netz(&p).is_err());
        b.norm.as_mut().unwrap().aktionen.insert(
            "Brand".into(),
            Aktion {
                art: Art::Ad,
                kategorie: "Temperaturbrand".into(),
                quelle: "Synthetische Prüfung mit freier Ausdehnung".into(),
                unfall: Some(false),
                ..Default::default()
            },
        );
        assert!(b.netz(&p).is_err());
        b.lasten.last_mut().unwrap().brandbeleg =
            "Synthetischer Rechenfall · freie Ausdehnung, keine indirekte Zwangswirkung".into();
        b.lasten.last_mut().unwrap().v[0] = 1.;
        assert!(b.netz(&p).is_err());
        b.lasten.last_mut().unwrap().v[0] = 0.;
        b.bestaetigt = b.stand(&p);
        let warm = arbeit::erneut(&p, &mit_brand).unwrap();
        let brand = warm["designBasis"]["combinations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|q| {
                q["kind"] == "ULS_ACC" && q["factors"]["Brand"] == 1.0 && q["factors"]["Q"] == 0.3
            })
            .unwrap();
        let i = warm["cases"]
            .as_array()
            .unwrap()
            .iter()
            .position(|v| v == &brand["case"])
            .unwrap();
        let kraft = warm["results"][i]["lager"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q[2].as_f64().unwrap())
            .sum::<f64>();
        assert!((kraft - (6. + 2. * 0.3) * 19.).abs() < 1e-6);
        if let Some(ziel) = std::env::var_os("STRUCT_PLATTE_ORDNER") {
            let dir = Path::new(&ziel).join(land);
            assert!(dir.is_absolute() && dir.is_dir());
            for (name, data) in [
                ("Platte.kplan", fs::read(&file).unwrap()),
                ("Tragwerk.json", fs::read(&path).unwrap()),
                ("Bericht.json", serde_json::to_vec(&report).unwrap()),
            ] {
                use std::io::Write;
                fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(dir.join(name))
                    .unwrap()
                    .write_all(&data)
                    .unwrap();
            }
        }
        fs::remove_file(path).unwrap();
    }
    fs::remove_file(file).unwrap();
    fs::remove_dir(root).unwrap();
}
