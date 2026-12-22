//! N, My, Mz im Schwerpunkt. Basis [1, 2z/h, -2y/b] in lokalen STRUCT-Achsen.
use super::*;
type P = [f64; 3];
type Mat = [P; 3];
fn dot(a: P, b: P) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn plus(a: P, b: P, t: f64) -> P {
    std::array::from_fn(|i| a[i] + t * b[i])
}
fn norm(a: P) -> f64 {
    dot(a, a).sqrt()
}
fn punkt(q: &Schnitt, a: &Eisen) -> P {
    [1., 1. - 2. * a.y / q.h, 2. * a.x / q.b - 1.]
}
fn loese(mut a: Mat, mut b: P) -> Option<P> {
    let mass = a.iter().flatten().map(|x| x.abs()).fold(0., f64::max);
    for i in 0..3 {
        let k = (i..3).max_by(|&j, &k| a[j][i].abs().total_cmp(&a[k][i].abs()))?;
        a.swap(i, k);
        b.swap(i, k);
        let d = a[i][i];
        if d.abs() < 1e-12 * mass || d == 0. {
            return None;
        }
        a[i] = a[i].map(|x| x / d);
        b[i] /= d;
        for j in 0..3 {
            if i != j {
                let t = a[j][i];
                a[j] = plus(a[j], a[i], -t);
                b[j] -= t * b[i]
            }
        }
    }
    b.iter().all(|v| v.is_finite()).then_some(b)
}
fn clip(poly: &[P], e: P, limit: f64, oben: bool) -> Vec<P> {
    let mut out = vec![];
    let Some(&mut_a) = poly.last() else {
        return out;
    };
    let mut a = mut_a;
    for &b in poly {
        let (x, y) = (dot(e, a) - limit, dot(e, b) - limit);
        if (x <= 0.) != (y <= 0.) {
            out.push(plus(a, plus(b, a, -1.), x / (x - y)))
        }
        if (y <= 0.) == oben {
            out.push(b)
        }
        a = b;
    }
    out
}
fn beton(q: &Schnitt, e: f64, gzg: bool) -> (f64, f64) {
    if e > 0. {
        (0., 0.)
    } else if gzg {
        (e * q.ec, q.ec)
    } else if e <= -0.002 {
        (-q.fcd, 0.)
    } else {
        let t = 1. + e / 0.002;
        (q.fcd * (t * t - 1.), 1000. * q.fcd * t)
    }
}
fn innen(q: &Schnitt, e: P, gzg: bool) -> (P, Mat) {
    let mut kraft = [0.; 3];
    let mut tangent = [[0.; 3]; 3];
    let mut add = |p: P, a: f64, s: f64, k: f64| {
        for i in 0..3 {
            kraft[i] += p[i] * a * s;
            for j in 0..3 {
                tangent[i][j] += a * k * p[i] * p[j]
            }
        }
    };
    let rect = [[1., -1., -1.], [1., 1., -1.], [1., 1., 1.], [1., -1., 1.]];
    let druck = clip(&rect, e, 0., true);
    // Teilpolygone an den Materialgrenzen. Dreiecksregel vom Grad 3
    // integriert sowohl Moment als auch Tangente exakt je Polynomast.
    for teil in [
        clip(&druck, e, -0.002, true),
        clip(&druck, e, -0.002, false),
    ] {
        for i in 2..teil.len() {
            let (a, b, c) = (teil[0], teil[i - 1], teil[i]);
            let fl =
                ((b[1] - a[1]) * (c[2] - a[2]) - (c[1] - a[1]) * (b[2] - a[2])).abs() * q.b * q.h
                    / 8.;
            for (u, v, w) in [
                (1. / 3., 1. / 3., -27. / 48.),
                (0.6, 0.2, 25. / 48.),
                (0.2, 0.6, 25. / 48.),
                (0.2, 0.2, 25. / 48.),
            ] {
                let p = std::array::from_fn(|j| u * a[j] + v * b[j] + (1. - u - v) * c[j]);
                let (s, k) = beton(q, dot(p, e), gzg);
                add(p, w * fl, s, k)
            }
        }
    }
    for a in &q.stahl {
        let p = punkt(q, a);
        let eps = dot(e, p);
        let (c, k) = beton(q, eps, gzg);
        let mut s = eps * q.es;
        let mut t = q.es;
        if !gzg && s.abs() > q.fyd {
            s = s.signum() * q.fyd;
            t = 0.
        }
        add(p, a.a, s - c, t - k);
    }
    (kraft, tangent)
}
fn gleichgewicht(q: &Schnitt, last: P, gzg: bool) -> R<(P, f64)> {
    let mut e = [0.; 3];
    let mut ziel = 0.;
    let mut schritt = 0.25_f64;
    for _ in 0..100 {
        let next = (ziel + schritt).min(1.);
        let soll = last.map(|x| next * x);
        let mut trial = e;
        let mut ok = false;
        for _ in 0..44 {
            let (ist, k) = innen(q, trial, gzg);
            let r = plus(soll, ist, -1.);
            let err = norm(r);
            if err < 0.0001 + 1e-10 * norm(soll) {
                ok = true;
                break;
            }
            let Some(delta) = loese(k, r) else { break };
            let mut t = 1.;
            while t > 1e-6 {
                let neu = plus(trial, delta, t);
                if norm(neu) < 0.5 && norm(plus(soll, innen(q, neu, gzg).0, -1.)) < err {
                    trial = neu;
                    break;
                }
                t *= 0.5
            }
            if t <= 1e-6 {
                break;
            }
        }
        if ok {
            e = trial;
            ziel = next;
            if ziel == 1. {
                return Ok((e, norm(plus(last, innen(q, e, gzg).0, -1.))));
            }
            schritt = (schritt * 1.6).min(1. - ziel);
        } else {
            schritt *= 0.5;
            if schritt < 1e-6 {
                break;
            }
        }
    }
    Err(format!(
        "N–My–Mz · kein belastbares Gleichgewicht · letzter Lastanteil {} %",
        dez(ziel * 100.)
    ))
}
fn pruefe(q: &Schnitt, s: &Satz, e: &Eingabe, w: &mut Werte, info: String) -> R<()> {
    let last = [s.k[0] * 1000., s.k[4] * 2e6 / q.h, s.k[5] * 2e6 / q.b];
    let gzg = s.art != "ULS_STR";
    let (p, r) = gleichgewicht(q, last, gzg)?;
    let k = p[1].abs() + p[2].abs();
    let (min, max) = (p[0] - k, p[0] + k);
    let mut eps = 0f64;
    let mut zug = 0.;
    let mut druck = 0.;
    for st in &q.stahl {
        let x = dot(p, punkt(q, st));
        eps = eps.max(x.abs());
        if x > 0. {
            zug += st.a
        } else {
            druck += st.a
        }
    }
    let text=format!("ε₀ {} ‰ · Anteile z / −y {} / {} ‰ · Ecken {} bis {} ‰ · max |εs| {} ‰ · As Zug / Druck {} / {} mm² · skalierter Rest {} N · {info}",dez(p[0]*1000.),dez(p[1]*1000.),dez(p[2]*1000.),dez(min*1000.),dez(max*1000.),dez(eps*1000.),dez(zug),dez(druck),dez(r));
    if !gzg {
        let pivot = if max < 0. {
            -(min + (max - min) * 3. / 7.) / 0.002
        } else {
            0.
        };
        let eta = (-min / 0.0035).max(pivot).max(eps / q.eps);
        w.test("6.1 · N–My–Mz Dehnungsgrenzen", s, eta, text);
    } else {
        if s.art != "SLS_FREQ" {
            let charak = s.art == "SLS_CHAR";
            w.test(
                if charak {
                    "7.2 · Ebene Beton charakteristisch"
                } else {
                    "7.2 · Ebene Beton quasi-ständig"
                },
                s,
                (-min * q.ec).max(0.) / e.n(if charak { "sc" } else { "sq" })?,
                text.clone(),
            );
            if charak {
                w.test("7.2 · Ebene Stahl", s, eps * q.es / e.n("ss")?, text)
            }
        }
        if s.art != "SLS_CHAR" && zug > 0. {
            w.offen.insert(format!(
                "EC2 · geneigte Zugzone und Rissbreite separat prüfen · {}",
                s.text()
            ));
        }
    }
    Ok(())
}
pub(super) fn rechnen(
    q: &mut Schnitt,
    s: &Satz,
    e: &Eingabe,
    bl: &Blatt,
    f: &Feld,
    v: &Vorgabe,
    z: &Layout,
    w: &mut Werte,
    brutto: f64,
) -> R<()> {
    // Der einachsige Zweig spiegelt bei positivem My, hier reale Koordinaten verwenden.
    if s.k[4] > 0. {
        q.spiegeln()
    }
    if s.art != "ULS_STR" {
        return pruefe(q, s, e, w, "Zustand II".into());
    }
    let de = bl.land == "DE";
    let max = e
        .n("amax")?
        .min(if de { 0.08 * q.b * q.h } else { q.b * q.h });
    w.test(
        "9.2.1 · Höchstbewehrung",
        s,
        brutto / max,
        format!("As gesamt {} / {} mm²", dez(brutto), dez(max)),
    );
    let mut anteil = [0., 0.];
    let mut deck = [f64::INFINITY; 2];
    let mut d = [0.; 2];
    let mut reserve = vec![0.; q.stahl.len()];
    let abstand = |a: &Eisen| {
        [
            if s.k[4] > 0. { q.h - a.y } else { a.y },
            if s.k[5] < 0. { q.b - a.x } else { a.x },
        ]
    };
    let groesse = [q.h, q.b];
    let breite = [q.b, q.h];
    let schub = [s.k[2].abs() * 1000., s.k[1].abs() * 1000.];
    let arm = [e.n("z")?, e.n("zy")?];
    let cot = e.n("cot")?;
    let nu = e.n("nu")?;
    let acw = e.n("acw")?;
    if cot < e.n("cotmin")?
        || cot > e.n("cotmax")?
        || nu > 1.
        || acw > 1.25
        || e.n("rho")? >= 1.
        || de
            && (nu > 0.75 * (1.1 - e.n("fck")? / 500.).min(1.)
                || acw != 1.
                || cot < 1.
                || cot > if s.k[0] > 1e-8 { 1. } else { 1.2 })
    {
        return Err("Schubparameter und Winkel prüfen".into());
    }
    let mut eta = 0.;
    let mut req = 0.;
    let mut zusatz = String::new();
    for i in 0..2 {
        for st in &q.stahl {
            let y = abstand(st)[i];
            if y > groesse[i] / 2. {
                anteil[i] += st.a;
                d[i] += st.a * y
            } else {
                deck[i] = deck[i].min(y - st.d / 2.)
            }
        }
        if anteil[i] <= 0. {
            return Err("Keine wirksame Zuglage in einer Biegerichtung".into());
        }
        d[i] /= anteil[i];
        if arm[i] >= d[i]
            || de
                && (!deck[i].is_finite()
                    || arm[i] > (0.9 * d[i]).min((d[i] - 2. * deck[i]).max(d[i] - deck[i] - 30.)))
        {
            return Err("Hebelarm und Druckgurt beider Richtungen prüfen".into());
        }
        let mut min = e.n(if i == 0 { "amin" } else { "aminy" })?;
        if de {
            min =
                min.max(breite[i] * groesse[i].powi(2) * e.n("fctm")? / (6. * arm[i] * e.n("fyk")?))
        }
        w.test(
            if i == 0 {
                "9.2.1 · Zuglage My"
            } else {
                "9.2.1 · Zuglage Mz"
            },
            s,
            min / anteil[i],
            format!("As,min {} / {} mm²", dez(min), dez(anteil[i])),
        );
        let vmax = acw * breite[i] * arm[i] * nu * q.fcd / (cot + 1. / cot);
        eta += schub[i] / vmax;
        req += (schub[i] / (arm[i] * q.fyd * cot)).max(e.n("rho")? * breite[i]);
        let da = 0.5 * schub[i] * cot / q.fyd;
        zusatz += &format!(
            " · {} z {} mm · VRd,max {} kN · ΔAs {} mm²",
            ["Vz", "Vy"][i],
            dez(arm[i]),
            dez(vmax / 1000.),
            dez(da)
        );
        for (j, a) in q.stahl.iter().enumerate() {
            if abstand(a)[i] > groesse[i] / 2. {
                reserve[j] += da * a.a / anteil[i]
            }
        }
    }
    let mut sl = e.n("sl")?.min(e.n("sly")?);
    let t = s.k[3].abs() * 1e6;
    if t > 1e-3 {
        let te = e.n("te")?;
        let nut = e.n("nut")?;
        if te >= q.b.min(q.h) || nut > 1. || de && (nut > 0.525 || cot != 1.) {
            return Err("Torsion · Wanddicke, ν und Winkel prüfen".into());
        }
        let ak = (q.b - te) * (q.h - te);
        let u = 2. * (q.b + q.h - 2. * te);
        let tm = 2. * nut * acw * q.fcd * ak * te / (cot + 1. / cot);
        eta += t / tm;
        let at = t * u * cot / (2. * ak * q.fyd);
        for x in [te / 2., q.b - te / 2.] {
            for y in [te / 2., q.h - te / 2.] {
                let j = q
                    .stahl
                    .iter()
                    .position(|a| (a.x - x).abs() < 1e-6 && (a.y - y).abs() < 1e-6)
                    .ok_or("Torsion · Eckstab auf der Wandmittellinie fehlt")?;
                reserve[j] += at / 4.;
            }
        }
        req += t / (ak * q.fyd * cot);
        sl = sl.min(e.n("ts")?);
        w.test(
            "9.2.3 · Torsionslängsstäbe",
            s,
            (q.b.max(q.h) - te) / e.n("tl")?,
            format!("Eckabstand {} mm", dez(q.b.max(q.h) - te)),
        );
        zusatz += &format!(" · TRd,max {} kNm · As,T {} mm²", dez(tm / 1e6), dez(at));
        w.offen
            .insert("EC2 · Torsionsschluss und Eckverankerung fachlich prüfen".into());
    }
    w.test("6.2/6.3 · Vy + Vz + Mt", s, eta, zusatz.clone());
    let mut prev: Option<(i32, f64, [f32; 4])> = None;
    let mut ok = false;
    for (&x, &(i, r)) in &z.stellen {
        let dia = f.bereich(v, i).2.diameter as f64;
        if let Some((x0, d0, r0)) = prev {
            if s.x >= x0 as f64 - 1e-6
                && s.x <= x as f64 + 1e-6
                && !(s.seite.starts_with("links") && (s.x - x0 as f64).abs() < 1e-6)
                && !(s.seite.starts_with("rechts") && (s.x - x as f64).abs() < 1e-6)
            {
                ok = true;
                let ab = (x - x0) as f64;
                let ist = PI * dia.min(d0).powi(2) / (2. * ab);
                w.test(
                    "6.2/6.3 · gemeinsame Bügelreserve",
                    s,
                    req / ist,
                    format!(
                        "{}–{} mm · Summe {} / {} cm²/m",
                        x0,
                        x,
                        dez(req * 10.),
                        dez(ist * 10.)
                    ),
                );
                for rect in [r, r0] {
                    let breit = (rect[2] - rect[0]) as f64;
                    let hoch = (rect[3] - rect[1]) as f64;
                    w.test(
                        "9.2.2 · Bügel beide Richtungen",
                        s,
                        (ab / sl).max(breit / e.n("st")?).max(hoch / e.n("sty")?),
                        format!(
                            "Teilung {} · Schenkel {} / {} mm",
                            dez(ab),
                            dez(breit),
                            dez(hoch)
                        ),
                    );
                }
            }
        }
        prev = Some((x, dia, r));
    }
    if !ok {
        return Err("Bügelteilung fehlt".into());
    }
    for (a, abzug) in q.stahl.iter_mut().zip(reserve) {
        a.a -= abzug;
        if a.a <= 0. {
            return Err("Stabfläche durch V/T aufgebraucht".into());
        }
    }
    pruefe(q, s, e, w, zusatz)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unabhaengige_schiefe_ebene() {
        // Vollständig gedrückter Rechteckquerschnitt. Integrale der
        // normierten Koordinaten verschwinden, zweite Momente sind A/3.
        let mut q = Schnitt {
            b: 300.,
            h: 500.,
            ec: 33000.,
            es: 200000.,
            fcd: 17.,
            fyd: 435.,
            eps: 0.025,
            stahl: vec![],
        };
        let e = [-0.0007, 0.0002, -0.0001];
        let a = q.b * q.h;
        let c = 1. + 500. * e[0];
        let last = [
            q.fcd * a * (c * c - 1. + 250000. * (e[1] * e[1] + e[2] * e[2]) / 3.),
            q.fcd * a * 1000. * c * e[1] / 3.,
            q.fcd * a * 1000. * c * e[2] / 3.,
        ];
        let (ist, r) = gleichgewicht(&q, last, false).unwrap();
        assert!(norm(plus(ist, e, -1.)) < 1e-10 && r < 0.001);
        for (x, y, d) in [
            (50., 45., 20.),
            (232., 62., 16.),
            (37., 447., 25.),
            (238., 441., 28.),
        ] {
            q.stahl.push(Eisen {
                x,
                y,
                d,
                a: PI * d * d / 4.,
            });
        }
        let last = [-90000., -320000., 90000.];
        let (e, _) = gleichgewicht(&q, last, false).unwrap();
        // Unabhängige Mittelpunktsintegration mit 600 × 600 Teilflächen.
        let mut f = [0.; 3];
        for i in 0..600 {
            for j in 0..600 {
                let p = [
                    1.,
                    (i as f64 + 0.5) / 300. - 1.,
                    (j as f64 + 0.5) / 300. - 1.,
                ];
                let t = (1. + dot(p, e) * 500.).clamp(0., 1.);
                f = plus(f, p, q.fcd * (t * t - 1.) * a / 360000.);
            }
        }
        for st in &q.stahl {
            let p = punkt(&q, st);
            let eps = dot(p, e);
            let t = (1. + eps * 500.).clamp(0., 1.);
            f = plus(
                f,
                p,
                st.a * ((eps * q.es).clamp(-q.fyd, q.fyd) - q.fcd * (t * t - 1.)),
            );
        }
        assert!(norm(plus(f, last, -1.)) < 10.);
        assert!(gleichgewicht(&q, [1e9, 0., 0.], false).is_err());
    }
}
