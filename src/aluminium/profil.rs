use super::*;
#[derive(Debug, Serialize)]
pub(super) struct Profil {
    pub l: f64,
    pub h: f64,
    pub b: f64,
    pub t: f64,
    pub tf: f64,
    pub d: f64,
    pub duenn: f64,
    pub a: f64,
    pub iy: f64,
    pub iz: f64,
    pub j: f64,
    pub wy: f64,
    pub wz: f64,
    pub av: [f64; 2],
    pub form: String,
    pub art: &'static str,
    pub teile: Vec<(&'static str, f64, bool)>,
}
impl Profil {
    pub fn lesen(k: &Körper) -> R<Self> {
        if k.kaltprofil.is_some() || k.beton_gurt.is_some() {
            return Err("Kaltprofil oder Plattenbalken kann nicht zugleich als Aluminiumquerschnitt bemessen werden.".into());
        }
        let [u, v] = k.punkte.ok_or("Stabachse fehlt")?;
        let l = norm(minus(v, u));
        let (b, h) = (k.b * 1000., k.h * 1000.);
        let [a, iy, iz, j, _] = k.stabwerte()?;
        let (a, iy, iz, j) = (a * 1e6, iy * 1e12, iz * 1e12, j * 1e12);
        let q = json!(k.stahlprofil);
        let form = q["form"].as_str().unwrap_or("Voll").to_string();
        let mut t = q["steg_mm"].as_f64().unwrap_or_default();
        let mut tf = t;
        let r = q["innenradius_mm"].as_f64().unwrap_or_default();
        let mut teile = vec![];
        let (art, av) = match form.as_str() {
            "Voll" => {
                t = b.min(h);
                tf = t;
                ("Voll", [a * 0.8; 2])
            }
            "Walz" | "Geschweisst" => {
                tf = q["gurt_mm"].as_f64().ok_or("Gurtdicke fehlt")?;
                teile.push(("Steg", (h - 2. * tf) / t, false));
                teile.push(("Gurt", (b - t) / (2. * tf), true));
                ("I", [2. * tf * (b - t), (h - 2. * tf) * t])
            }
            "KastenKalt" | "KastenWarm" => {
                teile.push(("Seitenwand", (h - 2. * t) / t, false));
                teile.push(("Gurt", (b - 2. * t) / t, false));
                (
                    "RHS",
                    [2. * t * (b - 2. * (r + t)), 2. * t * (h - 2. * (r + t))],
                )
            }
            "RohrKalt" | "RohrWarm" => {
                teile.push(("Rohr", 3. * ((b - t) / t).sqrt(), false));
                ("CHS", [a * 0.6; 2])
            }
            _ => return Err("Profil nicht unterstützt".into()),
        };
        if ![t, tf, l, av[0], av[1]].into_iter().all(positiv) || !q["katalog"].is_null() {
            return Err("Freie Profilgeometrie ohne Stahlkatalog und mit positiven Schubflächen erforderlich".into());
        }
        Ok(Self {
            l,
            h,
            b,
            t,
            tf,
            d: t.max(tf),
            duenn: t.min(tf),
            a,
            iy,
            iz,
            j,
            wy: 2. * iy / h,
            wz: 2. * iz / b,
            av,
            form,
            art,
            teile,
        })
    }
}
pub(super) fn katalog() -> Vec<Legierung> {
    let alle = "EP ET ER/B";
    [
        ("5083", "O/H111", alle, "B", 200, [110, 270, 110, 270]),
        ("5754", "O/H111", alle, "B", 25, [80, 180, 80, 180]),
        ("6060", "T5", alle, "B", 5, [120, 160, 50, 80]),
        ("6060", "T6", alle, "A", 15, [140, 170, 60, 100]),
        ("6060", "T66", alle, "A", 3, [160, 215, 65, 110]),
        ("6063", "T6", alle, "A", 25, [160, 195, 65, 110]),
        ("6063", "T66", alle, "A", 10, [200, 245, 75, 130]),
        ("6005A", "T6", "EP/O ER/B", "A", 5, [225, 270, 115, 165]),
        ("6005A", "T6", "EP/H ET", "A", 5, [215, 255, 115, 165]),
        ("6082", "T6", "EP", "A", 5, [250, 290, 125, 185]),
        ("6082", "T6", "ER/B", "A", 20, [250, 295, 125, 185]),
        ("6082", "T4", alle, "B", 25, [110, 205, 100, 160]),
        ("7020", "T6", alle, "A", 15, [290, 350, 205, 280]),
    ]
    .into_iter()
    .map(|(aw, z, p, k, b, [f, u, fw, uw])| Legierung {
        aw: aw.into(),
        zustand: z.into(),
        produkt: p.into(),
        klasse: k.into(),
        bis: b as f64,
        f0: f as f64,
        fu: u as f64,
        f0w: fw as f64,
        fuw: uw as f64,
        katalog: format!("3.2b · {aw} {z} · {p} ≤ {b} mm"),
    })
    .collect()
}
impl Legierung {
    pub(super) fn pruefen(&self, p: &Profil) -> R<()> {
        if !self.katalog.is_empty() && !katalog().contains(self) {
            return Err("Katalogwerte verändert. Neu wählen oder als Projektwert belegen".into());
        }
        if !matches!(
            self.aw.as_str(),
            "5083"
                | "5454"
                | "5754"
                | "6005A"
                | "6060"
                | "6061"
                | "6063"
                | "6082"
                | "6106"
                | "7020"
        ) || offen(&self.zustand)
            || offen(&self.produkt)
            || !matches!(self.klasse.as_str(), "A" | "B")
            || !(p.d..=250.).contains(&self.bis)
            || ![self.f0, self.fu, self.f0w, self.fuw]
                .iter()
                .all(|v| (20.0..=500.).contains(v))
            || self.f0 >= self.fu
            || self.f0w > self.f0
            || self.fuw > self.fu
            || self.f0w >= self.fuw
        {
            return Err(
                "Legierung, Zustand, Produkt, Dickenbereich, Knickklasse und Festigkeiten prüfen"
                    .into(),
            );
        }
        if !self.katalog.is_empty()
            && !self.produkt.split_whitespace().any(|k| match p.art {
                "Voll" => k == "ER/B",
                "I" => matches!(k, "EP" | "EP/O"),
                _ => matches!(k, "EP" | "EP/H" | "ET"),
            })
        {
            return Err("Produktform passt nicht zur Geometrie".into());
        }
        Ok(())
    }
}
#[derive(Debug, Serialize)]
pub(super) struct Klasse {
    pub nummer: u8,
    pub rho: f64,
    pub eps: f64,
    pub teile: Vec<Value>,
}
impl Profil {
    pub fn klasse(&self, w: &Legierung, naht: bool) -> Klasse {
        let eps = (250. / w.f0).sqrt();
        let mut k = Klasse {
            nummer: 1,
            rho: 1.,
            eps,
            teile: vec![],
        };
        for &(name, beta, frei) in &self.teile {
            let [a, b, c, c1, c2] = match (w.klasse.as_str(), naht, frei) {
                ("A", false, false) => [11., 16., 22., 32., 220.],
                ("A", false, true) => [3., 4.5, 6., 10., 24.],
                ("B", true, false) => [10., 13.5, 15., 25., 150.],
                ("B", true, true) => [3., 3.5, 4., 8., 16.],
                (_, _, false) => [
                    if naht { 9. } else { 13. },
                    if naht { 13. } else { 16.5 },
                    18.,
                    29.,
                    198.,
                ],
                (_, _, true) => [
                    if naht { 2.5 } else { 3.5 },
                    if naht { 4. } else { 4.5 },
                    5.,
                    9.,
                    20.,
                ],
            };
            let u = beta / eps;
            let n = 1 + [a, b, c].iter().filter(|&&v| u > v).count() as u8;
            let rho = if n == 4 {
                (c1 / u - c2 / u.powi(2)).min(1.)
            } else {
                1.
            };
            k.nummer = k.nummer.max(n);
            k.rho = k.rho.min(rho);
            k.teile.push(json!({"part":name,"beta":beta,"betaOverEpsilon":u,"limits":[a,b,c],"C":[c1,c2],"class":n,"rho":rho}));
        }
        k
    }
}
