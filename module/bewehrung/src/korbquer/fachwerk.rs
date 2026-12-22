use super::*;
fn cot_de(v: f64, breite: f64, z: f64, cp: f64, fc: f64, fck: f64) -> f64 {
    let vcc = 0.24 * fck.cbrt() * (1. - 1.2 * cp / fc) * breite * z;
    if v <= vcc || v == 0. {
        3.
    } else {
        ((1.2 + 1.4 * cp / fc) / (1. - vcc / v)).min(3.)
    }
}
fn anschluss(s: &Stuetze, e: &mut Ergebnis, q: &Eingabe, sigma: f64) -> R<()> {
    let d = &s.daten;
    let k = &d.modell.korb;
    for (i, a) in q.enden.iter().enumerate() {
        let name = ["Fuß", "Kopf"][i];
        let u = [&s.detail.unten, &s.detail.oben][i];
        ok(da(&a.beleg)&&inhalt(a.breite,1.,50000.)&&inhalt(a.hoehe,1.,50000.)&&inhalt(a.stirn,1.,500.)&&inhalt(a.fctd,0.01,5.)&&inhalt(a.eta1,0.1,1.)&&inhalt(a.quer,1.,3.)&&inhalt(a.querhalt_kn,0.001,10000.),&format!("{name} · Anschlussmaße, Festigkeit, Verbundlage, Querzugfaktor und Rückhalt mit Quelle angeben"))?;
        let force = sigma * fl(k.d) / 1000.;
        let fbd = 2.25 * a.eta1 * a.fctd;
        let grund = k.d * u.sigma / (4. * u.fbd);
        let soll = (grund * a.quer).max(10. * k.d).max(100.).max(u.min_l);
        let mut min = u.raum - u.ueberstand;
        let mut count = 0;
        for l in &e.pos {
            if (i == 0 && l.von < 0.) || (i == 1 && l.bis > d.l) {
                for p in &l.stab {
                    min = min
                        .min(a.breite / 2. - (p[0] - d.b / 2. - a.versatz[0]).abs() - l.d / 2.)
                        .min(a.hoehe / 2. - (p[1] - d.h / 2. - a.versatz[1]).abs() - l.d / 2.);
                    count += 1
                }
            }
        }
        e.check(
            count > 0 && min >= a.stirn.max(s.detail.deckung + s.detail.vorhalt).max(k.d),
            format!("{name} · Anschlussraum oder seitliche Deckung nicht ausreichend"),
        );
        e.check(
            u.fbd <= fbd + 1e-6 && u.sigma + 1e-6 >= sigma && u.ueberstand + 1e-6 >= soll,
            format!("{name} · Verbundspannung, erhöhte Stabspannung oder Länge nicht gedeckt"),
        );
        e.check(
            q.halter_kn <= a.querhalt_kn,
            format!("{name} · Haltekraft im Anschluss nicht gedeckt"),
        );
        e.info(format!("{name} · 8.4 / 9.2 · {} · {} × {} mm, Versatz y/z {:.1}/{:.1}, {} Achsen · Deckung min {:.2} mm · Haltekraft {:.2}/{:.2} kN · Stahlzug bis {:.3} kN je Stab · σsd erforderlich {:.2}, angesetzt {:.2} MPa · fbd {:.3} ≤ Obergrenze {:.3} MPa · lb,rqd {:.1} × {:.2}, lbd {:.1} / {:.1} mm",a.beleg,a.breite,a.hoehe,a.versatz[0],a.versatz[1],count,min,q.halter_kn,a.querhalt_kn,force,sigma,u.sigma,u.fbd,fbd,grund,a.quer,soll,u.ueberstand));
        if u.art == STOSS {
            e.offen(format!("{name} · Stoßbereich mit erhöhter Stahlspannung und Anschlussstäben gesondert nachweisen"))
        }
    }
    Ok(())
}
pub(super) fn vergleich(s: &Stuetze, e: &mut Ergebnis, x: &[f64], q: &Eingabe) -> R<()> {
    let d = &s.daten;
    let t = &s.detail;
    let m = &d.modell;
    let k = &m.korb;
    let de = m.land == "DE";
    let db = k.buegel;
    let fy = m.fyk / m.gamma_s;
    let fc = m.alpha * m.fck / m.gamma_c;
    let pts = d.achsen(t.innen)?;
    let a = pts[0][0];
    let cv = a - k.d / 2.;
    let te = if de { 2. * a } else { q.tef };
    let ak = (d.b - te) * (d.h - te);
    let uk = 2. * (d.b + d.h - 2. * te);
    let cot = q.cot;
    let nu = if de {
        0.75 * (1.1 - m.fck / 500.).min(1.)
    } else {
        t.nu
    };
    let nt = if de { 0.525 } else { q.nu_t };
    let cw = if de { 1. } else { t.cw };
    ok(
        x.len() >= 2
            && inhalt(cot, 1., if de { 3. } else { q.cot_max })
            && inhalt(nt, 0.01, 1.)
            && inhalt(te, 2. * a, d.b.min(d.h) / 2.)
            && (de || inhalt(q.cot_max, 1., 3.)),
        "Geschlossener Vollquerschnitt · cot θ, νT, t_eff oder Mindestzahl der Bügelebenen prüfen",
    )?;
    if !de {
        e.offen("AT · t_eff, Druckstrebenwinkel, Beiwert und nationale Anwendungsgrenzen anhand des genannten Belegs prüfen.")
    }
    let pitch = x
        .windows(2)
        .map(|p| p[1] - p[0])
        .fold(0., f64::max)
        .max(x[0])
        .max(d.l - x.last().unwrap());
    let min = x
        .windows(2)
        .map(|p| p[1] - p[0])
        .fold(f64::INFINITY, f64::min);
    let ab = (min / 2.).min(k.c + db / 2.);
    let tr = 2. * nt * cw * fc * ak * te / (cot + 1. / cot);
    let z = [t.zy, t.zz];
    let bw = [d.h, d.b];
    let h = [d.b, d.h];
    let legs = [if q.ring { 2. } else { 1. }, 2.];
    let ds = [
        (d.b - 2. * a) / (k.ny - 1) as f64,
        (d.h - 2. * a) / (k.nz - 1) as f64,
    ];
    let torsion = d.faelle.iter().any(|l| l.mt.abs() > 1e-9);
    let mut vmax = [0.; 2];
    for j in 0..2 {
        let nutz = h[j] - a;
        let zmax = if de {
            (0.9 * nutz).min(nutz - (2. * cv).min(cv + 30.))
        } else {
            nutz
        };
        let licht = bw[j] - 2. * k.c - db;
        e.check(
            z[j] <= zmax + 1e-6,
            format!(
                "6.2.3 · z{} {:.2} mm über der Grenze {zmax:.2} mm der realen Lage",
                ["y", "z"][j],
                z[j]
            ),
        );
        e.check(
            licht <= t.schub_t,
            format!("9.2.2 · Querabstand {} überschritten", ["y", "z"][j]),
        );
        vmax[j] = cw * nu * fc * bw[j] * z[j] / (cot + 1. / cot);
        e.info(format!("6.2.3 · V{} · {} wirksame Schenkel, z {:.2} / {:.2} mm · VRd,s {:.3}, VRd,max {:.3} kN",["y","z"][j],legs[j],z[j],zmax,legs[j]*fl(db)*z[j]*fy*cot/pitch/1000.,vmax[j]/1000.));
    }
    e.info(format!("6.2.3 / 6.3.2 · θ {:.3}° · cot θ {cot:.3} · ν1 {nu:.3} · νT {nt:.3} · αcw {cw:.3} · tef {te:.2} mm · Ak {ak:.2} mm² · uk {uk:.2} mm · TRd,max {:.3} kNm · s ungünstig {pitch:.2} mm", (1./cot).atan().to_degrees(),tr/1e6));
    if torsion {
        e.check(q.ring,"6.3 / 9.2.3 · offenes Schloss ohne geschlossenen Schubfluss. Kein Torsionswiderstand anrechenbar.");
        e.check(
            pitch <= (uk / 8.).min(d.b).min(d.h).min(t.schub_s) && ds[0].max(ds[1]) <= 350.,
            "9.2.3 · Torsionsbügelabstand oder Abstand der Umfangsstäbe überschritten",
        );
    }
    let mut max = [0.; 4];
    let mut wo: [String; 4] = Default::default();
    let mut kraft = q.halter_kn * 1000.;
    let mut stabmax = vec![0f64; pts.len()];
    let mut ratio = [0f64; 2];
    for l in &d.faelle {
        let v = [l.vy.abs() * 1000., l.vz.abs() * 1000.];
        let torque = l.mt.abs() * 1e6;
        let flow = torque / (2. * ak);
        let cp = l.n * 1000. / (d.b * d.h);
        let name = format!("{} · x {:.3} mm {}", l.name, l.x, l.seite);
        let mut bed = [0.; 2];
        let mut grenze = if de { 3f64 } else { q.cot_max };
        let mut druck = torque / tr;
        for j in 0..2 {
            let wand = flow * (h[j] - te) + v[j] * te / bw[j];
            if de {
                grenze = grenze.min(cot_de(v[j], bw[j], z[j], cp, fc, m.fck));
                if torque > 0. {
                    grenze = grenze.min(cot_de(wand, te, z[j], cp, fc, m.fck))
                }
            }
            let eta = v[j] / vmax[j];
            ratio[j] = ratio[j].max(eta);
            druck += eta;
            bed[j] = (v[j] / (legs[j] * z[j]) + flow) / (fy * cot);
        }
        let ft = bed[0].max(bed[1]) * fy * pitch;
        kraft = kraft.max(ft);
        let asw = ft / (fl(db) * fy);
        let delta = v.map(|v| 0.5 * v * cot);
        let al = flow * uk * cot / fy;
        let mut sigma = 0f64;
        for (i, &[y, z]) in pts.iter().enumerate() {
            let iy = gleich(y, a) || gleich(y, d.b - a);
            let iz = gleich(z, a) || gleich(z, d.h - a);
            let anteil_y = if iy {
                (if iz { 0.5 } else { 1. }) * ds[1]
            } else {
                0.
            };
            let anteil_z = if iz {
                (if iy { 0.5 } else { 1. }) * ds[0]
            } else {
                0.
            };
            // Vorzeichenunabhängige Hülle auf beiden Rändern. Keine Druckentlastung.
            let extra = delta[0] * anteil_y / (d.h - 2. * a)
                + delta[1] * anteil_z / (d.b - 2. * a)
                + flow * cot * (anteil_y + anteil_z);
            let spannung = q.sigma_zug + extra / fl(k.d);
            sigma = sigma.max(spannung);
            stabmax[i] = stabmax[i].max(spannung)
        }
        let winkel = if grenze > 0. { cot / grenze } else { 1e9 };
        for (j, wert) in [druck, asw, sigma / fy, winkel].into_iter().enumerate() {
            if wert > max[j] || wo[j].is_empty() {
                max[j] = wert;
                wo[j] = name.clone()
            }
        }
        e.info(format!("{name} · Druck σcp {cp:.3} · cot θ ≤ {grenze:.3} · |T| {:.3} kNm, qT {flow:.3} N/mm · Asw/s je Schenkel y/z {:.3}/{:.3} mm²/m inkl. T · ΔFtd y/z {:.3}/{:.3} kN · Asl,T {al:.2} mm² · σs,max {sigma:.2} MPa · η Druck V+T {druck:.4} · η Bügel {asw:.4}",l.mt.abs(),bed[0]*1000.,bed[1]*1000.,delta[0]/1000.,delta[1]/1000.));
    }
    for (i, label) in [
        "Druckstrebe V+T",
        "Bügel V+T",
        "Längsstahl N–M + V + T",
        "Druckstrebenwinkel",
    ]
    .iter()
    .enumerate()
    {
        e.info(format!("{label} · maßgebend {} · η {:.5}", wo[i], max[i]));
        e.check(
            max[i] <= 1. + 1e-8,
            format!("{label} · {} · η {:.4} > 1", wo[i], max[i]),
        )
    }
    for (i, pt) in pts.iter().enumerate() {
        e.info(format!(
            "L1.{} · y/z {:.2}/{:.2} · Zug inkl. V + T bis {:.3} MPa · Reserve {:.3} MPa",
            i + 1,
            pt[0],
            pt[1],
            stabmax[i],
            fy - stabmax[i]
        ))
    }
    if de {
        for j in 0..2 {
            let u = ratio[j];
            let sl = if u <= 0.3 {
                (0.7 * h[j]).min(300.)
            } else if u <= 0.6 {
                (0.5 * h[j]).min(300.)
            } else {
                (0.25 * h[j]).min(200.)
            };
            let st = h[j].min(if u <= 0.3 { 800. } else { 600. });
            e.check(
                pitch <= sl + 1e-6 && bw[j] - 2. * k.c - db <= st + 1e-6,
                format!(
                    "NA.9.1/2 · V{} · sl {sl:.1}, st {st:.1} mm überschritten",
                    ["y", "z"][j]
                ),
            )
        }
    }
    let rolle = kraft * (1. / ab + 1. / (2. * db)) / fc;
    e.check(
        rolle <= t.rolle + 1e-6 && kraft <= fl(db) * fy + 1e-6,
        "8.3 · Biegedruck oder Haltekraft überschreitet Widerstand",
    );
    e.info(format!("8.1 · Fbt {:.3} kN · ab {:.2} mm · D erforderlich {:.2}, vorhanden {:.2} mm · Haltbeleg {:.3} kN",kraft/1000.,ab,rolle,t.rolle,q.halter_kn));
    if q.ring {
        e.check(
            q.naht_kn * 1000. >= kraft,
            "Ringnaht für Schubfluss oder Haltekraft zu schwach",
        );
        e.info(format!(
            "Naht nach dem Biegen · Bemessungswert {:.3} kN · η {:.4}",
            q.naht_kn,
            kraft / 1000. / q.naht_kn
        ))
    }
    anschluss(s, e, q, max[2] * fy)
}
