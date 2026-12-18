//! Einzelprüfungen in derselben ULS-STR-Kombination.
use super::*;
use schnitt::{bereich, ebene, punkt, sprungfrei, Netto, Rand};
use verstaerkung::Zone;

pub(super) fn kv(k: &Kerbe, b: &Basis) -> f64 {
    let h = b.h;
    let a = k.hef_mm / h;
    if k.gegenseite {
        if k.na62 {
            (1. - (1. - a) * k.x_mm / k.hef_mm) / a
        } else {
            1.
        }
    } else {
        let kn = if b.bsh { 6.5 } else { 5. };
        let nenner =
            h.sqrt() * ((a * (1. - a)).sqrt() + 0.8 * k.x_mm / h * (1. / a - a * a).sqrt());
        (kn * (1. + 1.1 * k.i.powf(1.5) / h.sqrt()) / nenner).min(1.)
    }
}
/// Die deutschen Gleichungen NA.64 bis NA.68 verwenden den Betrag der
/// gleichzeitig am selben Rand wirkenden Kräfte, nicht deren Hüllkurve.
pub(super) fn durchbruch(
    m: geometrie::Masse,
    h: f64,
    rund: bool,
    reduziert: bool,
    v: f64,
    my: f64,
) -> [f64; 5] {
    let hr = m.oben.min(m.unten) + if rund { 0.15 * m.hd } else { 0. };
    let lk = if rund {
        0.353 * m.hd + 0.5 * h
    } else {
        0.5 * (m.hd + h)
    };
    let kt = (450. / h).sqrt().min(1.);
    let r = m.hd / h * if rund && reduziert { 0.7 } else { 1. };
    [
        v.abs() * r / 4. * (3. - r * r),
        0.008 * my.abs() * 1000. / hr,
        hr,
        lk,
        kt,
    ]
}
fn bohrungen(
    d: &mut Detail,
    b: &Basis,
    f: &Last,
    seg: &[Segment],
    vs: &Verstaerkung,
    orte: &[f64],
) -> R<()> {
    if vs.innen() {
        let q = Netto::rechteck(vs.restbreite(b), b.h, 0.);
        for x in orte {
            bereich(
                d,
                b,
                f,
                seg,
                [x - 0.5 * vs.loch_mm, x + 0.5 * vs.loch_mm],
                q,
                Rand::Bohrung,
            )?
        }
    }
    Ok(())
}
fn ende(k: &Kerbe, i: usize, b: &Basis, f: &Last, seg: &[Segment], ft90: Option<f64>) -> R<Detail> {
    let p = k.lager(b, i)?;
    let richtung = if i == 0 { 1. } else { -1. };
    let start = if i == 0 { 0. } else { b.l };
    let ecke = k.ecke(p, i);
    let ende = k.ende(b, p, i);
    let unten = p.von_unten != k.gegenseite;
    let tief = b.h - k.hef_mm;
    let alpha = k.hef_mm / b.h;
    let kv = kv(k, b);
    let q = Netto::rechteck(b.b, k.hef_mm, if unten { 0.5 * tief } else { -0.5 * tief });
    let gerader_teil = [start.min(ecke), start.max(ecke)];
    let mut d = Detail::neu(
        format!("Ausklinkung {}", um(i == 0, "A", "B")),
        [start.min(ende), start.max(ende)],
        json!({"kontakt":p.name,"x_lager_mm":p.x_mm,"x_ecke_mm":ecke,"x_voutenende_mm":ende,"lage":um(unten,"unten","oben"),
        "alpha":alpha,"kv":kv,"kn":if b.bsh{6.5}else{5.},"winkel_grad":if k.i>0.{(1./k.i).atan().to_degrees()}else{90.},
        "netto":q,"lagerkraft_kN":f.lager_kn.get(&p.name),"querdruck_eta_brutto":f.lager_eta.get(&p.name)}),
    );
    let regel = if k.gegenseite {
        um(k.na62, "DIN-NA (NA.62)", "EC5 (6.61)")
    } else {
        "EC5 (6.62–63)"
    };
    bereich(
        &mut d,
        b,
        f,
        seg,
        gerader_teil,
        q,
        Rand::Kerbe {
            unten,
            kerb: k.kerbfaktor,
            kv,
        },
    )?;
    if k.i > 0. {
        let voute = [ecke.min(ende), ecke.max(ende)];
        let rand = Rand::Voute {
            unten,
            kerb: k.kerbfaktor,
            kv,
            i: k.i,
            ft90: ft90.ok_or("Querzugfestigkeit der Voute fehlt.")?,
        };
        for z in [0., q.z_mm] {
            bereich(&mut d, b, f, seg, voute, Netto { z_mm: z, ..q }, rand)?;
        }
    }
    let vs = &k.verstaerkung;
    let mut punkte = punkt(seg, p.x_mm)?;
    punkte.extend(punkt(seg, ecke)?);
    // Auf dem reduzierten Abschnitt ist die Querkraft elementweise linear.
    for s in seg {
        for u in [0., 1.] {
            let x = s.ort(u) * 1000.;
            if x > gerader_teil[0] + TOL && x < gerader_teil[1] - TOL {
                punkte.push(schnitt::ort(s, u));
            }
        }
    }
    let pos = punkte
        .iter()
        .max_by(|a, b| a.werte[2].abs().total_cmp(&b.werte[2].abs()))
        .ok_or("Schubschnitt fehlt.")?;
    let v = pos.werte[2].abs();
    let tau = 1500. * v / (b.b * k.hef_mm);
    d.pruefe(
        "Ausklinkung ohne Traganteil der Verstärkung",
        &format!("EC5 (6.60) · {regel}"),
        "N/mm²",
        tau,
        kv * f.fv,
        pos,
        json!({"Vz_kN":v,"kv":kv,"hef_mm":k.hef_mm,"b_mm":b.b,"fv_d":f.fv}),
    )?;
    if vs.aktiv() {
        if b.de() {
            let zug = 1.3 * v * (3. * (1. - alpha).powi(2) - 2. * (1. - alpha).powi(3));
            d.geometrie["querzug"] =
                json!({"regel":"NA.77","V_d_kN":v,"Ft90_d_kN":zug,"schnitt":pos});
            vs.nachweisen(b, Zone::Kerbe { tiefe: tief }, zug, pos, &mut d)?;
            bohrungen(&mut d, b, f, seg, vs, &[ecke + richtung * vs.a1c_mm])?;
        } else {
            let ansatz = k
                .projekt
                .as_ref()
                .ok_or("Projektmodell für die Verstärkung fehlt.")?;
            d.pruefe(
                "Querzugverstärkung",
                "AT · projektspezifischer Kraftansatz",
                "kN",
                ansatz.cv * v,
                ansatz.rd_kn,
                pos,
                json!({"cV":ansatz.cv,"V_d_kN":v}),
            )?;
        }
    }
    Ok(d)
}

