use super::*;
use crate::{
    bilanz::Rolle,
    entwurf::{self, Stand},
    system::{Körper, Lager, Last},
};

fn probe(p: &Plan) -> Stand {
    let mut stand = Stand::neu(p);
    let s = &mut stand.system;
    s.name = "Netzfolge · Kragplatte".into();
    s.annahmen = "Synthetische Plausibilitätskontrolle der Netzfolge".into();
    s.pruefer = "Softwareprobe".into();
    s.teilung = 1;
    s.revision = "R1".into();
    s.zielweite = Some(0.75);
    s.schubkontrolle = true;
    s.teile.push(Körper {
        id: "K".into(),
        material: "Synthetisch".into(),
        e_gpa: 30.,
        nu: Some(0.2),
        rolle: Rolle::Tragend,
        gelenke: Some([false; 2]),
        b: 0.3,
        h: 0.3,
        flaeche: true,
        versatz: Some([0.; 3]),
        kontur: vec![[0., 0., 0.], [2., 0., 0.], [2., 4., 0.], [0., 4., 0.]],
        ..Default::default()
    });
    for x in [0., 1., 2.] {
        s.lager.push(Lager {
            ort: [x, 0., 0.],
            fix: [true, true, true, true, true, false],
            ..Default::default()
        });
    }
    s.lasten.push(Last {
        id: "K".into(),
        fall: "G".into(),
        v: [0., 0., -4.],
        ..Default::default()
    });
    s.schnitte = Some(schnitte::Plan {
        ebenen: vec![schnitte::Ebene {
            name: "Kopf".into(),
            punkt: [1., 3., 0.],
            normale: [1., 0., 0.],
            einschliessen: false,
            kasten: Some(schnitte::raum::Kasten {
                halb_m: [1.2, 1.18, 0.2],
                quer: [0., 1., 0.],
                grundlage: "Endbereich".into(),
            }),
        }],
        grenzen: Some(schnitte::Grenzen {
            relativ_prozent: 1.,
            kraft_kn: 1e-4,
            moment_knm: 1e-4,
            kraft_kn_m: 0.01,
            moment_knm_m: 0.01,
            weg_mm: 0.05,
            quelle: "Synthetische Toleranzen".into(),
        }),
        ..Default::default()
    });
    s.kontrollnetz = Some(Vorgabe {
        teilung: 2,
        zielweite: s.zielweite,
        auszug: String::new(),
        lagerbild: None,
    });
    s.netzfolge = Some(Auftrag {
        schritte: 2,
        begruendung: "Geometrisch feste Resultierende des freien Endes.".into(),
        anschlussraeume: true,
        ..Default::default()
    });
    s.bestaetigt = s.stand(p);
    stand
}
#[test]
fn drei_stufen_und_keine_stille_freigabe() {
    let p = Plan::neu();
    let mut stand = probe(&p);
    let s = &mut stand.system;
    s.netzfolge.as_mut().unwrap().schritte = 3;
    s.bestaetigt = s.stand(&p);
    let key = s.stand(&p);
    let m = s.netz(&p).unwrap();
    let z = vorbereiten(s, &p, &m).unwrap().unwrap();
    let stop = AtomicBool::new(false);
    let l = fem::mit_abbruch(&m, false, &stop).unwrap();
    let b = schnitte::Bericht::neu(s, &key, &m, &l, &stop).unwrap();
    let t = rechnen(s, &key, &m, &l, &z, &stop, &b).unwrap();
    let f = t.adaptive.as_ref().unwrap();
    assert!((2..=3).contains(&f.steps.len()), "{}", f.termination);
    assert!(!f.design_approved && !f.whole_verified);
    assert!(
        f.target_met,
        "{} · {:?}",
        f.termination,
        f.steps
            .iter()
            .map(|x| serde_json::to_value(&x.joints).unwrap())
            .collect::<Vec<_>>()
    );
    assert!(f.steps.iter().rev().take(2).all(|s| s.joints.complete));
    assert_eq!(f.steps.last().unwrap().consecutive, 2);
    assert!(f.steps.last().unwrap().joints.direct_exceeded > 0);
    assert!(f.steps[1].size.shells > f.steps[0].size.shells);
    assert!(f
        .steps
        .iter()
        .rev()
        .take(2)
        .all(|w| w.joints.rooms["Kopf"].fully_finer));
    assert_eq!(f.steps[0].marked.rooms, ["Kopf"]);
    assert_eq!(s.bestaetigt, key);
    let mut a = s.clone();
    a.lasten[0].v[2] = -5.;
    assert!(f.uebernehmen(&mut a, &p, 1).is_err());
    f.uebernehmen(s, &p, 1).unwrap();
    assert_eq!(s.stand(&p), f.steps[1].to);
    assert!(s.bestaetigt.is_empty() && s.netzfolge.is_none() && s.kontrollnetz.is_none());
    let mut stand = probe(&p);
    let s = &mut stand.system;
    s.netzfolge.as_mut().unwrap().anschlussraeume = false;
    s.bestaetigt = s.stand(&p);
    let d = crate::arbeit::erneut(&p, &stand).unwrap();
    let w = &d["meshStudy"]["adaptive"];
    assert_eq!(
        w["steps"].as_array().unwrap().len(),
        2,
        "{}",
        w["termination"]
    );
    assert!(!w["steps"][0]["marked"]["areas"]
        .as_array()
        .unwrap()
        .is_empty());
    assert_eq!(w["targetMet"], false);
    assert_eq!(w["designApproved"], false);
    assert!(w["steps"][0]["fields"]["exceeded"].as_u64().unwrap() > 0);
    assert_eq!(w["steps"][0]["to"], w["steps"][1]["from"]);
    assert_eq!(d["cases"], w["cases"]);
}

