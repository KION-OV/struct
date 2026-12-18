use super::*;
pub(super) struct Zug {
    pub u: f64,
    pub weg: f64,
    pub start: f64,
    pub ende: f64,
    pub front: f64,
}
impl Träger {
    // y measured downward from the upper edge, x in metres.
    pub(super) fn form(&self, g: Geo, x: f64) -> (f64, f64) {
        let [a, m, b] = self.profil;
        let f = m - (a + b) / 2.;
        let u = x / g.l;
        (
            a + (b - a) * u + 4. * f * u * (1. - u),
            (b - a + 4. * f * (1. - 2. * u)) / (g.l * 1000.),
        )
    }
    pub(super) fn lage(&self, g: Geo) -> R<()> {
        if self.gruppen.is_empty()
            || self.gruppen.len() > 16
            || ![
                self.rohr,
                self.rand,
                self.licht,
                self.anker,
                self.achse,
                self.anker_rand,
                self.radius,
            ]
            .into_iter()
            .all(|v| ok(v, 0.01, 100000.))
        {
            return Err(
                "1–16 Spannschritte sowie Rohr-, Anker-, Radius- und Abstandsangaben erforderlich"
                    .into(),
            );
        }
        let mut seiten = vec![];
        for q in &self.gruppen {
            if leer(&q.name)
                || self
                    .gruppen
                    .iter()
                    .filter(|v| v.name.trim() == q.name.trim())
                    .count()
                    != 1
                || !ok(q.kraft, 0.01, 100000.)
                || !q.schlupf.is_some_and(|x| ok(x, 0., 100.))
                || !ok(q.seite, 0., g.b / 2.)
                || (!q.paar && q.seite != 0.)
            {
                return Err("Schritte eindeutig benennen, Kraft je Kabel, Schlupf und symmetrische Seitenlage prüfen".into());
            }
            seiten.push(q.seite);
            if q.paar {
                seiten.push(-q.seite)
            }
        }
        seiten.sort_by(f64::total_cmp);
        if seiten
            .windows(2)
            .any(|w| w[1] - w[0] < (self.rohr + self.licht).max(self.achse))
            || seiten
                .iter()
                .any(|x| g.b / 2. - x.abs() < (self.rand + self.rohr / 2.).max(self.anker_rand))
        {
            return Err("Seitliche Rohr- oder Ankerabstände unterschritten".into());
        }
        let (a, p) = self.form(g, 0.);
        let (b, q) = self.form(g, g.l);
        let k = (q - p) / g.l;
        let x = if k == 0. { 0. } else { (-p / k).clamp(0., g.l) };
        let (y, t) = self.form(g, x);
        let cos = 1. / (1. + p.abs().max(q.abs()).powi(2)).sqrt();
        let d = self.rohr / (2. * cos);
        if p.abs().max(q.abs()) > 0.15
            || k.abs() * self.radius > (1. + t * t).powf(1.5)
            || [a, b]
                .iter()
                .any(|&v| !ok(v, self.anker_rand, g.h - self.anker_rand))
            || [a, b, y].iter().any(|&v| {
                !ok(
                    v,
                    d + self.rand.max(self.abstand[0] + self.licht),
                    g.h - d - self.rand.max(self.abstand[1] + self.licht),
                )
            })
            || seiten.len() as f64 * std::f64::consts::PI * d * d > 0.1 * g.a()
        {
            return Err("Rohrlage, Randlagen, Ankerzone, Krümmungsradius, Neigung ≤ 15 % und Abzug ≤ 10 % prüfen".into());
        }
        Ok(())
    }
    fn laenge(&self, g: Geo, x: f64) -> f64 {
        let p = self.form(g, 0.).1;
        let q = self.form(g, x).1;
        let f = |v: f64| 0.5 * (v * v.hypot(1.) + v.asinh());
        if (q - p).abs() < 1e-8 {
            x * (0.5 * (p + q)).hypot(1.)
        } else {
            x * (f(q) - f(p)) / (q - p)
        }
    }
    fn reib(&self, g: Geo, q: &Gruppe, x: f64) -> f64 {
        let start = if q.von_b { g.l } else { 0. };
        let winkel = (self.form(g, x).1.atan() - self.form(g, start).1.atan()).abs();
        self.mu * (winkel + self.k.unwrap() * (self.laenge(g, x) - self.laenge(g, start)).abs())
    }
    // Lösungsparameter u: nach dem Setzen F = Fjack exp(min(-r,r-u)).
    pub(super) fn spannen(&self, g: Geo, q: &Gruppe) -> R<Zug> {
        let n = 1024;
        let dx = g.l / n as f64;
        let dxs: Vec<_> = (0..n)
            .map(|i| {
                let x = (i as f64 + 0.5) * dx;
                (
                    self.reib(g, q, x),
                    dx * self.form(g, x).1.hypot(1.) * 1e6 * q.kraft / (self.ep * self.ap),
                )
            })
            .collect();
        let weg = dxs.iter().map(|(r, d)| (-r).exp() * d).sum::<f64>();
        let slip = q.schlupf.unwrap();
        if slip >= weg {
            return Err(format!("{} · Schlupf erreicht freien Dehnweg", q.name));
        }
        let mut lo = 0.;
        let mut hi = 64.;
        for _ in 0..64 {
            let u = (lo + hi) / 2.;
            let rest = dxs
                .iter()
                .map(|&(r, d)| (-r).min(r - u).exp() * d)
                .sum::<f64>();
            if weg - rest < slip {
                lo = u
            } else {
                hi = u
            }
        }
        let u = if slip == 0. { 0. } else { hi };
        let mut a = 0.;
        let mut b = g.l;
        for _ in 0..50 {
            let d = (a + b) / 2.;
            let x = if q.von_b { g.l - d } else { d };
            if 2. * self.reib(g, q, x) < u {
                a = d
            } else {
                b = d
            }
        }
        let wert = |x| self.kraft(g, q, x, u).1;
        Ok(Zug {
            u,
            weg,
            start: wert(0.),
            ende: wert(g.l),
            front: if q.von_b { g.l - b } else { b },
        })
    }
    pub(super) fn kraft(&self, g: Geo, q: &Gruppe, x: f64, u: f64) -> (f64, f64) {
        let r = self.reib(g, q, x);
        (q.kraft * (-r).exp(), q.kraft * (-r).min(r - u).exp())
    }
    pub(super) fn verluste(
        &self,
        g: Geo,
        x: f64,
        zuege: &[Zug],
        transfer: [f64; 2],
        dauer: [f64; 2],
        r: &Regeln,
    ) -> R<Verlust> {
        let (d, t) = self.form(g, x);
        let cos = 1. / t.hypot(1.);
        let e = d - g.h / 2.;
        let anzahl = self.gruppen.iter().map(Gruppe::anzahl).sum::<f64>();
        let ap = anzahl * self.ap;
        let loch = anzahl * std::f64::consts::PI * self.rohr.powi(2) / 4. / cos;
        let a = g.a() - loch;
        let ys = -loch * e / a;
        let i = g.i() - loch * (e * e + self.rohr.powi(2) / (16. * cos * cos)) - a * ys * ys;
        if i <= 0. {
            return Err("Nettoquerschnitt entartet".into());
        }
        let druck = |p: f64, z: f64| {
            let n = transfer[0] - p * cos;
            n / a + (transfer[1] - p * cos * e - n * ys) * (z - ys) / i
        };
        let mut sofort: Vec<f64> = vec![];
        let mut schritte = vec![];
        let mut sum = 0_f64;
        let mut eta = 0_f64;
        let mut zug = 0_f64;
        for (k, q) in self.gruppen.iter().enumerate() {
            let (vor, nach) = self.kraft(g, q, x, zuege[k].u);
            let p = nach * q.anzahl() * 1000.;
            let kurz = (druck(0., e) - druck(p, e)) * self.ep / self.ec0 * cos * cos;
            for s in &mut sofort {
                *s -= kurz
            }
            sofort.push(nach * 1000. / self.ap);
            let peak = sum + vor * q.anzahl() * 1000.;
            sum = self
                .gruppen
                .iter()
                .zip(&sofort)
                .map(|(v, s)| v.anzahl() * self.ap * s)
                .sum();
            let rand = |p| [druck(p, -g.h / 2.), druck(p, g.h / 2.)];
            for v in rand(peak).into_iter().chain(rand(sum)) {
                eta = eta.max(-v / (0.6 * self.fc0)).max(v / self.fct);
                zug = zug.max(v);
            }
            let sigma = q.kraft * 1000. / self.ap;
            eta = eta
                .max(sigma / (r.press[0] * self.fpk).min(r.press[1] * self.fp01))
                .max(q.kraft / self.anker);
            for &s in &sofort {
                eta = eta.max(s / (r.sofort[0] * self.fpk).min(r.sofort[1] * self.fp01))
            }
            schritte.push(json!({"group":q.name,"beforeSeatingKN":vor,"afterSeatingKN":nach,"shorteningEarlierMPa":kurz,"peakEdgesMPa":rand(peak),"lockedEdgesMPa":rand(sum),"lockedSteelMPa":sofort}));
        }
        let qp = |z: f64| (dauer[0] - sum * cos) / g.a() + (dauer[1] - sum * cos * e) * z / g.i();
        let sig = -qp(e);
        if sig < 0.
            || (-qp(-g.h / 2.)).max(-qp(g.h / 2.)) > r.druck[1] * self.fck
            || qp(-g.h / 2.).max(qp(g.h / 2.)) > self.fct
        {
            return Err(format!("x={x:.3} m · Gl. 5.46 außerhalb des linearen Bereichs, Zug am Kabel, Randzug oder Kriechgrenze prüfen"));
        }
        let alpha = self.ep / self.ec;
        let nenner = 1. + alpha * ap / g.a() * (1. + g.a() / g.i() * e * e) * (1. + 0.8 * self.phi);
        let cs = self.ep * self.schwinden * 1e-6 / nenner;
        let cc = alpha * self.phi * sig / nenner;
        let mut end = vec![];
        let mut details = vec![];
        for (k, q) in self.gruppen.iter().enumerate() {
            let s = sofort[k];
            let pi = s + alpha * (qp(e) - druck(sum, e)) * cos * cos;
            if !ok(pi, 0., self.fpk) {
                return Err("Anfangsspannung für Relaxation ungültig".into());
            }
            let mu = pi / self.fpk;
            let rel = pi
                * 0.66
                * self.rho
                * (9.1 * mu).exp()
                * (self.stunden / 1000.).powf(0.75 * (1. - mu))
                * 1e-5;
            let cr = 0.8 * rel / nenner;
            let wirksam = s - cs - cc - cr;
            if wirksam <= 0. {
                return Err(format!("{} · kein wirksamer Zug nach Verlusten", q.name));
            }
            let (vor, nach) = self.kraft(g, q, x, zuege[k].u);
            details.push(json!({"group":q.name,"count":q.anzahl(),"jackKN":q.kraft,"frictionKN":q.kraft-vor,"seatKN":vor-nach,"elasticKN":nach-s*self.ap/1000.,"initialMPa":s,"relaxationBaseMPa":pi,"freeRelaxationMPa":rel,"creepMPa":cc,"shrinkageMPa":cs,"relaxationMPa":cr,"finalMPa":wirksam,"effectiveKN":wirksam*self.ap/1000.}));
            end.push(wirksam)
        }
        let force = self
            .gruppen
            .iter()
            .zip(&end)
            .map(|(q, s)| q.anzahl() * self.ap * s)
            .sum::<f64>();
        Ok(Verlust {
            d,
            cos,
            end,
            eta,
            data: json!({"xM":x,"depthMm":d,"slope":t,"netArea":a,"netI":i,"centroidShiftMm":ys,"stages":schritte,"peakTensionMPa":zug,"transferRatio":eta,"P0KN":sum/1000.,"PmtKN":force/1000.,"qpCompressionMPa":sig,"denominator":nenner,"losses":details}),
        })
    }
}
pub(super) struct Verlust {
    pub d: f64,
    pub cos: f64,
    pub end: Vec<f64>,
    pub eta: f64,
    pub data: Value,
}
