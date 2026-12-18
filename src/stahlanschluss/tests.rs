use super::{
    naht::Linie,
    schrauben::{Kategorie, Klasse, Reibung},
    stummel::{Ansatz, Stummel},
    *,
};
use crate::{
    entwurf::{self, Stand},
    fem,
    norm::{Aktion, Ansatz as Norm, Art as Lastart},
    plan::Plan,
    system::{Lager, Last},
};

const TEST:&str="Synthetische Prüfwerte für die Softwarekontrolle. Kein Nachweis einer nationalen Festlegung oder Projektgeltung.";
fn nah(a: f64, b: f64) {
    assert!((a - b).abs() < 1e-6, "{a} statt {b}");
}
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
    s.name = format!("Anschluss IPE 300 · {code} · Softwarevergleich");
    s.revision = "E1".into();
    s.teilung = 3;
    s.teile.push(Körper {
        id: "ST-01".into(),
        rolle: Rolle::Tragend,
        punkte: Some([[0.; 3], [6., 0., 0.]]),
        versatz: Some([0.; 3]),
        gelenke: Some([false; 2]),
        b: 0.15,
        h: 0.3,
        stahlprofil: Some(crate::stahlbau::Profil::ipe300()),
        material: "S355JR · Probe".into(),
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
    s.annahmen = "Synthetische Gleichlast 10 kN/m einschließlich Eigengewicht.".into();
    s.lasten.push(Last {
        id: "ST-01".into(),
        fall: "G".into(),
        v: [0., 0., -10.],
        manuelles_gewicht: true,
        ..Default::default()
    });
    s.norm = Some(Norm {
        country: code.into(),
        region: region.into(),
        basis: basis.into(),
        generation: 1,
        geltung: TEST.into(),
        probe: true,
        aktionen: BTreeMap::from([(
            "G".into(),
            Aktion {
                art: Lastart::G,
                kategorie: "ständig".into(),
                quelle: TEST.into(),
                gamma: [1., 1.35],
                ..Default::default()
            },
        )]),
        ..Default::default()
    });
    s.pruefer = "Softwaretest".into();
    s.bestaetigt = s.stand(&p);
    let stahl = Stahl {
        sorte: "S355JR".into(),
        nenn: 355,
        fy_mpa: 355.,
        fu_mpa: 510.,
        bis_mm: 40.,
        quelle: TEST.into(),
    };
    let blech = |t_mm: f64| Blech {
        b_mm: 300.,
        h_mm: 430.,
        t_mm,
        versatz_mm: [0.; 2],
        stahl: stahl.clone(),
    };
    let mut b = Basis::default();
    b.setzen(if de { DE10 } else { AT15 });
    b.region = region.into();
    b.geltung = TEST.into();
    b.bestaetigt = true;
    if !de {
        b.gamma0 = 1.;
        b.gamma2 = 1.25;
        b.gamma_netto = 1.25;
        b.gamma3_ser = 1.1;
        b.gamma3 = 1.25;
        b.quelle = TEST.into();
    }
    let mut v = Eingabe {
        bauteil: "ST-01".into(),
        art: Art::Stirnplatte,
        basis: b,
        stahl: stahl.clone(),
        bleche: [blech(12.), blech(16.)],
        lastpfad: TEST.into(),
        anschlusswirkung: TEST.into(),
        grenzen: true,
        schrauben: Schraubendaten {
            kategorie: Kategorie::B,
            vorgespannt: true,
            klasse: Klasse::K88,
            d_mm: 20.,
            d0_mm: 22.,
            as_mm2: 245.,
            gewinde: true,
            kopf_mm: [30., 34.],
            mutter_mm: [30., 34.],
            montage_mm: 40.,
            anzahl: [2, 3],
            teilung_mm: [210., 155.],
            scheiben: true,
            ausfuehrung: TEST.into(),
            geprueft: true,
            reibung: Reibung::B,
            reibbeleg: TEST.into(),
            vorspannbeleg: TEST.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    let q = Profil::lesen(&s.teile[0], 355.).unwrap();
    v.naehte.vorschlag(&q, [0., 0.], 4.).unwrap();
    v.naehte.beta_w = 0.9;
    v.naehte.a_min_mm = 3.;
    v.naehte.ausfuehrung = TEST.into();
    v.naehte.bestaetigt = true;
    v.bestaetigt = v.schluessel("SA-01", &s.bestaetigt);
    stand.stahlanschluss.insert("SA-01".into(), v);
    stand.stahlbau.insert(
        "ST-01".into(),
        crate::stahlbau::tests::einfeld_s355(code, region, &s.bestaetigt, "ST-01"),
    );
    (p, stand)
}
#[test]
fn stirnplatte_mit_fem_scherung_und_gleiten_de_at() {
    for land in ["DE", "AT"] {
        let (p, stand) = beispiel(land);
        let s = &stand.system;
        let m = s.netz(&p).unwrap();
        let l = fem::rechnen(&m, false).unwrap();
        let v = &stand.stahlanschluss["SA-01"];
        let auswerten =
            |v: &Eingabe| rechnen("SA-01", v, &s.teile[0], s, &s.bestaetigt, Some((&m, &l)));
        let r = auswerten(v).unwrap();
        let f = r
            .faelle
            .iter()
            .max_by(|a, b| {
                a.satz.am_schnitt[2]
                    .abs()
                    .total_cmp(&b.satz.am_schnitt[2].abs())
            })
            .unwrap();
        // Gleichlast mit γG = 1,35. Die Auflagerkraft hat je Ende 40,5 kN.
        nah(f.satz.am_ursprung.kraft_kn[1], -40.5);
        let a = f.schrauben.as_ref().unwrap();
        nah(a.punkte[0].abscherung_kn, 6.75);
        nah(a.beta_lf, 0.9975);
        nah(a.fv_rd_kn, 0.9975 * 0.6 * 800. * 245. / 1250.);
        nah(f.naht.as_ref().unwrap().last.moment_knm[0], -0.486);
        let g = r.faelle.iter().find(|f| f.satz.gzg).unwrap();
        let k = &g.schrauben.as_ref().unwrap().punkte[0];
        nah(k.abscherung_kn, 5.);
        nah(k.gleitwiderstand_kn.unwrap(), 0.4 * 137.2 / 1.1);
        assert!(g.naht.is_none());
        let json = ausgabe(&stand.stahlanschluss, s, &s.bestaetigt, &m, &l);
        assert_eq!(json["designApproved"], false);
        assert_eq!(json["coverage"]["blockedCount"], 0);
        assert_eq!(json["joints"][0]["memberId"], "ST-01");
        assert_eq!(json["joints"][0]["jointId"], "SA-01");
        let bericht = crate::arbeit::erneut(&p, &stand).unwrap();
        assert_eq!(bericht["steelDesign"]["coverage"]["blockedCount"], 0);
        assert_eq!(bericht["steelConnections"], json);
        assert_eq!(
            stand,
            serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap()
        );
        if let Some(dir) = std::env::var_os("STRUCT_STAHLANSCHLUSS_ORDNER") {
            let o = std::path::Path::new(&dir);
            let dst = o.join(format!("Stahlanschluss-{land}.json"));
            assert!(o.is_absolute() && o.is_dir() && !dst.exists());
            entwurf::speichern(&dst, &p, &stand).unwrap();
            assert_eq!(entwurf::lesen(&dst, &p).unwrap(), stand);
        }
        let mut b = v.clone();
        b.ende = Ende::B;
        assert!(auswerten(&b).is_err());
        b.bestaetigt = b.schluessel("SA-01", &s.bestaetigt);
        let r = auswerten(&b).unwrap();
        let f = r
            .faelle
            .iter()
            .max_by(|a, b| {
                a.satz.am_schnitt[2]
                    .abs()
                    .total_cmp(&b.satz.am_schnitt[2].abs())
            })
            .unwrap();
        nah(f.satz.am_ursprung.kraft_kn[1], 40.5);
        b.schrauben.teilung_mm[0] = 100.;
        assert!(b.geometrie(s, &s.teile[0]).is_err());
    }
}

fn manuell(v: &mut Eingabe, s: &System, x: [f64; 6]) -> R<Ergebnis> {
    v.manuell = true;
    v.hand = vec![Handwert {
        fall: "K1".into(),
        gzg: false,
        werte: x,
        beleg: TEST.into(),
    }];
    v.bestaetigt = v.schluessel("SA-01", &s.bestaetigt);
    rechnen("SA-01", v, &s.teile[0], s, &s.bestaetigt, None)
}
#[test]
fn t_stummel_schrauben_und_reihengruppen() {
    let (_, mut stand) = beispiel("DE");
    let s = &stand.system;
    let v = stand.stahlanschluss.get_mut("SA-01").unwrap();
    v.art = Art::Schrauben;
    for b in &mut v.bleche {
        b.b_mm = 240.;
        b.h_mm = 300.;
        b.t_mm = 12.;
    }
    v.schrauben.kategorie = Kategorie::C;
    v.schrauben.teilung_mm = [160., 100.];
    v.schrauben.zugfaktor = 1.25;
    v.schrauben.dehnlaenge_mm = 50.;
    v.schrauben.zugbeleg = TEST.into();
    v.schrauben.stummel = std::array::from_fn(|_| Stummel {
        ansatz: Ansatz::Flansch,
        m_mm: 60.,
        e_min_mm: 40.,
        beleg: TEST.into(),
        ..Default::default()
    });
    let last = [120., 6., -12., 0.4, 1.5, 0.8];
    let r = manuell(v, s, last).unwrap();
    let f = r.faelle[0].schrauben.as_ref().unwrap();
    assert_eq!(f.stummel.len(), 12);
    let z = f.stummel.iter().find(|x| x.von == 2 && x.bis == 2).unwrap();
    nah(z.leff_mm[0], 290.);
    nah(z.ft1_kn, 247.08);
    nah(z.ft3_kn, 282.24);
    let mut summe = [0.; 6];
    for p in &f.punkte {
        let [u, w, n] = p.kraft_kn;
        let [x, y] = p.ort_mm;
        for (i, q) in [u, w, n, y * n, -x * n, x * w - y * u]
            .into_iter()
            .enumerate()
        {
            summe[i] += q;
        }
        nah(
            p.gleitwiderstand_kn.unwrap(),
            0.4 * (137.2 - 0.8 * p.zug_kn) / 1.25,
        );
    }
    for (x, y) in summe.into_iter().zip([6., -12., 120., 1500., 800., 400.]) {
        nah(x, y);
    }
    v.schrauben.zugfaktor = 1.;
    assert!(manuell(v, s, last).is_err());
}
#[test]
fn zwei_kehlnaehte_und_exzentrizitaet() {
    let (_, mut stand) = beispiel("DE");
    let s = &stand.system;
    let v = stand.stahlanschluss.get_mut("SA-01").unwrap();
    v.art = Art::Kehlnaehte;
    v.ebene = Ebene::XZ;
    v.naehte.linien = [-50., 50.]
        .map(|w| Linie {
            von: [-50., w],
            bis: [50., w],
            teil_mm: 7.1,
            platz_mm: 8.,
            a_mm: 4.,
            volle_enden: true,
            links: w > 0.,
        })
        .to_vec();
    let x = [40., 0., 0., 0., 0., 0.];
    let r = manuell(v, s, x).unwrap();
    nah(r.geometrie.naehte.as_ref().unwrap().flaeche_mm2, 800.);
    let p = r.faelle[0].naht.as_ref().unwrap().massgebend;
    nah(p.parallel_mpa, 50.);
    nah(p.grad_vergleich, 50. * 3_f64.sqrt() * 0.9 * 1.25 / 510.);
    v.hebel_mm[1] = 25.;
    let r = manuell(v, s, x).unwrap();
    nah(r.faelle[0].naht.as_ref().unwrap().last.moment_knm[2], -1.);
    assert!(r.ausnutzung > p.ausnutzung);
    v.naehte.linien[1] = v.naehte.linien[0].clone();
    assert!(manuell(v, s, x).is_err());
}
