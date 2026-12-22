//! Bezug von Lager, Stahlachse, Profil, Kombination und Vorzeichen.
use super::*;
use crate::{bilanz::Rolle, stabschnitt::achsen};

#[derive(Debug, Serialize)]
pub(super) struct Bezug {
    pub id: String,
    pub run: String,
    pub land: String,
    pub region: String,
    pub probe: bool,
    pub knoten: usize,
    pub ort_m: [f64; 3],
    pub ende: &'static str,
    pub fix: [bool; 6],
    pub feder: [f64; 6],
    pub u: [f64; 3],
    pub v: [f64; 3],
    pub material: String,
    pub profil: Querschnitt,
    pub wirkungen: Vec<Wirkung>,
    pub ausgelassen: Vec<String>,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Querschnitt {
    pub form: &'static str,
    pub b: f64,
    pub h: f64,
    pub tw: f64,
    pub tf: f64,
    pub r: f64,
    pub a_mm2: f64,
    pub iy_mm4: f64,
    pub iz_mm4: f64,
    pub av_u_mm2: f64,
    pub av_v_mm2: f64,
    pub wt_mm3: f64,
}
impl From<Brandprofil> for Querschnitt {
    fn from(q: Brandprofil) -> Self {
        Self {
            form: q.form,
            b: q.b_mm,
            h: q.h_mm,
            tw: q.steg_mm,
            tf: q.gurt_mm,
            r: q.radius_mm,
            a_mm2: q.a_mm2,
            iy_mm4: q.iy_mm4,
            iz_mm4: q.iz_mm4,
            av_u_mm2: q.av_el_y_mm2,
            av_v_mm2: q.av_el_z_mm2,
            wt_mm3: q.wt_mm3,
        }
    }
}
#[derive(Debug, Clone, Serialize)]
pub(super) struct Wirkung {
    pub fall: String,
    pub leitend: Option<String>,
    pub faktoren: BTreeMap<String, f64>,
    pub reaktion: [f64; 6],
    pub oben: [f64; 6],
    pub fem_rest: f64,
}
impl Wirkung {
    pub fn unten(&self, t_mm: f64) -> [f64; 6] {
        let [n, vu, vv, mu, mv, mz] = self.oben;
        // Schnitt an UK Platte. Der Fußknoten liegt t darüber.
        [
            n,
            vu,
            vv,
            mu - t_mm * vv / 1000.,
            mv + t_mm * vu / 1000.,
            mz,
        ]
    }
}
fn gleich(x: [f64; 3], y: [f64; 3]) -> bool {
    (0..3).all(|i| (x[i] - y[i]).abs() < TOL)
}
fn anteil(a: [f64; 3], f: [f64; 6], j: usize) -> f64 {
    -(0..3).map(|k| a[k] * f[j + k]).sum::<f64>()
}
pub(super) fn uebernehmen(t: &Körper, s: &System, run: &str, m: &Netz, l: &Lauf) -> R<Bezug> {
    if run.is_empty() || run != s.bestaetigt || s.teile.iter().filter(|x| x.id == t.id).count() != 1
    {
        return Err(
            "Aktuellen Gebäudestand mit eindeutiger Stützen-ID bestätigen und neu rechnen.".into(),
        );
    }
    let n = s
        .norm
        .as_ref()
        .ok_or("Das System braucht ein Einwirkungsmodell für Deutschland oder Österreich.")?;
    if n.generation != 1 || !matches!(n.country.as_str(), "DE" | "AT") || n.region.trim().is_empty()
    {
        return Err("Land DE oder AT, Region und erste Eurocode-Generation wählen.".into());
    }
    let design = n.bilden(s)?;
    if m.regelstand != hash(&(n, &design, &s.kombinationen))
        || hash(&m.design) != hash(&design)
        || l.faelle.len() != m.faelle.len()
        || m.faelle.iter().collect::<BTreeSet<_>>().len() != m.faelle.len()
        || design.iter().any(|d| !m.faelle.contains(&d.case))
    {
        return Err(
            "FEM-Fälle und Resultate gehören nicht zum aktuellen Kombinationsstand.".into(),
        );
    }
    if s.iteration.is_some()
        || m.iteration.is_some()
        || !m.kontakt.is_empty()
        || !m.verhalten.is_empty()
        || l.faelle.iter().any(|f| {
            !f.schritte.is_empty()
                || !bereich(f.fehler, 0., 1e-5)
                || f.lager.len() != m.lager.len()
                || f.enden.len() != m.staebe.len()
        })
    {
        return Err("Vollständiger linearer Gebäudelauf mit geprüften Reaktionen erforderlich. Kontakt wird örtlich am Fuß ausgewertet.".into());
    }
    if t.flaeche
        || t.bogen.is_some()
        || t.rolle != Rolle::Tragend
        || t.versatz.unwrap_or_default() != [0.; 3]
        || t.e_gpa != 210.
        || !t.loecher.is_empty()
    {
        return Err("Gerade tragende Stahlstütze mit E = 210 GPa ohne Versatz und ohne Aussparungen wählen.".into());
    }
    let [a, b] = t.punkte.ok_or("Stützenachse fehlt.")?;
    let d = std::array::from_fn(|i| b[i] - a[i]);
    if d[0].abs() > TOL || d[1].abs() > TOL || !bereich(d[2].abs(), 1e-3, 1e4) {
        return Err("Nur senkrechte Stützen auf horizontalen Fußplatten sind abgedeckt.".into());
    }
    let unten = if d[2] > 0. { a } else { b };
    let [_, mut u, v] = achsen(d);
    if d[2] < 0. {
        u = u.map(|x| -x)
    }
    let i = m
        .lager
        .iter()
        .position(|k| m.punkte.get(*k).is_some_and(|p| gleich(*p, unten)))
        .ok_or("Am unteren Stützenende fehlt ein passendes Lager.")?;
    let knoten = *m.lager.iter().nth(i).ok_or("Lager fehlt.")?;
    crate::polster::einzelwert(m, knoten)?;
    let lager = s
        .lager
        .iter()
        .find(|f| gleich(f.ort, unten))
        .ok_or("Das gewählte Lager fehlt im System.")?;
    if lager.kontakt.is_some()
        || m.fix.get(&knoten) != Some(&lager.fix)
        || m.federn.get(&knoten).copied().unwrap_or_default() != lager.feder
        || (!lager.fix[2] && lager.feder[2] <= 0.)
    {
        return Err("Lagerbedingungen oder Systemfedern stimmen nicht überein. Vertikale Stützung in beiden Richtungen erforderlich.".into());
    }
    let elemente: Vec<_> = m
        .staebe
        .iter()
        .filter(|x| x.0 == knoten || x.1 == knoten)
        .collect();
    if elemente.len() != 1
        || elemente[0].4 != t.id
        || m.schalen.iter().any(|x| x.0.contains(&knoten))
        || m.arme.iter().any(|x| x.bezug == knoten || x.ende == knoten)
    {
        return Err("Die Auflagerreaktion lässt sich nicht einer einzelnen Stütze zuordnen. Weitere Stäbe, Schalen oder starre Arme am Fuß getrennt modellieren.".into());
    }
    if m.querschnitte.get(&t.id) != Some(&t.stabwerte()?)
        || m.material.get(&t.id) != Some(&[t.e_gpa * 1e6, t.nu.ok_or("Querdehnzahl fehlt.")?])
    {
        return Err(
            "Profil oder Material passen nicht zum Steifigkeitsansatz des Gebäudelaufs.".into(),
        );
    }
    // Nur geometrische Profilwerte. Die brandspezifischen Klassifizierungen werden nicht übernommen.
    let q = t
        .stahlprofil
        .as_ref()
        .ok_or("Stahlprofil am Modellstab ergänzen.")?
        .brandwerte(t.b, t.h, 235.)?;
    if !q.i_profil {
        return Err(
            "Die äußeren Ankerreihen und die Nahtgruppe setzen ein I/H-Profil voraus.".into(),
        );
    }
    let mut wirkungen = vec![];
    let mut ausgelassen = vec![];
    for fall in &design {
        if fall.kind != "ULS_STR" {
            ausgelassen.push(format!("{} · {}", fall.case, fall.kind));
            continue;
        }
        let j = m
            .faelle
            .iter()
            .position(|x| *x == fall.case)
            .ok_or("STR-Fall fehlt.")?;
        let f = &l.faelle[j];
        let r = f.lager[i];
        if r.iter().any(|x| !bereich(x.abs(), 0., 1e10)) {
            return Err(format!("{} · Ungültige Reaktion.", fall.case));
        }
        // Im linearen Lauf muss die Reaktion jeder Kombination auch aus den
        // zugehörigen Basisfällen rekonstruierbar sein. Fremde Fallreihenfolge sperren.
        let mut pruefe = [0.; 6];
        for (basis, faktor) in &fall.factors {
            let k = m
                .faelle
                .iter()
                .position(|x| x == basis)
                .ok_or("Basisfall für STR fehlt.")?;
            for (p, x) in pruefe.iter_mut().zip(l.faelle[k].lager[i]) {
                *p += x * faktor
            }
        }
        if pruefe
            .iter()
            .zip(r)
            .any(|(x, y)| !x.is_finite() || (x - y).abs() > 1e-5 + 1e-7 * y.abs())
        {
            return Err(format!(
                "{} · Reaktion und gewichtete Basisfälle stimmen nicht überein.",
                fall.case
            ));
        }
        let oben = [
            r[2],
            anteil(u, r, 0),
            anteil(v, r, 0),
            anteil(u, r, 3),
            anteil(v, r, 3),
            -r[5],
        ];
        wirkungen.push(Wirkung {
            fall: fall.case.clone(),
            leitend: fall.leading.clone(),
            faktoren: fall.factors.clone(),
            reaktion: r,
            oben,
            fem_rest: f.fehler,
        });
    }
    if wirkungen.is_empty() {
        return Err("Mindestens eine klassifizierte STR-Kombination erforderlich.".into());
    }
    if wirkungen
        .iter()
        .all(|w| w.oben.iter().all(|x| x.abs() <= TOL))
    {
        return Err(
            "Für das gewählte Lager ist in keiner STR-Kombination eine Reaktion vorhanden.".into(),
        );
    }
    Ok(Bezug {
        id: t.id.clone(),
        run: run.into(),
        land: n.country.clone(),
        region: n.region.clone(),
        probe: n.probe,
        knoten,
        ort_m: unten,
        ende: if d[2] > 0. { "A" } else { "B" },
        fix: lager.fix,
        feder: lager.feder,
        u,
        v,
        material: t.material.clone(),
        profil: q.into(),
        wirkungen,
        ausgelassen,
    })
}

fn werkstoff(s: &Stahl, t: f64) -> R<f64> {
    let (fy, fu, beta) = match s.sorte.trim() {
        "S235" => (235., 360., 0.8),
        "S275" => (275., 430., 0.85),
        "S355" => (355., 510., 0.9),
        "S460" => (460., 550., 1.),
        _ => return Err("S235, S275, S355 oder S460 als Werkstoffgruppe wählen.".into()),
    };
    if !bereich(s.fy_mpa, 0.7 * fy, fy)
        || !bereich(s.fu_mpa, s.fy_mpa.max(0.75 * fu), fu)
        || !bereich(s.bis_mm, t, 80.)
        || !belegt(&s.zeugnis)
    {
        return Err("Für S235 bis S460 die dickenabhängigen charakteristischen Werte fy, fu und die maßgebende Erzeugnisnorm mit Dickenbereich belegen.".into());
    }
    Ok(beta)
}
pub(super) fn pruefen(v: &Fuss, g: &Bezug) -> R<(Anker, platte::Aufbau)> {
    let p = &v.werte;
    let de = g.land == "DE";
    if g.land != v.land
        || !belegt(&v.gelten)
        || !belegt(&p.ec2)
        || !belegt(&p.ec3)
        || !belegt(&p.verankerung)
        || (!g.probe
            && [&v.gelten, &p.ec2, &p.ec3, &p.verankerung]
                .iter()
                .any(|s| s.to_lowercase().contains("synthetisch")))
    {
        return Err("Land und Geltung, EC2, EC3 und Verankerung jeweils mit anwendbarer nationaler Ausgabe und Abschnitt belegen.".into());
    }
    if !v.randbedingungen
        || !v.steif_bestaetigt
        || !belegt(&v.bestandsplan)
        || !belegt(&v.steifigkeit)
        || !belegt(&v.montage)
    {
        return Err("Ausführungsplan, Montage und Steifigkeitsnachweis einschließlich Abstützeffekten angeben. Anwendungsgrenzen bestätigen.".into());
    }
    if !g.probe {
        let kennung = if de { "DIN" } else { "ÖNORM" };
        for (text, teil) in [
            (&p.ec2, "1992-1-1"),
            (&p.ec3, "1993-1-8"),
            (&p.verankerung, "1992-4"),
        ] {
            let quelle = text.to_uppercase().replace("OENORM", "ÖNORM");
            let jahr = quelle
                .split(|c: char| !c.is_ascii_digit())
                .any(|x| x.len() == 4 && x.starts_with("20"));
            if !quelle.contains(kennung) || !quelle.contains(teil) || !jahr {
                return Err(format!("Für {kennung} {teil} die nationale Ausgabe mit Jahr und einschlägigem Abschnitt eintragen."));
            }
        }
    }
    if !bereich(p.gamma_m0, 1., 2.)
        || !bereich(p.gamma_m2, 1.25, 2.)
        || !bereich(p.alpha_cc, 0.5, 1.)
        || !bereich(p.gamma_c, 1.5, 2.5)
        || !bereich(p.gamma_s, 1.15, 2.)
        || !bereich(p.gamma_c_anker, 1.5, 2.5)
        || !bereich(p.min_a_mm, 3., 30.)
        || (de && (p.alpha_cc > 0.85 || p.gamma_c_anker != 1.5))
    {
        return Err("Nationale Beiwerte für Hochbau und Nachweisgrenze prüfen. DE mit αcc ≤ 0,85 und γc,Anker = 1,50 nach DIN EN 1992-4/NA:2019-04. Andere Bemessungssituationen sind ausgeschlossen.".into());
    }
    let b = &v.beton;
    if ![20., 25., 30., 35., 40., 45., 50.].contains(&b.fck_mpa)
        || !bereich(b.h_mm, 100., 10000.)
        || !bereich(b.c_nom_mm, 10., 300.)
        || !bereich(b.ec_mpa, 10000., 60000.)
        || !bereich(b.tiefe_bettung_mm, 5., b.h_mm)
        || !bereich(b.t_moertel_mm, 0., 0.2 * v.b_mm.min(v.l_mm))
        || !bereich(
            b.f_moertel_mpa,
            if b.t_moertel_mm > 50. {
                b.fck_mpa
            } else if b.t_moertel_mm > 0. {
                0.2 * b.fck_mpa
            } else {
                0.
            },
            200.,
        )
        || !belegt(&b.beleg)
    {
        return Err("Beton C20/25 bis C50/60, Nennbetondeckung, Bettung und Mörtel nach EN 1993-1-8 Abschnitt 6.2.5(7) mit Beleg eintragen.".into());
    }
    let q = &g.profil;
    if !bereich(v.b_mm, q.b, 5000.)
        || !bereich(v.l_mm, q.h, 5000.)
        || !bereich(v.t_mm, 6., 80.)
        || !bereich(v.raster_mm[0], 10., v.b_mm)
        || !bereich(v.raster_mm[1], q.h, v.l_mm)
        || b.seiten_mm
            .iter()
            .enumerate()
            .any(|(i, &c)| !bereich(c, if i < 2 { v.b_mm / 2. } else { v.l_mm / 2. }, 1e5))
    {
        return Err("Platte muss Stütze und beide äußeren Ankerreihen aufnehmen und vollständig auf dem rechteckigen Betonsockel liegen.".into());
    }
    let beta1 = werkstoff(&v.profil, q.tf.max(q.tw))?;
    let beta2 = werkstoff(&v.platte, v.t_mm)?;
    if !bereich(p.beta_w, beta1.max(beta2), 1.2) {
        return Err("βw für die verbundene Werkstoffpaarung belegen. Hier gilt mindestens der größere Tabellenwert.".into());
    }
    if ["S235", "S275", "S355", "S460"]
        .iter()
        .any(|x| g.material.contains(x) && v.profil.sorte != *x)
    {
        return Err("Die Stahlsorte am Fuß weicht vom Stabmaterial ab.".into());
    }
    let a = Anker::aus(v)?;
    if de {
        let gn = (1.2 * a.fuk_mpa / a.fyk_mpa).max(1.4);
        let gv = if a.fuk_mpa <= 800. && a.fyk_mpa / a.fuk_mpa <= 0.8 {
            (a.fuk_mpa / a.fyk_mpa).max(1.25)
        } else {
            1.5
        };
        if p.gamma_ms_n + TOL < gn || p.gamma_ms_v + TOL < gv {
            return Err(format!("DIN EN 1992-4/NA Abschnitt 4.4.2.2 und Tabelle 4.1 verlangen γMs,N ≥ {gn:.3} und γMs,V ≥ {gv:.3}."));
        }
    }
    if !bereich(p.gamma_ms_n, a.gamma_ms_n, 3.) || !bereich(p.gamma_ms_v, a.gamma_ms_v, 3.) {
        return Err(format!("Ankerstahl · γMs,N mindestens {:.2}, γMs,V mindestens {:.2}. Produkt und nationalen Anhang prüfen.",a.gamma_ms_n,a.gamma_ms_v));
    }
    let kopf = matches!(v.produkt, Produkt::Hpm(_));
    if kopf
        && (!bereich(b.fyk_bewehrung_mpa, 400., 600.)
            || !bereich(b.rissbreite_mm, 0.001, 0.3)
            || b.spalt_mm2.iter().any(|&a| !bereich(a, 1., 1e6))
            || !belegt(&b.spalt_beleg))
    {
        return Err("HPM L erfordert Spaltbewehrung in beiden Richtungen. Wirksame Querschnitte, Stahl und Rissbreitennachweis wk ≤ 0,30 mm belegen.".into());
    }
    let p = platte::aufbau(v, q, &a)?;
    Ok((a, p))
}
