use super::*;
pub(super) fn laengs(e: &mut Ergebnis, v: &Eingabe, k: &Kontext<'_>, raum: &mut Raum<'_>) -> R<()> {
    for a in v
        .raender
        .iter()
        .filter(|a| a.art == "Frei" && a.laengs_mm > 0.)
    {
        let r = Kante::neu(&k.b, a.ring, a.nr)?;
        let j = r.j ^ 1;
        let d = a.laengs_mm;
        let ab = a.laengs_abstand_mm;
        gilt(
            pruefe_wert(d, 6., 32.) && pruefe_wert(ab, 1., 1e4),
            "Randlängsstab · Durchmesser und Achse prüfen.",
        )?;
        let p = &v.profile[j];
        let id = text(a.ring, a.nr);
        for seite in 0..2 {
            let i = 2 * seite + j;
            let kraft = p.spannung_zug.max(k.spannung[i].zug);
            let anker = e.verbund.anker(d, j, kraft, false)?;
            let l = anker.lbd.ceil();
            let start = if a.ring == 0 {
                k.stahl.rand_mm + d / 2.
            } else {
                -l
            };
            let mut f = Form::neu(d, r.p(start, ab, k.achse(i)));
            f.linie(r.p(r.lang - start, ab, k.achse(i)));
            let m = raum
                .pruefen(&f)
                .map_err(|s| format!("{id} · Randlängsstab {} · {s}", LAGEN[i]))?;
            let pos = raum.setzen(
                e,
                f,
                m,
                a.ring,
                a.nr,
                "Gerade",
                format!("{id} · Eckstab"),
                None,
                None,
                anker.lbd,
            )?;
            let nutzbar = if a.ring == 0 {
                p.schnitt_mm - p.versatz_mm - start
            } else {
                l
            };
            let erfuellt = nutzbar + EPS >= anker.lbd && r.lang - 2. * start + EPS >= 2. * nutzbar;
            if !erfuellt {
                e.fehler(format!("{id} · Eckstab Pos. {pos} · Verankerung {} mm bei erforderlichen {} mm je Ende.",z(nutzbar),z(anker.lbd)));
            }
            e.zusaetze.push(Verankerung {
                pos,
                ring: a.ring,
                kante: a.nr,
                form: "Randlängsstab".into(),
                anker,
                vorhanden_mm: [nutzbar; 2],
                erfuellt,
            });
        }
    }
    Ok(())
}
pub(super) fn diagonalen(
    e: &mut Ergebnis,
    v: &Eingabe,
    k: &Kontext<'_>,
    raum: &mut Raum<'_>,
) -> R<()> {
    let Some(q) = &v.ecke else {
        if k.b.kontur.len() > 1 {
            e.offen("Zusätzliche diagonal verlaufende Eckbewehrung an Öffnungen bewerten.");
        }
        return Ok(());
    };
    gilt(
        belegt(&q.beleg)
            && pruefe_wert(q.d_mm, 6., 32.)
            && pruefe_wert(q.stirn_mm, 1., 1e4)
            && pruefe_wert(q.z_mm, 1., k.b.dicke / 2.)
            && pruefe_wert(q.laenge_mm, 100., 2e4)
            && q.kraft_kn > 0.,
        "Eckdiagonalen · Kraft je Stab, Achslage, Länge und Nachweis angeben.",
    )?;
    let anker = e
        .verbund
        .anker(q.d_mm, 2, q.kraft_kn * 1000. / as_mm2(q.d_mm), false)?;
    let l = q.laenge_mm / 2.;
    for (ring, r) in k.b.kontur.iter().enumerate().skip(1) {
        for nr in 0..r.len() {
            let a = Kante::neu(&k.b, ring, nr)?;
            let b = Kante::neu(&k.b, ring, (nr + r.len() - 1) % r.len())?;
            let normal = plus(a.n, b.n);
            let id = text(ring, nr);
            gilt(len(normal)>EPS&&dot(a.t,b.t).abs()<EPS,format!("{id} · Für nicht rechtwinklige Öffnungen die Eckstäbe manuell im Randdetail anordnen."))?;
            let normal = mal(normal, 1. / len(normal));
            let t = [normal[1], -normal[0], 0.];
            let y = ziel(a.a, normal, q.stirn_mm);
            for z0 in [-q.z_mm, q.z_mm] {
                let c = ziel(y, Z, z0);
                let mut f = Form::neu(q.d_mm, ziel(c, t, -l));
                f.linie(ziel(c, t, l));
                let min = raum
                    .pruefen(&f)
                    .map_err(|m| format!("{id} · Diagonale bei z {} mm · {m}", z(z0)))?;
                let pos = raum.setzen(
                    e,
                    f,
                    min,
                    ring,
                    nr,
                    "Eckdiagonale",
                    format!("{id} · Eckzug"),
                    None,
                    None,
                    anker.lbd,
                )?;
                let erfuellt = l + EPS >= anker.lbd;
                if !erfuellt {
                    e.fehler(format!(
                        "{id} · Diagonale Pos. {pos} · {} mm bis zum Eckriss, {} mm erforderlich.",
                        z(l),
                        z(anker.lbd)
                    ));
                }
                e.zusaetze.push(Verankerung {
                    pos,
                    ring,
                    kante: nr,
                    form: "Eckdiagonale".into(),
                    anker: anker.clone(),
                    vorhanden_mm: [l; 2],
                    erfuellt,
                });
            }
        }
    }
    Ok(())
}
fn u_form(k: &Kontext<'_>, r: &Kante, p: &Profil, x: f64) -> Form {
    let z = k.b.dicke / 2. - p.achse_mm;
    let rad = (p.rolle_mm + p.u_mm) / 2.;
    let y = p.stirn_mm + rad;
    let mut f = Form::neu(p.u_mm, r.p(x, y + p.schenkel_mm, -z));
    f.linie(r.p(x, y, -z));
    f.biegen(r.p(x, y, -z + rad), mal(r.n, -1.), FRAC_PI_2, 1.);
    f.linie(r.p(x, y - rad, z - rad));
    f.biegen(r.p(x, y, z - rad), Z, FRAC_PI_2, 1.);
    f.linie(r.p(x, y + p.schenkel_mm, z));
    f
}
fn probeorte(d: f64) -> Vec<f64> {
    let mut q = vec![0.];
    let mut v = 5.;
    while v < d - EPS {
        q.extend([v, -v]);
        v += 5.;
    }
    if d > 0. {
        q.extend([d, -d]);
    }
    q
}
fn grundpaare(k: &Kontext<'_>, r: &Kante) -> Vec<(f64, [usize; 2])> {
    let mut liste: [Vec<(f64, usize)>; 2] = Default::default();
    for (i, s) in k
        .grund
        .iter()
        .enumerate()
        .filter(|(_, s)| s.lage % 2 == r.j)
    {
        let [a, b] = [s.a, s.b].map(|p| ort(p, 0.));
        let von = r.y(a).min(r.y(b));
        let x = r.x(a);
        if von >= -EPS && von <= k.stahl.rand_mm + s.d / 2. + 1. && x >= -EPS && x <= r.lang + EPS {
            liste[s.lage / 2].push((x, i));
        }
    }
    for l in &mut liste {
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
    }
    let mut aus = vec![];
    let mut frei = 0;
    for &(x, n) in &liste[0] {
        if let Some((j, &(y, m))) = liste[1]
            .iter()
            .enumerate()
            .skip(frei)
            .take_while(|(_, q)| q.0 <= x + 150.)
            .min_by(|(_, a), (_, b)| (a.0 - x).abs().total_cmp(&(b.0 - x).abs()))
        {
            if (x - y).abs() <= 150. {
                aus.push(((x + y) / 2., [n, m]));
                frei = j + 1;
            }
        }
    }
    aus
}
pub(super) fn steckbuegel(
    e: &mut Ergebnis,
    v: &Eingabe,
    k: &Kontext<'_>,
    raum: &mut Raum<'_>,
) -> R<()> {
    for a in &v.raender {
        let r = Kante::neu(&k.b, a.ring, a.nr)?;
        let p = &v.profile[r.j];
        let id = text(a.ring, a.nr);
        let mut q = Kontrolle {
            ring: a.ring,
            kante: a.nr,
            art: a.art.clone(),
            beleg: a.beleg.clone(),
            teilung_mm: a.teilung_mm,
            as_mm2: a.as_mm2,
            max_ist_mm: 0.,
            laenge_mm: r.lang,
            mindestflaeche_mm2: [0.; 2],
            buegel: 0,
            ecklagen: Default::default(),
            ab_mm: 0.,
            rolle_min_mm: 0.,
            tragkraft_kn: 0.,
        };
        if a.art != "Frei" {
            e.offen(format!("{id} · {} · Auflagerkräfte und Weiterführung in das anschließende Bauteil separat prüfen.",a.art));
            e.raender.push(q);
            continue;
        }
        gilt(
            r.n[r.j].abs() >= 1. - EPS,
            format!("{id} · Das automatische U-Detail setzt Kanten parallel zum Raster voraus."),
        )?;
        let d = p.u_mm;
        let h = k.b.dicke - 2. * p.achse_mm;
        gilt(pruefe_wert(d,6.,19.)&&pruefe_wert(p.rolle_mm,d,h-d)&&pruefe_wert(p.schenkel_mm,100.,1e4)
            &&pruefe_wert(p.achse_mm,1.,k.b.dicke/2.)&&pruefe_wert(p.stirn_mm,1.,1e4)
            &&pruefe_wert(p.suchraum_mm,0.,150.)&&pruefe_wert(a.teilung_mm,20.,1000.)&&pruefe_wert(a.as_mm2,1.,1e5),
            format!("{id} · Bügeldurchmesser, Rollen, Achslage, Schenkel, Teilung und Eckbewehrung je Seite prüfen."))?;
        let mut xs = vec![];
        let start = e.stoss.len();
        let mut ab_mindest = p.referenz_mm;
        let mut zuletzt = String::new();
        let kandidaten = grundpaare(k, &r);
        let (min_rolle, tragkraft) = e.verbund.bogen(d, p.rolle_mm, p.referenz_mm, p.kraft_kn)?;
        gilt(p.rolle_mm+EPS>=min_rolle&&p.kraft_kn<=tragkraft+EPS,format!("{id} · Rolle {} mm zu klein. Aus Verminderung der Betonpressung und Stabdurchmesser folgen {} mm.",z(p.rolle_mm),z(min_rolle)))?;
        for (x0, ids) in kandidaten {
            let mut beste = None;
            for dx in probeorte(p.suchraum_mm) {
                let x = x0 + dx;
                let vorne = (p.stirn_mm + (p.rolle_mm + d) / 2. + d).max(k.stahl.rand_mm + 10.);
                if x < vorne
                    || x > r.lang - vorne
                    || xs.last().is_some_and(|s: &f64| x - *s < 2. * p.referenz_mm)
                {
                    continue;
                }
                let (umfasst, fl) = nachweis::umfasst(e, k, &r, a, p, x);
                if fl.iter().any(|q| *q + EPS < a.as_mm2) {
                    zuletzt=format!("Die geforderten {} mm² Eckstahl je Seite liegen außerhalb des Bügels. Erfasst {} / {} mm².",z(a.as_mm2),z(fl[0]),z(fl[1]));
                    continue;
                }
                let mut stoss = vec![];
                for (seite, stab) in ids.into_iter().enumerate() {
                    let s = nachweis::uebergreifung(k, e, &r, a, p, x, seite, stab)?;
                    if !s.erfuellt {
                        zuletzt=format!("Pos. {} · {} mm Übergreifung, {} mm erforderlich. {} mm licht, {} kreuzende Stäbe, Anteil {} %, Grundstab {} MPa bei höchstens {} MPa. Für den begrenzten Zuganschluss Ø unter 20 mm und höchstens 50 % vorsehen.",s.grund_pos,z(s.vorhanden_mm),z(s.erforderlich_mm),z(s.licht_mm),s.querstaebe,z(s.anteil*100.),z(s.sigma_grund_mpa),z(e.verbund.fyd));
                        break;
                    }
                    stoss.push(s);
                }
                if stoss.len() != 2 {
                    continue;
                }
                let f = u_form(k, &r, p, x);
                match raum.pruefen(&f) {
                    Ok(m) => {
                        beste = Some((x, f, m, umfasst, fl, stoss));
                        break;
                    }
                    Err(m) => {
                        zuletzt = m;
                        raum.verworfen()?;
                    }
                }
            }
            if let Some((x, f, m, umfasst, fl, stoss)) = beste {
                let lbd = stoss.iter().map(|s| s.erforderlich_mm).fold(0., f64::max);
                let pos = raum.setzen(
                    e,
                    f,
                    m,
                    a.ring,
                    a.nr,
                    "Steckbügel",
                    format!("{id} · U"),
                    Some(p.schenkel_mm),
                    Some(h),
                    lbd,
                )?;
                for mut s in stoss {
                    s.pos = pos;
                    e.stoss.push(s);
                }
                for j in 0..2 {
                    q.mindestflaeche_mm2[j] = if xs.is_empty() {
                        fl[j]
                    } else {
                        q.mindestflaeche_mm2[j].min(fl[j])
                    };
                    for u in &umfasst[j] {
                        if !q.ecklagen[j].contains(u) {
                            q.ecklagen[j].push(*u);
                        }
                    }
                }
                if let Some(&y) = xs.last() {
                    ab_mindest = ab_mindest.min((x - y) * 0.5);
                }
                ab_mindest = ab_mindest.min(x).min(r.lang - x);
                xs.push(x);
            }
        }
        nachweis::nachbarn(e, k, &r, start);
        let mut alt = 0.;
        for &x in xs.iter().chain(std::iter::once(&r.lang)) {
            q.max_ist_mm = q.max_ist_mm.max(x - alt);
            alt = x;
        }
        q.buegel = xs.len();
        q.ab_mm = ab_mindest;
        (q.rolle_min_mm, q.tragkraft_kn) =
            e.verbund.bogen(d, p.rolle_mm, ab_mindest, p.kraft_kn)?;
        if p.rolle_mm + EPS < q.rolle_min_mm || p.kraft_kn > q.tragkraft_kn + EPS {
            e.fehler(format!(
                "{id} · Bogenpressung oder Zugtragfähigkeit überschritten."
            ));
        }
        if q.buegel < 2 || q.max_ist_mm > a.teilung_mm + EPS {
            if zuletzt.is_empty() {
                zuletzt = "Abdeckung mit beidseitigen Grundstäben und Suchraum prüfen.".into()
            }
            e.fehler(format!("{id} · {} Steckbügel, größte Rand- oder Achslücke {} statt höchstens {} mm. {zuletzt}",q.buegel,z(q.max_ist_mm),z(a.teilung_mm)));
        }
        e.raender.push(q);
    }
    Ok(())
}
/// Innere gemeinsame Tangente der beiden gegenläufigen Hakenbögen.
/// Beide Enden umschlingen den jeweils äußeren Tragstab über 180°.
fn s_form(d: f64, rolle: f64, ende: f64, mitte: [Ort; 2], u: Ort) -> R<Form> {
    let r = (rolle + d) * 0.5;
    let delta = minus(mitte[1], mitte[0]);
    let l = len(delta);
    gilt(
        l > 2. * r + EPS,
        "Zu wenig Platz für die beiden Hakenbögen.",
    )?;
    let z = mal(delta, 1. / l);
    let s = 2. * r / l;
    let c = (1. - s * s).sqrt();
    let n = plus(mal(u, c), mal(z, s));
    let g = minus(mal(z, c), mal(u, s));
    let a = ziel(mitte[0], n, -r);
    let mut f = Form::neu(d, ziel(a, g, ende));
    f.linie(a);
    f.biegen(mitte[0], mal(g, -1.), PI, -1.);
    f.linie(ziel(mitte[1], n, -r));
    f.biegen(mitte[1], g, PI, 1.);
    f.linie(ziel(*f.punkte.last().unwrap(), g, -ende));
    gilt(
        2. * r - d + EPS >= d && 2. * r - d + EPS >= 20.,
        "S-Haken · Abstand des geraden Rücklaufs zu gering.",
    )?;
    Ok(f)
}
pub(super) fn quer(e: &mut Ergebnis, v: &Eingabe, k: &Kontext<'_>, raum: &mut Raum<'_>) -> R<()> {
    let (d, orte) = &k.haken;
    let d = *d;
    if orte.is_empty() {
        return Ok(());
    }
    let q = &v.quer;
    let min_ende = (e.verbund.ende_faktor * d).max(e.verbund.ende_min);
    gilt(belegt(&q.beleg)&&pruefe_wert(d,6.,32.)&&pruefe_wert(q.verschieben_mm,0.,250.)&&pruefe_wert(q.ende_mm,min_ende,500.)&&pruefe_wert(q.rolle_mm,k.stahl.min_licht_fuer_mm(d),1000.)&&orte.len()<=3000,
        format!("Querhaken · Beleg, zulässige Verschiebung und Biegerolle prüfen. Gerades Ende mindestens {} mm.",z(min_ende)))?;
    gilt(
        k.stahl.aussen_y[0] == k.stahl.aussen_y[1],
        "Für S-Haken gleichgerichtete Außenstäbe auf beiden Seiten vorsehen.",
    )?;
    let j = usize::from(k.stahl.aussen_y[0]);
    let quer = j ^ 1;
    let radius = (q.rolle_mm + d) / 2.;
    let null = k.null();
    let mut achsen = vec![];
    for (i, &p) in orte.iter().enumerate() {
        gilt(
            p.iter().all(|x| pruefe_wert(*x, -1e7, 1e7)),
            "Ungültige Hakenkoordinate.",
        )?;
        let pos = [p[0] + null[0], p[1] + null[1]];
        let host = [0, 1].map(|seite| {
            k.grund.iter().enumerate().find(|(_, s)| {
                s.lage == seite * 2 + j
                    && (s.a[quer] - pos[quer]).abs() < EPS
                    && s.a[j] <= pos[j] + EPS
                    && s.b[j] >= pos[j] - EPS
            })
        });
        let [Some(a), Some(b)] = host else {
            return Err(format!(
                "Haken {} · Ursprüngliche Position trifft kein gemeinsames Tragstabpaar.",
                i + 1
            ));
        };
        let hosts = [a.1, b.1];
        let druck = hosts.map(|s| radius - (s.d + d) * 0.5 - 0.20);
        gilt(
            druck.iter().all(|g| *g >= 0.),
            format!(
                "Haken {} · Biegerolle umfasst den Durchmesser des Tragstabs nicht.",
                i + 1
            ),
        )?;
        let von = a.1.a[j].max(b.1.a[j]);
        let bis = a.1.b[j].min(b.1.b[j]);
        let mut fehler = "Kein ausreichender Abstand zu den Enden der gefassten Stäbe.".to_string();
        let mut gesetzt = false;
        for dx in probeorte(q.verschieben_mm) {
            let mut ort0 = pos;
            ort0[j] += dx;
            let ab = (ort0[j] - von)
                .min(bis - ort0[j])
                .min(v.deckung_mm[2] + d / 2.);
            if ab < d * 2. {
                continue;
            }
            let mitte = [0, 1].map(|t| {
                ort(
                    ort0,
                    k.achse(j + t * 2) + if t == 0 { druck[t] } else { -druck[t] },
                )
            });
            for richtung in [1., -1.] {
                let mut u = [0.; 3];
                u[quer] = richtung;
                let f = s_form(d, q.rolle_mm, q.ende_mm, mitte, u)?;
                let min = match raum.pruefen(&f) {
                    Ok(m) => m,
                    Err(m) => {
                        fehler = m;
                        raum.verworfen()?;
                        continue;
                    }
                };
                let (rolle_min_mm, tragkraft_kn) =
                    e.verbund.bogen(d, q.rolle_mm, ab, q.kraft_kn)?;
                let posnr = raum.setzen(
                    e,
                    f,
                    min,
                    0,
                    k.b.kontur[0].len(),
                    "S-Haken",
                    "Querabstützung".into(),
                    Some(q.ende_mm),
                    Some(mitte[1][2] - mitte[0][2]),
                    0.,
                )?;
                let mut ist = p;
                ist[j] += dx;
                achsen.push(ort0);
                e.haken_orte.push(ist);
                e.quer.push(Anschluss {
                    nr: i + 1,
                    pos: posnr,
                    plan_mm: p,
                    ist_mm: ist,
                    versatz_mm: dx,
                    umfasst: hosts.map(|s| s.pos),
                    kontakt_mm: [0.2; 2],
                    tragstaebe: hosts.map(|s| (ort(ort0, k.achse(s.lage)), s.d)),
                    ab_mm: ab,
                    rolle_min_mm,
                    tragkraft_kn,
                    erfuellt: true,
                });
                gesetzt = true;
                break;
            }
            if gesetzt {
                break;
            }
        }
        if !gesetzt {
            return Err(format!(
                "Haken {} bei {} / {} mm · Keine Lage innerhalb ±{} mm. {fehler}",
                i + 1,
                z(p[0]),
                z(p[1]),
                z(q.verschieben_mm)
            ));
        }
    }
    for i in 0..achsen.len() {
        let mut ab = e.quer[i].ab_mm;
        for (n, p) in achsen.iter().enumerate() {
            if i != n && (p[quer] - achsen[i][quer]).abs() <= 2. * radius + d + EPS {
                ab = ab.min((p[j] - achsen[i][j]).abs() * 0.5);
            }
        }
        let (rolle_min, tragkraft) = e.verbund.bogen(d, q.rolle_mm, ab, q.kraft_kn)?;
        let passt = rolle_min <= q.rolle_mm + EPS && q.kraft_kn <= tragkraft + EPS;
        if !passt {
            e.fehler(format!("Haken {} · Betriebskraft {} kN übersteigt den Ansatz für die Biegung oder den Stahl. D erforderlich {} mm.",i+1,z(q.kraft_kn),z(rolle_min)));
        }
        let h = &mut e.quer[i];
        h.ab_mm = ab;
        h.rolle_min_mm = rolle_min;
        h.tragkraft_kn = tragkraft;
        h.erfuellt = passt;
    }
    e.haken_geprueft = e.quer.len() == orte.len() && e.quer.iter().all(|q| q.erfuellt);
    Ok(())
}
