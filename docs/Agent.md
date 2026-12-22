# KI-Agent in KIONOV.struct

Der Dialog erscheint beim ersten regulären Start. Wähle **Ohne KI**, **Später einrichten** oder einen Anbieter. Die Fachwerkzeuge, die FEM und die lokalen Regeln lassen sich jederzeit manuell verwenden. Über **Strg+J → Einstellungen**, das Menü **… → Einstellungen · KI-Agent** oder die Hilfe erreichst du die Auswahl erneut.

**Auswahl speichern** legt das Profil im persönlichen Konfigurationsverzeichnis ab. Unter Windows ist das `%LOCALAPPDATA%\KIONOV\struct\ki.json`. Die Wahl gilt für Tragwerk, Bewehrung und Holzwerkplanung. Beim Start einer Bildschirmaufnahme und bei den automatischen Oberflächentests wird das persönliche Profil nicht geöffnet.

## Anbieter

- **ChatGPT** nutzt die installierte Codex CLI. Bei der Auswahl wird die aktuelle Anmeldeart über den [Codex App Server](https://learn.chatgpt.com/docs/app-server) abgefragt. Eine bestehende ChatGPT-Anmeldung bleibt erhalten. Bei einem anderen Kontotyp zeigt STRUCT einen Hinweis. Fehlt die Anmeldung, öffnet **Bei ChatGPT anmelden** nach einer erneuten Prüfung den [Anmeldevorgang im Browser](https://learn.chatgpt.com/docs/auth). Wähle eine Modellkennung aus der persönlichen Liste. Die App sucht die ausführbare Datei im Programmpfad und bei der üblichen Windows-npm-Installation. Optional kannst du mit `KIONOV_CODEX_EXE` den absoluten Programmpfad angeben. STRUCT liest keine Anmeldedateien. Für eine Frage startet ein kurzlebiger Textauftrag. Die fachliche Auswertung der Antwort erfolgt in STRUCT.
- **Lokales Modell** erwartet einen selbst betriebenen OpenAI-kompatiblen Dienst auf dem eigenen Gerät. Mit der Voreinstellung `http://127.0.0.1:18473/v1` und Modell `grat` ist das Ziel `POST /v1/chat/completions`. Die bisherigen Startervariablen `KIONOV_ASTRA_PORT` und `KIONOV_ASTRA_MODEL` bleiben als technische Startwerte erhalten. `KIONOV_AI_PORT` und `KIONOV_AI_MODEL` haben beim erstmaligen Einrichten Vorrang. Eine gespeicherte Auswahl bleibt bestehen. Die App installiert und startet keine Modelle.
- **Modellserver** erwartet die Basis-URL und die genaue Modellkennung. Verwende HTTPS. In einem privaten Netz ist unverschlüsseltes HTTP mit einer privaten IP-Adresse für geeignete Testdaten möglich. Keine Zugangsdaten, Fragmente oder Abfrageparameter in die URL schreiben. Falls dein Dienst einen Bearer benötigt, kann die Startumgebung `KIONOV_STRUCT_SERVER_TOKEN` und die zugehörige HTTPS-Basis in `KIONOV_STRUCT_SERVER_URL` setzen. Ein abweichendes Ziel sperrt diesen Zugang. STRUCT folgt keinen Weiterleitungen und wechselt den Dienst oder das Modell nie automatisch.

## Vor dem Senden

Die Fachanfrage im Tragwerk enthält ungesperrte Objekte, die aktuelle Auswahl, das Gespräch sowie verfügbare Last-, Lager-, Kombinations- und Ergebnisangaben. Büro- und Projektregeln für externe Daten gelten auch bei kleinen Ausschnitten. Im Tragwerk kannst du den Verlauf ausdrücklich im Entwurf speichern. Das Gespräch gehört nicht zum Rechenbericht. Der Bewehrungsdialog beschränkt sich auf die Bügelbereiche des aktiven Trägers. In der Holzwerkplanung sind die ausgewählte Baugruppe, Bauteile, Stifte und Bohrungen maßgebend.

Ein Auftrag an das lokale Modell benötigt den Klick auf **Fragen** oder Enter. Bei ChatGPT und einem Modellserver zeigt STRUCT zusätzlich das Ziel, das Modell und den fachlichen Auftrag an. Prüfe den Inhalt und wähle **Einmal senden** oder **Abbrechen**. Nach einem Projektwechsel ist der Auftrag ungültig. Eine bereits übermittelte Nachricht lässt sich durch Verwerfen der Antwort nicht zurückholen.

Ein Vorschlag verändert den Entwurf erst bei Übernahme. Prüfe Objektzuordnung und Einheiten in der Vorschau. Korrigiere über den Dialog oder direkt in der Fachmaske. **Strg+Z** nimmt einen übernommenen Schritt zurück. Eine Rechenbestätigung, die Beurteilung einer Konstruktion und jede Freigabe bleiben eigenständige Handlungen.

## Prüfgrenze

Die automatisierten Tests verwenden synthetische Antworten auf der Loopback-Schnittstelle und prüfen die Anbieterauswahl, eine verworfene Serveranfrage und die Zuordnung von App-Server-Antworten. Die persönliche Browseranmeldung, der tatsächliche ChatGPT-Auftrag und der Betrieb an einem entfernten Modellserver erfordern eine gesonderte Prüfung mit dafür freigegebenen Daten.
