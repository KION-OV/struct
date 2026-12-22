//! Lastverteilung im Grundriss. Projektion im Quellsystem wie im Raumbuch.
//! Die Clip-Flächen folgen den Platten am Rechenstand, einschließlich Löchern.
use super::*;

struct Sichtfeld {
    x: f64,
    y: f64,
    skala: f64,
    vorzeichen: f64,
}
fn xy(v: &V) -> R<[f64; 2]> {
    Ok([
        v[0].as_f64().ok_or("Lastplan · X fehlt.")?,
        v[1].as_f64().ok_or("Lastplan · Y fehlt.")?,
    ])
}
fn index(v: &V) -> R<usize> {
    v["index"]
        .as_u64()
        .and_then(|i| i.try_into().ok())
        .ok_or_else(|| "Lastplan · Bezug fehlt.".into())
}
impl Sichtfeld {
    fn neu(g: &V) -> R<Self> {
        let mut min = [f64::INFINITY; 2];
        let mut max = [f64::NEG_INFINITY; 2];
        for p in g["plates"]
            .as_object()
            .ok_or("Lastplan · Leere Zuordnung.")?
            .values()
            .flat_map(seq)
            .flat_map(seq)
        {
            let ort = xy(p)?;
            for k in 0..2 {
                min[k] = min[k].min(ort[k]);
                max[k] = max[k].max(ort[k]);
            }
        }
        let skala = (716. / (max[0] - min[0])).min(318. / (max[1] - min[1]));
        if !skala.is_finite() || skala <= 0. {
            return Err("Lastplan · Abmessungen prüfen.".into());
        }
        Ok(Self {
            x: (max[0] + min[0]) * 0.5,
            y: (max[1] + min[1]) * 0.5,
            skala,
            vorzeichen: if g["yDown"] == true { 1. } else { -1. },
        })
    }
    fn proj(&self, q: &V) -> R<[f64; 2]> {
        let [x, y] = xy(q)?;
        Ok([
            380. + self.skala * (x - self.x),
            177. + self.vorzeichen * self.skala * (y - self.y),
        ])
    }
    fn ring(&self, v: &V) -> R<String> {
        let mut d = String::new();
        for (i, p) in seq(v).iter().enumerate() {
            let [x, y] = self.proj(p)?;
            let _ = write!(d, "{}{x:.3} {y:.3}", if i == 0 { 'M' } else { 'L' });
        }
        if d.is_empty() {
            return Err("Lastplan · leere Lastfläche.".into());
        }
        d.push('Z');
        Ok(d)
    }
}
fn farbe(r: &V) -> String {
    let [a, b, c] = crate::lastmanager::raumfarbe(r["klasse"].as_str().unwrap_or_default());
    format!("#{a:02x}{b:02x}{c:02x}")
}
pub(super) fn grundrisse(d: &V, out: &mut String) -> R<()> {
    let b = &d["system"]["raumlasten"];
    let l = &d["loadManager"];
    let plaene = seq(&l["floorPlans"]);
    if plaene.is_empty() {
        return Ok(());
    }
    out.push_str("<h3>Lastpläne der Räume</h3><p>Die Farbe bezeichnet die Nutzungsgruppe. Grau bleibt außerhalb der zugewiesenen Nettoflächen. Weiße Aussparungen erhalten keine Last. Rot zeigt Teilflächen, Einzelkräfte und Mittelpunkte von Aufstandsflächen. Die Symbole sind vergrößert. Die Darstellung vereint auch alternative Laststellungen. Maßgebend ist die jeweilige Kombination.</p>");
    for (nr, g) in plaene.iter().enumerate() {
        let bild = Sichtfeld::neu(g)?;
        let name = txt(&g["storey"]);
        let orient = if bild.vorzeichen > 0. {
            "PLAN · +Y ↓"
        } else {
            "+Y ↑"
        };
        let _=write!(out,"<figure class='lastplan'><figcaption>{name} · Raumlasten · +X → · {orient}</figcaption><svg viewBox='0 0 760 366' role='img' aria-label='Lastplan {name}'>");
        let mut clips = BTreeMap::new();
        for (j, (id, rohre)) in g["plates"]
            .as_object()
            .ok_or("Lastplan · keine Platten.")?
            .iter()
            .enumerate()
        {
            let mut umriss = String::new();
            for e in seq(rohre) {
                umriss.push_str(&bild.ring(e)?);
            }
            let key = format!("decke{nr}-{j}");
            let _=write!(out,"<defs><clipPath id='{key}'><path d='{umriss}' clip-rule='evenodd'/></clipPath></defs><path d='{umriss}' fill-rule='evenodd' stroke='#7c909c' stroke-width='1.3' fill='#e8eef1'><title>{}</title></path>",esc(id));
            clips.insert(id.as_str(), key);
            begrenzen(out)?;
        }
        let mut extra = String::new();
        let mut legende = String::new();
        let mut labels = Vec::new();
        let mut marken = Vec::new();
        for eintrag in seq(&g["rooms"]) {
            let i = index(eintrag)?;
            let r = &b["raeume"][i];
            let nummer = i + 1;
            let bezeichnung = format!(
                "{} · {} · {}",
                txt(&r["nummer"]),
                txt(&r["name"]),
                txt(&r["klasse"])
            );
            let schirm = farbe(r);
            let d = bild.ring(&r["rand"])?;
            let ziele = seq(&r["traeger"])
                .iter()
                .map(|k| {
                    clips
                        .get(k.as_str().unwrap_or_default())
                        .ok_or("Lastplan · Platte fehlt.".to_string())
                })
                .collect::<R<Vec<_>>>()?;
            for key in &ziele {
                let _=write!(out,"<path clip-path='url(#{key})' fill='{schirm}' fill-opacity='.52' stroke='{schirm}' stroke-width='1.4' d='{d}'><title>{bezeichnung}</title></path>");
                begrenzen(out)?;
            }
            let mut zusatz = Vec::new();
            for e in seq(&eintrag["extras"]) {
                let v = &r["ergaenzung"][index(e)?];
                let bez = format!("{} · {}", txt(&v["fall"]), txt(&v["name"]));
                zusatz.push(bez.clone());
                if !seq(&e["ring"]).is_empty() {
                    let kontur = bild.ring(&e["ring"])?;
                    for key in &ziele {
                        let _=write!(extra,"<path clip-path='url(#{key})' fill='#d74136' fill-opacity='.16' stroke='#aa2619' stroke-width='1.65' stroke-dasharray='5 2' d='{kontur}'><title>{bez}</title></path>");
                    }
                    begrenzen(&extra)?;
                }
                if !e["point"].is_null() {
                    let [x, y] = bild.proj(&e["point"])?;
                    marken.push([x, y]);
                    let _=write!(extra,"<circle cx='{x:.2}' cy='{y:.2}' r='4.4' stroke='#fff' stroke-width='1.2' fill='#b62824'><title>{bez}</title></circle>");
                }
            }
            labels.push((bild.proj(&eintrag["label"])?, nummer));
            let _=write!(legende,"<span><b style='border-left:7px solid {schirm}'>{nummer}</b> {bezeichnung} · {} m²{}</span>", txt(&l["roomCheck"]["raeume"][i]["netto"]), if zusatz.is_empty(){String::new()}else{format!(" · {}",zusatz.join(" · "))});
        }
        out.push_str(&extra);
        let mut gesetzt = Vec::<[f64; 2]>::new();
        for ([x, y], nummer) in labels {
            let breite = 9. + nummer.to_string().len() as f64 * 3.8;
            let [u, v] = (0..=6)
                .flat_map(|n| {
                    (0..8).map(move |j| {
                        let w = std::f64::consts::FRAC_PI_4 * j as f64;
                        [
                            x + n as f64 * breite * 1.8 * w.cos(),
                            y + n as f64 * 17. * w.sin(),
                        ]
                    })
                })
                .find(|[a, b]| {
                    (breite..760. - breite).contains(a)
                        && (10.0..342.).contains(b)
                        && !marken
                            .iter()
                            .any(|[c, d]| (a - c).abs() < breite && (b - d).abs() < 11.)
                        && !gesetzt
                            .iter()
                            .any(|[c, d]| (a - c).abs() < 2. * breite && (b - d).abs() < 16.)
                })
                .unwrap_or([x, y]);
            gesetzt.push([u, v]);
            if (u - x).abs() + (v - y).abs() > 1. {
                let _=write!(out,"<line x1='{x:.2}' y1='{y:.2}' x2='{u:.2}' y2='{v:.2}' stroke='#10314a' stroke-width='1'/>");
            }
            let _ = write!(
                out,
                "<text x='{u:.2}' y='{:.2}' text-anchor='middle'>{nummer}</text>",
                v + 4.
            );
        }
        let m = 10_f64.powf((120. / bild.skala).log10().floor());
        let meter = if m * 5. * bild.skala <= 120. {
            m * 5.
        } else if m * 2. * bild.skala <= 120. {
            m * 2.
        } else {
            m
        };
        let ende = 20. + meter * bild.skala;
        let _=write!(out,"<path d='M20 349 V357 M20 353 H{ende:.2} M{ende:.2} 349 V357' fill='none' stroke='#10314a' stroke-width='1.5'/><text x='{:.2}' y='357'>{} m</text></svg><div class='legende'>{legende}</div></figure>",ende+7.,dez(meter));
        begrenzen(out)?;
    }
    Ok(())
}
