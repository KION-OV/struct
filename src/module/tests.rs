use super::*;
use crate::{arbeit::Platz, entwurf, raum::paket::Vorschau};
use bewehrung::Bereich;
use holzwerk::{Achse, Bohrung};
use std::path::PathBuf;

fn ziel(name: &str) -> PathBuf {
    if let Some(dir) = std::env::var_os("STRUCT_FACHBEISPIELE") {
        let p = PathBuf::from(dir);
        std::fs::create_dir_all(&p).unwrap();
        return p.join(format!("{name}.json"));
    }
    let zeit = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    std::env::temp_dir().join(format!("struct-test-{name}-{zeit}.json"))
}

pub(crate) fn werk() -> (Plan, Stand) {
    let p = Plan::neu();
    let mut s = Stand::neu(&p);
    s.system.name = "Synthetische Werkplanung · gedrehter Riegel".into();
    s.system.revision = "T1".into();
    let a = [12., 8., 3.2];
    let b = [15., 12., 4.7];
    let id = "H-01";
    let t = Körper {
        id: id.into(),
        material: "Holz · synthetisch".into(),
        punkte: Some([a, b]),
        versatz: Some([0.05, 0., 0.]),
        b: 0.14,
        h: 0.32,
        geschoss: "EG".into(),
        ..Default::default()
    };
    s.system.teile.push(t);
    let mut h = Holz::anlegen(&p, &s.system, None).unwrap();
    let mut teil = holzteil(&s.system, id, &h.plan(&p).unwrap()).unwrap();
    for x in [220., 510., 4200.] {
        teil.bohrungen.push(Bohrung {
            id: format!("B-{x}"),
            quelle: "Synthetisch".into(),
            achse: Achse {
                start: [x, 0., 160.],
                richtung: [0., 1., 0.],
                laenge: 140.,
                durchmesser: 24.,
            },
            ..Default::default()
        })
    }
    let [l, u, v] = teil.mass;
    for (x, punkt) in [(0., a), (l, b)] {
        let ist = teil.ort([x, u / 2., v / 2.]);
        for j in 0..3 {
            assert!((ist[j] - (punkt[j] + if j == 0 { 0.05 } else { 0. }) * 1000.).abs() < 1e-6)
        }
    }
    h.daten.platzieren(0, teil, false).unwrap();
    s.holzwerk = Some(Arc::new(h));
    (p, s)
}

