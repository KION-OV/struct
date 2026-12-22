use super::R;
use serde_json::Value;
use std::{io::Read, time::Duration};
use url::{Host, Url};

pub(super) fn ziel(basis: &str, lokal: bool) -> R<String> {
    if basis.len() > 1024
        || basis.contains(['\\', '@', '?', '#', '%'])
        || basis.chars().any(|c| c.is_control() || c.is_whitespace())
        || !basis.contains("://")
    {
        return Err(
            "Basis-URL ohne Anmeldedaten, Leerzeichen, Parameter oder Fragment angeben.".into(),
        );
    }
    let mut url = Url::parse(basis).map_err(|_| "Bitte eine vollständige Basis-URL eingeben.")?;
    if !matches!(url.scheme(), "http" | "https")
        || url.port() == Some(0)
        || !url.username().is_empty()
        || url.password().is_some()
    {
        return Err("Nur HTTP(S) mit gültigem Port und ohne Zugangsdaten.".into());
    }
    let (auf_pc, privat) = match url.host().ok_or("Serveradresse fehlt.")? {
        Host::Domain("localhost") => (true, false),
        Host::Ipv4(a) => (a.is_loopback(), a.is_private()),
        Host::Ipv6(a) => (a.is_loopback(), a.is_unique_local()),
        _ => (false, false),
    };
    if lokal && !auf_pc {
        return Err("Lokales Modell erfordert 127.0.0.1, [::1] oder localhost. Für andere Ziele Modellserver wählen.".into());
    }
    if auf_pc && url.host_str() == Some("localhost") && url.scheme() == "http" {
        url.set_host(Some("127.0.0.1"))
            .map_err(|_| "Ungültige Adresse.")?;
    }
    if !lokal && auf_pc {
        return Err("Für Adressen auf diesem Rechner bitte „Lokales Modell“ wählen.".into());
    }
    if !lokal && !privat && url.scheme() != "https" {
        return Err("Modellserver außerhalb des privaten Netzes benötigen HTTPS.".into());
    }
    let path = url.path().trim_end_matches('/').to_owned();
    if path.contains("sk-") || path.contains("/token/") {
        return Err("Keine Zugangsdaten in der Basis-URL verwenden.".into());
    }
    if path.is_empty() {
        url.set_path("/v1/chat/completions")
    } else if path.ends_with("/chat/completions") {
        url.set_path(&path)
    } else {
        url.set_path(&format!("{path}/chat/completions"))
    }
    Ok(url.into())
}
pub(super) fn anfrage(ziel: &str, body: Value, server: bool) -> R<Value> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
    let a: ureq::Agent = ureq::Agent::config_builder()
        .proxy(None)
        .max_redirects(0)
        .http_status_as_error(false)
        .timeout_global(Some(Duration::from_secs(360)))
        .timeout_connect(Some(Duration::from_secs(8)))
        .user_agent(concat!("KIONOV.struct/", env!("CARGO_PKG_VERSION")))
        .build()
        .into();
    let mut req = a.post(ziel);
    // Optionale Serverauthentifizierung nur für die explizit gebundene,
    // verschlüsselte Adresse. Kein implizites Weiterreichen bei Serverwechsel.
    if server {
        if let Ok(token) = std::env::var("KIONOV_STRUCT_SERVER_TOKEN") {
            if !token.is_empty() {
                let bindung = std::env::var("KIONOV_STRUCT_SERVER_URL")
                    .ok()
                    .and_then(|s| self::ziel(&s, false).ok());
                if !ziel.starts_with("https://") || bindung.as_deref() != Some(ziel) {
                    return Err("Serverzugang nur über die gebundene HTTPS-Adresse. KIONOV_STRUCT_SERVER_URL prüfen.".into());
                }
                if !token.bytes().all(|b| b.is_ascii_graphic()) {
                    return Err("Serverzugang ungültig.".into());
                }
                req = req.header("Authorization", format!("Bearer {token}"));
            }
        }
    }
    let r = req
        .header("Content-Type", "application/json")
        .send(body.to_string().as_bytes())
        .map_err(|_| {
            "Modell nicht erreichbar. Adresse, Dienst, Zertifikat und Zeitlimit prüfen."
        })?;
    if r.status().as_u16() != 200 {
        return Err(format!(
            "Modellserver meldet HTTP {}. Keine Weiterleitung oder Ersatzanfrage.",
            r.status().as_u16()
        ));
    }
    let mut antwort = Vec::new();
    r.into_body()
        .into_reader()
        .take(2_000_001)
        .read_to_end(&mut antwort)
        .map_err(|_| "Modellantwort abgebrochen.")?;
    if antwort.len() > 2_000_000 {
        return Err("Modellantwort zu groß.".into());
    }
    let wert: Value =
        serde_json::from_slice(&antwort).map_err(|_| "Modellantwort ist kein gültiges JSON.")?;
    if wert["choices"].as_array().is_none_or(|a| a.len() != 1) {
        return Err("Genau eine Antwort erwartet.".into());
    }
    Ok(wert)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn keine_stille_umleitung() {
        assert_eq!(
            ziel("http://localhost:18473", true).unwrap(),
            "http://127.0.0.1:18473/v1/chat/completions"
        );
        assert_eq!(
            ziel("https://modell.example/api/v1/", false).unwrap(),
            "https://modell.example/api/v1/chat/completions"
        );
        for u in [
            "http://10.1.1.2",
            "http://127.0.0.1.example",
            "http://u:p@127.0.0.1",
            "file:///test",
            "http://localhost:123/a?x=y",
        ] {
            assert!(ziel(u, true).is_err())
        }
        assert!(ziel("http://extern.example", false).is_err());
    }
}
