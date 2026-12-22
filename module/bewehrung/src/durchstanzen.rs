//! EC2, erste Generation. Nur Flachdecken, senkrechte Bügelschenkel.
use eframe::egui;
use serde::{Deserialize, Serialize};
use std::f64::consts::{PI, TAU};
mod geometrie;
use geometrie::*;
mod sicht;
pub use sicht::{anzeigen, bericht, zeigen};
type P = [f64; 2];
type R<T> = Result<T, String>;
#[derive(Serialize)]
pub struct Kontext<'a> {
    pub land: &'a str,
    pub region: &'a str,
    pub dicke_mm: f64,
    pub ringe_mm: &'a [Vec<P>],
    pub lagen: [[f64; 3]; 4],
    pub faelle: &'a [String],
}
macro_rules! daten {($name:ident {$($key:ident:$t:ty),*$(,)?})=>{
#[derive(Clone,Debug,Default,PartialEq,Serialize,Deserialize)]
#[serde(deny_unknown_fields)]
pub struct $name {$(pub $key:$t),*}
}}
daten!(Eingabe{ausgabe:String,generation:u8,fck:f64,fyk:f64,gamma_c:f64,gamma_s:f64,alpha_cc:f64,at:Option<Oesterreich>,stuetzen:Vec<Stuetze>,stand:String});
daten!(Oesterreich {
    crdc: f64,
    vmin: f64,
    rho_max: f64,
    beta_min: f64,
    vmax_rand: f64,
    vmax_u1: f64,
    k_out: f64,
    fyd_eff: f64,
    phi_d: f64,
    kappa1: f64,
    kappa2: f64,
    s0_min: f64
});
daten!(Stuetze{name:String,x:f64,y:f64,form:String,cx:f64,cy:f64,lage:String,as_x:f64,as_y:f64,detail:String,deckung:f64,lasten:Vec<Last>,reihen:Vec<Reihe>});
daten!(Last{fall:String,quelle:String,v:f64,mx:Option<f64>,my:Option<f64>,q:Option<f64>,flaeche:f64,beta:f64,kx:f64,ky:f64});
daten!(Reihe {
    radius: f64,
    anzahl: usize,
    phi: f64
});
#[derive(Serialize, Default)]
pub struct Ergebnis {
    pub offen: Vec<String>,
    pub fehler: Vec<String>,
    pub zeilen: Vec<String>,
    bilder: Vec<Bild>,
}
#[derive(Serialize)]
struct Bild {
    name: String,
    ringe: Vec<Vec<P>>,
    kopf: Vec<P>,
    innen: Vec<[P; 2]>,
    aussen: Vec<[P; 2]>,
    punkte: Vec<P>,
}
fn stand(v: &Eingabe, k: &Kontext) -> String {
    use sha2::{Digest, Sha256};
    let mut w = v.clone();
    w.stand.clear();
    format!(
        "{:x}",
        Sha256::digest(serde_json::to_vec(&("EC2-6.4/1", w, k)).unwrap_or_default())
    )
}
fn ok(x: bool, s: &str) -> R<()> {
    if x {
        Ok(())
    } else {
        Err(s.into())
    }
}
fn wert(x: f64, min: f64, max: f64) -> bool {
    (min..=max).contains(&x)
}
fn beleg(s: &str) -> bool {
    (5..=2000).contains(&s.trim().len())
}
fn as_mm(phi: f64) -> f64 {
    PI * phi * phi / 4.
}
impl Stuetze {
    fn rund(&self) -> bool {
        self.form == "Kreis"
    }
    fn halb(&self) -> P {
        [
            self.cx / 2.,
            if self.rund() {
                self.cx / 2.
            } else {
                self.cy / 2.
            },
        ]
    }
}
pub fn rechnen(v: &Eingabe, k: &Kontext<'_>) -> R<Ergebnis> {
    ok(matches!(k.land,"DE"|"AT")&&!k.region.trim().is_empty()&&v.generation==1&&beleg(&v.ausgabe),"Land DE/AT, Region und belegte EC2-Ausgabe der ersten Generation mit nationalen Abschnitten erforderlich.")?;
    ok(
        [12., 16., 20., 25., 30., 35., 40., 45., 50.].contains(&v.fck)
            && wert(v.fyk, 400., 600.)
            && wert(v.gamma_c, 1., 2.)
            && wert(v.gamma_s, 1., 2.)
            && wert(v.alpha_cc, 0.5, 1.),
        "Normalbeton C12/15 bis C50/60, Betonstahl und Teilsicherheiten prüfen.",
    )?;
    ok(
        wert(k.dicke_mm, 100., 1200.) && !v.stuetzen.is_empty() && v.stuetzen.len() <= 100,
        "Plattendicke oder Stützenzahl außerhalb des Modells.",
    )?;
    pruefe_ringe(k.ringe_mm)?;
    let [[px, sx, zx], [py, sy, zy]] = [k.lagen[2], k.lagen[3]];
    let dx = k.dicke_mm - zx;
    let dy = k.dicke_mm - zy;
    let d = (dx + dy) / 2.;
    ok(
        k.lagen.iter().all(|&[p, s, z]| {
            wert(p, 4., 40.) && wert(s, p + 1., 1000.) && wert(z, p / 2., k.dicke_mm / 2.)
        }) && (zx - zy).abs() + 1e-6 >= (px + py) / 2.,
        "Obere Zuglagen oder Achsabstände der Bewehrung widersprüchlich.",
    )?;
    let fcd = v.alpha_cc * v.fck / v.gamma_c;
    let fyd = v.fyk / v.gamma_s;
    let de = k.land == "DE";
    let a = if de {
        ok(
            v.at.is_none(),
            "Österreichisches Profil im deutschen Nachweis entfernen.",
        )?;
        Oesterreich {
            crdc: 0.18 / v.gamma_c,
            vmin: (0.0525 - 0.015 * ((d - 600.) / 200.).clamp(0., 1.)) / v.gamma_c,
            rho_max: (0.5 * fcd / fyd).min(0.02),
            beta_min: 1.10,
            vmax_rand: 0.,
            vmax_u1: 1.4,
            k_out: 1.5,
            fyd_eff: fyd.min(250. + 0.25 * d),
            phi_d: 0.05,
            kappa1: 2.5,
            kappa2: 1.4,
            s0_min: 0.3,
        }
    } else {
        let p =
            v.at.clone()
                .ok_or("ÖNORM-Projektparameter mit Beleg fehlen.")?;
        ok(wert(p.crdc,0.01,0.3)&&wert(p.vmin,0.001,0.1)&&wert(p.rho_max,0.001,0.02)&&wert(p.beta_min,1.,3.)&&wert(p.vmax_rand,0.1,0.6*fcd)&&wert(p.vmax_u1,1.,3.)&&wert(p.k_out,0.1,2.)&&wert(p.fyd_eff,50.,fyd.min(250.+0.25*d)+1e-6)&&wert(p.phi_d,0.01,0.1)&&wert(p.kappa1,1.,5.)&&wert(p.kappa2,1.,5.)&&wert(p.s0_min,0.01,0.5),"AT-Projektwerte für 6.4 und 9.4.3 fehlen oder liegen außerhalb des unterstützten Bereichs.")?;
        p
    };
    ok(v.stand==stand(v,k),"Grundlage, Kombinationen, Lasten und Details nach der letzten Änderung fachlich bestätigen.")?;
    let mut e = Ergebnis::default();
    if !de {
        e.offen.push("AT · Nationale Anwendungsgrenzen einschließlich Mindestdicke, Momentenübertragung und Detailregeln anhand der Projektfassung prüfen.".into());
    }
    e.zeilen.push(format!(
        "EC2 Gen. 1 · {} / {} · {} · Stand {}",
        k.land, k.region, v.ausgabe, v.stand
    ));
    e.zeilen.push(format!("h {:.1} · dx {dx:.2} · dy {dy:.2} · d {d:.2} mm · fck {} / γc {} · αcc {} · fcd {fcd:.3} · fyk {} / γs {} · fyd {fyd:.3} N/mm²",k.dicke_mm,v.fck,v.gamma_c,v.alpha_cc,v.fyk,v.gamma_s));
    e.zeilen.push(format!("CRd,c {:.5} · vmin-Faktor {:.5} · ρ-Grenze {:.5} · βmin {:.3} · fywd,ef {:.2} · κ1/2 {:.2}/{:.2} · k,out {:.2} · s0/d ≥ {:.2} · Ø/d ≤ {:.3}",a.crdc,a.vmin,a.rho_max,a.beta_min,a.fyd_eff,a.kappa1,a.kappa2,a.k_out,a.s0_min,a.phi_d));
    e.zeilen.push("vEd = β (V − q A) / (u1 d) · β aus Momenten über ∫|Abstand| ds am wirksamen Umfang · vRd,c = max(C k ∛(100 ρl fck), vmin) · vRd,cs = 0,75 vRd,c + 1,5 Asw fywd,ef / (κ sr u1) · Außenumfang mit voller Stützenkraft.".into());
    let mut zonen: Vec<(P, P, f64)> = vec![];
    for (i, s) in v.stuetzen.iter().enumerate() {
        let name = s.name.trim();
        ok(
            !name.is_empty()
                && name.len() <= 120
                && !v.stuetzen[..i].iter().any(|t| t.name.trim() == name),
            "Stützen eindeutig bezeichnen.",
        )?;
        let [b, h] = s.halb();
        let u0 = if s.rund() { TAU * b } else { 4. * (b + h) };
        ok(matches!(s.form.as_str(),"Kreis"|"Rechteck")&&wert(b,25.,3.*d)&&wert(h,25.,3.*d)&&b.max(h)<=2.*b.min(h)&&u0<=12.*d&&s.x.abs()<1e8&&s.y.abs()<1e8,"Stützenform, Koordinaten oder Abmessungen prüfen. Teilrundschnitte für Wände und große Stützen nicht unterstützt.")?;
        let g = Gebiet::neu(k, s, d).map_err(|m| format!("{name} · {m}"))?;
        let innen = g.schnitt(2. * d)?;
        if g.ringe.len() > 1 {
            e.zeilen.push(format!(
                "{name} · {} Aussparungen · Winkelvereinigung mit einhüllender Ersatzbreite.",
                g.ringe.len() - 1
            ));
        }
        let lage = match innen.rang {
            0 => "Innen",
            1 => "Rand",
            _ => "Ecke",
        };
        ok(
            lage == s.lage,
            &format!("{name} · Kürzester wirksamer Schnitt ergibt {lage}. Stützenlage prüfen."),
        )?;
        let u = innen.u;
        let ax = 1000. * as_mm(px) / sx;
        let ay = 1000. * as_mm(py) / sy;
        ok(wert(s.as_x,1.,ax+1e-6)&&wert(s.as_y,1.,ay+1e-6)&&beleg(&s.detail),"Wirksame verankerte obere As je Richtung im Stützstreifen belegen und auf die vorhandenen Lagen begrenzen.")?;
        let rx = s.as_x / (1000. * dx);
        let ry = s.as_y / (1000. * dy);
        let rho = (rx * ry).sqrt().min(a.rho_max);
        let cr = a.crdc
            * if de && lage == "Innen" {
                (0.6 + 0.1 * u0 / d).min(1.)
            } else {
                1.
            };
        let kk = (1. + (200. / d).sqrt()).min(2.);
        let vmin = a.vmin * (kk.powi(3) * v.fck).sqrt();
        let vc = (cr * kk * (100. * rho * v.fck).cbrt()).max(vmin);
        let out_v = if de {
            (0.15 / v.gamma_c * kk * (100. * rho * v.fck).cbrt()).max(vmin)
        } else {
            vc
        };
        let vmax = a.vmax_u1 * vc;
        e.zeilen.push(format!("{name} · {lage} · Achse ({:.2}, {:.2}) · {} {:.1} × {:.1} mm · u0 {u0:.2} · 2d {:.2} · u1 {u:.2} mm (Schatten {:.2}) · Netto {:.4} m²",s.x,s.y,s.form,2.*b,2.*h,2.*d,innen.brutto-u,innen.area));
        e.zeilen.push(format!("As oben X/Y {:.2}/{:.2} von {ax:.2}/{ay:.2} mm²/m · ρx {rx:.6} · ρy {ry:.6} · ρl {rho:.6} · {}",s.as_x,s.as_y,s.detail));
        e.zeilen.push(format!("k {kk:.4} · C {cr:.5} · vmin {vmin:.4} · vRd,c {vc:.4} · vRd,max(u1) {vmax:.4} · außen {out_v:.4} N/mm²"));
        ok(
            !k.faelle.is_empty()
                && s.lasten.len() == k.faelle.len()
                && s.lasten.len() <= 5000
                && k.faelle.iter().enumerate().all(|(j, f)| {
                    !k.faelle[..j].contains(f)
                        && !f.trim().is_empty()
                        && s.lasten.iter().filter(|l| &l.fall == f).count() == 1
                })
                && s.lasten.iter().all(|l| k.faelle.contains(&l.fall)),
            "Jede ULS_STR-Kombination je Stütze genau einmal zuordnen.",
        )?;
        let mut worst = 0.;
        let mut fall = "";
        let mut ziel: f64 = 0.;
        for l in &s.lasten {
            let (Some(mx), Some(my), Some(q)) = (l.mx, l.my, l.q) else {
                return Err(
                    "Mx, My und anrechenbare Last q ausdrücklich angeben, auch bei Null.".into(),
                );
            };
            ok(
                beleg(&l.quelle)
                    && wert(l.v, 0.001, 1e6)
                    && wert(q, 0., 1e5)
                    && wert(l.flaeche, 0., innen.area)
                    && ((q == 0.) == (l.flaeche == 0.))
                    && mx.abs() < 1e6
                    && my.abs() < 1e6
                    && wert(l.beta, a.beta_min, 20.)
                    && wert(l.kx, 0.01, 1.)
                    && wert(l.ky, 0.01, 1.),
                "V, M, q, Nettofläche, k, β und Quellenbezug prüfen.",
            )?;
            let net = l.v - q * l.flaeche;
            ok(net > 0., "Lastabzug erreicht die Stützenkraft.")?;
            let ex = 1000. * mx.abs() / net;
            let ey = 1000. * my.abs() / net;
            let bx = l.kx * ex * u / innen.wx;
            let by = l.ky * ey * u / innen.wy;
            let rech = 1. + if de { bx.hypot(by) } else { bx + by };
            let beta = l.beta.max(rech);
            let ved = beta * net * 1000. / (u * d);
            if ved > worst {
                worst = ved;
                fall = &l.fall;
            }
            if ved > vc {
                ziel = ziel.max(beta * l.v * 1000. / (out_v * d));
            }
            e.zeilen.push(format!("{} · V {:.3} − {:.3} kN/m² × {:.4} m² = {net:.3} kN · Mx/My {mx:.3}/{my:.3} kNm · kx/ky {:.3}/{:.3} · Wx/Wy {:.1}/{:.1} mm² · β Vorgabe {:.3}, Moment {rech:.3}, maßg. {beta:.3} · vEd {ved:.4} N/mm² · ηc {:.3} · {}",l.fall,l.v,q,l.flaeche,l.kx,l.ky,innen.wx,innen.wy,l.beta,ved/vc,l.quelle));
            if de {
                let (quer, parallel) = match lage {
                    "Innen" => (0.125, 0.125),
                    "Rand" => (0.25, 0.125),
                    _ => (0.5, 0.5),
                };
                e.zeilen.push(format!("DE · NA.6.54.1 · Mindestmomente oben {:.3} / {:.3} kNm/m (Randfälle in Tabellenfolge nach NA.6.1.1 zuordnen) · unten {:.3} / {:.3} kNm/m · Verteilungsbreiten separat prüfen",quer*l.v,parallel*l.v,if lage=="Ecke"{quer*l.v}else{0.},if lage=="Innen"{0.}else{parallel*l.v}));
            }
            if ved > vmax {
                e.fehler.push(format!(
                    "{name} · {} überschreitet vRd,max im kritischen Schnitt.",
                    l.fall
                ));
            }
            if !de {
                let rand = g.schnitt(0.)?;
                let ur = match lage {
                    "Innen" => u0,
                    "Rand" => 2. * b.min(h) + 3. * d,
                    _ => 3. * d,
                }
                .min(rand.u)
                .min(match lage {
                    "Innen" => u0,
                    "Rand" => 2. * b.max(h) + 4. * b.min(h),
                    _ => 2. * (b + h),
                });
                let v0 = beta * l.v * 1000. / (ur * d);
                e.zeilen.push(format!(
                    "AT · Anschnitt u0,eff {ur:.2} mm · vEd,0 {v0:.4} / {:.4} N/mm²",
                    a.vmax_rand
                ));
                if v0 > a.vmax_rand {
                    e.fehler.push(format!(
                        "{name} · {} überschreitet den Widerstand am Anschnitt.",
                        l.fall
                    ));
                }
            }
        }

        let mut bild = Bild {
            name: name.into(),
            ringe: g.ringe.clone(),
            kopf: g.kopf(),
            innen: innen.teile,
            aussen: vec![],
            punkte: vec![],
        };
        let mut radius = 2. * d;
        e.zeilen.push(format!(
            "{name} · maßgebend {fall} · vEd {worst:.5} / vRd,c {vc:.5} N/mm² · {}",
            if worst > vc {
                "Durchstanzbewehrung erforderlich"
            } else {
                "ohne rechnerische Durchstanzbewehrung"
            }
        ));
        if de && k.dicke_mm < 200. && (ziel > 0. || !s.reihen.is_empty()) {
            e.fehler.push(format!("{name} · Ortbetonvollplatte mit Durchstanzbewehrung erfordert nach DIN NA zu 9.3.2(1) mindestens 200 mm Dicke."));
        }
        if ziel > 0. {
            let mut lo = 2. * d;
            let mut hi = lo;
            while hi < 30. * d && g.schnitt(hi)?.u < ziel {
                hi += d / 2.;
            }
            ok(g.schnitt(hi)?.u>=ziel,"Außenumfang nicht erreichbar. Plattenränder, Aussparungen und Stützenabstände prüfen.")?;
            for _ in 0..28 {
                let m = (lo + hi) / 2.;
                if g.schnitt(m)?.u >= ziel {
                    hi = m
                } else {
                    lo = m
                }
            }
            radius = hi;
            let out = g.schnitt(hi)?;
            e.zeilen.push(format!("uout erforderlich {ziel:.2} · wirksam {:.2} mm bei a = {hi:.2} mm · letzte Reihe ≥ {:.2} mm",out.u,hi-a.k_out*d));
            bild.aussen = out.teile;
            if s.reihen.len() < 2 || s.reihen.last().is_none_or(|r| r.radius < hi - a.k_out * d) {
                e.fehler.push(format!("{name} · Mindestens zwei Reihen und ausreichende Ausdehnung bis uout erforderlich."));
            }
        }
        if !s.reihen.is_empty() {
            ok(
                s.reihen.len() <= 60 && wert(s.deckung, 1., d / 2.),
                "Seitliche Betondeckung und Reihenzahl prüfen.",
            )?;
            let sr = s
                .reihen
                .windows(2)
                .map(|p| p[1].radius - p[0].radius)
                .fold(0., f64::max);
            ok(
                sr > 0. && sr <= 0.75 * d && wert(s.reihen[0].radius, a.s0_min * d, 0.5 * d),
                "Erste Reihe und radiale Abstände prüfen. Mindestens zwei Reihen, sr ≤ 0,75d.",
            )?;
            e.zeilen.push(format!(
                "sr,max {sr:.2} mm · seitliche Deckung {:.2} mm",
                s.deckung
            ));
            let mut alt = 0.;
            let mut alle: Vec<(P, f64)> = vec![];
            for (j, r) in s.reihen.iter().enumerate() {
                ok(r.radius>alt&&r.radius<=radius+1e-5&&wert(r.phi,4.,(a.phi_d*d).min(40.))&&(2..=250).contains(&r.anzahl),"Radien aufsteigend bis zum äußeren Schnitt, Bügeldurchmesser und Schenkelzahl prüfen.")?;
                alt = r.radius;
                let ring = g.schnitt(r.radius)?;
                let (punkte, st) = ring.verteilen(r.anzahl)?;
                let grenze = if r.radius <= 2. * d { 1.5 * d } else { 2. * d };
                let kap = match j {
                    0 => a.kappa1,
                    1 => a.kappa2,
                    _ => 1.,
                };
                let bedarf = (worst - 0.75 * vc).max(0.) * u * sr * kap / (1.5 * a.fyd_eff);
                let amin = 0.08 / 1.5 * v.fck.sqrt() / v.fyk * sr * st;
                let vorh = r.anzahl as f64 * as_mm(r.phi);
                let vcs = 0.75 * vc + 1.5 * vorh * a.fyd_eff / (kap * sr * u);
                let nr = j + 1;
                e.zeilen.push(format!("Reihe {nr} · a {:.2} mm · {} Ø{} · st,max {st:.2} / {grenze:.2} mm · κ {kap:.2} · Asw {vorh:.2} / erf. {bedarf:.2} mm² · je Schenkel min {amin:.2} mm² · vRd,cs {vcs:.4} N/mm²",r.radius,r.anzahl,r.phi));
                if st > grenze || vorh < bedarf || as_mm(r.phi) < amin {
                    e.fehler.push(format!(
                        "{name} · Reihe {nr} zu schwach oder zu großer Tangentialabstand."
                    ));
                }
                for p in punkte {
                    ok(g.abstand(p)>=s.deckung+r.phi/2.-1e-7&&alle.iter().all(|&(q,phi)|dist(p,q)>(phi+r.phi)/2.),"Schenkel kollidiert mit Rand, Öffnung oder anderem Schenkel. Anordnung ändern.")?;
                    alle.push((p, r.phi));
                    bild.punkte.push(p);
                }
            }
        }
        let achse = [s.x, s.y];
        let kern = if s.rund() { [0., 0.] } else { [b, h] };
        let rad = radius + if s.rund() { b } else { 0. };
        for (p, t, r) in &zonen {
            let diff = |j: usize| ((achse[j] - p[j]).abs() - kern[j] - t[j]).max(0.);
            ok(diff(0).hypot(diff(1))>*r+rad,"Benachbarte Durchstanzbereiche überschneiden sich. Gemeinsames Modell erforderlich.")?;
        }
        zonen.push((achse, kern, rad));
        e.bilder.push(bild);
    }
    e.offen.push("Gesondert prüfen und dokumentieren — Mindestmomente und Abreißbewehrung, Rand- und Öffnungszulagen, Verankerung, lichte Abstände und räumliche Bügelkollisionen. Keine Ausführungsfreigabe.".into());
    Ok(e)
}
#[cfg(test)]
mod tests;
