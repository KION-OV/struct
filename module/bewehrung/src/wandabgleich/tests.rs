use super::*;
pub(crate) fn ergaenzen(v: &mut Eingabe) {
    let text = "Synthetische Prüfung ohne Projektgeltung";
    v.ausbau = Detail {
        beleg: format!("{text} · Modell aus STRUCT"),
        ausfuehrung: format!("{text} · B500"),
        verankerung: format!("{text} · durchlaufend"),
        umlenkung: format!("{text} · hälftiger Ersatz"),
        aussen_haupt: true,
        querbeleg: format!("{text} · horizontale äußere Lage"),
        at: (v.quelle.projekt.land == "AT").then(|| At {
            quelle: "ÖNORM B 1992-1-1:2018-01-01 · frei gewählte Annahmen für den Softwaretest"
                .into(),
            querdichte: 4.,
            grenze_buegel: 0.02,
            grenze_rand: 0.003,
            entfall: false,
        }),
        haken: None,
    };
}
pub(crate) fn haken(v: &mut Eingabe, staebe: Vec<Grundstab>, ringe: &[Vec<P>], aussen: [bool; 2]) {
    let [l, _, u, _] = netz::grenze(&ringe[0]);
    let ort = |p: P| [p[0] - l, p[1] - u];
    let ringe = ringe
        .iter()
        .map(|r| r.iter().copied().map(ort).collect())
        .collect::<Vec<Vec<P>>>();
    let achsen = staebe
        .iter()
        .map(|s| verlegung::Achse {
            lage: s.lage,
            pos: s.pos,
            d: s.d,
            a: ort(s.a),
            b: ort(s.b),
            rand: 35.,
        })
        .collect::<Vec<_>>();
    let orte = quer::anordnen(&ringe, &achsen, aussen, 4., 39.).unwrap();
    assert_eq!(orte.len(), 32);
    v.ausbau.haken = Some(Haken {
        d: 8.,
        beleg: "Synthetisch · Hakenpositionen zur Kontrolle".into(),
        orte,
    });
}
pub(crate) fn fehlplatzieren(v: &mut Eingabe) {
    let h = v.ausbau.haken.as_mut().unwrap();
    h.orte[0] = [1500., 1500.];
    h.orte[1] = h.orte[2];
    v.ausbau.verankerung = "Test <script>1</script>".into();
}
#[test]
fn fenster_vereinigen_und_loch_abziehen() {
    let ringe = vec![
        vec![[0., 0.], [3000., 0.], [3000., 3000.], [0., 3000.]],
        vec![
            [1000., 1000.],
            [2000., 1000.],
            [2000., 2000.],
            [1000., 2000.],
        ],
    ];
    let unten = [0., 3000., 0., 1000.];
    let rechts = [2000., 3000., 0., 3000.];
    assert!(nah(nicht_abgedeckt(&ringe, &[]).unwrap(), 8.));
    assert!(nah(
        nicht_abgedeckt(&ringe, &[unten, rechts, unten]).unwrap(),
        3.
    ));
    let quer = verlegung::bereiche(&ringe, 1, 1000., true);
    assert_eq!(quer, vec![[0., 1000.], [2000., 3000.]]);
    assert_eq!(
        verlegung::bereiche(&ringe, 1, 1000., false),
        vec![[0., 3000.]]
    );
    let dreieck = vec![vec![[0., 0.], [1000., 0.], [1000., 1000.]]];
    assert!(nah(
        nicht_abgedeckt(&dreieck, &[[0., 1000., 0., 500.]]).unwrap(),
        0.125
    ));
}
#[test]
fn druck_und_momente_richtig_zuordnen() {
    let l = Last {
        feld: None,
        fall: "U".into(),
        art: "ULS_STR".into(),
        element: 0,
        werte: [1., -2., 3., 4., 5., -6., 7., 8.],
    };
    assert_eq!(wandwerte(&l), [1., -2., 3., -4., -5., 6., 7., 8.]);
    let h = [1., 0., 0.];
    let v = [0., 0., 1.];
    let n = [0., -1., 0.];
    let g = netz::Geometrie {
        quelle: [v, [-1., 0., 0.], n],
        achsen: [h, v, n],
        null: [0.; 3],
        ringe: vec![],
        grenzen: [0.; 4],
        bereich: [0.; 4],
        felder: vec![],
        flaeche: 1.,
    };
    assert_eq!(
        g.drehen([1., 2., 3., 4., 5., 6., 7., 8.]),
        [2., 1., -3., 5., 4., -6., -8., 7.]
    );
}
#[test]
fn querverbindung_braucht_beide_aussenlagen() {
    let ringe = vec![vec![[0., 0.], [500., 0.], [500., 500.], [0., 500.]]];
    let h = verlegung::Achse {
        lage: 0,
        pos: 1,
        d: 12.,
        a: [40., 250.],
        b: [460., 250.],
        rand: 34.,
    };
    let v = verlegung::Achse {
        lage: 1,
        pos: 2,
        d: 12.,
        a: [250., 40.],
        b: [250., 460.],
        rand: 34.,
    };
    let mut achsen = vec![h.clone(), v];
    assert!(quer::anordnen(&ringe, &achsen, [false; 2], 4., 39.).is_err());
    achsen.push(verlegung::Achse { lage: 2, ..h });
    assert_eq!(
        quer::anordnen(&ringe, &achsen, [false; 2], 4., 39.).unwrap(),
        vec![[250., 250.]]
    );
    assert!(quer::anordnen(&ringe, &achsen, [false, true], 4., 39.).is_err());
}
