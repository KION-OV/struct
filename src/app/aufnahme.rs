//! Für die Bildausgabe liefert eframe die gerenderte App-Fläche. Im
//! interaktiven Betrieb wird ausschließlich das vorbereitete Modellblatt
//! angefordert. Die Datei wird immer neu angelegt.
use super::*;

pub(crate) type Fehler = Arc<std::sync::Mutex<Option<String>>>;
#[derive(Default)]
pub(super) struct Aufnahme {
    pub modell: bool,
    pub cli: bool,
    pub fehler: Fehler,
    ziel: Option<[usize; 2]>,
    anpassungen: usize,
    nr: u64,
}

fn schreiben(path: &Path, bild: &ColorImage) -> Result<(), String> {
    let bytes = bild
        .pixels
        .iter()
        .flat_map(|x| x.to_array())
        .collect::<Vec<_>>();
    let mut f = std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(path)
        .map_err(|e| format!("Bitte einen neuen Dateinamen wählen. {e}"))?;
    image::ImageEncoder::write_image(
        image::codecs::png::PngEncoder::new(&mut f),
        &bytes,
        bild.width() as u32,
        bild.height() as u32,
        image::ExtendedColorType::Rgba8,
    )
    .map_err(|e| format!("Modellbild unvollständig. {e}"))?;
    f.sync_all()
        .map_err(|e| format!("Bild konnte nicht gesichert werden. {e}"))
}
impl App {
    pub(crate) fn bildauftrag(&mut self, modell: bool, size: [f32; 2], fehler: Fehler) {
        self.aufnahme.cli = true;
        self.aufnahme.modell = modell;
        self.aufnahme.fehler = fehler;
        self.aufnahme.ziel = Some(size.map(|x| x as usize));
    }
    fn fertig(&mut self, c: &Context, result: Result<(), String>) {
        let Some(pfad) = self.capture.take() else {
            return;
        };
        if self.aufnahme.cli {
            if let Err(e) = result {
                *self.aufnahme.fehler.lock().unwrap() = Some(e);
            }
            self.exit_ok = true;
            c.send_viewport_cmd(ViewportCommand::Close);
        } else {
            self.frame = 0;
            self.aufnahme.modell = false;
            match result {
                Ok(()) => self.melden(format!("Modellbild gesichert · {}", pfad.display()), false),
                Err(e) => self.melden(e, true),
            }
        }
        c.request_repaint();
    }
    pub(super) fn bild_zeigen(&mut self, c: &Context) -> bool {
        if self.capture.is_none() || !self.aufnahme.modell || self.frame < 2 {
            return false;
        }
        if !self.aufnahme.cli {
            if c.input(|i| i.viewport().close_requested()) {
                c.send_viewport_cmd(ViewportCommand::CancelClose);
                self.fertig(c, Err("Bildausgabe abgebrochen".into()));
                self.anfordern(Aktion::Schliessen, c);
                return true;
            }
            if c.input(|i| i.key_pressed(Key::Escape)) {
                self.fertig(c, Err("Bildausgabe abgebrochen".into()));
                return true;
            }
        }
        if self.frame == 2 {
            if let Err(e) = self.raum.bildbereit(&self.plan, &self.stand) {
                self.fertig(c, Err(e));
                return true;
            }
        }
        let projekt = self.projekttext();
        self.raum.druckbild(c, &projekt, &mut self.wahl);
        true
    }
    pub(super) fn capture(&mut self, c: &Context) {
        if self.capture.is_none() {
            if self.raum.bildwunsch() && !self.aufnahme.cli {
                if let Err(e) = self.raum.bildbereit(&self.plan, &self.stand) {
                    self.melden(e, true);
                    return;
                }
                if let Some(mut path) = rfd::FileDialog::new()
                    .set_title("Modellbild als neue PNG-Datei sichern")
                    .set_file_name("Tragwerk.png")
                    .add_filter("Modellbild", &["png"])
                    .save_file()
                {
                    if path.extension().is_none() {
                        path.set_extension("png");
                    }
                    if !path
                        .extension()
                        .is_some_and(|ext| ext.eq_ignore_ascii_case("png"))
                        || path.exists()
                    {
                        self.melden(
                            "Für das Modellbild einen neuen PNG-Dateinamen wählen.",
                            true,
                        );
                        return;
                    }
                    self.aufnahme.modell = true;
                    self.capture = Some(path);
                    self.frame = 2;
                    c.request_repaint();
                }
            }
            return;
        }
        // Der Fensterstart erfolgt in Windows-Anzeigepunkten. Bei 125 %
        // wäre ein verdecktes 1440er Fenster physisch 1800 Pixel breit.
        // Erst nach dem Wechsel auf 1:1 die Pixelgröße einstellen, damit
        // die echte Oberfläche im gewünschten Layout gerendert wird.
        if let Some([w, h]) = self.aufnahme.ziel {
            let p = c.pixels_per_point();
            let px = c.screen_rect().size() * p;
            if (p - 1.).abs() > 0.0001
                || (px.x - w as f32).abs() > 0.5
                || (px.y - h as f32).abs() > 0.5
            {
                if self.aufnahme.anpassungen >= 40 {
                    self.fertig(
                        c,
                        Err(format!(
                            "Grafikfenster erreicht die gewünschte Größe {w} × {h} Pixel nicht."
                        )),
                    );
                    return;
                }
                self.aufnahme.anpassungen += 1;
                self.frame = 0;
                c.set_pixels_per_point(1.);
                c.send_viewport_cmd(ViewportCommand::InnerSize(vec2(w as f32, h as f32) / p));
                c.request_repaint();
                return;
            }
        }
        self.frame += 1;
        if self.frame == 5 {
            self.aufnahme.nr = self.aufnahme.nr.wrapping_add(1);
            c.send_viewport_cmd(ViewportCommand::Screenshot(UserData::new(self.aufnahme.nr)));
        }
        if let Some(bild) = c.input(|i| {
            i.events.iter().find_map(|e| {
                if let Event::Screenshot {
                    viewport_id,
                    user_data,
                    image,
                } = e
                {
                    if self.frame > 5
                        && *viewport_id == ViewportId::ROOT
                        && user_data.data.as_ref()?.downcast_ref::<u64>() == Some(&self.aufnahme.nr)
                    {
                        return Some(image.clone());
                    }
                }
                None
            })
        }) {
            let result = if self.aufnahme.ziel.is_some_and(|s| s != bild.size) {
                Err("Bildgröße und Anforderung stimmen nicht überein.".into())
            } else if self.aufnahme.modell {
                self.plan.aktuell()
            } else {
                Ok(())
            }
            .and_then(|_| schreiben(self.capture.as_ref().unwrap(), &bild));
            self.fertig(c, result);
        } else if self.frame > 400 {
            self.fertig(c, Err("Der Grafikadapter liefert kein Bild.".into()));
        }
        c.request_repaint();
    }
}
