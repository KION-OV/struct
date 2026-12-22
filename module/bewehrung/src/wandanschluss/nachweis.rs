use super::*;
pub(super) fn enden(e: &mut Ergebnis, v: &Eingabe, k: &Kontext<'_>) -> R<()> {
    let mut kanten = vec![];
    for a in &v.raender {
        kanten.push((a, Kante::neu(&k.b, a.ring, a.nr)?));
    }
    let mut alle = [k.vollstaendig; 4];
    for (nr, s) in k.grund.iter().enumerate() {
        let i = s.lage;
        let j = i % 2;
        let profil = &v.profile[j];
        let zug = e
            .verbund
            .anker(s.d, j, profil.spannung_zug.max(k.spannung[i].zug), false)?;
        let druck =
            e.verbund
                .anker(s.d, j, profil.spannung_druck.max(k.spannung[i].druck), true)?;
        let erforderlich = zug.lbd.max(druck.lbd);
        let mut sum = 0.;
        let mut beide = true;
        for (anfang, p) in [(true, s.a), (false, s.b)] {
            let richtung = if anfang { 1. } else { -1. };
            let ort = ort(p, k.achse(i));
            let max = k.stahl.rand_mm + s.d / 2. + 1.;
            let treffer = kanten
                .iter()
                .filter(|(_, r)| {
                    r.n[j] * richtung >= 1. - EPS
                        && r.y(ort) >= -EPS
                        && r.y(ort) <= max + EPS
                        && r.x(ort) >= -max
                        && r.x(ort) <= r.lang + max
                })
                .min_by(|(_, a), (_, b)| {
                    let dist = |r: &Kante| r.y(ort).hypot(r.x(ort) - r.x(ort).clamp(0., r.lang));
                    dist(a).total_cmp(&dist(b))
                });
            let Some((rand, r)) = treffer else {
                alle[i] = false;
                beide = false;
                e.offen(format!("Pos. {} · Stab {} · {} · Keine eindeutige orthogonale Stirnkante für die Verankerung.",s.pos,nr+1,if anfang{"Anfang"}else{"Ende"}));
                continue;
            };
            let abstand = r.y(ort);
            let strecke = s.b[j] - s.a[j];
            let nutzbar = (profil.schnitt_mm - profil.versatz_mm - abstand)
                .max(0.)
                .min(strecke);
            let im_stab = profil.schnitt_mm - abstand <= strecke + EPS;
            sum += nutzbar;
            let erfuellt = nutzbar + EPS >= erforderlich && im_stab;
            if !erfuellt {
                alle[i] = false;
                let id = text(rand.ring, rand.nr);
                if !im_stab {
                    e.offen(format!("{id} · Pos. {} · Bemessungsschnitt hinter dem gegenüberliegenden Stabende.",s.pos));
                } else {
                    e.fehler(format!(
                        "{id} · {} · Pos. {} · Verankerung {} mm statt {} mm nach Versatz.",
                        LAGEN[i],
                        s.pos,
                        z(nutzbar),
                        z(erforderlich)
                    ));
                }
            }
            e.enden.push(Ende {
                stab: nr + 1,
                pos: s.pos,
                lage: i,
                ring: rand.ring,
                kante: rand.nr,
                anfang,
                ort,
                abstand_mm: abstand,
                schnitt_mm: profil.schnitt_mm,
                versatz_mm: profil.versatz_mm,
                nutzbar_mm: nutzbar,
                zug: zug.clone(),
                druck: druck.clone(),
                erfuellt,
            });
        }
        if beide && sum > s.b[j] - s.a[j] + EPS {
            alle[i] = false;
            e.offen(format!("{} · Pos. {} · Bemessungsschnitte überschneiden sich. Spannungsverlauf zwischen beiden Enden prüfen.",LAGEN[i],s.pos));
        }
    }
    e.enden_geprueft = alle;
    Ok(())
}
pub(super) fn ersatz(e: &mut Ergebnis, k: &Kontext<'_>) -> R<()> {
    for s in k.zusatz {
        if s.form != "Gerade" || s.lokal_mm.len() != 2 || s.ring == 0 {
            e.offen(format!("Pos. {} · Vorgegebene Zusatzposition separat auf Anschluss und Verankerung prüfen.",s.pos));
            continue;
        }
        let r = Kante::neu(&k.b, s.ring, s.kante)?;
        let mut x = s.lokal_mm.iter().map(|p| r.x(*p));
        let a = x.next().unwrap();
        let b = x.next().unwrap();
        let vorhanden_mm = [-a.min(b), a.max(b) - r.lang];
        let j = r.j ^ 1;
        let sigma = k
            .zusatz_sigma
            .max(k.spannung[j].zug)
            .max(k.spannung[j + 2].zug);
        let anker = e.verbund.anker(s.d, j, sigma, false)?;
        let soll = anker.lbd.max(s.lbd_mm);
        let erfuellt = vorhanden_mm.iter().all(|l| *l + EPS >= soll);
        if !erfuellt {
            e.fehler(format!(
                "{} · Ersatzstab Pos. {} · Verankerung {} / {} mm statt {} mm.",
                text(s.ring, s.kante),
                s.pos,
                z(vorhanden_mm[0]),
                z(vorhanden_mm[1]),
                z(soll)
            ));
        }
        e.zusaetze.push(Verankerung {
            pos: s.pos,
            ring: s.ring,
            kante: s.kante,
            form: s.form.clone(),
            anker,
            vorhanden_mm,
            erfuellt,
        });
    }
    Ok(())
}
/// Zugeordneter Längsabschnitt eines Steckbügels. Beide Schenkel müssen
/// einen eigenen, gleichgerichteten Stab über die wirksame Länge erreichen.
#[allow(clippy::too_many_arguments)]
pub(super) fn uebergreifung(
    k: &Kontext<'_>,
    e: &Ergebnis,
    r: &Kante,
    a: &Rand,
    p: &Profil,
    x: f64,
    seite: usize,
    stab: usize,
) -> R<Uebergreifung> {
    let s = &k.grund[stab];
    let j = r.j;
    let [u, v] = [s.a, s.b].map(|q| ort(q, k.achse(s.lage)));
    let z_s = (k.b.dicke / 2. - p.achse_mm) * if seite == 0 { -1. } else { 1. };
    let licht = (x - r.x(u)).hypot(z_s - u[2]) - (p.u_mm + s.d) * 0.5;
    let start = p.stirn_mm + (p.rolle_mm + p.u_mm) / 2.;
    let ende = start + p.schenkel_mm;
    let von = start.max(r.y(u).min(r.y(v)));
    let bis = ende.min(r.y(u).max(r.y(v)));
    let vorhanden = (bis - von).max(0.);
    let grund = e
        .verbund
        .anker(s.d, j, p.kraft_kn * 1000. / as_mm2(s.d), false)?;
    let schenkel = e
        .verbund
        .anker(p.u_mm, j, p.kraft_kn * 1000. / as_mm2(p.u_mm), false)?;
    let d = s.d.max(p.u_mm);
    let alpha6 = e.verbund.alpha6(d);
    let delta = (licht - (4. * s.d.min(p.u_mm)).min(50.)).max(0.);
    let erforderlich = e
        .verbund
        .l0(&grund, alpha6)
        .max(e.verbund.l0(&schenkel, alpha6))
        + delta;
    let mut quer = 0;
    for t in &k.grund {
        if t.lage != 2 * seite + (j ^ 1) {
            continue;
        }
        let [a, b] = [t.a, t.b].map(|p| ort(p, k.achse(t.lage)));
        let y = r.y(a);
        if y >= von - EPS
            && y <= bis + EPS
            && r.x(a).min(r.x(b)) <= x.min(r.x(u)) + EPS
            && r.x(a).max(r.x(b)) >= x.max(r.x(u)) - EPS
        {
            quer += 1;
        }
    }
    let anteil = as_mm2(p.u_mm) / as_mm2(s.d);
    // Bei ungünstiger Gleichzeitigkeit wird der gesamte konstruktive
    // Zusatzanteil auf denselben Grundstab übertragen.
    let sigma_grund_mpa = k.spannung[s.lage].zug.max(p.spannung_zug) + grund.sigma;
    let erfuellt = vorhanden + EPS >= erforderlich
        && anteil <= 0.5 + EPS
        && sigma_grund_mpa <= e.verbund.fyd + EPS
        && licht + EPS >= k.stahl.min_licht_fuer_mm(d)
        && quer > 0
        && quer as f64 * as_mm2(k.lagen[2 * seite + (j ^ 1)][0]) + EPS
            >= as_mm2(p.u_mm) * e.verbund.querbedarf
        && d < 20.;
    Ok(Uebergreifung {
        pos: 0,
        ring: a.ring,
        kante: a.nr,
        achse_mm: x,
        seite,
        grund_pos: s.pos,
        grund_nr: stab + 1,
        licht_mm: licht,
        nachbar_mm: None,
        faktor_quer: 1.,
        sigma_grund_mpa,
        querstaebe: quer,
        anteil,
        alpha6,
        delta_mm: delta,
        erforderlich_mm: erforderlich,
        vorhanden_mm: vorhanden,
        kraft_kn: p.kraft_kn,
        grund,
        schenkel,
        erfuellt,
    })
}
pub(super) fn eng(land: &str, d: f64, abstand: f64) -> bool {
    land == "DE" && abstand <= 5. * d + EPS
}
/// Lichte Querabstände zweier benachbarter Paare. Konservativ wird die
/// Projektion auf die Kante ohne günstig wirkende Tiefenstaffelung geprüft.
pub(super) fn nachbarn(e: &mut Ergebnis, k: &Kontext<'_>, r: &Kante, start: usize) {
    let z = &mut e.stoss[start..];
    let erste_pos = e.staebe.len() - z.len() / 2;
    for i in 2..z.len() {
        let lage = |q: &Uebergreifung| {
            let s = &k.grund[q.grund_nr - 1];
            let x = r.x(ort(s.a, 0.));
            let (a, b) = (s.d * 0.5, q.schenkel.d * 0.5);
            ((x - a).min(q.achse_mm - b), (x + a).max(q.achse_mm + b))
        };
        let frei = lage(&z[i]).0 - lage(&z[i - 2]).1;
        for j in [i - 2, i] {
            let q = &mut z[j];
            q.nachbar_mm = Some(q.nachbar_mm.map_or(frei, |f| f.min(frei)));
        }
    }
    let mut fehler = vec![];
    for (i, q) in z.iter_mut().enumerate() {
        let Some(frei) = q.nachbar_mm else { continue };
        let d = q.grund.d.max(q.schenkel.d);
        let a_min = (2. * d).max(20.);
        if eng(k.b.land, d, frei) {
            // NCI 8.7.4.1 (3) · Gerade Querbewehrung.
            q.faktor_quer = 1.30;
            q.erforderlich_mm *= q.faktor_quer;
            let n = erste_pos + i / 2;
            e.staebe[n].lbd_mm = e.staebe[n].lbd_mm.max(q.erforderlich_mm);
        }
        q.erfuellt &= frei + EPS >= a_min && q.vorhanden_mm + EPS >= q.erforderlich_mm;
        if !q.erfuellt {
            fehler.push(format!("{} · Pos. {} bei {} mm · Nachbarabstand {} mm, mindestens {} mm. Übergreifung {} mm statt erforderlicher {} mm einschließlich Faktor {}.",text(q.ring,q.kante),q.pos,super::z(q.achse_mm),super::z(frei),super::z(a_min),super::z(q.vorhanden_mm),super::z(q.erforderlich_mm),super::z(q.faktor_quer)));
        }
    }
    for meldung in fehler {
        e.fehler(meldung);
    }
}
/// Beidseitige Längsstäbe innerhalb der gekrümmten U-Kontur. Die Grenze
/// beginnt hinter dem Bogenende und lässt den gesamten Stabquerschnitt frei.
pub(super) fn umfasst(
    e: &Ergebnis,
    k: &Kontext<'_>,
    r: &Kante,
    a: &Rand,
    p: &Profil,
    x: f64,
) -> ([Vec<usize>; 2], P) {
    let mut sum = [0.; 2];
    let mut ids: [Vec<usize>; 2] = Default::default();
    let radius = (p.rolle_mm + p.u_mm) / 2.;
    let z = k.b.dicke / 2. - p.achse_mm;
    for s in k.zusatz.iter().chain(&e.staebe).filter(|s| {
        s.form == "Gerade" && s.lokal_mm.len() == 2 && s.ring == a.ring && s.kante == a.nr
    }) {
        let t = s.lokal_mm[0];
        let q = s.lokal_mm[1];
        let rad = (s.d + p.u_mm) / 2.;
        if r.x(t).min(r.x(q)) > x + EPS
            || r.x(t).max(r.x(q)) < x - EPS
            || t[2].abs() + rad > z + EPS
            || r.y(t) < p.stirn_mm + radius - EPS
            || r.y(t) > p.stirn_mm + radius + p.schenkel_mm - rad + EPS
        {
            continue;
        }
        let j = usize::from(t[2] > 0.);
        sum[j] += as_mm2(s.d);
        ids[j].push(s.pos);
    }
    (ids, sum)
}
