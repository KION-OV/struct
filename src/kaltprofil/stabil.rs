//! Knicklasten nach 6.2.3. Für die Gleichung 6.35 müssen die
//! effektiven Längen um y und für Torsion übereinstimmen.
use super::*;

#[derive(Clone, Debug, Serialize)]
pub(super) struct Linie {
    pub art: &'static str,
    pub kurve: &'static str,
    pub alpha: f64,
    pub n_cr_kn: f64,
    pub lambda: f64,
    pub phi: f64,
    pub chi: f64,
    pub n_b_rd_kn: f64,
}
#[derive(Clone, Debug, Serialize)]
pub(super) struct Stabilitaet {
    pub io2_mm2: f64,
    pub beta: f64,
    pub n_tf_extern: bool,
    pub knicken: [Linie; 4],
    pub n_b_rd_kn: f64,
    pub massgebend: &'static str,
    pub m_cr_knm: Option<f64>,
    pub m_cr_ansatz: &'static str,
    pub w_y_mm3: f64,
    pub lambda_lt: f64,
    pub chi_lt: f64,
    pub m_b_rd_knm: f64,
    pub m_z_rd_knm: [f64; 2],
    pub hauptachsen_grad: f64,
}
fn faktor(alpha: f64, lambda: f64) -> (f64, f64) {
    let phi = 0.5 * (1. + alpha * (lambda - 0.2) + lambda * lambda);
    let chi = 1. / (phi + (phi * phi - lambda * lambda).max(0.).sqrt());
    (phi, chi.min(1.))
}
impl Stabilitaet {
    pub fn neu(g: &Geometrie, w: &Breiten, v: &Stab, n: &National) -> R<Self> {
        let h = &v.halt;
        if ![h.ly_m, h.lz_m, h.lt_m]
            .into_iter()
            .all(|l| gueltig(l, 0.01, 500.))
            || !beleg(&h.knicken)
        {
            return Err("Positive Knicklängen ly, lz und lT mit Herleitung und Anschlussbedingungen belegen.".into());
        }
        let bl = &g.brutto;
        let n_y = PI * PI * E * bl.iy / (h.ly_m * 1000.).powi(2) / 1000.;
        let n_z = PI * PI * E * bl.iz / (h.lz_m * 1000.).powi(2) / 1000.;
        let io2 = (bl.iy + bl.iz) / bl.a + g.y0 * g.y0;
        let n_t = (G * g.j + PI * PI * E * g.iw / (h.lt_m * 1000.).powi(2)) / io2 / 1000.;
        let beta = 1. - g.y0 * g.y0 / io2;
        let n_tf_extern = (h.ly_m - h.lt_m).abs() > 1e-8;
        let n_tf = if n_tf_extern {
            if !beleg(&h.beleg_tf) || !gueltig(h.n_tf_kn, 1e-6, 1e10) {
                return Err("Bei ly ≠ lT gilt Gl. 6.35 nicht. Gekoppelte kritische Last aus einer belegten Eigenwertberechnung mit Wölbfreiheitsgrad angeben.".into());
            }
            h.n_tf_kn
        } else {
            // Rationalisierte kleine Wurzel von Gleichung (6.35).
            2. * n_y * n_t
                / (n_y + n_t + ((n_y - n_t).powi(2) + 4. * (1. - beta) * n_t * n_y).sqrt())
        };
        let (alpha, kurve) = if g.lippe() { (0.34, "b") } else { (0.49, "c") };
        let n_eff = w.druck.q.a * v.fy_mpa / 1000.;
        let linie = |art, x: f64| {
            let lambda = (n_eff / x).sqrt();
            let (phi, chi) = faktor(alpha, lambda);
            Linie {
                art,
                kurve,
                alpha,
                n_cr_kn: x,
                lambda,
                phi,
                chi,
                n_b_rd_kn: chi * n_eff / n.gamma_m1,
            }
        };
        let knicken = [
            linie("Biegeknicken um y", n_y),
            linie("Biegeknicken um z", n_z),
            linie("Drillknicken", n_t),
            linie("Biegedrillknicken bei Druck", n_tf),
        ];
        let i = (0..4)
            .min_by(|&i, &j| knicken[i].n_b_rd_kn.total_cmp(&knicken[j].n_b_rd_kn))
            .unwrap();
        let n_b_rd_kn = knicken[i].n_b_rd_kn;
        let massgebend = knicken[i].art;
        if !beleg(&h.beleg) || !h.gegenverformung {
            return Err("Kippsicherung oder Kippmoment sowie Halterungen und seitliches Ausweichen beider Gurte belegen.".into());
        }
        let hauptachsen_grad = w.my.iter().map(|z| z.winkel_grad.abs()).fold(0., f64::max);
        if h.kippen != Kippen::Gehalten && (!h.hauptachsen || bl.iy <= bl.iz) {
            return Err(format!("Hauptachsenlage prüfen. Wirksamer Querschnitt um bis zu {hauptachsen_grad:.3}° gedreht. 6.2.4 nur um die starke y-Achse und ohne ausgeprägte Drehung anwenden."));
        }
        let (m_cr_knm,m_cr_ansatz)=match h.kippen{
            Kippen::Offen=>return Err("Biegedrillknicken oder gesicherte Halterung festlegen.".into()),
            Kippen::Gehalten=>(None,"Beide Gurte in den relevanten Lastzuständen durchgehend gehalten. Halterungen gesondert nachweisen."),
            Kippen::Extern=>{
                if !gueltig(h.mcr_knm,1e-8,1e10){return Err("Positives Mcr für die tatsächlichen Lastangriffe, Momentenverläufe und Lagerungen belegen.".into())}
                (Some(h.mcr_knm),"Externes elastisches Kippmoment für den ungünstigsten Lastfall")
            }
            Kippen::Gabel=>{
                if v.torsion.angriff!=Angriff::Schubmittelpunkt||v.torsion.drill!=Drill::Beide
                    ||v.torsion.woelbfix!=[false;2]||!gueltig(h.c1,0.1,10.)||!gueltig(h.ll_m,0.01,500.){
                    return Err("Gabelmodell nur bei Last im Schubmittelpunkt, beidseitiger Gabel und freier Verwölbung. C1 und Kipplänge belegen.".into())
                }
                let a=PI*PI*E*bl.iz/(h.ll_m*1000.).powi(2);
                (Some(h.c1*a*(g.iw/bl.iz+G*g.j/a).sqrt()/1e6),"Gabeln, freie Verwölbung, Last im Schubmittelpunkt · SCI AD390 · C1 π² E Iz / L² √(Iw/Iz + L² G J /(π² E Iz))")
            }
        };
        let w_y_mm3 =
            w.my.iter()
                .map(|u| u.w_druck.min(u.w_zug))
                .fold(f64::INFINITY, f64::min);
        let m = w_y_mm3 * v.fy_mpa / 1e6;
        let lambda_lt = m_cr_knm.map_or(0., |x| (m / x).sqrt());
        let chi_lt = faktor(0.34, lambda_lt).1;
        let m_b_rd_knm = (m * chi_lt / n.gamma_m1).min(m / n.gamma_m0);
        let m_z_rd_knm = std::array::from_fn(|i| {
            w.mz[i].w_druck.min(w.mz[i].w_zug) * v.fy_mpa / 1e6 / n.gamma_m1.max(n.gamma_m0)
        });
        if !n_b_rd_kn.is_finite() || n_b_rd_kn <= 0. || m_b_rd_knm <= 0. || !m_b_rd_knm.is_finite()
        {
            return Err("Kritische Last oder Stabilitätswiderstand nicht bestimmbar.".into());
        }
        Ok(Self {
            io2_mm2: io2,
            beta,
            n_tf_extern,
            knicken,
            n_b_rd_kn,
            massgebend,
            m_cr_knm,
            m_cr_ansatz,
            w_y_mm3,
            lambda_lt,
            chi_lt,
            m_b_rd_knm,
            m_z_rd_knm,
            hauptachsen_grad,
        })
    }
}
