mod ebene;
use super::*;
use crate::laengs::Bilanz;
use std::f64::consts::PI;
#[derive(Clone, Copy)]
struct Eisen {
    x: f64,
    y: f64,
    d: f64,
    a: f64,
}
struct Schnitt {
    b: f64,
    h: f64,
    fcd: f64,
    fyd: f64,
    es: f64,
    ec: f64,
    eps: f64,
    stahl: Vec<Eisen>,
}
struct Zustand {
    n: f64,
    m: f64,
    oben: f64,
    unten: f64,
}
impl Schnitt {
    // y ab Druckrand. Zug positiv. Integration in Teilintervallen mit
    // linearer Dehnung und höchstens quadratischer Betonspannung.
    fn zustand(&self, o: f64, u: f64, faktor: f64, gzg: bool) -> Zustand {
        let dehn = |y: f64| o + (u - o) * y / self.h;
        let beton = |e: f64| {
            if gzg {
                self.ec * e.min(0.)
            } else {
                -self.fcd * (1. - (1. + e.clamp(-0.002, 0.) / 0.002).powi(2))
            }
        };
        let mut n = 0.;
        let mut m = 0.;
        let mut add = |y: f64, k: f64| {
            n += k;
            m += k * (y - self.h / 2.)
        };
        let grenze = |e: f64| {
            if (u - o).abs() < 1e-16 {
                0.
            } else {
                (self.h * (e - o) / (u - o)).clamp(0., self.h)
            }
        };
        let mut y0 = 0.;
        for y1 in [grenze(-0.002), grenze(0.), self.h] {
            let t = (y1 - y0) / 2.;
            let mitte = y0 + t;
            for y in [mitte - t / 3f64.sqrt(), mitte + t / 3f64.sqrt()] {
                add(y, self.b * t * beton(dehn(y)))
            }
            y0 = y1
        }
        for s in &self.stahl {
            let e = dehn(s.y);
            let sigma = if gzg {
                self.es * e
            } else {
                (self.es * e).clamp(-self.fyd, self.fyd)
            };
            add(s.y, s.a * faktor * (sigma - beton(e)));
        }
        Zustand {
            n,
            m,
            oben: o,
            unten: u,
        }
    }
    fn d(&self) -> f64 {
        self.stahl.iter().map(|s| s.y).fold(0., f64::max)
    }
    fn grenze(&self, t: f64, faktor: f64) -> Zustand {
        // EC2 6.1, Bild 6.1: Drehpunkte C, B, A.
        let (o, u) = if t <= 1. {
            (-0.002 - 0.0015 * t, -0.002 + 0.002 * t)
        } else if t <= 2. {
            (-0.0035, (t - 1.) * (self.eps + 0.0035) * self.h / self.d())
        } else {
            let o = -0.0035 + (t - 2.) * (self.eps + 0.0035);
            (o, o + (self.eps - o) * self.h / self.d())
        };
        self.zustand(o, u, faktor, false)
    }
    fn trag(&self, n: f64, faktor: f64) -> Option<Zustand> {
        if self.grenze(0., faktor).n > n + 1e-5 || self.grenze(3., faktor).n < n - 1e-5 {
            return None;
        }
        let (mut a, mut b) = (0., 3.);
        for _ in 0..45 {
            let t = (a + b) / 2.;
            if self.grenze(t, faktor).n < n {
                a = t
            } else {
                b = t
            }
        }
        let z = self.grenze((a + b) / 2., faktor);
        ((z.n - n).abs() < 0.001).then_some(z)
    }
    fn spiegeln(&mut self) {
        for s in &mut self.stahl {
            s.y = self.h - s.y
        }
    }
    fn intervall(&mut self, n: f64, faktor: f64) -> Option<(f64, Zustand)> {
        let max = self.trag(n, faktor)?;
        self.spiegeln();
        let min = self.trag(n, faktor);
        self.spiegeln();
        Some((-min?.m, max))
    }
    // Elastischer Zustand II, Betonzug vollständig vernachlässigt.
    fn dienst(&self, n: f64, m: f64) -> R<Zustand> {
        let bei = |delta: f64| {
            let (mut a, mut b) = (-0.2, 0.2);
            for _ in 0..46 {
                let o = (a + b) / 2.;
                if self.zustand(o, o + delta, 1., true).n < n {
                    a = o
                } else {
                    b = o
                }
            }
            let o = (a + b) / 2.;
            self.zustand(o, o + delta, 1., true)
        };
        let (mut a, mut b) = (0., 0.05);
        if bei(0.).m > m + 0.01 {
            return Err("Unsymmetrische Normalkraft · umgekehrte Krümmung separat prüfen".into());
        }
        for _ in 0..48 {
            let t = (a + b) / 2.;
            if bei(t).m < m {
                a = t
            } else {
                b = t
            }
        }
        let z = bei((a + b) / 2.);
        if (z.n - n).abs() > 0.01 || (z.m - m).abs() > 1. {
            return Err("GZG · kein Gleichgewicht im elastischen Bereich".into());
        }
        Ok(z)
    }
    fn lagen(&self) -> (f64, f64, f64) {
        let mut zug = 0.;
        let mut druck = 0.;
        let mut moment = 0.;
        for s in &self.stahl {
            if s.y > self.h / 2. {
                zug += s.a;
                moment += s.a * s.y
            } else {
                druck += s.a
            }
        }
        (zug, druck, moment / zug)
    }
}
pub(super) fn station(
    e: &Eingabe,
    bl: &Blatt,
    f: &Feld,
    v: &Vorgabe,
    z: &Layout,
    l: &Bilanz,
    s: &Satz,
    w: &mut Werte,
) -> R<()> {
    if f.oeffnungen()
        .iter()
        .any(|(_, [a, b, ..])| s.x >= *a && s.x <= *b)
    {
        return Err("Aussparung · kein Vollquerschnitt".into());
    }
    let [b, h] = f.quelle.plan.section_mm.map(f64::from);
    let mut stahl = vec![];
    let mut brutto = 0.;
    let mut ids = vec![];
    for p in &l.stab {
        let a = PI * (p.d as f64 / 2.).powi(2);
        if s.x + 1e-6 >= p.von as f64 && s.x <= p.bis as f64 + 1e-6 {
            brutto += a
        }
        if s.x + 1e-6 >= p.ab as f64 && s.x <= p.ende as f64 + 1e-6 {
            ids.push(p.id.as_str());
            stahl.push(Eisen {
                x: p.x as f64,
                y: if s.k[4] > 0. {
                    h - p.y as f64
                } else {
                    p.y as f64
                },
                d: p.d as f64,
                a,
            })
        }
    }
    if stahl.is_empty() {
        return Err("Keine voll verankerten Stäbe · Auflager- und Endbereich prüfen".into());
    }
    let fck = e.n("fck")?;
    let gc = e.n("gc")?;
    let gs = e.n("gs")?;
    let acc = e.n("acc")?;
    let mut q = Schnitt {
        b,
        h,
        stahl,
        fcd: acc * fck / gc,
        fyd: e.n("fyk")? / gs,
        ec: e.n("ec")?,
        es: e.n("es")?,
        eps: e.n("eps")? / 1000.,
    };
    if !(12.0..=50.0).contains(&fck)
        || gc < 1.
        || gs < 1.
        || acc > 1.
        || q.es < 100000.
        || q.es > 250000.
        || q.ec < 10000.
        || q.ec > 60000.
        || q.eps < q.fyd / q.es
        || q.eps > 0.1
        || q.fyd <= q.fcd
        || e.n("fctm")? >= fck
    {
        return Err("Material außerhalb des Rechenbereichs · Normalbeton C12/15 bis C50/60, Stahl und Teilsicherheiten prüfen".into());
    }
    let sym = q.stahl.iter().all(|a| {
        q.stahl
            .iter()
            .any(|b| (a.x + b.x - q.b).abs() < 1e-6 && a.y == b.y && a.d == b.d)
    });
    if !sym || s.k[1].abs() > 1e-8 || s.k[5].abs() > 1e-8 {
        return ebene::rechnen(&mut q, s, e, bl, f, v, z, w, brutto);
    }
    let (az, ad, d) = q.lagen();
    if az <= 0. || !d.is_finite() {
        return Err("Kein wirksamer Stahl auf der Biegezugseite".into());
    }
    let n = s.k[0] * 1000.;
    let m = s.k[4].abs() * 1e6;
    if s.art != "ULS_STR" {
        return gzg(e, s, w, &q, n, m, d);
    }
    let de = bl.land == "DE";
    let amax = e.n("amax")?;
    if amax > b * h || e.n("amin")? > amax {
        return Err("Mindest- und Höchstbewehrung widersprüchlich".into());
    }
    let max = if de { amax.min(0.08 * b * h) } else { amax };
    w.test(
        "9.2.1 · Höchstbewehrung",
        s,
        brutto / max,
        format!("As gesamt inkl. Stöße {} / {} mm²", dez(brutto), dez(max)),
    );
    let min = if de {
        e.n("amin")?
            .max(b * h * h / 6. * e.n("fctm")? / (e.n("fyk")? * e.n("z")?))
    } else {
        e.n("amin")?
    };
    w.test(
        "9.2.1 · Mindestbewehrung",
        s,
        min / az,
        format!(
            "As,min {} / vorhanden {} mm² · d {} mm",
            dez(min),
            dez(az),
            dez(d)
        ),
    );
    // Der Schnitt mit höchster Momentenausnutzung muss nicht derjenige
    // mit größtem Bedarf nach Reservierung der Zusatzlängskraft sein.
    if let Some((lo, hi)) = q.intervall(n, 1.) {
        if m < lo - 1. || hi.m < 0. {
            w.fehler
                .insert(format!("EC2 · N/My außerhalb der Tragkurve · {}", s.text()));
        } else {
            w.test(
                if s.k[4] > 0. {
                    "6.1 · N/My Zug oben"
                } else {
                    "6.1 · N/My Zug unten"
                },
                s,
                m / hi.m.max(1e-9),
                format!(
                    "Vor Reservierung · MRd bei N {} bis {} kNm in Biegerichtung · d {} mm",
                    dez(lo / 1e6),
                    dez(hi.m / 1e6),
                    dez(d)
                ),
            );
        }
    } else {
        w.fehler
            .insert(format!("EC2 · N außerhalb des Tragbereichs · {}", s.text()));
    }
    let schub = quer(e, s, w, &mut q, f, v, z, d, de)?;
    if n.abs() > 1e-5 {
        let grenze = q.grenze(if n > 0. { 3. } else { 0. }, 1.).n;
        w.test(
            "6.1 · Normalkraftgrenze",
            s,
            n / grenze,
            format!(
                "Axialer Grenzwert {} kN · Moment separat im N-M-Intervall",
                dez(grenze / 1000.)
            ),
        );
    }
    let Some((unten, oben)) = q.intervall(n, 1.) else {
        w.fehler.insert(format!(
            "EC2 · Normalkraft außerhalb des Tragbereichs · {}",
            s.text()
        ));
        return Ok(());
    };
    if m < unten - 1. || oben.m < 0. {
        w.fehler.insert(format!(
            "EC2 · Moment außerhalb N-M-Intervall · {}",
            s.text()
        ));
        return Ok(());
    }
    let passt = |q: &mut Schnitt, r: f64| {
        q.intervall(n, r)
            .is_some_and(|(lo, hi)| lo <= m + 0.01 && hi.m >= m - 0.01)
    };
    let (mut lo, mut hi) = (0., 1.);
    while hi < 8. && !passt(&mut q, hi) {
        hi *= 2.
    }
    let (za, da, _) = q.lagen();
    let bedarf = if passt(&mut q, hi) {
        for _ in 0..26 {
            let t = (lo + hi) / 2.;
            if passt(&mut q, t) {
                hi = t
            } else {
                lo = t
            }
        }
        format!(
            "As erforderlich bei gleichem Lagenverhältnis inkl. Reservierung {} / {} mm²",
            dez((za * hi + az - za).max(min)),
            dez(da * hi + ad - da)
        )
    } else {
        "As-Bedarf außerhalb Suchbereich".into()
    };
    let eta = if m == 0. { 0. } else { m / oben.m.max(1e-9) };
    w.test(if s.k[4]>0.{"6.1/6.2 · mit Zusatzkraft oben"}else{"6.1/6.2 · mit Zusatzkraft unten"},s,eta,format!("{} · fcd {} · fyd {} MPa · Randdehnungen {} / {} ‰ · MRd bei N {} bis {} kNm · As Zug-/Gegenseite {} / {} mm² · {} · {}",ids.join(", "),dez(q.fcd),dez(q.fyd),dez(1000.*oben.oben),dez(1000.*oben.unten),dez(unten/1e6),dez(oben.m/1e6),dez(az),dez(ad),bedarf,schub));
    Ok(())
}

