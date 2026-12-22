use super::*;
// Gleicher EC2-Streifen wie in betonwand/nachweis.rs.
#[derive(Clone, Copy, Serialize)]
struct Streifen {
    h: f64,
    b: f64,
    a: [f64; 2],
    c: [f64; 2],
    fcd: f64,
    fyd: f64,
}
#[derive(Serialize)]
struct Grenze {
    n: f64,
    m: f64,
    x: f64,
    eps_c: f64,
    eps_s: [f64; 2],
}
impl Streifen {
    // Druckrand gegenüber der gesuchten Zugseite. Bezug Mitte, Zug positiv.
    fn rand(&self, r: f64, seite: usize) -> Grenze {
        let h = self.h;
        let x = h * r / (1. - r);
        let eps_c = if x <= h {
            3.5
        } else {
            2. * x / (x - 3. * h / 7.)
        };
        let pl = (x * (1. - 2. / eps_c)).clamp(0., h);
        let u = x.min(h) - pl;
        let v = u / (x - pl);
        let tiefe = pl + u * (1. - v * v / 3.);
        let first = pl * pl / 2. + pl * u * (1. - v * v / 3.) + u * u * (0.5 - v * v / 4.);
        let mut n = -self.b * self.fcd * tiefe;
        let mut m = self.b * self.fcd * (tiefe * h / 2. - first);
        let mut eps_s = [0.; 2];
        for (i, s) in eps_s.iter_mut().enumerate() {
            let t = if i == seite { h - self.c[i] } else { self.c[i] };
            *s = eps_c * (t / x - 1.);
            let fs = (200. * *s).clamp(-self.fyd, self.fyd);
            let fc = self.fcd * (1. - (1. - (-*s).clamp(0., 2.) / 2.).powi(2));
            let kraft = (fs + fc) * self.a[i];
            n += kraft;
            m += kraft * (t - h / 2.);
        }
        Grenze {
            n: n / 1000.,
            m: if seite == 1 { m / 1e6 } else { -m / 1e6 },
            x,
            eps_c,
            eps_s,
        }
    }
    fn grenze(&self, n: f64, i: usize) -> Option<Grenze> {
        let (mut l, mut r) = (1e-8, 1. - 1e-10);
        if n >= self.rand(l, i).n || n <= self.rand(r, i).n {
            return None;
        }
        for _ in 0..52 {
            let x = (l + r) / 2.;
            if self.rand(x, i).n > n {
                l = x
            } else {
                r = x
            }
        }
        let g = self.rand((l + r) / 2., i);
        ((g.n - n).abs() < 1e-6 * n.abs().max(1.) && g.m.is_finite()).then_some(g)
    }
    // Ebene Dehnung e(z)=e0+k*z. Beton nur im Druck, Stahl verdrängt den Beton.
    fn gzg(&self, n: f64, m: f64, ec: f64) -> R<([f64; 2], f64, f64)> {
        let h = self.h;
        let z = [self.c[0] - h / 2., h / 2. - self.c[1]];
        let mut e = 0f64;
        let mut k = 0f64;
        for _ in 0..48 {
            let mut l = -h / 2.;
            let mut r = h / 2.;
            if k > 0. {
                r = (-e / k).clamp(l, r)
            } else if k < 0. {
                l = (-e / k).clamp(l, r)
            } else if e > 0. {
                r = l
            }
            let mut a = self.b * ec * (r - l);
            let mut b = self.b * ec * (r * r - l * l) / 2.;
            let mut c = self.b * ec * (r.powi(3) - l.powi(3)) / 3.;
            for (i, &v) in z.iter().enumerate() {
                let ea = self.a[i] * (200000. - if e + k * v <= 0. { ec } else { 0. });
                a += ea;
                b += ea * v;
                c += ea * v * v;
            }
            let det = a * c - b * b;
            if det <= 0. || !det.is_finite() {
                break;
            }
            let (fnn, fmm) = (n * 1e3, m * 1e6);
            if (a * e + b * k - fnn).abs() < 1e-5 * (1. + fnn.abs())
                && (b * e + c * k - fmm).abs() < 1e-5 * (1. + fmm.abs())
            {
                return Ok((
                    z.map(|x| 200000. * (e + k * x)),
                    ec * (k.abs() * h / 2. - e).max(0.),
                    k,
                ));
            }
            e = (c * fnn - b * fmm) / det;
            k = (a * fmm - b * fnn) / det;
        }
        Err("GZG-Gleichgewicht im gerissenen Streifen nicht konvergiert".into())
    }
}

