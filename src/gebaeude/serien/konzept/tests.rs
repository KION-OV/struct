use super::*;
#[test]
fn ebene_mit_loecher_und_zweifelhafter_bezug() {
    let q = |x: f64, y: f64, z: f64| [0.8 * x - 0.6 * y, 0.6 * x + 0.8 * y, z];
    let mut s = System::default();
    let rechteck = |a: f64, b: f64| vec![q(a, a, 0.), q(b, a, 0.), q(b, b, 0.), q(a, b, 0.)];
    s.teile.push(Körper {
        id: "Platte".into(),
        flaeche: true,
        rolle: Rolle::Tragend,
        kontur: rechteck(0., 6.),
        aussparungen: vec![rechteck(2., 4.)],
        versatz: Some([0.; 3]),
        ..Default::default()
    });
    for (name, x, z) in [("OK", 1., 0.12), ("Loch", 3., 0.09), ("Schnitt", 5., -0.1)] {
        s.teile.push(Körper {
            id: name.into(),
            punkte: Some([q(x, x, z), q(x, x, 3.)]),
            rolle: Rolle::Tragend,
            versatz: Some([0.; 3]),
            ..Default::default()
        })
    }
    let a = kopplung::suchen(&s, 0.15).unwrap();
    assert_eq!(a.len(), 1);
    let starr = a[0].arm.as_ref().unwrap();
    assert_eq!(starr.id, "OK");
    let [p, t] = starr.punkte(&s.teile).unwrap();
    assert!(norm(minus(p, q(1., 1., 0.))) < 1e-10);
    assert!((norm(minus(p, t)) - 0.12).abs() < 1e-10);
    let mut k = Konzept {
        abstand: Some(0.15),
        beleg: "Reine Softwareprobe".into(),
        ..Default::default()
    };
    k.auslassen.insert(a[0].key());
    k.verbinden(&Plan::neu(), &mut s).unwrap();
    assert!(s.arme.is_empty());
    let mut zweite = s.teile[0].clone();
    zweite.id = "Andere Fläche".into();
    zweite.versatz = Some([0., 0., 0.02]);
    s.teile.push(zweite);
    let a = kopplung::suchen(&s, 0.15).unwrap();
    assert!(a[0].arm.is_none() && a[0].info.contains("einzeln"));
}
#[test]
fn gruppen_und_anderungen_bleiben_getrennt() {
    let mut p = Plan::neu();
    p.teile.push(Bauteil {
        token: "T1".into(),
        art: "Träger".into(),
        a: Pt { x: 0., y: 0. },
        b: Pt { x: 4., y: 0. },
        dicke: 0.3,
        hoehe: 0.6,
        geschoss: 0,
        bezug: None,
        fach: crate::bilanz::Quelle {
            linie: Some([[0.; 3], [4., 0., 0.]]),
            ..Default::default()
        },
    });
    p.ebenen = vec!["EG".into()];
    let s = System::quelle(&p);
    let mut gruppe = vorlage(&p, &s, &Eingabe::neu(&p), false);
    gruppe.erkennen(&p, &s);
    assert!(!gruppe.gruppen.values().next().unwrap().gewaehlt);
    let k = gruppe.konzept.as_mut().unwrap();
    k.material = "Prüfmaterial".into();
    k.beleg = "Synthetische Kennwerte".into();
    k.e_gpa = 30.;
    k.nu = Some(0.2);
    k.wichte = 25.;
    assert!(!k.aktuell());
    gruppe.erkennen(&p, &s);
    let g = gruppe.gruppen.values_mut().next().unwrap();
    assert!(g.gewaehlt);
    g.ansatz.material = "Fachliche Korrektur".into();
    gruppe.konzept.as_mut().unwrap().e_gpa = 29.;
    gruppe.erkennen(&p, &s);
    let g = gruppe.gruppen.values().next().unwrap();
    assert_eq!(g.ansatz.e_gpa, 30.);
    assert_eq!(g.ansatz.material, "Fachliche Korrektur");
    assert!(gruppe.skizze(&p, &s).lager.is_empty());
    assert_eq!(
        gruppe,
        serde_json::from_slice(&serde_json::to_vec(&gruppe).unwrap()).unwrap()
    );
}