// Bügel über alle an der Station anschließenden Teilungen prüfen.
fn quer(
    e: &Eingabe,
    s: &Satz,
    w: &mut Werte,
    q: &mut Schnitt,
    f: &Feld,
    v: &Vorgabe,
    z: &Layout,
    d: f64,
    de: bool,
) -> R<String> {
    let cot = e.n("cot")?;
    let arm = e.n("z")?;
    let nu = e.n("nu")?;
    let acw = e.n("acw")?;
    let vq = s.k[2].abs() * 1000.;
    let t = s.k[3].abs() * 1e6;
    let fc = e.n("fck")?;
    if arm >= d
        || nu > 1.
        || acw > 1.25
        || cot < e.n("cotmin")?
        || cot > e.n("cotmax")?
        || e.n("rho")? >= 1.
    {
        return Err(
            "Hebelarm, Druckstrebe oder Mindestbewehrungsgrad außerhalb der Eingabegrenzen".into(),
        );
    }
    if de {
        let c = q
            .stahl
            .iter()
            .filter(|a| a.y < q.h / 2.)
            .map(|a| a.y - a.d / 2.)
            .fold(f64::INFINITY, f64::min);
        let grenze = (d - 2. * c).max(d - c - 30.).min(0.9 * d);
        if !grenze.is_finite()
            || arm > grenze + 1e-6
            || nu > 0.75 * (1.1 - fc / 500.).min(1.)
            || acw != 1.
            || cot < 1.
            || cot > if s.k[0] > 1e-8 { 1. } else { 1.2 }
        {
            return Err(format!("DE 6.2.3 · vereinfachter Ansatz nicht erfüllt · z ≤ {} mm, ν1, αcw, cot θ und Druckgurt prüfen",dez(grenze)));
        }
    }
    let vmax = acw * q.b * arm * nu * q.fcd / (cot + 1. / cot);
    let av = vq / (arm * q.fyd * cot);
    let mut eta = vq / vmax;
    let mut at = 0.;
    let mut laengs = 0.;
    let mut sl = e.n("sl")?;
    let mut torsion = String::new();
    if t > 1e-3 {
        let te = e.n("te")?;
        let nut = e.n("nut")?;
        if te >= q.b.min(q.h)
            || nut > 1.
            || q.stahl.len() != 4
            || q.stahl.iter().any(|a| {
                (a.x.min(q.b - a.x) - te / 2.).abs() > 1e-6
                    || (a.y.min(q.h - a.y) - te / 2.).abs() > 1e-6
            })
            || de && (nut > 0.525 || cot != 1.)
        {
            return Err("6.3 · erforderlich sind vier symmetrische Eckstäbe auf der Wandmittellinie, gültige Wanddicke und ν. DE hier mit cot θ = 1.".into());
        }
        let ak = (q.b - te) * (q.h - te);
        let u = 2. * (q.b + q.h - 2. * te);
        let tm = 2. * nut * acw * q.fcd * ak * te / (cot + 1. / cot);
        eta += t / tm;
        at = t / (2. * ak * q.fyd * cot);
        laengs = t * u * cot / (2. * ak * q.fyd);
        sl = sl.min(e.n("ts")?);
        w.test(
            "9.2.3 · Torsionslängsstäbe",
            s,
            (q.b.max(q.h) - te) / e.n("tl")?,
            format!("größter Abstand {} mm", dez(q.b.max(q.h) - te)),
        );
        torsion = format!(
            " · Ak {} mm² · uk {} mm · TRd,max {} kNm · Asl,T {} mm² · je Schenkel {} cm²/m",
            dez(ak),
            dez(u),
            dez(tm / 1e6),
            dez(laengs),
            dez(at * 10.)
        );
        w.offen
            .insert("EC2 · Torsion · Schließform und Eckverankerungen gesondert bestätigen".into());
    }
    w.test(
        "6.2/6.3 · Druckstrebe V/T",
        s,
        eta,
        format!(
            "z {} mm · cot θ {} · VRd,max {} kN{}",
            dez(arm),
            dez(cot),
            dez(vmax / 1000.),
            torsion
        ),
    );
    let amin = e.n("rho")? * q.b;
    let bedarf = av.max(amin) + 2. * at;
    let mut prev: Option<(i32, f64, f64)> = None;
    let mut gefunden = false;
    for (&x, &(i, r)) in &z.stellen {
        let a = f.bereich(v, i).2;
        let dia = a.diameter as f64;
        let quer = (r[2] - r[0]) as f64;
        if let Some((x0, d0, q0)) = prev {
            if s.x >= x0 as f64 - 1e-6
                && s.x <= x as f64 + 1e-6
                && !(s.seite.starts_with("links") && (s.x - x0 as f64).abs() < 1e-6)
                && !(s.seite.starts_with("rechts") && (s.x - x as f64).abs() < 1e-6)
            {
                gefunden = true;
                let ab = (x - x0) as f64;
                let ist = PI * dia.min(d0).powi(2) / (2. * ab);
                w.test(
                    "6.2/6.3 · Bügel",
                    s,
                    bedarf / ist,
                    format!(
                        "{}–{} mm · Asw/s V {} · min {} · gesamt {} / vorhanden {} cm²/m{}",
                        x0,
                        x,
                        dez(10. * av),
                        dez(10. * amin),
                        dez(10. * bedarf),
                        dez(10. * ist),
                        torsion
                    ),
                );
                w.test(
                    "9.2.2 · Bügelteilung",
                    s,
                    (ab / sl).max(quer.max(q0) / e.n("st")?),
                    format!(
                        "längs {} / {} · quer {} / {} mm",
                        dez(ab),
                        dez(sl),
                        dez(quer.max(q0)),
                        dez(e.n("st")?)
                    ),
                );
            }
        }
        prev = Some((x, dia, quer));
    }
    if !gefunden {
        w.offen
            .insert(format!("EC2 · Bügel im Randbereich prüfen · {}", s.text()));
    }
    let zug = 0.5 * vq * cot / q.fyd;
    let az = q.lagen().0;
    for a in &mut q.stahl {
        let reserve = laengs / 4. + if a.y > q.h / 2. { zug * a.a / az } else { 0. };
        if reserve >= a.a {
            w.fehler.insert(format!(
                "EC2 · Zusatzlängskraft übersteigt Stahlfläche · {}",
                s.text()
            ));
            return Err("Keine verbleibende Fläche für Biegung".into());
        }
        a.a -= reserve;
    }
    Ok(format!(
        "Reserviert · ΔAs,V {} mm² · As,T {} mm²",
        dez(zug),
        dez(laengs)
    ))
}
fn gzg(e: &Eingabe, s: &Satz, w: &mut Werte, q: &Schnitt, n: f64, m: f64, d: f64) -> R<()> {
    if s.k[3].abs() > 1e-8 {
        w.offen
            .insert("EC2 · GZG mit Torsion · Schubrisse separat untersuchen".into());
    }
    let z = q.dienst(n, m)?;
    let dehn = |y: f64| z.oben + (z.unten - z.oben) * y / q.h;
    let sc = (-q.ec * z.oben).max(0.);
    let ss = q.stahl.iter().map(|a| q.es * dehn(a.y)).fold(0., f64::max);
    let info = format!(
        "Zustand II · ε {} / {} ‰ · σc {} · σs {} MPa",
        dez(z.oben * 1000.),
        dez(z.unten * 1000.),
        dez(sc),
        dez(ss)
    );
    if s.art == "SLS_CHAR" {
        w.test(
            "7.2 · Beton charakteristisch",
            s,
            sc / e.n("sc")?,
            info.clone(),
        );
        w.test("7.2 · Stahl charakteristisch", s, ss / e.n("ss")?, info);
        return Ok(());
    }
    if s.art == "SLS_QP" {
        w.test(
            "7.2 · Beton quasi-ständig",
            s,
            sc / e.n("sq")?,
            info.clone(),
        );
    }
    if ss <= 1e-8 {
        return Ok(());
    }
    let x = (-z.oben * q.h / (z.unten - z.oben)).clamp(0., q.h);
    if !x.is_finite() || z.oben >= 0. {
        return Err("GZG · vollständig gezogener Querschnitt".into());
    }
    let heff = (2.5 * (q.h - d)).min((q.h - x) / 3.).min(q.h / 2.);
    let mut st: Vec<_> = q.stahl.iter().filter(|a| a.y >= q.h - heff).collect();
    st.sort_by(|a, b| a.x.total_cmp(&b.x));
    if st.len() < 2 || st.iter().any(|a| a.y != st[0].y || a.d != st[0].d) {
        return Err(
            "7.3 · eine einheitliche Zuglage mit mindestens zwei Stäben erforderlich".into(),
        );
    }
    let phi = st[0].d;
    let c = q.h - st[0].y - phi / 2.;
    let grenze = e.n("sr")?.min(5. * (c + phi / 2.));
    if st.windows(2).any(|p| p[1].x - p[0].x > grenze) {
        return Err("7.3 · Stababstand für Gleichung 7.11 zu groß".into());
    }
    let a = st.iter().map(|a| a.a).sum::<f64>();
    let rho = a / (q.b * heff);
    let kt = e.n("kt")?;
    let fct = e.n("fct")?;
    if kt > 1. || rho >= 1. || fct > e.n("fck")? {
        return Err("7.3 · kt, ρeff oder fct,eff prüfen".into());
    }
    let diff = ((ss - kt * fct / rho * (1. + q.es / q.ec * rho)).max(0.6 * ss)) / q.es;
    let sr = e.n("k3")? * c + e.n("k124")? * phi / rho;
    let zwang = match &e.zwang {
        Some(p) => p.zusatz(s.x, s.k[4] > 0.)?,
        None => 0.,
    };
    let wk = sr * (diff + zwang);
    if e.zwang.is_some() {
        w.test(
            "7.3.4 · Stahl mit Zwang",
            s,
            (ss + zwang * q.es) / e.n("fyk")?,
            format!(
                "σs {} MPa + εZ,II {} ‰ × Es {} MPa",
                dez(ss),
                dez(zwang * 1000.),
                dez(q.es)
            ),
        );
    } else {
        w.test(
            "7.3.2 · Mindestbewehrung",
            s,
            e.n("rissmin")? / a,
            format!(
                "As,eff {} mm² · Projektminimum {} mm²",
                dez(a),
                dez(e.n("rissmin")?)
            ),
        );
    }
    let zusatz = if e.zwang.is_some() {
        format!(" · zusätzlich εZ,II {} ‰", dez(zwang * 1000.))
    } else {
        String::new()
    };
    w.test(
        if s.art == "SLS_FREQ" {
            "7.3.4 · Riss häufig"
        } else {
            "7.3.4 · Riss quasi-ständig"
        },
        s,
        wk / e.n("wk")?,
        format!(
            "{info} · x {} · hc,eff {} mm · ρeff {} % · Δε {} ‰{zusatz} · sr,max {} mm · wk {} / {} mm",
            dez(x),
            dez(heff),
            dez(100. * rho),
            dez(diff * 1000.),
            dez(sr),
            dez(wk),
            dez(e.n("wk")?)
        ),
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unabhaengiges_moment_und_zustand_ii() {
        // Geschlossene Integration bei x=100 mm, Zuglage im Fließplateau.
        let kraft = 300. * 100. * 20. * 17. / 21.;
        let a = kraft / 400.;
        let q = Schnitt {
            b: 300.,
            h: 500.,
            es: 200000.,
            ec: 30000.,
            eps: 0.025,
            fcd: 20.,
            fyd: 400.,
            stahl: vec![Eisen {
                x: 150.,
                y: 450.,
                a,
                d: 20.,
            }],
        };
        let g = q.trag(0., 1.).unwrap();
        assert!((g.m - kraft * (450. - 100. * 99. / 238.)).abs() < 0.01);
        assert!((g.oben + 0.0035).abs() < 1e-10);
        // Dreieckige Druckzone, Schwerpunkt bei x/3.
        let na = a * q.es / q.ec;
        let x = ((na * na + 2. * q.b * na * 450.).sqrt() - na) / q.b;
        let sigma = 100e6 / (a * (450. - x / 3.));
        let z = q.dienst(0., 100e6).unwrap();
        assert!(((z.oben + 0.9 * (z.unten - z.oben)) * q.es - sigma).abs() < 1e-5);
        let n = q.grenze(0.45, 1.).n;
        let zz = q.trag(n, 1.).unwrap();
        assert!((zz.n - n).abs() < 0.001 && zz.unten < 0.);
    }
}

/// Zustand II. Ergebnis in der Reihenfolge der übergebenen Positionen.
/// Beton oben/unten druckpositiv, Betonstahl zugpositiv.
pub(crate) fn wechselspannung(
    e: &Eingabe,
    b: f64,
    h: f64,
    staebe: &[&crate::laengs::Position],
    s: &Satz,
) -> R<([f64; 2], Vec<f64>)> {
    let stahl: Vec<_> = staebe
        .iter()
        .map(|p| Eisen {
            x: p.x as f64,
            y: p.y as f64,
            d: p.d as f64,
            a: PI * (p.d as f64).powi(2) / 4.,
        })
        .collect();
    if stahl.is_empty()
        || stahl.iter().any(|a| {
            !stahl
                .iter()
                .any(|t| t.x + a.x == b && t.y == a.y && t.d == a.d)
        })
    {
        return Err(
            "Für den einachsigen Wechsel sind symmetrische Stäbe zur Stegmitte erforderlich."
                .into(),
        );
    }
    let mut q = Schnitt {
        b,
        h,
        stahl,
        fcd: 0.,
        fyd: 0.,
        ec: e.n("ec")?,
        es: e.n("es")?,
        eps: 0.,
    };
    let n = 1000. * s.k[0];
    let m = -1e6 * s.k[4];
    // Die Lage des Krümmungsnullpunkts hängt bei unsymmetrischen
    // Ober- und Unterlagen auch von N ab. Beide Orientierungen zulassen.
    let z = match q.dienst(n, m) {
        Ok(x) => x,
        Err(_) => {
            for a in &mut q.stahl {
                a.y = h - a.y;
            }
            let mut u = q.dienst(n, -m)?;
            std::mem::swap(&mut u.oben, &mut u.unten);
            u
        }
    };
    Ok((
        [z.oben, z.unten].map(|x| (-x * q.ec).max(0.)),
        staebe
            .iter()
            .map(|p| q.es * (z.oben + (z.unten - z.oben) * p.y as f64 / h))
            .collect(),
    ))
}