fn loch(
    v: &Stab,
    h: &Loch,
    i: usize,
    b: &Basis,
    f: &Last,
    seg: &[Segment],
    ft90: Option<f64>,
) -> R<Detail> {
    let m = h.masse(b, v, i);
    let q = Netto::oeffnung(b, m)?;
    let [l, r] = m.rand;
    let rund = h.form == Form::Rund;
    let vs = &h.verstaerkung;
    let mut d = Detail::neu(
        format!("Öffnung {}", i + 1),
        m.rand,
        json!({"form":h.form,"masse_mm":m,"netto_mitte":q,"randkraefte":[]}),
    );
    sprungfrei(seg, l, r)?;
    if h.k_tau == 0. {
        d.offen("Örtliche Spitzen, Gurtbiegung und Schubumlagerung sind mit dem Nettoquerschnitt allein nicht nachgewiesen. Belegte Faktoren ergänzen.");
        if !rund && vs.innen() && b.de() {
            d.offen("NA.6.8.4 (NA.4) · Erhöhte Schubspannungen an den inneren Durchbruchsecken nachweisen.")
        }
    }
    bereich(
        &mut d,
        b,
        f,
        seg,
        [l, r],
        q,
        Rand::Loch {
            sigma: h.k_sigma.max(1.),
            tau: h.k_tau.max(1.),
        },
    )?;
    if b.de() && m.d <= 50. {
        d.offen("NA.6.7 (NA.3) · Lichtes Maß bis 50 mm. Nettoquerschnitt ausgewertet, besondere Querzug- und Abstandsregeln der Kleinöffnung separat klären.");
        return Ok(d);
    }
    let mut zeilen = Vec::new();
    for (name, x) in [("links", l), ("rechts", r)] {
        for o in punkt(seg, x)? {
            ebene(&mut d, &o);
            let vz = o.werte[2];
            let my = o.werte[4];
            if b.de() {
                let [fv, fm, hr, lt, kt] = durchbruch(m, b.h, rund, h.rund_reduktion, vz, my);
                let ft = fv + fm;
                let daten = json!({"seite":name,"schnitt":o,"regel":"NA.64–68","F_V_kN":fv,"F_M_kN":fm,
                    "Ft90_d_kN":ft,"hr_mm":hr,"lt90_mm":lt,"kt90":kt,"zusatzbereich_NA11":fm>fv});
                zeilen.push(daten.clone());
                if vs.aktiv() {
                    // Durchgehende, symmetrische Verstärkung auf beiden Seiten
                    // ober- und unterhalb, auch für den Zusatzbereich nach NA.11.
                    vs.nachweisen(b, m.zone(rund), ft, &o, &mut d)?;
                } else {
                    let rd = 0.5 * lt * b.b * kt * ft90.ok_or("Querzugfestigkeit fehlt.")? * 0.001;
                    d.pruefe(
                        &format!("Querzug {name}"),
                        "NA.63–68",
                        "kN",
                        ft,
                        rd,
                        &o,
                        daten,
                    )?;
                }
            } else {
                let p = h.projekt.as_ref().ok_or("Österreichisches Modell fehlt.")?;
                let fv = p.cv * vz.abs();
                let fm = p.cm_pro_m * my.abs();
                let daten =
                    json!({"seite":name,"schnitt":o,"F_V_kN":fv,"F_M_kN":fm,"Ft90_d_kN":fv+fm});
                zeilen.push(daten.clone());
                d.pruefe(
                    &format!("Querzug {name}"),
                    "AT · belegtes Detailmodell cV |V| + cM |M|",
                    "kN",
                    fv + fm,
                    p.rd_kn,
                    &o,
                    daten,
                )?;
            }
        }
    }
    d.geometrie["randkraefte"] = Value::Array(zeilen);
    bohrungen(&mut d, b, f, seg, vs, &[l - vs.a1c_mm, r + vs.a1c_mm])?;
    Ok(d)
}

