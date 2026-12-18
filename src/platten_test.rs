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
