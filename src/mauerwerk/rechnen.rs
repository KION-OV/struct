use super::*;
fn pruefe(liste: &mut Vec<String>, ok: bool, msg: &str) {
    if !ok {
        liste.push(msg.into())
    }
}
impl Wand {
    fn schnitt(&self, de: bool, fall: &Fall, i: usize, sl: f64, fd: f64) -> R<Value> {
        let p = fall.werte[i];
        let l = self.l;
        let t = self.t;
        let n = p.n;
        if ![n, p.m, p.mw, p.v, p.q].iter().all(|v| v.is_finite()) || n <= 1e-8 {
            return Err("Keine resultierende Druckkraft oder ungültiger Schnitt".into());
        }
        let ep = p.m.abs() / n;
        let ew = p.mw.abs() / n;
        if ep >= t / 2. || ew >= l / 2. {
            return Err("Resultierende außerhalb des Wandquerschnitts".into());
        }
        let mut offen = vec![];
        let mut r = json!({"eLoadM":ep,"eInPlaneM":ew});
        let lc = (1.5 * (l - 2. * ew)).min(l);
        let gzg = fall.art != "ULS_STR";
        if gzg {
            if fall.art == "SLS_CHAR" {
                if de {
                    pruefe(
                        &mut offen,
                        ep <= t / 3.,
                        "Planmäßige Ausmitte über t/3, NA 7.2",
                    );
                    if self.fvk0.unwrap() > 0. && ew > l / 6. {
                        let eps = 2. * n / (1000. * t * lc * self.emod) * (l - lc) / lc;
                        r["edgeStrain"] = json!(eps);
                        pruefe(
                            &mut offen,
                            eps <= 1e-4,
                            "Randdehnung über 0,1 ‰ bei Ansatz der Haftscherfestigkeit",
                        );
                    }
                } else {
                    pruefe(
                        &mut offen,
                        ep / t + ew / l <= 1. / 6.,
                        "AT · klaffende Fuge, gesonderter GZG erforderlich",
                    );
                }
            } else if fall.art == "SLS_FREQ" && de && i == 0 && l / self.h < 0.5 {
                pruefe(&mut offen, ew <= l / 3., "Häufige Ausmitte am Fuß über l/3");
            }
            r["issues"] = json!(offen);
            return Ok(r);
        }
        let mitte = i == 1 || i == 2;
        let init = if mitte || !de { sl * t / 450. } else { 0. };
        let em = ep + init;
        let ek = if mitte {
            0.002 * self.kriechen.unwrap() * sl * (t * em).sqrt()
        } else {
            0.
        };
        let e = (em + ek).max(0.05 * t);
        if e >= t / 2. {
            return Err("Kein Druckblock nach Imperfektion und Kriechen".into());
        }
        let a = 1. - 2. * e / t;
        let lambda = sl * (self.fk / self.emod).sqrt();
        let phi = if !mitte {
            a
        } else if de {
            a.min(1.14 * a - 0.024 * sl)
        } else {
            let u = (lambda - 0.063) / (0.73 - 1.17 * e / t);
            r["u"] = json!(u);
            a * (-0.5 * u * u).exp()
        };
        if phi <= 0. {
            return Err("Keine positive Knicktragfähigkeit".into());
        }
        // DE NA.16. AT nur voll überdrückter, linearer Längsschnitt mit Randstreifen.
        let laengs = if de {
            1. - 2. * ew / l
        } else {
            pruefe(
                &mut offen,
                ew <= l / 6.,
                "AT · Längsausmitte außerhalb des Kerns",
            );
            1. / (1. + 6. * ew / l)
        };
        let nrd = phi * laengs * fd * t * l * 1000.;
        let eta = n / nrd;
        pruefe(
            &mut offen,
            eta <= 1.,
            "Biegedrucktragfähigkeit überschritten",
        );
        let tc = (1.5 * (t - 2. * e)).min(t);
        let sigma = n / (1000. * lc * t);
        let c = if de {
            (0.5 + 0.5 * self.h / l).clamp(1., 1.5)
        } else {
            1.
        };
        let lcal = if de && self.wind {
            (1.125 * l).min(1.333 * lc)
        } else {
            lc
        };
        let tcal = if de && i == 0 { t.min(1.25 * tc) } else { tc };
        let f0 = self.fvk0.unwrap();
        let haft = if self.vermortelt { f0 } else { 0.5 * f0 };
        let reib = haft + if de { 0.4 } else { self.reibung } * sigma;
        let grenze = if de {
            0.45 * self.fbt * (1. + sigma / self.fbt).sqrt()
        } else {
            self.schubgrenze
        };
        let fvk = reib.min(grenze);
        // Bei zusätzlicher Plattenbiegung nur den überdrückten Teil ansetzen.
        let vrd = lcal * tc * 1000. * fvk / (self.gamma * c);
        let qk = if de {
            0.6 * sigma + if self.vermortelt { f0 } else { 2. * f0 / 3. }
        } else {
            self.quergrenze
        };
        let qrd = tcal * lc * 1000. * qk / (1.5 * self.gamma);
        if !positiv(vrd) || !positiv(qrd) || !positiv(nrd) {
            return Err("Keine positive Tragfähigkeit, Schubparameter prüfen".into());
        }
        let ev = p.v.abs() / vrd;
        let eq = p.q.abs() / qrd;
        pruefe(&mut offen, ev <= 1., "Scheibenschub überschritten");
        pruefe(&mut offen, eq <= 1., "Plattenschub überschritten");
        pruefe(
            &mut offen,
            ev + eq <= 1.,
            "Konservative Summe der Schubanteile über 1 · Interaktion gesondert untersuchen",
        );
        if !de {
            pruefe(
                &mut offen,
                ep / t + ew / l <= 1. / 6.,
                "AT · biaxiale Teilpressung gesondert prüfen",
            )
        }
        r["stability"] = json!({"eInitM":init,"eCreepM":ek,"eDesignM":e,"lambdaRelative":lambda,"phiTransverse":phi,"phiLongitudinal":laengs,"NRd":nrd,"utilization":eta});
        r["shear"] = json!({"lcM":lc,"tcM":tc,"lcalM":lcal,"tcalM":tcal,"sigmaMPa":sigma,"c":c,"frictionMPa":reib,"limitMPa":grenze,"fvkMPa":fvk,"fPlateKMPa":qk,"VRd":vrd,"QRd":qrd,"ratioV":ev,"ratioQ":eq,"sum":ev+eq});
        r["governing"] = json!(eta.max(ev + eq));
        r["issues"] = json!(offen);
        Ok(r)
    }
    fn lagerwerte(&self, a: &Auflager, faelle: &[Fall], fd: f64) -> R<Value> {
        if leer(&a.name)
            || leer(&a.beleg)
            || !a.vollstein
            || self
                .lager
                .iter()
                .filter(|x| x.name.trim() == a.name.trim())
                .count()
                != 1
        {
            return Err("Kennung, Vollstein Gruppe 1, Lastverteilung und Quelle bestätigen".into());
        }
        let fall = faelle
            .iter()
            .find(|f| f.name == a.fall && f.art == "ULS_STR")
            .ok_or("Passenden STR-Fall wählen")?;
        let extra = a.hintergrund.filter(|v| v.is_finite() && *v >= 0.).ok_or(
            "Zusätzliche gleichzeitige Pressung in MPa einschließlich Nachbarlasten angeben",
        )?;
        if ![a.breite, a.tiefe, a.kraft].into_iter().all(positiv)
            || a.x < 0.
            || a.x + a.breite > self.l + 1e-8
            || a.tiefe / 2. + a.ex.abs() > self.t / 2. + 1e-8
            || a.ex.abs() > self.t / 4.
        {
            return Err("Auflager muss vollständig in der Wand liegen, e ≤ t/4".into());
        }
        if self.lager.iter().any(|b| {
            b.name != a.name && b.fall == a.fall && a.x < b.x + b.breite && b.x < a.x + a.breite
        }) {
            return Err("Überlagerte Auflagerflächen zusammen untersuchen".into());
        }
        let gesamt = self
            .lager
            .iter()
            .filter(|b| b.fall == a.fall)
            .map(|b| b.kraft)
            .sum::<f64>();
        if gesamt > fall.werte[3].n * 1.00001 {
            return Err("Auflagerkräfte übersteigen Wandkopfkraft desselben Falls".into());
        }
        let ab = a.breite * a.tiefe;
        let sigma = a.kraft / (ab * 1000.) + extra;
        let u = sigma / fd;
        Ok(
            json!({"areaM2":ab,"beta":1.0,"pressureMPa":sigma,"NRdWithoutBackground":ab*1000.*fd,"utilization":u,"headN":fall.werte[3].n,"sumLocalN":gesamt}),
        )
    }
    pub(super) fn rechnen(&self, e: &Eingabe, s: &System, run: &str, f: Fem) -> R<Value> {
        self.basis(e, s, run)?;
        let de = e.land == "DE";
        let (faelle, netz) = self.faelle(s, run, f)?;
        let mut offen = vec![];
        if self.pfeiler.is_some() {
            offen.push("Pfeilerausschnitt · Lastumlagerung, Sturz, lokale Auflager, Verbund und übrige Wandbereiche separat prüfen.".into());
        }
        if let Some(q) = &self.wege {
            if !faelle.iter().any(|d| d.art == q.familie) {
                offen.push(format!("Wegkontrolle · {} fehlt", q.familie));
            }
        }
        pruefe(
            &mut offen,
            self.ausgesteift,
            "Aussteifung und Lagerung prüfen",
        );
        pruefe(
            &mut offen,
            self.material_ok,
            "Material, Lagerfugen, Überbindung und Ausführung bestätigen",
        );
        pruefe(
            &mut offen,
            self.schnitte_ok,
            "Schnittlage, lokale Lastspitzen, Torsion und Laststellungen prüfen",
        );
        pruefe(
            &mut offen,
            self.national,
            "Nationale Geltung, Parameter und Anwendungsgrenzen bestätigen",
        );
        pruefe(
            &mut offen,
            self.lagerfrei || !self.lager.is_empty(),
            "Lokale Auflager erfassen oder ausschließen",
        );
        for k in ["ULS_STR", "SLS_CHAR", "SLS_FREQ"] {
            if !faelle.iter().any(|f| f.art == k) {
                offen.push(format!("{k} fehlt"))
            }
        }
        let fl = self.t * self.l;
        let klein = (0.7 + 3. * fl).min(1.);
        let fd = self.dauer * self.fk * klein / self.gamma;
        let mut rows = vec![];
        let mut maxwert = 0.;
        let mut kritisch = Value::Null;
        for fall in &faelle {
            if let Some(q) = fall.bezug["sectionControl"].as_array() {
                let mut ursachen = std::collections::BTreeSet::new();
                for a in q {
                    let c = &a["control"];
                    if let Some(text) = c["open"].as_str() {
                        ursachen.insert(text.to_string());
                    }
                    if c["balanced"][4].as_f64().is_some_and(|x| x.abs() > 1e-8) {
                        ursachen.insert(
                            "Drillmoment um die Hochachse gesondert untersuchen.".to_string(),
                        );
                    }
                }
                for text in ursachen {
                    offen.push(format!("{} · {text}", fall.name));
                }
            }
            let kopf = fall.werte[3];
            let rho = if self.massiv && kopf.n > 0. {
                (0.5 + 1.5 * kopf.m.abs() / (kopf.n * self.t)).clamp(0.75, 1.)
            } else {
                self.rho
            };
            let sl = self.h * rho / self.t;
            let mut teile = vec![];
            for (i, p) in fall.werte.iter().enumerate() {
                let mut z = self
                    .schnitt(de, fall, i, sl, fd)
                    .unwrap_or_else(|x| json!({"issues":[x]}));
                if z["issues"].as_array().is_none_or(|a| !a.is_empty()) {
                    offen.push(format!("{} · {}", fall.name, ORTE[i]))
                }
                if let Some(u) = z["governing"].as_f64() {
                    if u > maxwert {
                        maxwert = u;
                        kritisch =
                            json!({"case":fall.name,"location":ORTE[i],"actions":p,"ratio":u})
                    }
                }
                z["location"] = json!(ORTE[i]);
                z["actions"] = json!(p);
                teile.push(z);
            }
            if sl > 27. {
                offen.push(format!("{} · Schlankheit über 27", fall.name))
            }
            if fall.bezug["movement"]["exceeded"] == true {
                offen.push(format!(
                    "{} · Relative Wege zwischen Kopf und Fuß überschritten.",
                    fall.name
                ));
            }
            for &(z, oben, q) in &fall.zusatz {
                let i = if oben { 2 } else { 1 };
                let mut werte = fall.werte;
                werte[i] = q;
                let ort = Fall {
                    name: fall.name.clone(),
                    art: fall.art.clone(),
                    bezug: Value::Null,
                    werte,
                    zusatz: vec![],
                };
                // Die Öffnungsränder sind keine neuen Lagerstellen. Zusatz-
                // schnitte daher nur mit ausgewiesenem Vergleich zur Feldregel.
                let mut v = self
                    .schnitt(de, &ort, i, sl, fd)
                    .unwrap_or_else(|x| json!({"issues":[x]}));
                let name = format!(
                    "z {z:.4} m · {} · Feldvergleich",
                    if oben { "oben" } else { "unten" }
                );
                if v["issues"].as_array().is_none_or(|a| !a.is_empty()) {
                    offen.push(format!("{} · {name}", fall.name));
                }
                if let Some(u) = v["governing"].as_f64().filter(|x| *x > maxwert) {
                    maxwert = u;
                    kritisch = json!({"case":fall.name,"location":name,"actions":q,"ratio":u,"additional":true});
                }
                v["location"] = json!(name);
                v["actions"] = json!(q);
                v["heightM"] = json!(z);
                v["additional"] = json!(true);
                teile.push(v);
            }
            rows.push(json!({"case":fall.name,"kind":fall.art,"source":fall.bezug,"rho":rho,"effectiveHeightM":rho*self.h,"slenderness":sl,"sections":teile}));
        }
        let mut lager = vec![];
        for a in &self.lager {
            let mut v = self
                .lagerwerte(a, &faelle, fd)
                .unwrap_or_else(|x| json!({"blocked":x}));
            if let Some(u) = v["utilization"].as_f64() {
                if u > maxwert {
                    maxwert = u;
                    kritisch = json!({"case":a.fall,"bearing":a.name,"ratio":u})
                }
                if u > 1. {
                    offen.push(format!("{} · Pressung überschritten", a.name))
                }
            } else {
                offen.push(format!("{} · Auflager prüfen", a.name))
            }
            v["name"] = json!(a.name);
            v["case"] = json!(a.fall);
            lager.push(v);
        }
        let aktuell = self.stand == self.key(e, run);
        Ok(
            json!({"method":if de{"DIN NA.G.3, NA.16, NA.19, NA.24"}else{"EN Annex G, project parameters"},"areaM2":fl,"areaFactor":klein,"fdMPa":fd,"mesh":netz,"cases":rows,"bearings":lager,"governing":kritisch,"issues":offen,"reviewCurrent":aktuell,"criteriaMet":aktuell&&offen.is_empty(),"designApproved":false}),
        )
    }
}