fn quer(q: &Quer, i: usize, b: &Basis, f: &Last, seg: &[Segment]) -> R<Detail> {
    let x = q.station_m * 1000.;
    let beide = punkt(seg, x)?;
    let [links, rechts] = beide.as_slice() else {
        return Err(format!(
            "Queranschluss {} · An der Station ist ein innerer FEM-Knoten erforderlich.",
            i + 1
        ));
    };
    let fz = links.werte[2] - rechts.werte[2];
    let kraft = fz * if q.nach_oben { 1. } else { -1. };
    if kraft < -1e-6 {
        return Err(format!("Queranschluss {} · Vorzeichen der Anschlusskraft wechselt oder belasteter Rand falsch.",i+1));
    }
    let alpha = q.he_mm / b.h;
    let mut d = Detail::neu(
        format!("Queranschluss {}", i + 1),
        q.bereich(),
        json!({"links":links,"rechts":rechts,"Fz_Sprung_kN":fz,"alpha":alpha}),
    );
    ebene(&mut d, links);
    ebene(&mut d, rechts);
    if [0, 1, 3, 4, 5]
        .iter()
        .any(|&i| (links.werte[i] - rechts.werte[i]).abs() > 1e-6)
    {
        d.offen("Weitere Anschlusskräfte oder Knotenmomente vorhanden. Getrennte Lasteinleitung und Interaktion belegen.");
    }
    let vs = &q.verstaerkung;
    if b.de() {
        let ft = (1. - 3. * alpha.powi(2) + 2. * alpha.powi(3)) * kraft.max(0.);
        d.geometrie["querzug"] = json!({"regel":"NA.69","Ft90_d_kN":ft});
        vs.nachweisen(b, Zone::Quer { he: q.he_mm }, ft, links, &mut d)?;
        let a = q.breite_mm * 0.5 + vs.a1c_mm;
        bohrungen(&mut d, b, f, seg, vs, &[x - a, x + a])?;
    } else {
        let p = q.projekt.as_ref().ok_or("Projektmodell fehlt.")?;
        d.pruefe(
            "Querzugverstärkung",
            "AT · belegter Anteil der Anschlusskraft",
            "kN",
            p.cv * kraft.max(0.),
            p.rd_kn,
            links,
            json!({"cV":p.cv,"Fz_Sprung_kN":fz}),
        )?;
    }
    Ok(d)
}
pub(super) fn bemessen(v: &Stab, b: &Basis, last: Last, seg: &[Segment]) -> R<Kombination> {
    let ft90 = (v.ft90_k > 0.).then_some(v.ft90_k * last.kmod / b.gamma);
    let mut details = Vec::new();
    for (i, k) in v.enden.iter().enumerate() {
        if let Some(k) = k {
            details.push(ende(k, i, b, &last, seg, ft90)?);
        }
    }
    for (i, h) in v.oeffnungen.iter().enumerate() {
        details.push(
            loch(v, h, i, b, &last, seg, ft90).map_err(|e| format!("Öffnung {} · {e}", i + 1))?,
        );
    }
    for (i, q) in v.quer.iter().enumerate() {
        details.push(quer(q, i, b, &last, seg)?);
    }
    Ok(Kombination {
        last,
        ft90_d: ft90,
        details,
    })
}
