use super::*;
fn pruefe(q: f64, max: &mut f64, fehler: &mut Vec<String>, name: String) {
    if q > 1. + 1e-9 || !q.is_finite() {
        fehler.push(name)
    }
    *max = max.max(q)
}
impl Modell {
    fn platte(
        &self,
        k: &Platte,
        f: P,
        fd: f64,
        fs: f64,
        grenze: f64,
        ohne: f64,
    ) -> R<(Value, f64)> {
        if (len(k.normal) - 1.).abs() > 1e-6
            || leer(&k.beleg)
            || !k.breite.into_iter().chain(k.verteilung).all(ok)
            || k.breite[1] > self.dicke
            || k.verteilung[1] > self.dicke
            || !ok(k.tiefe)
            || k.spalt
                .iter()
                .chain(&k.spaltbedarf)
                .any(|x| *x < 0. || !x.is_finite())
        {
            return Err("Platte, Einheitsnormale, Verteilung, Bauteildicke, Querzugbewehrung und Beleg prüfen".into());
        }
        let druck = f[0] * k.normal[0] + f[1] * k.normal[1];
        let quer = f[0] * k.normal[1] - f[1] * k.normal[0];
        if druck < -1e-6 || quer.abs() > 1e-6 * len(f).max(1.) {
            return Err("Schräger Lastangriff oder Abheben an Druckfläche. Kraftkomponenten getrennt modellieren".into());
        }
        let a = [0, 1].map(|i| k.breite[i] - 2. * k.ex[i].abs());
        if !a.into_iter().all(ok) {
            return Err("Ausmitte außerhalb der Druckfläche".into());
        }
        // Ähnliche, zentrische Projektion, beidseitige Ausbreitung mit h ≥ Δb.
        let scale = (0..2)
            .map(|i| ((k.verteilung[i] - 2. * k.ex[i].abs()) / a[i]).min(1. + k.tiefe / a[i]))
            .fold(3., f64::min);
        if scale < 1. - 1e-8 {
            return Err("Verteilungsfläche deckt die wirksame Druckfläche nicht ab".into());
        }
        let a0 = a[0] * a[1];
        let a1 = a0 * scale * scale;
        let t = [0, 1].map(|i| k.spaltbedarf[i].max(druck.max(0.) * 0.25 * (1. - 1. / scale)));
        let sicher = (0..2)
            .all(|i| k.spalt[i] > 0. && k.spaltbedarf[i] > 0. && k.spalt[i] * fs >= t[i] * 1e3);
        if !sicher && ohne == 0. {
            return Err("Kein belegter Widerstand ohne Spaltbewehrung".into());
        }
        let frd = a0 * fd * (if sicher { scale } else { ohne }) / 1000.;
        let eta = druck.max(0.) / frd;
        let ek = druck.max(0.) * 1000. / (a0 * grenze);
        let mut q = eta.max(ek);
        for i in 0..2 {
            if k.spaltbedarf[i] > 0. {
                q = q.max(1000. * t[i] / (k.spalt[i] * fs).max(1e-9))
            }
        }
        Ok((
            json!({"compression":druck,"effective":a,"Ac0":a0,"Ac1":a1,"factor":scale,"transverseKN":t,"confined":sicher,"FRdu":frd,"etaBearing":eta,"etaNodeFace":ek}),
            q,
        ))
    }
    pub(super) fn pruefen(&self, e: &Eingabe, q: &solver::Loesung, last: &[P]) -> R<Value> {
        let r = &e.regeln;
        let fd = self.fck * r.acc / r.gc;
        let fs = self.fyk / r.gs;
        let mut max = 0f64;
        let mut fehler = vec![];
        let mut offen = vec![];
        let mut staebe = vec![];
        let mut knoten = vec![];
        let mut zug = vec![0usize; self.knoten.len()];
        for (i, s) in self.staebe.iter().enumerate() {
            if s.zug && q.kraefte[i] > 1e-7 {
                zug[s.a] += 1;
                zug[s.b] += 1
            }
        }
        let limit = |i: usize| fd * r.knoten[zug[i].min(2)];
        for (i, s) in self.staebe.iter().enumerate() {
            let kraft = q.kraefte[i];
            let f = kraft.abs() * 1000.;
            let name = format!(
                "Stab {} · {}–{}",
                i + 1,
                self.knoten[s.a].name,
                self.knoten[s.b].name
            );
            if kraft.abs() > 1e-7 && (kraft > 0.) != s.zug {
                fehler.push(format!("{name} · falsches Kraftvorzeichen"))
            }
            if s.zug {
                let as_v = s.as_mm();
                let sigma = f / as_v;
                let fbd = 2.25 * if s.gut { 1. } else { r.verbund } * r.act * self.fctk / r.gc;
                let grund = s.d * sigma / (4. * fbd);
                let minimum = (0.3 * grund).max(10. * s.d).max(100.);
                let lbd = if f <= 1e-4 {
                    0.
                } else {
                    minimum.max(grund * if s.querzug { r.quer } else { 1. })
                };
                let eta = sigma / fs;
                let eb = s.laenge.map(|x| lbd / x);
                pruefe(
                    eta,
                    &mut max,
                    &mut fehler,
                    format!("{name} · Stahlspannung"),
                );
                for j in 0..2 {
                    pruefe(
                        eb[j],
                        &mut max,
                        &mut fehler,
                        format!("{name} · Verankerung {}", ["A", "B"][j]),
                    )
                }
                staebe.push(json!({"index":i,"N":kraft,"As":as_v,"requiredAs":f/fs,"stress":sigma,"limit":fs,"eta":eta,"fbd":fbd,"lbRqd":grund,"lbMin":minimum,"lbd":lbd,"etaAnchorage":eb}));
            } else {
                let limit_c = fd * (0.6 * r.nu[s.risse]).min(1.);
                let stress = s.breite.map(|b| f / (b * self.dicke));
                let eta = stress.map(|x| x / limit_c);
                let kn = [stress[0] / limit(s.a), stress[1] / limit(s.b)];
                let mut spalt = vec![];
                for j in 0..2 {
                    pruefe(
                        eta[j],
                        &mut max,
                        &mut fehler,
                        format!("{name} · Druck {}", ["A", "B"][j]),
                    );
                    pruefe(
                        kn[j],
                        &mut max,
                        &mut fehler,
                        format!("{name} · Knoten {}", ["A", "B"][j]),
                    );
                    let a = s.breite[j];
                    let b = s.ausbreitung;
                    if b > a + 1e-7 {
                        if !ok(s.hoehe) {
                            return Err(format!("{name} · H nach Bild 6.25 angeben"));
                        }
                        let (formel, anteil) = if b <= s.hoehe / 2. {
                            ("6.58", 1. - a / b)
                        } else {
                            let h = if e.land == "DE" { s.hoehe } else { s.h_at };
                            if !ok(h) || a >= h {
                                return Err(format!("{name} · Abmessung für 6.59 prüfen"));
                            }
                            ("6.59", 1. - 0.7 * a / h)
                        };
                        let t = 0.25 * f * anteil;
                        let bedarf = t / fs;
                        let eq = if s.quer_as[j] > 0. {
                            Some(bedarf / s.quer_as[j])
                        } else {
                            None
                        };
                        if let Some(q) = eq {
                            pruefe(
                                q,
                                &mut max,
                                &mut fehler,
                                format!("{name} · Querzug {}", ["A", "B"][j]),
                            )
                        } else if t > 1e-4 {
                            fehler.push(format!("{name} · Querzugbewehrung fehlt"))
                        }
                        spalt.push(json!({"end":j,"formula":formel,"T":t/1000.,"requiredAs":bedarf,"provided":s.quer_as[j],"eta":eq}));
                    }
                }
                staebe.push(json!({"index":i,"N":kraft,"stress":stress,"limit":limit_c,"eta":eta,"nodeLimits":[limit(s.a),limit(s.b)],"etaNodes":kn,"splitting":spalt}));
            }
        }
        for (i, k) in self.knoten.iter().enumerate() {
            let typ = ["CCC", "CCT", "CTT"][zug[i].min(2)];
            let reaktion = q.reaktionen[i];
            let mut row = json!({"index":i,"type":typ,"limit":limit(i),"ties":zug[i],"reaction":reaktion,"load":last[i]});
            if leer(&k.beleg) {
                offen.push(format!("{} · Knotengeometrie und Querzug belegen", k.name))
            }
            if len(reaktion) > 1e-7 && len(last[i]) > 1e-7 {
                fehler.push(format!(
                    "{} · Randlast und Reaktion am selben Knoten trennen",
                    k.name
                ))
            }
            if len(last[i]).max(len(reaktion)) > 1e-7 {
                let f = if len(last[i]) > len(reaktion) {
                    last[i]
                } else {
                    reaktion
                };
                if k.anker {
                    if zug[i] == 0
                        || k.pressung.is_some()
                        || self.staebe.iter().enumerate().any(|(j, s)| {
                            !s.zug && (s.a == i || s.b == i) && q.kraefte[j].abs() > 1e-7
                        })
                    {
                        fehler.push(format!("{} · reiner Zuganschluss nicht erfüllt", k.name))
                    }
                    row["anchorOnly"] = json!(true);
                } else if let Some(p) = &k.pressung {
                    match self.platte(p, f, fd, fs, limit(i), r.ohne_spalt) {
                        Ok((v, a)) => {
                            pruefe(
                                a,
                                &mut max,
                                &mut fehler,
                                format!("{} · Pressung, Spalten oder Knotengrenze", k.name),
                            );
                            row["bearing"] = v;
                        }
                        Err(x) => fehler.push(format!("{} · {x}", k.name)),
                    }
                } else {
                    offen.push(format!(
                        "{} · Druckfläche oder Zuganschluss festlegen",
                        k.name
                    ))
                }
            }
            knoten.push(row)
        }
        if !self.oeffnungen.is_empty() {
            offen.push("Sturz, Laibungen, Ecken, Aufhängung und verbleibende Wandpfeiler gesondert nachweisen".into())
        }
        if self.konsole {
            offen.push("Konsole · horizontale Zwangskräfte, Bügel, Anschlussfuge und Tragglied außerhalb des Stabwerks prüfen".into())
        }
        if last.iter().all(|v| len(*v) < 1e-8) {
            offen.push("Kein wirksamer Randlastanteil in diesem Fall".into())
        }
        Ok(
            json!({"fcd":fd,"fyd":fs,"solution":q,"members":staebe,"nodes":knoten,"eta":max,"issues":fehler,"open":offen,"criteriaMet":fehler.is_empty()&&offen.is_empty()}),
        )
    }
}