#[test]
fn gemeinsames_projekt_mit_werkstueck() {
    let (p, mut s) = werk();
    let key = s.system.stand(&p);
    s.bewehrung = Some(Arc::new(Eisen::anlegen(&p, &s, None).unwrap()));
    assert_eq!(key, s.system.stand(&p));
    let pfad = ziel("Holzbau");
    entwurf::speichern(&pfad, &p, &s).unwrap();
    assert_eq!(fremd(&pfad).unwrap(), None);
    let p2 = entwurf::lokal(&pfad).unwrap();
    let mut v = entwurf::lesen(&pfad, &p2).unwrap();
    assert_eq!(s, v);
    let bild = Vorschau::neu(&p, &s).unwrap();
    let inhalt = &bild.ansicht.paket().objekte;
    let bohrungen = inhalt
        .iter()
        .filter(|x| x.kennung.id.contains("/Bohrung/"))
        .count();
    assert_eq!(bohrungen, 3);
    let teil = inhalt
        .iter()
        .find(|x| x.kennung.id.ends_with("/Teil/H-01"))
        .unwrap();
    assert!(teil.dreiecke.len() > 12);
    assert!(inhalt
        .iter()
        .filter(|x| x.kennung.id.contains("/Bohrung/"))
        .all(|x| x.dreiecke.len() >= 12));
    assert_eq!(teil.kennung.gruppe, "H-01");
    assert!(bild.offen.is_empty(), "{:?}", bild.offen);
    bild.schreiben(&ziel("Werkansicht"), &p, &s).unwrap();
    assert!(entwurf::lesen(&pfad, &Plan::neu()).is_err());
    v.system.teile[0].b = 0.16;
    let h = Arc::make_mut(v.holzwerk.as_mut().unwrap());
    assert_eq!(h.konflikte(&v.system).len(), 1);
    let neues_teil = holzteil(&v.system, "H-01", &h.plan(&p2).unwrap()).unwrap();
    h.daten.platzieren(0, neues_teil, true).unwrap();
    assert!(h.konflikte(&v.system).is_empty());
    assert_eq!(h.daten.werk.verlauf.len(), 1);
    assert_eq!(h.daten.werk.projekt.gruppen[0].teile[0].bohrungen.len(), 3);
    assert!(!h.daten.werk.projekt.gruppen[0].teile[0].lage_bestaetigt);
    assert!(bild.schreiben(&ziel("Veraltet"), &p2, &v).is_err());
    assert_eq!(s.system.stand(&p), key);
}
#[test]
fn angebot_aus_dem_gesamtlauf_und_rueckweg() {
    // Vertragsszenen der gemeinsamen Fachprüfung. Nie auf echte Aufträge zugreifen.
    let Some(basis) = std::env::var_os("STRUCT_3D_ABGLEICH").map(PathBuf::from) else {
        return;
    };
    for (typ, unter, quelle, datei) in [
        (Bereich::Traeger, "DE", "Traeger.kplan", "Bewehrung.json"),
        (
            Bereich::Flaechen,
            "Wand/DE",
            "Wand.kplan",
            "REBAR/Bewehrung.json",
        ),
    ] {
        let ort = basis.join(unter);
        let source = ort.join(quelle);
        let vorher = std::fs::read(&source).unwrap();
        let p = Plan::oeffnen(&source, &AtomicBool::new(false)).unwrap();
        let mut s = entwurf::lesen(&ort.join("Tragwerk.json"), &p).unwrap();
        let key = s.system.stand(&p);
        let mut platz = Platz::start();
        platz
            .bildlauf(&p, &s, crate::raum::Modus::U(0), None)
            .unwrap();
        let (modell, daten) = if typ == Bereich::Flaechen {
            platz.schalenlauf(&s, &p, None)
        } else {
            platz.fachlauf(&s, &p)
        }
        .unwrap();
        let mut neu = Eisen::anlegen(&p, &s, None).unwrap();
        let id = s.system.teile[0].id.as_str();
        let mut sicht = bewehrung::Sicht::neu(neu.plan(&p).unwrap());
        sicht
            .vorschau(typ, &daten, &modell, Some(id), &mut neu.daten)
            .unwrap();
        assert_eq!(neu.daten.anzahl(), 0, "keine automatische Übernahme");
        let altes = ort.join(datei);
        assert_eq!(fremd(&altes).unwrap(), Some(BEWEHRUNG));
        let b = Eisen::anlegen(&p, &s, Some(&altes)).unwrap();
        assert!(b.daten.anzahl() > 0);
        assert!(
            b.passt_zu(&s, &p, typ),
            "{} · {} / {:?}",
            typ.titel(),
            key,
            b.daten.laeufe(typ)
        );
        let bild = b.daten.bild(&b.plan(&p).unwrap(), &key);
        if typ == Bereich::Flaechen {
            assert!(
                bild.eisen.len() >= 100,
                "{} Stäbe · {:?}",
                bild.eisen.len(),
                bild.offen
            );
        }
        s.bewehrung = Some(Arc::new(b));
        let teil = Vorschau::neu(&p, &s).unwrap();
        if typ == Bereich::Flaechen {
            let w = teil
                .ansicht
                .paket()
                .objekte
                .iter()
                .find(|v| v.kennung.layer == "Bewehrung")
                .unwrap();
            assert!(w.kennung.bezuege.len() >= 2);
        }
        let pfad = ziel(if typ == Bereich::Flaechen {
            "Wand"
        } else {
            "Traeger"
        });
        entwurf::speichern(&pfad, &p, &s).unwrap();
        let mut neu = entwurf::lesen(&pfad, &p).unwrap();
        assert_eq!(s, neu);
        assert_eq!(s.system.stand(&p), key);
        let mut out = serde_json::json!({});
        bericht(&s, &p, &mut out);
        assert_eq!(out["detailing"]["designApproved"], false);
        if typ == Bereich::Flaechen {
            neu.betonwand = None;
            assert_eq!(neu.system.stand(&p), key);
            assert!(!neu.bewehrung.as_ref().unwrap().passt_zu(&neu, &p, typ));
        }
        neu.system.teile[0].b += 0.02;
        assert!(!neu.bewehrung.as_ref().unwrap().passt_zu(&neu, &p, typ));
        assert_eq!(vorher, std::fs::read(&source).unwrap());
    }
}

