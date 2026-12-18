use super::{
    schnitt::Handwert,
    temperatur::{Bekleidung, Schutz, Stoff, Werkstoff},
    tragfaehigkeit::Haltung,
    *,
};
use crate::{
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz, Art},
    plan::Plan,
    stahlbau::Profil,
    system::{Lager, Last},
};

fn nah(ist: f64, soll: f64, grenze: f64) {
    assert!((ist - soll).abs() < grenze, "{ist} statt {soll}");
}

const PROBE: &str =
    "Synthetische Vergleichsrechnung. Kein nationaler Parameterbeleg und keine Projektgeltung.";
fn beispiel(code: &str) -> (Plan, Stand) {
    let p = Plan::neu();
    let mut stand = Stand::neu(&p);
    let s = &mut stand.system;
    let de = code == "DE";
    let region = if de { "Bayern" } else { "Tirol" };
    let basis = if de {
        "DIN EN 1990:2010-12 + DIN EN 1990/NA:2010-12 + A1:2024-05"
    } else {
        "ÖNORM EN 1990:2013-03-15 + ÖNORM B 1990-1:2013-01-01"
    };
    s.name = format!("IPE 300 · {code} · synthetischer Brandfall");
    s.revision = "E1".into();
    s.teilung = 1;
    s.teile.push(Körper {
        id: "BR-01".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.15,
        h: 0.3,
        stahlprofil: Some(Profil::ipe300()),
        material: "S355JR · Test".into(),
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
    s.annahmen="Synthetisch. G einschließlich Eigengewicht, Q als Wind, Ad-F als zusätzliche mechanische Brandwirkung, Ad-A als fremdes Ereignis.".into();
    for (name, q) in [("G", 10.), ("Q-W", 4.), ("Ad-F", 0.1), ("Ad-A", 20.)] {
        s.lasten.push(Last {
            id: "BR-01".into(),
            fall: name.into(),
            v: [0., 0., -q],
            manuelles_gewicht: name == "G",
            ..Default::default()
        });
    }
    let ad = |name: &str| Aktion {
        art: Art::Ad,
        kategorie: name.into(),
        quelle: PROBE.into(),
        unfall: Some(true),
        ..Default::default()
    };
    s.norm = Some(Ansatz {
        country: code.into(),
        region: region.into(),
        basis: basis.into(),
        generation: 1,
        geltung: PROBE.into(),
        probe: true,
        aktionen: BTreeMap::from([
            (
                "G".into(),
                Aktion {
                    art: Art::G,
                    kategorie: "ständig".into(),
                    quelle: PROBE.into(),
                    gamma: [1., 1.35],
                    ..Default::default()
                },
            ),
            (
                "Q-W".into(),
                Aktion {
                    art: Art::Q,
                    kategorie: "Wind · Probe".into(),
                    quelle: PROBE.into(),
                    gamma: [0., 1.5],
                    psi: Some([0.6, 0.5, 0.]),
                    alpha: 1.,
                    ..Default::default()
                },
            ),
            ("Ad-F".into(), ad("Brand")),
            ("Ad-A".into(), ad("Anprall")),
        ]),
        ..Default::default()
    });
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    let mut v = Eingabe::default();
    v.land_setzen(code);
    if !de {
        v.gamma_mech = 1.;
        v.gamma_therm = 1.;
        v.theta4_c = 350.;
        v.parameter_beleg = PROBE.into();
        v.begleit_beleg = PROBE.into();
    }
    v.region = region.into();
    v.geltung = PROBE.into();
    v.national = true;
    v.stahl = "S355JR".into();
    v.klasse = 355;
    v.fy_mpa = 355.;
    v.bis_mm = 40.;
    v.materialbeleg = PROBE.into();
    v.kaltbeleg = PROBE.into();
    v.grenzen = true;
    v.szenarien.push(Szenario {
        kombination: Kombination {
            ad: "Ad-F".into(),
            beleg: PROBE.into(),
            brand: true,
            haeufig: Some(true),
            wind_fuehrt: de.then_some(true),
            windkennung: if de { "Q-W".into() } else { String::new() },
            ..Default::default()
        },
        waerme: Waerme {
            dauer_min: 30,
            abschattung: true,
            beleg: PROBE.into(),
            innenbrand: true,
            temperaturmodell: true,
            ..Default::default()
        },
        lagerung: Lagerung {
            kippen: Haltung::Gabel,
            laenge_lt_m: 6.,
            k: 1.,
            kw: 1.,
            c1: 1.127,
            c2: 0.454,
            beleg:
                "Synthetischer Einfeldträger mit Gabelauflagern und Gleichlast im Schubmittelpunkt."
                    .into(),
            ..Default::default()
        },
        ..Default::default()
    });
    v.bestaetigt = v.schluessel(&s.bestaetigt, "BR-01");
    stand.stahlbrand.insert("BR-01".into(), v);
    let kalt = crate::stahlbau::tests::einfeld_s355(code, region, &s.bestaetigt, "BR-01");
    stand.stahlbau.insert("BR-01".into(), kalt);
    (p, stand)
}

#[test]
fn brandkombination_und_zeitverlauf_de_at() {
    for code in ["DE", "AT"] {
        let (p, stand) = beispiel(code);
        let s = &stand.system;
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let v = &stand.stahlbrand["BR-01"];
        let auswerten = |v: &Eingabe| rechnen(v, &s.teile[0], &s.bestaetigt, s, Some((&m, &l)));
        let e = auswerten(v).unwrap();
        let z = &e.ereignisse[0];
        let f = z
            .faelle
            .iter()
            .find(|f| f.schnitt.leitet.as_deref() == Some("Q-W"))
            .unwrap();
        assert!(z
            .faelle
            .iter()
            .all(|f| f.schnitt.faktoren.get("Ad-F") == Some(&1.)
                && !f.schnitt.faktoren.contains_key("Ad-A")));
        // q = 10 + 0,1 + 4 × 0,5. Feldmitte qL²/8, Auflager qL/2.
        nah(f.schnitt.max_abs[4], 54.45, 1e-6);
        nah(f.schnitt.max_abs[2], 36.3, 1e-6);
        nah(f.schnitt.orte_m[4], 3., 1e-6);
        nah(f.mcr_knm.unwrap(), 101.490225, 1e-5);
        assert_eq!(f.klasse, 1);
        assert!(f.anfang.unwrap().grenze.ausnutzung < 1.);
        assert!(f.ende.unwrap().grenze.ausnutzung > 1.);
        let first = f.erste_grenze.unwrap();
        // Aus M_b,Rd = 54,45 kNm rückwärts aufgelöst ergibt sich
        // k_E = 0,75675365 und damit θ = 343,246 °C bei k_y = 1.
        nah(f.anfang.unwrap().m_b_rd_knm.unwrap(), 67.1904695, 1e-5);
        assert!(first.zeit_s.abs_diff(414) <= 1);
        assert!((343.24..344.5).contains(&first.stahl_c));
        nah(z.temperatur.faktor_m_inv, 215.574114, 1e-5);
        // Vergleich aus unabhängiger Runge-Kutta-Integration mit 0,05 s.
        nah(z.temperatur.minuten[30].gas_c, 841.7958797, 1e-5);
        nah(z.temperatur.minuten[10].stahl_c, 491.668728, 0.5);
        nah(z.temperatur.minuten[30].stahl_c, 814.769981, 0.5);
        let export = ausgabe(&stand.stahlbrand, s, &s.bestaetigt, &m, &l);
        assert_eq!(export["designApproved"], false);
        assert_eq!(export["coverage"]["blockedCount"], 0);
        let kalt = crate::stahlbau::ausgabe(&stand.stahlbau, s, &s.bestaetigt, &m, &l);
        assert_eq!(
            kalt["coverage"]["blockedCount"], 0,
            "{}",
            kalt["members"][0]["blocked"]
        );
        assert!(kalt["members"][0]["result"]["tragfaehigkeit"]
            .as_array()
            .is_some_and(|a| !a.is_empty()));
        assert_eq!(
            ausgabe(&Liste::new(), s, &s.bestaetigt, &m, &l)["coverage"]["blockedCount"],
            1
        );
        assert_eq!(
            stand,
            serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap()
        );
        if let Some(dir) = std::env::var_os("STRUCT_STAHLBRAND_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Stahlbrand-{code}.json"));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
        }
        let mut a = v.clone();
        a.szenarien[0].waerme.dauer_min = 60;
        assert!(auswerten(&a).is_err());
        a.szenarien[0].kombination.brand = false;
        a.bestaetigt = a.schluessel(&s.bestaetigt, "BR-01");
        assert!(auswerten(&a).is_err());
        a.szenarien[0].kombination.brand = true;
        a.szenarien[0].kombination.ad = "Q-W".into();
        a.bestaetigt = a.schluessel(&s.bestaetigt, "BR-01");
        assert!(auswerten(&a).is_err());
        if code == "AT" {
            a.parameter_beleg.clear();
            assert!(a.modell(s, &s.teile[0]).is_err());
        }
    }
}
#[test]
fn passiver_schutz_bereich_und_stoffwerte() {
    let (_, stand) = beispiel("DE");
    let s = &stand.system;
    let v = &stand.stahlbrand["BR-01"];
    let q = v.modell(s, &s.teile[0]).unwrap().q;
    let mut w = v.szenarien[0].waerme.clone();
    w.abschattung = false;
    w.schutz = Schutz {
        aufbau: Bekleidung::Kasten,
        stoff: Stoff::GipsAA1,
        dicke_mm: 20.,
        lambda_w_mk: 0.2,
        c_j_kgk: 1700.,
        rho_kg_m3: 945.,
        dicke_zulaessig_mm: [15., 25.],
        faktor_zulaessig_m_inv: [50., 300.],
        stahl_bis_c: 700.,
        dauer_bis_min: 60,
        beleg: PROBE.into(),
        geprueft: true,
    };
    let t = w.rechnen(&q, true).unwrap();
    nah(t.faktor_m_inv, 167.2488894, 1e-5);
    nah(t.minuten[30].stahl_c, 254.32673, 0.5);
    assert!(t.erste_ueberschreitung_s.is_none());
    assert!(w.rechnen(&q, false).is_err());
    w.schutz.stahl_bis_c = 200.;
    let t = w.rechnen(&q, true).unwrap();
    assert!(t.erste_ueberschreitung_s.unwrap() < 1800);
    assert!(t.minuten.iter().all(|p| p.stahl_c <= 200.));
    assert_eq!(
        t.minuten.last().unwrap().zeit_s + 1,
        t.erste_ueberschreitung_s.unwrap()
    );
    w.schutz.dicke_mm = 10.;
    assert!(w.rechnen(&q, true).is_err());
    let k = Werkstoff::bei(550.);
    nah(k.k_e, 0.455, 1e-10);
    nah(k.k_y, 0.625, 1e-10);
    nah(Werkstoff::bei(735.).c_j_kgk, 5000., 1e-9);
    nah(Werkstoff::bei(20.).verlaengerung_mm_m, 0., 1e-9);
}
#[test]
fn manuelle_interaktion_heb_und_klasse_vier() {
    let (_, mut stand) = beispiel("DE");
    let s = &mut stand.system;
    let v = stand.stahlbrand.get_mut("BR-01").unwrap();
    let z = &mut v.szenarien[0];
    z.kombination.manuell = true;
    z.kombination.handbeleg = PROBE.into();
    z.kombination.schnitte = vec![Handwert {
        fall: "Spalte".into(),
        station_m: 3.,
        werte: [-200., 10., 20., 0.1, 12., 3.],
    }];
    z.lagerung.knicklaenge_m = [3.; 2];
    z.lagerung.beta = [1.3; 3];
    z.lagerung.kippen = Haltung::Extern;
    z.lagerung.mcr_knm = 220.;
    let rechnen_mit = |v: &mut Eingabe, s: &System| {
        v.bestaetigt = v.schluessel(&s.bestaetigt, "BR-01");
        rechnen(v, &s.teile[0], &s.bestaetigt, s, None)
    };
    assert!(rechnen_mit(v, s).is_err());
    v.szenarien[0].waerme.maximum_belegt = PROBE.into();
    let e = rechnen_mit(v, s).unwrap();
    let f = &e.ereignisse[0].faelle[0];
    assert_eq!(f.klasse, 4);
    assert!(f.erste_grenze.unwrap().stahl_c >= 350.);
    assert!(f.ende.is_none());
    let stab = &mut s.teile[0];
    stab.stahlprofil = Some(Profil::heb200());
    stab.b = 0.2;
    stab.h = 0.2;
    let e = rechnen_mit(v, s).unwrap();
    let f = &e.ereignisse[0].faelle[0];
    assert_eq!(f.klasse, 1);
    let ncr = f.ncr_kn.unwrap();
    nah(ncr[0], 13118., 12.);
    nah(ncr[1], 4613., 8.);
    let a = f.anfang.unwrap();
    assert!(a.chi[1] < a.chi[0] && a.chi[2] < 1.);
    assert!(a.interaktion[0] > 0. && a.interaktion[1] > 0.);
    assert!(f.offen.iter().any(|o| o.contains("Torsion")));
}
