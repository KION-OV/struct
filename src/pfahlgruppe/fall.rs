use super::*;
use matrix::Modell;
impl Fall {
    pub(super) fn art(&self, m: &Netz) -> R<&'static str> {
        let k = m
            .design
            .iter()
            .find(|k| k.case == self.vorlage && familie(k.kind))
            .ok_or_else(|| format!("{} · Bezugsfall fehlt", self.name))?;
        if self.geo && k.kind != "ULS_STR" {
            return Err(
                "GEO-Laststellung von einem STR-Fall ableiten und alle Faktoren separat belegen"
                    .into(),
            );
        }
        Ok(if self.geo { "ULS_GEO" } else { k.kind })
    }
    fn lasten(&self, g: &Gruppe, s: &System, m: &Netz, l: &Lauf) -> R<([f64; 6], Value)> {
        let art = self.art(m)?;
        let d = m.design.iter().find(|d| d.case == self.vorlage).unwrap();
        let n = s.norm.as_ref().unwrap();
        if leer(&self.name)
            || leer(&self.situation)
            || leer(&self.beleg)
            || g.faelle
                .iter()
                .filter(|v| v.name.trim() == self.name.trim())
                .count()
                != 1
        {
            return Err(
                "Eindeutiger Fallname, Bemessungssituation und Faktorenbeleg erforderlich".into(),
            );
        }
        if !ok(self.beton, 0.01, 5.)
            || !self.negativ.is_some_and(|x| ok(x, 0., 5.))
            || !self.zusatz.is_some_and(|x| ok(x, -1e8, 1e8))
            || art.starts_with("SLS")
                && (self.beton != 1. || !matches!(self.negativ, Some(0.) | Some(1.)))
        {
            return Err("Faktor Kopfplatte, Ansatz Mantelreibung und zentrische Zusatzkraft explizit eingeben · im GZG ungewichtet".into());
        }
        let mut sum = [0.; 6];
        let mut beitraege = vec![];
        let mut add = |name: &str, faktor: f64| -> R<()> {
            let i = m
                .faelle
                .iter()
                .position(|v| v == name)
                .ok_or_else(|| format!("Reaktionsfall {name} fehlt"))?;
            let a = &l.faelle[i];
            if a.lager.len() != m.lager.len() || !a.fehler.is_finite() || a.fehler > 1e-5 {
                return Err("Lagerreaktionen oder Gleichgewicht unvollständig".into());
            }
            for (j, k) in m.lager.iter().enumerate() {
                if let Some(&ort) = g.knoten.get(k) {
                    let r = a.lager[j];
                    let mut kraft = r.map(|x| -x);
                    let moment = kreuz(minus(ort, g.ort), [kraft[0], kraft[1], kraft[2]]);
                    for h in 0..3 {
                        kraft[h + 3] += moment[h]
                    }
                    for h in 0..6 {
                        sum[h] += kraft[h] * faktor
                    }
                    beitraege.push(json!({"case":name,"node":k,"point":ort,"reaction":r,"atCapUnfactored":kraft,"factor":faktor}));
                }
            }
            Ok(())
        };
        if self.geo {
            if s.iteration.is_some()
                || m.iteration.is_some()
                || !m.kontakt.is_empty()
                || !m.verhalten.is_empty()
                || self.faktoren.keys().ne(n.aktionen.keys())
                || s.faelle().iter().ne(self.faktoren.keys())
            {
                return Err("GEO benötigt lineare Basisfälle und eigene vollständige Faktoren einschließlich 0".into());
            }
            for (name, a) in &n.aktionen {
                let f = self.faktoren[name];
                if !ok(f, 0., 10.)
                    || a.art == Art::Offen
                    || a.art == Art::G && f == 0.
                    || a.art == Art::Ad && f != 0.
                    || (f > 0.) != (d.factors.get(name).copied().unwrap_or_default() > 0.)
                {
                    return Err(format!(
                        "{name} · GEO-Faktor und aktive Laststellung prüfen"
                    ));
                }
                for (b, aktion) in &n.aktionen {
                    if b == name {
                        continue;
                    }
                    let v = self.faktoren[b];
                    let gruppe =
                        !a.gruppe.trim().is_empty() && a.gruppe.trim() == aktion.gruppe.trim();
                    if f * v > 0.
                        && (a.ausschluss.contains(b) || gruppe && a.muster == Muster::Alternativ)
                        || gruppe && f != v && (a.muster == Muster::Zusammen || f * v > 0.)
                    {
                        return Err(format!("{name} und {b} · Gruppe oder Ausschluss verletzt"));
                    }
                }
                if f > 0. {
                    add(name, f)?
                }
            }
        } else {
            if !self.faktoren.is_empty() {
                return Err(
                    "Keine zusätzlichen Faktoren auf bereits kombinierte Reaktionen".into(),
                );
            }
            add(&self.vorlage, 1.)?
        }
        let eigen = g.platte.into_iter().product::<f64>() * g.wichte * self.beton;
        let oberbau = sum;
        sum[2] -= eigen + self.zusatz.unwrap();
        Ok((
            sum,
            json!({"referenceCombination":d,"kind":art,"superstructure":oberbau,"contributions":beitraege,"direct":!self.geo,"geoFactors":self.faktoren,"capWeightKN":eigen,"centralAdditionalKN":self.zusatz,"resultant":sum}),
        ))
    }
    fn pruefen(
        &self,
        g: &Gruppe,
        typen: &[&Typ],
        modell: &Modell,
        s: &System,
        m: &Netz,
        l: &Lauf,
    ) -> R<Value> {
        let art = self.art(m)?;
        let geo = art == "ULS_GEO";
        let str_ = art == "ULS_STR";
        let sls = art.starts_with("SLS");
        if geo
            && (!self.widerstand.iter().enumerate().all(|(i, &v)| match i {
                0 if !typen.iter().any(|t| t.rb > 0.) => true,
                1 if !typen.iter().any(|t| t.rs > 0.) => true,
                2 if !typen.iter().any(|t| !t.versuche.is_empty()) => true,
                _ => ok(v, 1., 5.),
            }) || !self.gruppe.into_iter().all(pos)
                || !self.reduktion.into_iter().all(|v| ok(v, 0.001, 1.)))
        {
            return Err(
                "GEO · Widerstandsfaktoren, Gruppenabminderung und drei Blockwiderstände belegen"
                    .into(),
            );
        }
        let (last, quelle) = self.lasten(g, s, m, l)?;
        let a = modell.rechnen(last)?;
        let mut rows = vec![];
        let mut eta = 0_f64;
        let mut ges = [0.; 3];
        let mut summen = [0.; 3];
        let mut paare = vec![];
        let [smax, hmax, dmax, bmax] = g.grenzen;
        let mut negativ = 0.;
        for (i, p) in g.pfaehle.iter().enumerate() {
            let t = typen[i];
            let [x, y, z] = a.last[i];
            let n = -z;
            let h = x.hypot(y);
            let drag = t.drag() * self.negativ.unwrap();
            negativ += drag;
            let druck = (n + drag).max(0.);
            let zug = (-n).max(0.);
            let mut row = json!({"id":p.id,"forceXYZ":a.last[i],"headDisplacementMm":a.kopf[i],"headCompression":n,"downdragKN":drag,"maxCompression":druck,"maxTension":zug,"transverse":h});
            if geo {
                let [gb, gs, gt, gzug, gh] = self.widerstand;
                let (rc, daten) = if t.versuche.is_empty() {
                    let rb = if t.rb == 0. { 0. } else { t.rb / gb };
                    let rs = if t.rs == 0. { 0. } else { t.rs / gs };
                    (rb + rs, json!({"baseRd":rb,"shaftRd":rs}))
                } else {
                    let mittel = t.versuche.iter().sum::<f64>() / t.versuche.len() as f64;
                    let min = t.versuche.iter().copied().fold(f64::INFINITY, f64::min);
                    let rk = (mittel / t.xi[0]).min(min / t.xi[1]);
                    (
                        rk / gt,
                        json!({"mean":mittel,"min":min,"xi":t.xi,"Rck":rk,"gammaTotal":gt}),
                    )
                };
                let rd = [
                    rc * self.reduktion[0],
                    t.rt / gzug * self.reduktion[1],
                    t.rh / gh * self.reduktion[2],
                ];
                let ed = [druck, zug, h];
                for k in 0..3 {
                    ges[k] += ed[k];
                    summen[k] += rd[k]
                }
                let ratio = (druck / rd[0]).max(zug / rd[1]) + h / rd[2];
                eta = eta.max(ratio);
                row["geo"] =
                    json!({"origin":daten,"Rd":rd,"Ed":ed,"ratio":ratio,"exceeded":ratio>1.});
            }
            if str_ {
                let [nc, nt, vr, mr] = t.innen;
                let moment = h * t.hebel;
                let axial = (druck / nc).max(zug / nt);
                let ratio = axial + h / vr + moment / mr;
                let fl = PI * t.d * t.d / 4.;
                let w = PI * t.d.powi(3) / 32.;
                row["section"] = json!({"areaM2":fl,"sectionModulusM3":w,"maxMomentKNm":moment,"elasticGrossExtremesMPa":[(-n-drag)/fl/1000.-moment/w/1000.,-n/fl/1000.+moment/w/1000.],"components":[axial,h/vr,moment/mr],"ratio":ratio,"exceeded":ratio>1.});
                eta = eta.max(ratio)
            }
            if sls {
                let [u, v, w] = a.kopf[i];
                let set = -w;
                let hor = u.hypot(v);
                let ratio = (set.abs() / smax).max(hor / hmax);
                eta = eta.max(ratio);
                row["service"] = json!({"settlementMm":set,"lateralMm":hor,"ratio":ratio});
                for (j, q) in g.pfaehle[..i].iter().enumerate() {
                    let ab = (p.xy[0] - q.xy[0]).hypot(p.xy[1] - q.xy[1]);
                    let diff = set + a.kopf[j][2];
                    let beta = diff.abs() / 1000. / ab;
                    let ratio = (diff.abs() / dmax).max(beta / bmax);
                    eta = eta.max(ratio);
                    paare.push(json!({"from":q.id,"to":p.id,"deltaMm":diff,"distanceM":ab,"beta":beta,"ratio":ratio}));
                }
            }
            rows.push(row)
        }
        let mut block = Value::Null;
        if geo {
            let rd: [f64; 3] = std::array::from_fn(|i| summen[i].min(self.gruppe[i]));
            let ratio = (ges[0] / rd[0]).max(ges[1] / rd[1]) + ges[2] / rd[2];
            eta = eta.max(ratio);
            block = json!({"separateDemands":ges,"sumRd":summen,"blockRd":self.gruppe,"governingRd":rd,"ratio":ratio,"exceeded":ratio>1.})
        }
        if sls {
            eta = eta.max(a.weg[3].hypot(a.weg[4]) / bmax)
        }
        if !eta.is_finite() {
            return Err("Rechenbereich überschritten".into());
        }
        Ok(
            json!({"kind":art,"situation":self.situation,"source":quelle,"capMotionMAndRad":a.weg,"equilibriumResidual":a.rest,"totalDowndragKN":negativ,"piles":rows,"pairs":paare,"group":block,"ratio":eta,"exceeded":eta>1.}),
        )
    }
}
impl Gruppe {
    pub(super) fn rechnen(
        &self,
        e: &Eingabe,
        s: &System,
        run: &str,
        m: &Netz,
        l: &Lauf,
    ) -> R<Value> {
        let typen = self.basis(e, s, run, m, l)?;
        let modell = Modell::neu(self, &typen)?;
        let mut cases = vec![];
        let mut fehlt = vec![];
        let mut block = false;
        let mut max = BTreeMap::<String, (String, f64)>::new();
        for f in &self.faelle {
            let mut a = f
                .pruefen(self, &typen, &modell, s, m, l)
                .unwrap_or_else(|x| {
                    block = true;
                    json!({"block":x})
                });
            a["name"] = json!(f.name);
            if let Some(v) = a["ratio"].as_f64() {
                let k = a["kind"].as_str().unwrap();
                let alt = max.entry(k.into()).or_insert((f.name.clone(), v));
                if v > alt.1 {
                    *alt = (f.name.clone(), v)
                }
            }
            cases.push(a)
        }
        for k in &m.design {
            if !familie(k.kind) {
                fehlt.push(format!("{} · {} gesondert untersuchen", k.case, k.kind));
                continue;
            }
            for geo in [false, true] {
                if geo && k.kind != "ULS_STR" {
                    continue;
                }
                if !self
                    .faelle
                    .iter()
                    .zip(&cases)
                    .any(|(f, x)| f.vorlage == k.case && f.geo == geo && x["block"].is_null())
                {
                    fehlt.push(format!("{} · {}", if geo { "GEO" } else { k.kind }, k.case))
                }
            }
        }
        for art in ["ULS_GEO", "ULS_STR", "SLS_CHAR", "SLS_FREQ", "SLS_QP"] {
            if !max.contains_key(art) {
                fehlt.push(format!("{art} ohne auswertbaren Fall"))
            }
        }
        Ok(
            json!({"cases":cases,"maxima":max,"missing":fehlt,"blockedCases":block,"exceeded":max.values().any(|a|a.1>1.),"open":["Vollständigkeit der GEO-Stellungen, Blockversagen und nationale Sonderregeln prüfen","Kopfplatte, UPL, Krafteinleitung, Bewehrung, Stabilität, Dauerhaftigkeit und zyklische Beanspruchung separat","Rückwirkung auf Oberbau und weitere Gruppen nicht enthalten"]}),
        )
    }
}
