//! Synthetische PLAN-Wand mit Fenster. Einbindung unter kplan, nur im Test.
use super::*;
use crate::{
    arbeit,
    betonwand::{Eingabe, Regeln, Stab, Wand},
    bilanz::Rolle,
    entwurf,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    system::{hash, Lager, Last},
};
use rusqlite::params;
use serde_json::{json, Value};
use std::{io::Write, sync::atomic::AtomicBool};

const ID: &str = "BW-01";
const MODELL: &str = "Wand-EG";
const PROJEKT: &str = "STRUCT-REBAR-WAND";
const DE: &str = "DIN EN 1992-1-1:2011-01 + A1:2015-03 + NA:2013-04 + NA/A1:2015-12";
const AT: &str = "ÖNORM EN 1992-1-1:2015-02-15 + ÖNORM B 1992-1-1:2018-01-01";

pub(crate) fn quelle(path: &Path) {
    let platte = json!({"outline":[{"x":0,"y":0},{"x":5,"y":0},{"x":5,"y":5},{"x":0,"y":5}],"slab":0.2,"finish":0.,"top":0.,"screed":0.});
    let project=serde_json::to_vec(&json!({
"lengthUnit":"m","modelId":MODELL,"levels":[[1,2]],
"other":[{"kind":"BUILDINGSTOREY","token":"EG","slot":"storey/0"},{"kind":"SLAB","token":"B","slot":"slab/0"},{"kind":"ROOF","token":"R","slot":"roof"},{"kind":"SLAB","token":"D","slot":"roof-slab"}],
"book":{"meta":{"project":"Wand mit Fenster · synthetische Kopplungsprüfung","uid":PROJEKT,"revision":"R1"},
"house":{"levels":[{"clear":3.,"plate":platte,"plan":{"items":[]}}],"roof":platte,"active":0,"datum":{"ground":0,"offset":0.}}}
})).unwrap();
    let mut bild = Image {
        project,
        rows: BTreeMap::new(),
    };
    let ort = |x: f64| json!({"x":1.+0.6*x,"y":1.+0.8*x});
    let wand = json!({"item":{"kind":"wall","id":1,"a":ort(0.),"b":ort(3.),"thick":0.24,"height":3.,"sill":0.,"host":0},
"parameters":{"wall":{"origin":ort(0.),"tangent":{"x":0.6,"y":0.8},"normal":{"x":-0.8,"y":0.6},"length":3.}}});
    let fenster = json!({"item":{"kind":"window","id":2,"a":ort(1.),"b":ort(2.),"thick":0.,"height":1.,"sill":1.,"host":1},
"parameters":{"opening":{"host":{"project":PROJEKT,"token":ID},"center":1.5,"width":1.,"sill":1.,"height":1.,"reversed":false}}});
    let db = Connection::open(path).unwrap();
    db.pragma_update(None, "application_id", APP).unwrap();
    db.pragma_update(None, "user_version", VERSION).unwrap();
    for sql in SCHEMA {
        db.execute_batch(sql).unwrap();
    }
    db.execute("INSERT INTO project VALUES(1,?1)", params![bild.project])
        .unwrap();
    for (key, local, class, host, obj) in [
        (ID, 1, "WALL", None, wand),
        ("F-01", 2, "WINDOW", Some(ID), fenster),
    ] {
        let payload = serde_json::to_vec(&obj).unwrap();
        db.execute(
            "INSERT INTO objects VALUES(?1,0,?2,?3,?4,?5)",
            params![key, local, class, host, payload],
        )
        .unwrap();
        bild.rows.insert(
            key.into(),
            Row {
                floor: 0,
                local,
                class: class.into(),
                host: host.map(str::to_string),
                payload,
            },
        );
    }
    let c = bild.content();
    db.execute(
        "INSERT INTO revisions VALUES(1,'',?1,?2,2,2,0)",
        params![c, digest(1, "", &c, 2, 2, 0)],
    )
    .unwrap();
}
fn entwurf(p: &Plan, at: bool) -> entwurf::Stand {
    let mut stand = entwurf::Stand::neu(p);
    let id = ID.to_string();
    stand.markierung = Some(id.clone());
    let s = &mut stand.system;
    s.regeln(p);
    s.lager.clear();
    s.lasten.clear();
    s.teilung = 1;
    s.pruefer = "Synthetischer Softwaretest".into();
    assert_eq!(s.teile.len(), 4);
    for t in &mut s.teile {
        t.offen.clear();
        if t.id != ID {
            t.rolle = Rolle::Nichttragend;
            t.grund = if t.id == "F-01" {
                "Fenster als Aussparung in BW-01"
            } else {
                "Begrenzungsplatte im isolierten Prüfmodell ohne Tragwirkung"
            }
            .into();
            continue;
        }
        assert_eq!(t.loecher.len(), 1);
        assert_eq!(t.b, 0.24);
        assert!(t.flaeche);
        t.rolle = Rolle::Tragend;
        t.material = "C30/37".into();
        t.e_gpa = 33.;
        t.nu = Some(0.);
        t.versatz = Some([0.; 3]);
        t.gelenke = Some([false; 2]);
        t.grund="Nur lichte Wandhöhe ab OK FFB ohne Erweiterung bis zu den Plattenmitten. Fenster aus PLAN.".into();
        let q = p.teile.iter().find(|q| q.token == ID).unwrap();
        t.kontur = crate::polygon::rechteck([[q.a.x, q.a.y, 0.], [q.b.x, q.b.y, q.hoehe]]);
    }
    let text = "Synthetische Prüfannahme, keine bauaufsichtliche Geltung".to_string();
    let pt = |x: f64, z: f64| [1. + 0.6 * x, 1. + 0.8 * x, z];
    for (x, k) in [(0., 0.25), (1.5, 0.5), (3., 0.25)] {
        s.lager.push(Lager {
            ort: pt(x, 0.),
            fix: [true; 6],
            ..Default::default()
        });
        s.lager.push(Lager {
            ort: pt(x, 3.),
            fix: [true, true, false, false, false, false],
            ..Default::default()
        });
        for (fall, z) in [("G", 120.), ("Q", 40.)] {
            s.lasten.push(Last {
                id: id.clone(),
                fall: fall.into(),
                punkt: Some(pt(x, 3.)),
                v: [0., 0., -k * z],
                ..Default::default()
            })
        }
    }
    {
        s.lasten.push(Last {
            id: id.clone(),
            fall: "Q".into(),
            v: [0.8, -0.6, 0.],
            ..Default::default()
        });
        s.annahmen="Synthetische gedrehte Stahlbetonwand mit Fenster und 1 kN/m² Querlast, ohne Eigengewicht. Oben horizontal gehalten, unten eingespannt, je drei Knoten. G 120 kN, Q 40 kN am Kopf. Querlast gleichzeitig mit Q. Öffnungsränder gesondert.".into();
    }
    let land = if at { "AT" } else { "DE" }.to_owned();
    let region = if at { "Tirol" } else { "Bayern" }.to_owned();
    s.norm = Some(Ansatz {
        country: land.clone(),
        region: region.clone(),
        generation: 1,
        probe: true,
        geltung: text.clone(),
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
                    art: Art::G,
                    gamma: [1., 1.35],
                    quelle: text.clone(),
                    kategorie: "ständig".into(),
                    ..Default::default()
                },
            ),
            (
                "Q".into(),
                Aktion {
                    art: Art::Q,
                    gamma: [0., 1.5],
                    psi: Some([0.7, 0.5, 0.3]),
                    alpha: 1.,
                    quelle: text.clone(),
                    kategorie: "A".into(),
                    ..Default::default()
                },
            ),
        ]),
        ..Default::default()
    });
    s.bestaetigt = s.stand(p);

    let w = Wand {
        id,
        name: "EG · Wandfeld".into(),
        rand: 0.24,
        schnitte: vec![0.75, 1., 2., 2.25],
        fck: 30.,
        fyk: 500.,
        ecm: 33000.,
        fct: 2.9,
        dg: 16.,
        cmin: 30.,
        decke: [35.; 2],
        stahl: [[Stab { d: 12., s: 150. }, Stab { d: 14., s: 150. }]; 2],
        dicke_min: 120.,
        l0: 3.,
        phi: Some(1.5),
        theta: 0.005,
        lambda_at: 25.,
        wk: 0.3,
        riss_as: [700.; 2],
        material: text.clone(),
        lagerung: text.clone(),
        risse: text.clone(),
        details: text.clone(),
        d_beleg: String::new(),
        fachlich: true,
        symmetrisch: true,
        ..Default::default()
    };
    let mut e = Eingabe {
        land,
        region,
        norm: if at { AT } else { DE }.into(),
        geltung: text.clone(),
        quelle: if at {
            format!("{AT} · synthetische Prüfwerte zu 5.8, 6, 7, 9.6. Keine nationalen Vorgaben")
        } else {
            text
        },
        probe: true,
        regeln: if at {
            Regeln {
                gc: 1.5,
                gs: 1.15,
                acc: 1.,
                strebe: 0.5,
                crdc: 0.12,
                vmin: 0.035,
                k1: 0.15,
                vert: 0.002,
                kraft: 0.,
                hoch: 0.003,
                n_lim: 0.3,
                vmax: 0.04,
                horizontal: 0.25,
                hhoch: 0.5,
                hmin: 0.001,
                sv: 350.,
                sh: 350.,
                durchmesser: 0.25,
                s_c: 0.6,
                s_qp: 0.45,
                s_s: 0.8,
                k3: 3.4,
                k4: 0.34,
            }
        } else {
            Regeln {
                gc: 1.5,
                gs: 1.15,
                acc: 0.85,
                strebe: 0.525,
                crdc: 0.15 / 1.5,
                vmin: 0.0525 / 1.5,
                k1: 0.12,
                vert: 0.0015,
                kraft: 0.15,
                hoch: 0.003,
                n_lim: 0.3,
                vmax: 0.04,
                horizontal: 0.2,
                hhoch: 0.5,
                hmin: 0.,
                sv: 300.,
                sh: 350.,
                durchmesser: 0.25,
                s_c: 0.6,
                s_qp: 0.45,
                s_s: 0.8,
                k3: 0.,
                k4: 1. / 3.6,
            }
        },
        waende: vec![w],
    };

    for (name, bereich, schnitte) in [
        ("Sturz", [0., 3., 2., 3.], vec![2.1, 2.25]),
        ("Brüstung", [0., 3., 0., 1.], vec![0.75, 0.9]),
    ] {
        let mut w = e.waende[0].clone();
        w.name = name.into();
        w.fenster = Some(bereich);
        w.schnitte = schnitte;
        e.waende.push(w);
    }
    for w in &mut e.waende {
        assert!(w.stand.is_empty());
        w.stand = hash(&(
            "EC2-wall-1",
            &s.bestaetigt,
            &e.land,
            &e.region,
            &e.norm,
            &e.geltung,
            &e.quelle,
            e.probe,
            &e.regeln,
            &*w,
        ));
    }
    stand.betonwand = Some(e);
    stand
}