#[test]
#[ignore = "Nur aus der bezeichneten synthetischen Hausprobe ableiten"]
fn beispiel_bauwerkslauf() {
    use std::path::PathBuf;
    let alt = PathBuf::from(std::env::var_os("STRUCT_HAUS_PROBE").unwrap());
    let dir = PathBuf::from(std::env::var_os("STRUCT_HAUS_NEU").unwrap());
    let p = Plan::oeffnen(&alt.join("Haus.kplan"), &AtomicBool::new(false)).unwrap();
    let mut stand = entwurf::lesen(&alt.join("Haus-Raumfolge.json"), &p).unwrap();
    let s = &mut stand.system;
    assert_eq!(
        s.bestaetigt,
        "sha256:0017f726bf16218f2f97ccd6130f62e5518e60240eda3e4a49b0f1cb273175f8"
    );
    assert_eq!(s.stand(&p), s.bestaetigt);
    assert!(s.norm.as_ref().unwrap().probe);
    s.bestaetigt.clear();
    s.netzfolge = Some(Auftrag {
        schritte: 3,
        anschlussraeume: true,
        begruendung: concat!(
            "Synthetische Untersuchung der endlichen Wandfußkräfte auf beiden Seiten des ",
            "Rücksprungs. Direkte Felder und singuläre Spitzen zusätzlich prüfen."
        )
        .into(),
        ..Default::default()
    });
    s.bestaetigt = s.stand(&p);
    let pfad = dir.join("Haus-Netzfolge.json");
    assert!(!pfad.exists());
    entwurf::speichern(&pfad, &p, &stand).unwrap();
    let neu = entwurf::lesen(&pfad, &p).unwrap();
    assert_eq!(neu.system, stand.system);
    assert_eq!(neu.system.stand(&p), neu.system.bestaetigt);
    let lokal = Plan::neu();
    let mut t = probe(&lokal);
    let pfad = dir.join("Platte-Netzfolge.json");
    assert!(!pfad.exists());
    t.system.netzfolge.as_mut().unwrap().anschlussraeume = false;
    t.system.netzfolge.as_mut().unwrap().begruendung =
        "Lokale Verfeinerung unter der Flächenlast mit Kontrolle auf dem Kragarm.".into();
    t.system.bestaetigt = t.system.stand(&lokal);
    entwurf::speichern(&pfad, &lokal, &t).unwrap();
    assert_eq!(entwurf::lesen(&pfad, &lokal).unwrap().system, t.system);
}
