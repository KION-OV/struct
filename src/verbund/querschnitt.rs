use super::*;
use std::f64::consts::PI;
#[derive(Clone, Copy, Serialize)]
struct Ersatz {
    n: f64,
    y: f64,
    i: f64,
    a: f64,
    ei_knm2: f64,
}
impl Traeger {
    fn ersatz(&self, p: Stahl, b: f64, psi: f64) -> Ersatz {
        let n = ES / self.ecm * (1. + psi * self.kriechen.unwrap());
        let ac = b * self.h / n;
        let a = p.a + ac;
        let ys = self.h + p.h / 2.;
        let y = (p.a * ys + ac * self.h / 2.) / a;
        let i =
            p.iy + p.a * (ys - y).powi(2) + ac * (self.h.powi(2) / 12. + (self.h / 2. - y).powi(2));
        Ersatz {
            n,
            y,
            i,
            a,
            ei_knm2: ES * i * 1e-9,
        }
    }
    fn gebrauch(&self, p: Stahl, l: f64, b: f64, q: [f64; 3], zeit: bool) -> R<Value> {
        let [vor, dauer, kurz] = q;
        let kurzzeit = self.ersatz(p, b, 0.);
        let lang = self.ersatz(p, b, if zeit { 1.1 } else { 0. });
        let schw = self.ersatz(p, b, 0.55);
        let eps = if zeit {
            self.schwinden.unwrap() / 1000.
        } else {
            0.
        };
        let ac = self.h * b / schw.n;
        let k = eps * ac * (schw.y - self.h / 2.) / schw.i;
        let e0 = -eps * ac / schw.a;
        let span = l * 1000.;
        let d = |q: f64, i: f64| 5. * q * span.powi(4) / (384. * ES * i);
        let w = [
            d(vor, p.iy),
            d(dauer, lang.i),
            d(kurz, kurzzeit.i),
            k * span * span / 8.,
        ];
        let sum = w.iter().sum::<f64>();
        let mut sigma = [0.; 4];
        let mut rand = [0.; 4];
        for (j, y) in [0., self.h, self.h, self.h + p.h].into_iter().enumerate() {
            let beton = j < 2;
            let s = |a: Ersatz, q: f64| {
                q * span.powi(2) / 8. * (y - a.y) / a.i / if beton { a.n } else { 1. }
            };
            rand[j] = ES * (e0 + k * (y - schw.y) + if beton { eps } else { 0. })
                / if beton { schw.n } else { 1. };
            sigma[j] = rand[j]
                + s(lang, dauer)
                + s(kurzzeit, kurz)
                + if beton {
                    0.
                } else {
                    vor * span.powi(2) / 8. * (y - self.h - p.h / 2.) / p.iy
                };
        }
        let mut us: f64 = 0.;
        let mut uc: f64 = 0.;
        let mut zug: f64 = 0.;
        for v in [sigma, rand] {
            us = us.max(v[2].abs().max(v[3].abs()) / self.stahl_limit);
            uc = uc.max((-v[0]).max(-v[1]) / self.beton_limit);
            zug = zug.max(v[0].max(v[1]) / self.fct);
        }
        if ![us, uc, zug, sum].into_iter().all(f64::is_finite) {
            return Err("Nicht endliche Spannungen oder Durchbiegung".into());
        }
        Ok(
            json!({"longTerm":zeit,"deflections":w,"total":sum,"net":sum-self.ueberhoehung.unwrap(),"stressAtMid":sigma,"stressAtSupport":rand,"steelRatio":us,"concreteRatio":uc,"crackRatio":zug,"shrinkCurvaturePerMM":k}),
        )
    }
    pub(super) fn rechnen(&self, e: &Eingabe, s: &System, run: &str, f: Fem) -> R<Value> {
        let (t, p, l) = self.basis(e, s, run)?;
        let (faelle, modell) =
            self.faelle(s, t, p, l, f.ok_or("Bestätigten Gesamtstand rechnen")?)?;
        let mut fehler = vec![];
        pruefe(
            &mut fehler,
            self.national,
            "Nationale Werte und Geltung offen",
        );
        pruefe(
            &mut fehler,
            self.gehalten,
            "Seitliche Halterung, Auflager und Biegedrillknicken in allen Phasen belegen",
        );
        pruefe(
            &mut fehler,
            self.details,
            "Schweißung, Abheben, Spalten, Verankerung und Querbewehrung prüfen",
        );
        pruefe(
            &mut fehler,
            self.nutzung,
            "Lastabgrenzung, Baufolge, Schwinden, Risse und Schwingungen beurteilen",
        );
        let span = l * 1000.;
        let b0 = self.abstand;
        let seiten = [self.links.min(span / 8.), self.rechts.min(span / 8.)];
        let b = b0 + seiten[0] + seiten[1];
        let randbreite = b0
            + seiten
                .iter()
                .map(|&v| v.min(0.55 * v + 0.025 * span))
                .sum::<f64>();
        let fyd = self.fy / self.gm;
        let fcd = self.acc * self.fck / self.gc;
        let eps = (235. / self.fy).sqrt();
        let hw = p.h - 2. * p.tf;
        let cf = (p.b - p.tw - 2. * p.r) / 2.;
        let cw = hw - 2. * p.r;
        pruefe(
            &mut fehler,
            cf / p.tf <= 10. * eps && cw / p.tw <= 83. * eps,
            "Stahlquerschnitt in Biegung außerhalb Klasse 1/2",
        );
        pruefe(
            &mut fehler,
            hw / p.tw <= 60. * eps,
            "Schubbeulen separat nachweisen",
        );
        // Untere Schranke für Wpl ohne Walzrundungen. Vollverbund mit tatsächlicher Stahlfläche.
        let wpl = p.b * p.tf * (p.h - p.tf) + p.tw * hw * hw / 4.;
        let ma = wpl * fyd / 1e6;
        let vrd = hw * p.tw * fyd / (3_f64.sqrt() * 1000.);
        let nc = p.a * fyd / 1000.;
        let x = nc * 1000. / (0.85 * fcd * b);
        if x > self.h {
            return Err(format!("Druckblock {x:.1} mm reicht in den Stahl. Nur plastische Nulllinie des Vollverbunds im Beton unterstützt"));
        }
        let voll = nc * (self.h + p.h / 2. - x / 2.) / 1000.;
        pruefe(
            &mut fehler,
            voll <= 2.5 * ma,
            "Äquidistante Verteilung unzulässig · zusätzliche kritische Schnitte erforderlich",
        );
        let ps = 0.8 * self.fu.min(500.) * PI * self.d.powi(2) / (4000. * self.gv_stahl);
        let pc = 0.29 * self.d.powi(2) * (self.fck * self.ecm).sqrt() / (1000. * self.gv_beton);
        let prd = ps.min(pc);
        let n = self.je_haelfte * self.reihen;
        let eta = (n as f64 * prd / nc).min(1.);
        let min = (1. - 355. / self.fy * (0.75 - 0.03 * l)).clamp(0.4, 1.);
        let mrd = ma + (voll - ma) * eta;
        let pitch = (span - 2. * self.rand) / (2. * self.je_haelfte as f64 - 1.);
        let max_pitch = (6. * self.h).min(800.);
        let edge = (p.b - b0 - self.d) / 2.;
        pruefe(
            &mut fehler,
            pitch >= 5. * self.d
                && pitch <= max_pitch
                && self.rand <= pitch
                && self.rand >= 6. * self.d,
            "Dübelteilung oder Endabstand außerhalb des Modellbereichs",
        );
        pruefe(
            &mut fehler,
            edge >= 20. && self.d <= 2.5 * p.tf && self.links.min(self.rechts) >= 300.,
            "Flanschrand, Flanschdicke oder Betongurtrand prüfen",
        );
        pruefe(
            &mut fehler,
            self.h - self.hoehe >= (self.deckung - 5.).max(20.)
                && self.unten >= self.deckung + self.quer_d / 2.
                && self.hoehe - self.dicke - self.unten - self.quer_d / 2. >= 40.,
            "Deckung oder lichter Abstand zwischen unterem Querstahl und Dübelkopf zu klein",
        );
        pruefe(
            &mut fehler,
            eta >= min,
            "Mindestverdübelungsgrad unterschritten",
        );
        pruefe(
            &mut fehler,
            eta >= 0.5,
            "Schlupf für GZG explizit nachweisen",
        );
        // Voller Schubfluss je Anschnitt als konservative obere Schranke, keine günstige Querverteilung.
        let fluss =
            (eta * nc / (span / 2.)).max((eta * nc / self.je_haelfte as f64) / pitch) * 1000.;
        let f_sd = self.fyk / self.gs;
        let as_unten = PI * self.quer_d.powi(2) * 250. / self.quer_s;
        let laengen = [self.h, 2. * self.hoehe + b0 + self.kopf];
        let druck = self.nu * fcd / (self.cot + 1. / self.cot);
        let mut schub = vec![];
        for (j, hf) in laengen.into_iter().enumerate() {
            let v = fluss / hf;
            let as_s = fluss * 1000. / (self.cot * f_sd);
            let min_as = self.rho_min * hf * 1000.;
            let erforderlich = as_s.max(min_as) + self.as_biegung.unwrap();
            // Keine doppelte Gutschrift der unteren Stäbe bei Umrissschnitt.
            let da = if j == 0 {
                as_unten + self.as_oben
            } else {
                as_unten
            };
            let u = v / druck + self.v_anteil.unwrap();
            pruefe(
                &mut fehler,
                u <= 1.,
                if j == 0 {
                    "Druckstrebe Plattenanschnitt überlastet"
                } else {
                    "Druckstrebe Dübelumriss überlastet"
                },
            );
            pruefe(
                &mut fehler,
                da >= erforderlich,
                if j == 0 {
                    "Querbewehrung im Plattenanschnitt fehlt"
                } else {
                    "Untere Querbewehrung im Dübelumriss fehlt"
                },
            );
            schub.push(json!({"cut":if j==0{"a-a"}else{"b-b"},"length":hf,"stress":v,"limit":druck,"strutRatio":u,"AsMin":min_as,"AsShear":as_s,"AsRequired":erforderlich,"AsProvided":da}));
        }
        let g = p.a * self.stahlwichte / 1e6
            + self.frisch * self.h * self.lastbreite / 1000.
            + self.schalung.unwrap();
        let qb = g * self.gamma_g + self.montage.unwrap() * self.gamma_q;
        let mb = qb * l * l / 8.;
        let vb = qb * l / 2.;
        let wb = 5. * (g + self.montage.unwrap()) * span.powi(4) / (384. * ES * p.iy);
        let mel = 2. * p.iy * fyd / p.h / 1e6;
        if !self.gestuetzt {
            pruefe(&mut fehler,mb<=mel&&vb<=0.5*vrd,"Bauzustand · elastische Biegung oder Grenze der Querkraftinteraktion überschritten");
            pruefe(
                &mut fehler,
                wb <= self.zulaessig[0],
                "Montagedurchbiegung überschritten",
            );
        }
        let mut rows = vec![];
        let mut max = 0.;
        let mut mass = Value::Null;
        for fall in faelle {
            let mut row = json!({"case":fall.name,"kind":fall.art,"source":fall.quelle,"phaseLoads":fall.q,"MEd":fall.moment,"VEd":fall.quer});
            let u = if fall.art == "ULS_STR" {
                let um = fall.moment / mrd;
                let uv = fall.quer / vrd;
                let need = ((fall.moment - ma) / (voll - ma)).clamp(0., 1.).max(min);
                row["uls"] = json!({"momentRatio":um,"shearRatio":uv,"requiredDegree":need,"requiredStudsEachSide":(need*nc/prd).ceil()});
                if uv > 0.5 {
                    fehler.push(format!(
                        "{} · VEd > 0,5 VRd, reduzierter Stahlquerschnitt erforderlich",
                        fall.name
                    ))
                }
                um.max(uv)
            } else {
                let j = match fall.art.as_str() {
                    "SLS_CHAR" => 1,
                    "SLS_FREQ" => 2,
                    _ => 3,
                };
                let mut worst: f64 = 0.;
                let mut states = vec![];
                for zeit in [false, true] {
                    let mut v = self.gebrauch(p, l, b, fall.q, zeit)?;
                    let ratio = v["net"].as_f64().unwrap().abs() / self.zulaessig[j];
                    v["deflectionRatio"] = json!(ratio);
                    v["limitMM"] = json!(self.zulaessig[j]);
                    worst = worst.max(ratio);
                    for key in ["steelRatio", "concreteRatio", "crackRatio"] {
                        worst = worst.max(v[key].as_f64().unwrap())
                    }
                    states.push(v);
                }
                row["sls"] = json!(states);
                worst
            };
            if u > 1. {
                fehler.push(format!(
                    "{} · Grenze überschritten, Einzelwerte prüfen",
                    fall.name
                ))
            }
            if u > max {
                max = u;
                mass = json!({"case":fall.name,"ratio":u})
            }
            row["ratio"] = json!(u);
            rows.push(row)
        }
        if ![b, fcd, ma, mrd, mel, vrd, prd, fluss, wb]
            .into_iter()
            .all(positiv)
        {
            return Err("Unbrauchbares Querschnitts- oder Belastungsergebnis".into());
        }
        let aktuell = self.stand == self.key(e, run);
        Ok(
            json!({"model":modell,"steel":p,"spanM":l,"width":{"b0":b0,"sides":seiten,"mid":b,"end":randbreite},"immediate":self.ersatz(p,b,0.),"permanent":self.ersatz(p,b,1.1),"shrinkage":self.ersatz(p,b,0.55),
 "steelChecks":{"flangeRatio":cf/p.tf,"webRatio":cw/p.tw,"epsilon":eps,"MplLower":ma,"VRd":vrd},
 "construction":{"propped":self.gestuetzt,"unproppedReferenceOnly":self.gestuetzt,"g":g,"qEd":qb,"MEd":mb,"VEd":vb,"Mel":mel,"w":wb},
 "plastic":{"fcd":fcd,"fyd":fyd,"xFull":x,"NcFull":nc,"MFull":voll,"MRd":mrd},
 "studs":{"steel":ps,"concrete":pc,"PRd":prd,"pitch":pitch,"edge":edge,"eachHalf":n,"fullRequired":(nc/prd).ceil(),"degree":eta,"minimum":min,"Nc":eta*nc,"flowNmm":fluss},
 "slabShear":schub,"cases":rows,"governingServiceOrULS":mass,"issues":fehler,"reviewCurrent":aktuell,"criteriaMet":aktuell&&fehler.is_empty(),"designApproved":false}),
        )
    }
}