#[test]
fn tafel_mit_fenster_entwurf_und_revision() {
    let p = Plan::neu();
    let mut s = Stand::neu(&p);
    s.system.name = "Synthetische Holztafel mit Fenster".into();
    s.system.revision = "T2".into();
    // Um 36,87° gedreht. Versatz quer zur Mittelfläche. Abgeschrägter Kopf.
    let punkt = |x: f64, z: f64| [21. + 0.8 * x, 8. + 0.6 * x, 1. + z];
    let id = "HT-02";
    let fenster = vec![
        punkt(1., 0.9),
        punkt(2.2, 0.9),
        punkt(2.2, 2.3),
        punkt(1., 2.3),
    ];
    let wand = Körper {
        id: id.into(),
        geschoss: "EG".into(),
        material: "Holztafel · synthetisch".into(),
        flaeche: true,
        b: 0.16,
        versatz: Some([-0.03, 0.04, 0.]),
        kontur: vec![
            punkt(0., 0.),
            punkt(5., 0.),
            punkt(5., 2.6),
            punkt(3.8, 3.),
            punkt(0., 3.),
        ],
        aussparungen: vec![fenster.clone()],
        ..Default::default()
    };
    s.system.teile.push(wand);
    let mut holz = Holz::anlegen(&p, &s.system, None).unwrap();
    let basis = holz.plan(&p).unwrap();
    let teil = holzteil(&s.system, id, &basis).unwrap();
    assert!(teil.form_ok() && teil.ist_platte() && !teil.lage_bestaetigt);
    for (x, y) in teil.mass.into_iter().zip([160., 5000., 3000.]) {
        assert!((x - y).abs() < 1e-6);
    }
    let aus = &teil.form.abtrag[0];
    for (x, y) in aus.mass.into_iter().zip([160., 1200., 1400.]) {
        assert!((x - y).abs() < 1e-6);
    }
    let mittel = teil.ort(std::array::from_fn(|i| aus.start[i] + 0.5 * aus.mass[i]));
    for (x, y) in mittel.into_iter().zip([22250., 9000., 2600.]) {
        assert!((x - y).abs() < 1e-6, "{x} / {y}");
    }
    let mut umgekehrt = s.system.clone();
    umgekehrt.teile[0].kontur.reverse();
    let t2 = holzteil(&umgekehrt, id, &basis).unwrap();
    for (a, b) in t2.ort([0.; 3]).into_iter().zip(teil.ort([0.; 3])) {
        assert!((a - b).abs() < 1e-6);
    }
    holz.daten.platzieren(0, teil, false).unwrap();
    s.holzwerk = Some(Arc::new(holz));
    let path = ziel("Holztafel");
    entwurf::speichern(&path, &p, &s).unwrap();
    let mut geladen = entwurf::lesen(&path, &entwurf::lokal(&path).unwrap()).unwrap();
    assert_eq!(s, geladen);
    let bild = Vorschau::neu(&p, &s).unwrap();
    let paket = bild.ansicht.paket();
    assert!(paket
        .objekte
        .iter()
        .any(|o| o.kennung.id.contains("/Abtrag/") && !o.dreiecke.is_empty()));
    geladen.system.teile[0].aussparungen[0][1] = punkt(2.5, 0.9);
    assert!(
        holzteil(&geladen.system, id, &basis).is_err(),
        "kein rechteckiger Ausschnitt"
    );
    assert_eq!(
        geladen
            .holzwerk
            .as_ref()
            .unwrap()
            .konflikte(&geladen.system)
            .len(),
        1
    );
    geladen.system.teile[0].aussparungen[0][2] = punkt(2.5, 2.3);
    let neu = holzteil(&geladen.system, id, &basis).unwrap();
    let h = Arc::make_mut(geladen.holzwerk.as_mut().unwrap());
    h.daten.platzieren(0, neu, true).unwrap();
    let jetzt = &h.daten.werk.projekt.gruppen[0].teile[0];
    assert_eq!(jetzt.form.abtrag.len(), 1);
    assert!((jetzt.form.abtrag[0].mass[1] - 1500.).abs() < 1e-6);
    assert_eq!(h.daten.werk.verlauf.len(), 1);
    assert!(h.konflikte(&geladen.system).is_empty());
    assert!(!jetzt.lage_bestaetigt);
    assert!(bild
        .schreiben(&ziel("Tafel-veraltet"), &p, &geladen)
        .is_err());
}

#[test]
fn geschosse_und_details_als_gemeinsamer_entwurf() {
    let Some(ordner) = std::env::var_os("STRUCT_3D_HAUS").map(PathBuf::from) else {
        return;
    };
    let datei = ordner.join("Haus.kplan");
    let bytes = std::fs::read(&datei).unwrap();
    let p = Plan::oeffnen(&datei, &AtomicBool::new(false)).unwrap();
    let mut s = entwurf::lesen(&ordner.join("Tragwerk.json"), &p).unwrap();
    let key = s.system.stand(&p);
    let b = Eisen::anlegen(&p, &s, Some(&ordner.join("REBAR/Bewehrung.json"))).unwrap();
    assert!(b.passt_zu(&s, &p, Bereich::Flaechen));
    let staebe = b.daten.bild(&b.plan(&p).unwrap(), &key).eisen.len();
    assert!(staebe > 1000);
    s.bewehrung = Some(Arc::new(b));
    let ziel = ziel("Haus");
    entwurf::speichern(&ziel, &p, &s).unwrap();
    let neu = entwurf::lesen(&ziel, &p).unwrap();
    assert_eq!(neu.system.stand(&p), key);
    assert!(neu == s, "Wiederöffnung weicht ab");
    assert_eq!(bytes, std::fs::read(&datei).unwrap());
    println!(
        "Gesamtentwurf · {} Objekte · {} Stäbe · {}",
        p.teile.len(),
        staebe,
        key
    );
}