fn nahe(x: f64, y: f64) {
    assert!((x - y).abs() < 1e-6, "{x} ≠ {y}");
}
fn pruefen(p: &Plan, r: &Value, land: &str) {
    let run = &r["run"];
    assert!(run.as_str().unwrap().starts_with("sha256:"));
    assert_eq!(r["system"]["bestaetigt"], *run);
    assert_eq!(r["analysis"], "linear");
    assert_eq!(r["designApproved"], false);
    assert_eq!(r["syntheticAssumptions"], true);
    assert_eq!(r["source"], json!(p.bezug));
    for key in ["concreteWallDesign", "surfaceMembers", "designBasis"] {
        assert_eq!(r[key]["run"], *run);
    }
    let basis = &r["designBasis"];
    assert_eq!(basis["country"], land);
    let komb = basis["combinations"].as_array().unwrap();
    assert_eq!(komb.len(), 10);
    let members = r["surfaceMembers"]["members"].as_array().unwrap();
    assert_eq!(members.len(), 1);
    let m = &members[0];
    assert_eq!(m["memberId"], ID, "{m}");
    assert_eq!(m["sourceId"], ID);
    assert_eq!(m["modelId"], MODELL);
    assert_eq!(m["projectId"], PROJEKT);
    assert_eq!(
        m["snapshotHash"],
        crate::planauftrag::snapshot(PROJEKT, MODELL, &p.bezug.revision, &p.bezug.digest)
    );
    assert_eq!(m["ringsM"].as_array().unwrap().len(), 2);
    assert_eq!(m["thicknessM"], 0.24);
    assert_eq!(
        m["faceIndices"].as_array().unwrap().len(),
        r["faces"].as_array().unwrap().len()
    );
    for (i, case) in r["cases"].as_array().unwrap().iter().enumerate() {
        let (g, q) = if case == "G" {
            (1., 0.)
        } else if case == "Q" {
            (0., 1.)
        } else {
            let f = &komb.iter().find(|k| k["case"] == *case).unwrap()["factors"];
            (f["G"].as_f64().unwrap(), f["Q"].as_f64().unwrap_or(0.))
        };
        for (j, soll) in [-6.4 * q, 4.8 * q, 120. * g + 40. * q]
            .into_iter()
            .enumerate()
        {
            nahe(
                r["results"][i]["lager"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|a| a[j].as_f64().unwrap())
                    .sum(),
                soll,
            );
        }
    }
    let walls = r["concreteWallDesign"]["walls"].as_array().unwrap();
    assert_eq!(walls.len(), 3);
    for (i, w) in walls.iter().enumerate() {
        assert!(w["blocked"].is_null(), "{}", w["blocked"]);
        assert_eq!(w["reviewCurrent"], true);
        assert_eq!(w["sourceId"], ID);
        assert_eq!(w["failedCaseElement"], json!([]));
        assert_eq!(w["criteriaMet"], false);
        assert!(!w["open"].as_array().unwrap().is_empty());
        nahe(w["mesh"]["flaeche"].as_f64().unwrap(), [8., 3., 3.][i]);
        let cases = w["cases"].as_array().unwrap();
        assert_eq!(cases.len(), komb.len());
        for k in komb {
            let case = cases
                .iter()
                .find(|v| v["combination"]["case"] == k["case"])
                .unwrap();
            assert_eq!(case["combination"]["factors"], k["factors"]);
            let cuts = case["cuts"].as_array().unwrap();
            for row in case["rows"].as_array().unwrap() {
                assert!(row["check"]["blocked"].is_null());
            }
            if i == 0 {
                for (z, seite, n) in [
                    (1., "below", 1),
                    (1., "above", 2),
                    (1.5, "above", 2),
                    (2., "below", 2),
                    (2., "above", 1),
                ] {
                    let cut = cuts
                        .iter()
                        .find(|c| c["height"] == z && c["side"] == seite)
                        .unwrap();
                    let seg = cut["segments"].as_array().unwrap();
                    assert_eq!(seg.len(), n);
                    for (j, a) in seg.iter().enumerate() {
                        nahe(a["from"].as_f64().unwrap(), 2. * j as f64);
                        nahe(
                            a["to"].as_f64().unwrap(),
                            if n == 1 { 3. } else { 1. + 2. * j as f64 },
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn plan_fenster() {
    let root = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    fs::create_dir(&root).unwrap();
    let file = root.join("Wand.kplan");
    quelle(&file);
    let p = Plan::oeffnen(&file, &AtomicBool::new(false)).unwrap();
    let mut daten = vec![];
    for land in ["DE", "AT"] {
        let stand = entwurf(&p, land == "AT");
        let path = root.join(format!("{land}.json"));
        entwurf::speichern(&path, &p, &stand).unwrap();
        let ab = entwurf::lesen(&path, &p).unwrap();
        assert_eq!(ab, stand);
        let bericht = arbeit::erneut(&p, &ab).unwrap();
        pruefen(&p, &bericht, land);
        let mut alt = ab.clone();
        alt.system.lasten[0].v[2] -= 1.;
        assert!(arbeit::erneut(&p, &alt).is_err());
        daten.push((land, path, serde_json::to_vec(&bericht).unwrap()));
    }
    if let Some(ziel) = std::env::var_os("STRUCT_WAND_ORDNER") {
        let ziel = Path::new(&ziel);
        assert!(ziel.is_absolute());
        for (land, path, bericht) in daten {
            let dir = ziel.join(land);
            fs::create_dir_all(&dir).unwrap();
            for (name, bytes) in [
                ("Wand.kplan", fs::read(&file).unwrap()),
                ("Tragwerk.json", fs::read(path).unwrap()),
                ("Bericht.json", bericht),
            ] {
                let dst = dir.join(name);
                fs::OpenOptions::new()
                    .create_new(true)
                    .write(true)
                    .open(&dst)
                    .unwrap()
                    .write_all(&bytes)
                    .unwrap();
                assert_eq!(fs::read(dst).unwrap(), bytes);
            }
            let quelle = Plan::oeffnen(&dir.join("Wand.kplan"), &AtomicBool::new(false)).unwrap();
            let neu = entwurf::lesen(&dir.join("Tragwerk.json"), &quelle).unwrap();
            let r: Value =
                serde_json::from_slice(&fs::read(dir.join("Bericht.json")).unwrap()).unwrap();
            assert_eq!(r["run"], neu.system.stand(&quelle));
            pruefen(&quelle, &r, land);
            println!("{land} · {} · {}", dir.display(), r["run"]);
        }
    }
}

#[test]
fn fenster_mit_schalenfeld_bis_zur_bewehrung() {
    let root = std::env::temp_dir().join(Plan::neu().bezug.projekt_id);
    fs::create_dir(&root).unwrap();
    let file = root.join("Wand.kplan");
    quelle(&file);
    let quelle = fs::read(&file).unwrap();
    let p = Plan::oeffnen(&file, &AtomicBool::new(false)).unwrap();
    let mut stand = entwurf(&p, false);
    stand.system.innenrotation = true;
    let run = stand.system.stand(&p);
    stand.system.bestaetigt = run.clone();
    let e = stand.betonwand.as_mut().unwrap();
    for i in 0..e.waende.len() {
        e.waende[i].stand = e.waende[i].key(e, &run);
    }
    let mut platz = arbeit::Platz::start();
    platz
        .bildlauf(&p, &stand, crate::raum::Modus::U(0), None)
        .unwrap();
    let (modell, daten) = platz.schalenlauf(&stand, &p, Some(ID)).unwrap();
    assert!(platz.schalenlauf(&stand, &p, Some("F-01")).is_err());
    let mut v: Value = serde_json::from_slice(&daten).unwrap();
    let w = &v["concreteWallDesign"]["walls"][0];
    assert_eq!(w["reviewCurrent"], true, "{}", w["blocked"]);
    assert_eq!(w["fieldPeak"]["variableMoments"], true);
    assert_eq!(w["criteriaMet"], false);
    assert_eq!(v["surfaceSelection"]["ids"], json!([ID]));
    let mut akte = crate::module::Eisen::anlegen(&p, &stand, None).unwrap();
    let mut ansicht = Box::new(bewehrung::Sicht::neu(akte.plan(&p).unwrap()));
    let mut pruefe = |b: &[u8]| {
        ansicht.vorschau(
            bewehrung::Bereich::Flaechen,
            b,
            &modell,
            Some(ID),
            &mut akte.daten,
        )
    };
    pruefe(&daten).unwrap();
    let j = v["concreteWallDesign"]["walls"][0]["cases"][0]["caseIndex"]
        .as_u64()
        .unwrap() as usize;
    let k = v["faces"][0][0][0].as_u64().unwrap() as usize;
    let alt = v["results"][j]["drehung"][k][0].take();
    v["results"][j]["drehung"][k][0] = json!(0.02);
    assert!(pruefe(&serde_json::to_vec(&v).unwrap()).is_err());
    v["results"][j]["drehung"][k][0] = alt;
    v["concreteWallDesign"]["walls"][0]["cases"][0]["rows"][0]["fieldPeak"]["wall"][3] =
        json!(927.);
    assert!(pruefe(&serde_json::to_vec(&v).unwrap()).is_err());
    assert_eq!(akte.daten.anzahl(), 0);
    assert_eq!(quelle, fs::read(&file).unwrap());
    if let Some(dir) = std::env::var_os("STRUCT_MATERIAL_PROBEN") {
        crate::nachweisplan::pruefaufgabe(
            &mut stand,
            ID,
            19,
            "Gesamtwand, Fensterpfeiler und Abschnitte über und unter der Öffnung",
        );
        let out = Path::new(&dir);
        let datei = out.join("Wand.kplan");
        fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&datei)
            .unwrap()
            .write_all(&quelle)
            .unwrap();
        let neu = Plan::oeffnen(&datei, &AtomicBool::new(false)).unwrap();
        let entwurf = out.join("Wandschale.json");
        assert!(!entwurf.exists());
        entwurf::speichern(&entwurf, &neu, &stand).unwrap();
        assert_eq!(stand, entwurf::lesen(&entwurf, &neu).unwrap());
    }
}
