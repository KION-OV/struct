use super::*;
#[derive(Default, Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub(super) struct Naht {
    pub art: String,
    pub c: f64,
    pub mu: f64,
    pub normal: f64,
    pub alpha: f64,
    pub stahl: f64,
    pub nu: f64,
    pub beta: f64,
    pub riss: bool,
    pub glatt: bool,
    pub beleg: String,
}
impl Naht {
    pub fn pruefen(&self) -> R<()> {
        if self.art.trim().len() < 4
            || self.beleg.trim().len() < 12
            || !(0. ..=0.5).contains(&self.c)
            || !(0.1..=1.).contains(&self.mu)
            || !(45. ..=90.).contains(&self.alpha)
            || !(0.01..=1.).contains(&self.nu)
            || !(0. ..=1.).contains(&self.beta)
            || !(0. ..=10000.).contains(&self.stahl)
        {
            return Err("Fuge · Rauigkeit, Beleg, Faktoren, Verbundstahl und Winkel prüfen".into());
        }
        Ok(())
    }
    fn reibung(&self, q: &Q, fluss: f64, fctd: f64) -> R<(f64, Value)> {
        if self.normal >= 0.6 * q.fcd {
            return Err("Fugendruck erreicht 0,6 fcd".into());
        }
        let fct = if self.normal < 0. || self.riss || self.glatt {
            0.
        } else {
            self.c
        };
        let rho = self.stahl / 1000. / q.bw;
        let (s, c) = self.alpha.to_radians().sin_cos();
        let adhesion = fct * fctd;
        let roh = adhesion + self.mu * self.normal + rho * q.fyd * (self.mu * s + c);
        let max = 0.5 * self.nu * q.fcd;
        let rd = roh.min(max);
        if rd <= 0. {
            return Err("Kein positiver Fugenwiderstand".into());
        }
        let ed = fluss / q.bw;
        let ratio = ed / rd;
        Ok((
            ratio,
            json!({"vEdi":ed,"rho":rho,"adhesion":adhesion,"friction":self.mu*self.normal,"uncapped":roh,"max":max,"vRdi":rd,"ratio":ratio}),
        ))
    }
}
fn num(x: &Value) -> R<f64> {
    x.as_f64()
        .filter(|x| x.is_finite())
        .ok_or_else(|| "Schnittgrößen für Gurtanschluss fehlen".into())
}
impl raum::Raum {
    pub(super) fn anschluss(
        &self,
        t: &Balken,
        q: &Q,
        a: &Value,
        b: &Value,
    ) -> R<Option<(f64, Value)>> {
        let dx = 1000. * (num(&b["xM"])? - num(&a["xM"])?);
        let u = &a["check"];
        let v = &b["check"];
        let delta =
            |i: usize| -> R<f64> { Ok(num(&v["partForceKN"][i])? - num(&u["partForceKN"][i])?) };
        let dp = num(&v["slabForceKN"])? - num(&u["slabForceKN"])?;
        if dx < 1e-6 {
            if delta(1)?.abs().max(delta(2)?.abs()).max(dp.abs()) > 1e-4 {
                return Err(
                    "Längskraftsprung bei gleicher Station · lokale Lasteinleitung klären".into(),
                );
            }
            return Ok(None);
        }
        if dx > self.ausbreitung * 1000. + 1e-6 {
            return Err("Anschlussabschnitt zu lang · Stationsraster verfeinern".into());
        }
        let mut eta = 0f64;
        let mut sides = vec![];
        let mut torsion = 0.;
        for i in 1..=2 {
            let f = delta(i)?;
            let flow = num(&v["flow"][i])?.max(num(&u["flow"][i])?);
            torsion += flow;
            let ed = (f.abs() * 1000. / dx + flow) / q.hf;
            let rd = t.nu * q.fcd / (t.cot_f + 1. / t.cot_f);
            let asf = ed * q.hf / t.cot_f / q.fyd * 1000.;
            let combined = asf.max(self.quer[i - 1] + 0.5 * asf);
            let ratio = (ed / rd).max(combined / t.flansch_as);
            eta = eta.max(ratio);
            sides.push(json!({"side":if i==1{"-y"}else{"+y"},"deltaKN":f,"additionalFlow":flow,"vEd":ed,"vRdMax":rd,"Asf":asf,"AsCombined":combined,"AsProvided":t.flansch_as,"ratio":ratio}));
        }
        let mut joint = Value::Null;
        if let Some(j) = &self.fugen {
            let vz = num(&a["values"][2])?.abs().max(num(&b["values"][2])?.abs());
            let slope = dp.abs() * 1000. / dx;
            let design = j.beta * vz * 1000. / t.z;
            let (ratio, mut x) = j.reibung(q, design.max(slope) + torsion, t.fctd)?;
            x["deltaSlabKN"] = json!(dp);
            x["betaFlow"] = json!(design);
            x["slopeFlow"] = json!(slope);
            joint = x;
            eta = eta.max(ratio)
        }
        Ok(Some((
            eta,
            json!({"startM":a["xM"],"endM":b["xM"],"sides":sides,"joint":joint,"ratio":eta}),
        )))
    }
}
