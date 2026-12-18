use super::*;
pub(super) fn grundriss(
    v: &Eingabe,
    b: &Basis,
    model: &Modell,
    m: &Netz,
    stop: &AtomicBool,
) -> R<Value> {
    let mut rows = vec![];
    let mut ok = true;
    for (j, e) in model.ebenen.iter().enumerate() {
        let kg = &e.deckenknoten;
        let mt = kg.iter().map(|&i| model.masse[i]).sum::<f64>();
        let mitte: [f64; 2] = std::array::from_fn(|d| {
            kg.iter()
                .map(|&i| model.masse[i] * m.punkte[i][d])
                .sum::<f64>()
                / mt
        });
        let rel = |i: usize| [m.punkte[i][0] - mitte[0], m.punkte[i][1] - mitte[1]];
        let pol = kg
            .iter()
            .map(|&i| {
                let [x, y] = rel(i);
                model.masse[i] * (x * x + y * y)
            })
            .sum::<f64>();
        if pol <= 1e-10 * mt {
            return Err("Polare Massenverteilung der Ebene fehlt".into());
        }
        let mut loads = vec![vec![0.; 3 * m.punkte.len()]; 3];
        for &i in kg {
            let [x, y] = rel(i);
            let w = model.masse[i];
            loads[0][3 * i] = w / mt;
            loads[1][3 * i + 1] = w / mt;
            loads[2][3 * i] = -w * y / pol;
            loads[2][3 * i + 1] = w * x / pol;
        }
        let sol = modal::statik(m, &loads, stop)?;
        let c: [[f64; 3]; 3] = std::array::from_fn(|a| {
            std::array::from_fn(|d| {
                kg.iter()
                    .map(|&i| {
                        (0..2)
                            .map(|k| loads[a][3 * i + k] * sol[d].u[i][k] / 1000.)
                            .sum::<f64>()
                    })
                    .sum::<f64>()
            })
        });
        if !pos(c[2][2])
            || (0..3).any(|i| {
                (0..3)
                    .any(|j| (c[i][j] - c[j][i]).abs() > 1e-7 * (c[i][i] * c[j][j]).sqrt() + 1e-12)
            })
        {
            return Err("Torsionsnachgiebigkeit oder Reziprozität ungültig".into());
        }
        let ls = (pol / mt).sqrt();
        let form = &b.ebenen[j];
        let schlank = form.lx.max(form.ly) / form.lx.min(form.ly);
        let mut test = vec![];
        let mut lokal = schlank <= 4.;
        for d in 0..2 {
            let ex = c[2][d] / c[2][2];
            let r2 = c[d][d] / c[2][2] - ex * ex;
            if !pos(r2) {
                return Err("Drehsteifigkeit nicht auswertbar".into());
            }
            let r = r2.sqrt();
            let k = ex.abs() <= 0.3 * r && r >= ls;
            lokal &= k;
            test.push(json!({"excitation":(["X","Y"])[d],"transverseOffsetM":ex.abs(),"torsionRadiusM":r,"limitM":0.3*r,"within":k}));
        }
        let gleich = (mt - e.masse_t).abs() < 1e-6 * e.masse_t;
        ok &= lokal && gleich;
        rows.push(json!({"name":form.name,"slenderness":schlank,"floorMassT":mt,"allMassAtFloor":gleich,"centreXY":mitte,"massRadiusM":ls,"flexibility":c,"directions":test,"numericCriteria":lokal,"massRatioToLower":if j>0{Some(e.masse_t/model.ebenen[j-1].masse_t)}else{None}}));
    }
    let annahme = [v.scheibe, v.symmetrie, v.kompakt, v.stetig]
        .into_iter()
        .all(|x| x == Some(true));
    Ok(
        json!({"levels":rows,"numericAndDeclaredCriteria":ok&&annahme,"open":"Einheitslastmethode nur bei steifen Decken, maßgebenden Hauptachsen und konzentrierten Geschossmassen. Rücksprünge, Festigkeits- und Steifigkeitssprünge sowie Systemkontinuität projektspezifisch prüfen."}),
    )
}
pub(super) fn duktil(v: &Eingabe, b: &Basis, mo: &modal::Moden) -> Value {
    let mut richtungen = vec![];
    let mut offen = false;
    let mut verletzt = v.qh > v.qmax;
    if v.beton() {
        for d in 0..2 {
            let t = mo.formen[b.bezugsform[d] - 1].periode_s;
            let q = v.q0[d];
            let min = 1. + 2. * (q - 1.) * (v.tc / t).max(1.);
            let vorhanden = v.kapazitaet[d];
            offen |= vorhanden.is_none();
            verletzt |= vorhanden.is_some_and(|x| x < min);
            richtungen.push(json!({"axis":(["X","Y"])[d],"referenceMode":b.bezugsform[d],"T1":t,"q0":q,"muPhiRequired":min,"available":vorhanden,"exceeded":vorhanden.map(|x|x<min)}))
        }
    } else {
        offen = true
    }
    json!({"class":v.klasse,"q":v.qh,"permittedQ":v.qmax,"exceeded":verletzt,"capacityOpen":offen,"directions":richtungen,"scope":"Lokale Krümmungsanforderung an dissipative Stahlbetonbereiche für DCM/DCH. Grundperioden und q₀ bestätigen. Kapazitätsbemessung, Bewehrungsklasse, Umschnürung und Sonderfaktoren gesondert."})
}
