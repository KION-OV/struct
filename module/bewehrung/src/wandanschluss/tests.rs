use super::*;
pub(crate) fn vorgabe(b: &Bezug<'_>) -> Eingabe {
    let mut v = Eingabe::neu(b);
    let quelle = "Synthetische Prüfung, keine Projektgeltung";
    v.beleg = format!("{quelle} · Abschnitte 8 und 9.6");
    v.werkstoff = format!("{quelle} · B500, ungeschweißte Einzelstäbe.");
    v.betonage =
        format!("{quelle} · stehende Betonage, horizontal mäßiger und vertikal guter Verbund.");
    v.verlegeplan=format!("{quelle} · U-Bügel vor dem Schließen des Korbs, Haken vor den letzten Längsstäben einschieben.");
    v.kraftquelle = format!(
        "{quelle} · Kontrollschnitte 499 mm hinter der Stirnfläche, Kräfte als Rechenvorgabe."
    );
    v.deckung_mm = [35.; 3];
    for (i, q) in v.profile.iter_mut().enumerate() {
        *q = Profil {
            spannung_zug: 120.,
            spannung_druck: 80.,
            schnitt_mm: 499.,
            versatz_mm: 0.,
            u_mm: 8.,
            rolle_mm: 32.,
            achse_mm: [40., 50.][i],
            stirn_mm: 40.,
            schenkel_mm: 410.,
            kraft_kn: 4.,
            suchraum_mm: 65.,
            referenz_mm: 20.,
        };
    }
    v.quer = Verbindung {
        rolle_mm: 32.,
        ende_mm: 55.,
        kraft_kn: 3.,
        verschieben_mm: 80.,
        beleg: format!("{quelle} · 180°-S-Haken, zwei Enden."),
    };
    v.ecke = Some(Diagonal {
        d_mm: 10.,
        laenge_mm: 800.,
        stirn_mm: 100.,
        z_mm: 20.,
        kraft_kn: 7.,
        beleg: format!("{quelle} · Eckzug je Stab."),
    });
    for q in &mut v.raender {
        q.art = "Frei".into();
        q.beleg = format!("{quelle} · örtlicher konstruktiver Randabschluss, Lager separat.");
        q.teilung_mm = 230.;
        q.as_mm2 = 100.;
        if q.ring == 0 && q.nr % 2 == 0 {
            q.art = "Gestützt".into();
            q.beleg = format!(
                "{quelle} · Lagerpunkte an Kopf und Fuß aus STRUCT. Anschlusskräfte separat."
            );
        } else if q.ring == 0 {
            q.laengs_mm = 12.;
            q.laengs_abstand_mm = 128.;
        }
    }
    if v.land == "AT" {
        v.national = Some(National {
            beleg: format!("{AT} · {quelle} · frei gewählte Annahmen für Abschnitt 8"),
            alpha_ct: 1.,
            verbund: 2.25,
            eta: [0.7, 1.],
            alpha6: 1.5,
            alpha5: 1.,
            rolle: 4.,
            ende_faktor: 5.,
            ende_min: 50.,
            querbedarf: 1.,
        });
    }
    v
}
pub(crate) fn konflikt(q: &mut Eingabe) {
    q.quer.verschieben_mm = 0.;
}
pub(crate) fn paare(a: &Ergebnis) -> bool {
    a.stoss.iter().all(|q| {
        q.erfuellt && q.nachbar_mm.is_some_and(|x| x >= 28. - EPS) && q.sigma_grund_mpa > 120.
    }) && a
        .quer
        .iter()
        .all(|q| q.erfuellt && q.versatz_mm.abs() > EPS)
}
pub(crate) fn kurz(q: &mut Eingabe) {
    q.profile[0].schnitt_mm = 180.;
}
#[test]
fn verbund_und_bogen() {
    let r = verbund::Regeln {
        fyd: 500. / 1.15,
        fcd: 17.,
        fbd: [2.1, 3.],
        alpha5: 1.,
        ..Default::default()
    };
    let z = r.anker(14., 0, 120., false).unwrap();
    assert!((z.lb_rqd - 200.).abs() < 1e-8);
    assert!((z.lbd - 0.3 * 14. * r.fyd / 8.4).abs() < 1e-8);
    assert!((r.anker(14., 0, 80., true).unwrap().lbd - 2. * z.lbd).abs() < 1e-8);
    assert!((r.l0(&z, 1.4) - 0.3 * 1.4 * 14. * r.fyd / 8.4).abs() < 1e-8);
    let (d, f) = r.bogen(8., 32., 20., 4.).unwrap();
    assert_eq!(d, 32.);
    assert!((f - 32. * 17. / 0.1125 / 1000.).abs() < 1e-8);
    assert!(r.bogen(8., 32., 20., 8.).unwrap().0 > 32.);
    assert!(r.anker(14., 0, 530., false).is_err());
    assert!(nachweis::eng("DE", 14., 70.));
    assert!(!nachweis::eng("DE", 14., 70.01));
    assert!(!nachweis::eng("AT", 14., 70.));
}