impl Eingabe {
    fn schnitt(
        &self,
        i: usize,
        h: f64,
        e: f64,
        axis: Punkt,
        frame: [Punkt; 3],
        p: [f64; 8],
        uls: bool,
    ) -> R<(f64, Value)> {
        let a = dot(axis, frame[0]);
        let b = dot(axis, frame[1]);
        let n = a * a * p[0] + b * b * p[1] + 2. * a * b * p[2];
        let m = a * a * p[3] + b * b * p[4] + 2. * a * b * p[5];
        let mt = a * b * (p[4] - p[3]) + (a * a - b * b) * p[5];
        let v = a * p[6] + b * p[7];
        let s = Streifen {
            h,
            b: 1000.,
            a: self.stahl[i],
            c: [self.rand[i]; 2],
            fcd: self.fcd,
            fyd: self.fyd,
        };
        let mut eta = 0f64;
        let mut result = json!({"N":n,"M":m,"Mxy":mt,"V":v,"frame":frame,"axis":axis,"raw":p});
        if uls {
            let lo = s
                .grenze(n, 0)
                .ok_or("Normalkraft außerhalb der N-M-Tragfähigkeit")?;
            let hi = s.grenze(n, 1).ok_or("Keine zweite N-M-Grenze")?;
            if lo.m >= 0. || hi.m <= 0. {
                return Err("N-M-Bereich ohne Nullmoment".into());
            }
            eta = ((m + mt.abs()) / hi.m)
                .max((m - mt.abs()) / lo.m)
                .max(v.abs() / self.vrd[i]);
            result["limits"] = json!({"negative":lo,"positive":hi,"VRd":self.vrd[i]});
        } else {
            let (steel, concrete, curvature) = s.gzg(n, m, e)?;
            eta = eta
                .max(steel[0].abs() / self.sigma[0])
                .max(steel[1].abs() / self.sigma[0])
                .max(concrete / self.sigma[1]);
            result["service"] = json!({"steel":steel,"concrete":concrete,"curvature":curvature});
        }
        result["ratio"] = json!(eta);
        Ok((eta, result))
    }
    fn rechnen(&self, s: &System, m: &Netz, l: &Lauf) -> R<Value> {
        self.pruefen(s)?;
        let teile = self.teile(s)?;
        let b = teile[1].b;
        if ![
            self.qr,
            self.s_max,
            self.u_max,
            self.fcd,
            self.fyd,
            self.sigma[0],
            self.sigma[1],
            self.vrd[0],
            self.vrd[1],
        ]
        .iter()
        .all(|v| v.is_finite() && *v > 0.)
            || !(0. ..=50.).contains(&self.delta)
            || self.delta == 0.
            || !(1. ..=10.).contains(&self.gamma_r)
            || !(12. ..=50.).contains(&self.fck)
            || self.fcd > self.fck
            || self.fyd > 600.
            || self.sigma[1] > self.fck
            || self.beton.trim().len() < 10
        {
            return Err(
                "Baugrundwiderstand, Grenzwerte und belegte EC2-Parameter ergänzen.".into(),
            );
        }
        for (i, t) in teile.iter().enumerate() {
            if !t.material.starts_with(&format!("C{}/", self.fck))
                || !(1. ..t.b * 500.).contains(&self.rand[i])
                || !self.stahl[i]
                    .iter()
                    .all(|a| (1. ..=t.b * 40000.).contains(a))
            {
                return Err(format!(
                    "{} · Betonklasse, Bewehrung und Achsabstand prüfen.",
                    t.id
                ));
            }
        }
        let nodes = |id: &str| {
            m.schalen
                .iter()
                .filter(|x| x.2 == id)
                .flat_map(|x| x.0.iter().copied())
                .collect::<BTreeSet<_>>()
        };
        let base = nodes(&self.sohle);
        let wall = nodes(&self.wand);
        if base.intersection(&wall).count() < 2 || !base.is_subset(&m.lager) {
            return Err("Gemeinsame Fußkante und vollständige Bettung prüfen.".into());
        }
        let width = self.vorn + self.hinten;
        let centre = self.ort(self.laenge / 2., (self.hinten - self.vorn) / 2., -b / 2.);
        let mut rows = vec![];
        let mut offen = BTreeSet::<String>::new();
        if m.innenrotation {
            offen.insert("Veränderliche Biegung · GZG-Spannungen an Momentenextrema geprüft. Zwischenwerte, Drillanteile und zweiachsige Interaktion gesondert beurteilen.".into());
        }
        let mut cases: Vec<_> = m
            .design
            .iter()
            .map(|d| (&d.case, d.kind, &d.factors))
            .collect();
        for (names, kind) in [(&self.geo, "ULS_GEO"), (&self.upl, "UPL")] {
            for name in names {
                let k = s
                    .kombinationen
                    .iter()
                    .find(|k| &k.name == name)
                    .ok_or("Manuelle Kombination fehlt")?;
                if cases.iter().any(|d| d.0 == name)
                    || self.faelle().iter().any(|x| !k.faktoren.contains_key(x))
                    || k.faktoren.values().any(|f| *f < 0.)
                {
                    return Err(format!("{name} · eindeutige Situation und alle Faktoren einschließlich Null angeben."));
                }
                cases.push((&k.name, kind, &k.faktoren))
            }
        }
        for kind in [
            "ULS_GEO", "ULS_EQU", "ULS_STR", "SLS_CHAR", "SLS_QP", "SLS_FREQ", "UPL",
        ] {
            if !cases.iter().any(|c| c.1 == kind)
                && (kind != "UPL" || self.faelle().contains(&self.faelle[3]))
            {
                offen.insert(format!("{kind} fehlt"));
            }
        }
        for (name, kind, factors) in cases {
            if !matches!(
                kind,
                "ULS_STR" | "ULS_EQU" | "SLS_CHAR" | "SLS_QP" | "SLS_FREQ" | "ULS_GEO" | "UPL"
            ) {
                offen.insert(format!("{name} · {kind} gesondert untersuchen"));
                continue;
            }
            let j = m
                .faelle
                .iter()
                .position(|x| x == name)
                .ok_or("Kombination nicht gerechnet")?;
            let f = &l.faelle[j];
            let mut force = [0.; 3];
            let mut moment = [0.; 3];
            let mut min = f64::INFINITY;
            let mut max = f64::NEG_INFINITY;
            let mut settle = 0f64;
            for (slot, k) in m
                .lager
                .iter()
                .enumerate()
                .filter(|(_, k)| base.contains(*k))
            {
                let [x, y, z, mx, my, mz] = f.lager[slot];
                force = plus(force, [x, y, z]);
                moment = plus(
                    moment,
                    plus([mx, my, mz], kreuz(minus(m.punkte[*k], centre), [x, y, z])),
                );
                let u = -f.u[*k][2];
                settle = settle.max(u.abs());
                let bedding = teile[1].bettung.as_ref().unwrap();
                let p = (if bedding.nur_druck { u.max(0.) } else { u }) * bedding.ks;
                min = min.min(p);
                max = max.max(p);
            }
            let n = force[2];
            let shear = force[0].hypot(force[1]);
            let mx = dot(moment, self.x());
            let my = dot(moment, self.y());
            let mut row = json!({"case":name,"kind":kind,"factors":factors,"origin":centre,"reaction":force,"moment":moment,"pressureRange":[min,max],"maxVerticalMm":settle,"upliftMarginKN":n});
            let mut problems = BTreeSet::<String>::new();
            if min < -1e-5 {
                problems.insert("Zugfedern · Druckkontakt neu rechnen".into());
            }
            if n <= 0. {
                problems.insert("Auftrieb oder fehlende Druckresultierende".into());
            } else {
                let ey = mx / n;
                let ex = -my / n;
                let area = (width - 2. * ey.abs()).max(0.) * (self.laenge - 2. * ex.abs()).max(0.);
                let kern = 6. * (ey.abs() / width + ex.abs() / self.laenge);
                row["eccentricity"] = json!([ex, ey]);
                row["effectiveArea"] = json!(area);
                row["kernRatio"] = json!(kern);
                let edge = [n * self.laenge / 2. - my.abs(), n * width / 2. - mx.abs()];
                row["edgeMarginsKNm"] = json!(edge);
                if area <= 0. {
                    problems.insert("Resultierende auf oder außerhalb der Sohlenkante".into());
                } else if kind == "ULS_GEO" {
                    let rd = n * self.delta.to_radians().tan() / self.gamma_r;
                    row["geo"] = json!({"slidingEd":shear,"slidingRd":rd,"bearingEd":n/area,"bearingRd":self.qr,"slidingRatio":shear/rd,"bearingRatio":n/area/self.qr});
                    if shear > rd || n / area > self.qr {
                        problems.insert("Gleiten oder Grundbruchgrenze überschritten".into());
                    }
                }
                if kind.starts_with("SLS") {
                    let u = wall
                        .iter()
                        .map(|k| dot(f.u[*k], self.y()).abs())
                        .fold(0., f64::max);
                    row["horizontalMm"] = json!(u);
                    if u > self.u_max || settle > self.s_max {
                        problems.insert("Verformungsgrenze überschritten".into());
                    }
                }
            }
            if kind == "ULS_STR" || kind.starts_with("SLS") {
                let mut critical = [Value::Null, Value::Null];
                let mut peak = [-1.; 2];
                for (k, (ids, _, id)) in m.schalen.iter().enumerate() {
                    let i = if id == &self.wand {
                        0
                    } else if id == &self.sohle {
                        1
                    } else {
                        continue;
                    };
                    let axis = if i == 0 { Z } else { self.y() };
                    let feld = crate::fem::Verlauf::neu(m, f, k)?;
                    if m.orthotrop.contains_key(id) || ids.len() != 3 {
                        return Err(format!(
                            "{id} · EC2-Streifen erfordern ebene isotrope Dreiecksschalen."
                        ));
                    }
                    let [u, v, _] = feld.achsen;
                    let (a, b) = (dot(axis, u), dot(axis, v));
                    if (a * a + b * b - 1.).abs() > 1e-8 {
                        return Err(format!(
                            "{id} · Streifenrichtung liegt außerhalb der Schalenebene."
                        ));
                    }
                    let [o, p, q] = [0, 1, 2].map(|i| m.punkte[ids[i]]);
                    let ort = |[x, y]: [f64; 2]| {
                        std::array::from_fn(|j| o[j] + x * (p[j] - o[j]) + y * (q[j] - o[j]))
                    };
                    // Mt und M in den tatsächlichen Streifenachsen. Bei
                    // konstantem N sind die Grenzmomente gleichbleibend.
                    // M ± |Mt| wird durch die Extrema von M ± Mt abgedeckt.
                    let stellen = gleichungen::feld::stellen(&gleichungen::feld::DREIECK, |uv| {
                        let r = feld.bei(ort(uv));
                        let mut t = r;
                        t[3] = a * a * r[3] + b * b * r[4] + 2. * a * b * r[5];
                        t[4] = b * b * r[3] + a * a * r[4] - 2. * a * b * r[5];
                        t[5] = a * b * (r[4] - r[3]) + (a * a - b * b) * r[5];
                        t
                    })?;
                    for &(uv, _) in &stellen {
                        let xyz = ort(uv);
                        match self.schnitt(
                            i,
                            teile[i].b * 1000.,
                            teile[i].e_gpa * 1000.,
                            axis,
                            feld.achsen,
                            feld.bei(xyz),
                            kind == "ULS_STR",
                        ) {
                            Ok((eta, mut v)) => {
                                if eta > peak[i] {
                                    peak[i] = eta;
                                    v["element"] = json!(k);
                                    v["id"] = json!(id);
                                    v["nodes"] = json!(ids);
                                    v["xyzM"] = json!(xyz);
                                    v["barycentric"] = json!([1. - uv[0] - uv[1], uv[0], uv[1]]);
                                    v["stationsInTriangle"] = json!(stellen.len());
                                    critical[i] = v
                                }
                            }
                            Err(msg) => {
                                problems.insert(format!("{id} · {msg}"));
                            }
                        }
                    }
                }
                if peak.iter().any(|a| *a > 1.) {
                    problems.insert("EC2-Streifengrenze überschritten".into());
                }
                row["sections"] = json!(critical);
            }
            row["issues"] = json!(problems);
            rows.push(row);
        }
        let mut hyd = vec![];
        if self.wasser[0] != self.wasser[1] && self.hyd.is_empty() {
            offen.insert("HYD · Strömungsmodell und kritische Bodensäulen fehlen".into());
        }
        for c in &self.hyd {
            if c.beleg.trim().len() < 8
                || !(0.001..=500.).contains(&c.hoehe)
                || c.satt <= self.gw
                || c.satt > 40.
                || !(0. ..=500.).contains(&c.differenz)
                || !(1. ..=10.).contains(&c.dest)
                || !(0.01..=1.).contains(&c.stb)
            {
                return Err("HYD · Bodensäule, Potentialdifferenz und Faktoren prüfen".into());
            }
            let dst = c.differenz * self.gw * c.dest;
            let stb = c.hoehe * (c.satt - self.gw) * c.stb;
            hyd.push(json!({"column":c,"gradient":c.differenz/c.hoehe,"Sdst":dst,"Gstb":stb,"ratio":dst/stb,"exceeded":dst>stb}));
        }
        Ok(
            json!({"hyd":hyd,"wall":self.wand,"base":self.sohle,"input":self,"bands":self.bänder(s)?,"cases":rows,"missing":offen,"open":["Gesamtgeländebruch, Vollständigkeit der HYD-Säulen, Erosion, Bauphasen und Wasserwege separat","EC2 Querbewehrung, Scheibenschub, Rissweite, Verankerung und D-Bereiche offen","Kontaktmodell, Torsionswiderstand, Laststellungen und Mobilisierung prüfen"]}),
        )
    }
}
pub fn ausgabe(v: &Eingabe, s: &System, run: &str, m: &Netz, l: &Lauf) -> Value {
    let row = if run.is_empty() || run != s.bestaetigt || s.stuetzwand.as_ref() != Some(v) {
        json!({"block":"Bestätigung fehlt"})
    } else {
        v.rechnen(s, m, l).unwrap_or_else(|e| json!({"block":e}))
    };
    json!({"schema":"kionov.retaining-wall/1","run":run,"approval":false,"walls":[row]})
}
