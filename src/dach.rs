//! PLAN-BIM-10. Höhen in m, Neigung als Winkel in Grad, Firstlage als Anteil.
use super::*;
use crate::polygon::dot;
pub(super) fn datum(p: &Plan, b: &Value) -> R<f64> {
    match b.get("level") {
        Some(Value::Null) => Ok(0.),
        Some(Value::String(key)) => {
            let mut ebenen = p
                .geschosse
                .iter()
                .filter(|e| e.kennung.strip_prefix("storey/").unwrap_or(&e.kennung) == key);
            match (ebenen.next(), ebenen.next()) {
                (Some(e), None) => Ok(e.ffb),
                _ => Err(format!("Dachgeschoss {key} fehlt oder ist mehrdeutig")),
            }
        }
        _ => Err("Höhenbezug des Dachs fehlt".into()),
    }
}
pub(super) struct Dach {
    pub ring: Vec<Punkt>,
    pub id: String,
    pub gap: f64,
    pub dicke: f64,
    pub tiefe: f64,
    normal: Punkt,
    mitte: f64,
    seite: f64,
    k: f64,
    first: f64,
}
impl Dach {
    pub fn lesen(p: &Plan, t: &Bauteil) -> R<Self> {
        let v = t.fach.bim.as_ref().ok_or("Wandprofil fehlt")?;
        let f = t.fach.bim_faktor.ok_or("Einheit fehlt")?;
        let b = t.fach.bezugsdach.as_ref().ok_or("Bezugsdach fehlt")?;
        if let Some(e) = b["error"].as_str() {
            return Err(e.into());
        }
        let id = b["id"].as_str().ok_or("Dach-ID fehlt")?;
        if v["head"]["roof"] != id || b["kind"] != "roof" || !v["end_height"].is_null() {
            return Err("Dachbindung, Kennung und Endhöhe prüfen".into());
        }
        if !b["cuts"].as_array().is_some_and(Vec::is_empty) {
            return Err(
                "Dach mit Durchbruch oder fehlenden Schnittdaten · Kopfprofil eingeben".into(),
            );
        }
        let gap = zahl(&v["head"], "gap")? * f;
        let dicke = zahl(b, "depth")? * f;
        let pitch = zahl(b, "pitch")?;
        let angle = zahl(b, "angle")?;
        let ridge = zahl(b, "ridge")?;
        if !(1.0..=80.).contains(&pitch)
            || !(0.0..=180.).contains(&angle)
            || !(0.0..=0.95).contains(&ridge)
            || !(0.02..=3.).contains(&dicke)
            || !(0.0..=2.).contains(&gap)
        {
            return Err(
                "Dachneigung, Richtung, First, Dicke oder Abstand außerhalb PLAN-Bereich".into(),
            );
        }
        let (s, c) = angle.to_radians().sin_cos();
        let normal = [-s, c, 0.];
        let slope = pitch.to_radians().tan();
        if slope * zahl(v, "lean")?.abs() >= 0.95 {
            return Err("Wand und Dach zu nahe an paralleler Lage".into());
        }
        let ring: Vec<_> = serde_json::from_value::<Vec<Pt>>(b["ring"].clone())
            .map_err(|_| "Dachkontur fehlt")?
            .into_iter()
            .map(|a| [a.x * f, a.y * f, 0.])
            .collect();
        if ring.len() < 3 || ring.len() > 1500 {
            return Err("Dachkontur prüfen".into());
        }
        crate::polygon::pruefe_ring_xy(&ring)?;
        let lo = ring
            .iter()
            .map(|&x| dot(x, normal))
            .fold(f64::INFINITY, f64::min);
        let hi = ring
            .iter()
            .map(|&x| dot(x, normal))
            .fold(f64::NEG_INFINITY, f64::max);
        let mitte = lo + ridge * (hi - lo);
        let bow = zahl(v, "bow")? * f;
        let l = t.laenge();
        if l < 0.04 {
            return Err("Wandachse zu kurz".into());
        }
        let m = [
            (t.a.x + t.b.x) / 2. - bow * (t.b.y - t.a.y) / l,
            (t.a.y + t.b.y) / 2. + bow * (t.b.x - t.a.x) / l,
            0.,
        ];
        let seite = (dot(m, normal) - mitte).signum();
        let tiefe = dicke / pitch.to_radians().cos();
        let first = datum(p, b)? + zahl(b, "z")? * f + slope * (mitte - lo).max(hi - mitte);
        Ok(Self {
            ring,
            normal,
            mitte,
            seite,
            k: slope * seite,
            first,
            gap,
            dicke,
            tiefe,
            id: id.into(),
        })
    }
    fn dist(&self, x: Punkt) -> f64 {
        dot(x, self.normal) - self.mitte
    }
    pub fn uk(&self, x: Punkt) -> f64 {
        self.first - self.tiefe - self.k * self.dist(x)
    }
    pub fn hoehe(&self, x: Punkt, n: Punkt, lean: f64) -> f64 {
        (self.uk(x) - self.gap - x[2]) / (1. + self.k * lean * dot(n, self.normal))
    }
    pub fn pruefen(&self, x: Punkt, s: f64) -> R<()> {
        if self.dist(x) * self.seite < -1e-8 {
            return Err(format!(
                "Firstwechsel bei {s:.3} m · Wand teilen oder Profil eingeben"
            ));
        }
        if !crate::polygon::innen_xy(&self.ring, x) {
            return Err(format!("Wandkopf bei {s:.3} m außerhalb des Dachs"));
        }
        Ok(())
    }
    // Nur eine zusammenhängende, konvexe Dachhälfte als editierbare Schale erzeugen.
    pub fn schale(&self, geschoss: &str) -> R<Körper> {
        let n = self.ring.len();
        let mut sign = 0_f64;
        let mut rand = vec![];
        for i in 0..n {
            let a = self.ring[i];
            let b = self.ring[(i + 1) % n];
            let c = self.ring[(i + 2) % n];
            let h = kreuz(minus(b, a), minus(c, b))[2];
            if h.abs() > 1e-9 {
                if sign * h < 0. {
                    return Err("Nicht konvexes Dach · Mittelfläche manuell anlegen".into());
                }
                sign = h;
            }
            let u = self.dist(a) * self.seite;
            let v = self.dist(b) * self.seite;
            if u >= -1e-9 {
                rand.push(a);
            }
            if u.min(v) < -1e-9 && u.max(v) > 1e-9 {
                rand.push(plus(a, minus(b, a).map(|d| d * u / (u - v))));
            }
        }
        for a in &mut rand {
            a[2] = self.uk(*a) + self.tiefe / 2.;
        }
        Rand::neu(&[rand.clone()], &[], &[])?;
        Ok(Körper{id:format!("Dach::{}::{:+}",self.id,self.seite),geschoss:geschoss.into(),flaeche:true,rolle:Rolle::Tragend,kontur:rand,b:self.dicke,gelenke:Some([false;2]),versatz:Some([0.;3]),gesperrt:true,grund:format!("Dachseite {} · PLAN {} · First OK {:.4} m",self.seite,self.id,self.first),offen:"Tragende Dicke, Werkstoff, Auflager, übrige Dachflächen und Abgrenzung zur Dachplatte prüfen".into(),..Default::default()})
    }
    pub fn text(&self) -> String {
        format!("PLAN {} · First OK {:.4} m · Neigung {:.2}° · Dicke {:.4} m · vertikaler Abstand {:.4} m",self.id,self.first,self.k.abs().atan().to_degrees(),self.dicke,self.gap)
    }
}
