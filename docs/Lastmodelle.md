
# Charakteristische Einwirkungen für Hochbauten

## Arbeitsablauf

1. Im Fachmodell die tragenden Körper und ihre Geometrie festlegen. Unter **Lasten** die Funktion **Last aus EN 1991 ermitteln** öffnen. Einen Basisfall und einen ebenen Flächenkörper oder geraden Stab wählen. Bei Stäben die Einzugsbreite des tatsächlich diesem Stab zugewiesenen Streifens eingeben. Dieselbe Last nicht zusätzlich auf die angrenzende Platte setzen.
2. Land, Normausgabe mit nationalem Anhang, genaue Fundstelle und Lastquelle angeben. Die Lastquelle bezeichnet den physischen Ursprung, etwa eine konkrete Dachhaut. Für einen Bezug zur Objektbilanz zusätzlich die originale Objekt-ID angeben. Die Eingabe lässt sich auch unvollständig als Fachentwurf speichern.
3. Ansatz und Vorzeichen über die angezeigte Resultierende in XYZ prüfen. **Last für diesen Stand übernehmen** bindet den Ansatz an den Empfänger und den PLAN-Stand. Geometrie, Kennung, Fall, Quelle oder Eingabewerte nachträglich geändert? Erneut prüfen und übernehmen. Eine Revision verlangt die erneute Übernahme auch bei gleichen Größen.
4. Einwirkungen unter EN 1990 abgleichen, ständige Lasten als G, Nutzlasten und reguläre Schnee- und Windstellungen als Q einordnen. Belege für Kombinationsfaktoren getrennt eintragen. Das Gesamtnetz prüfen, fachlich bestätigen und rechnen. Alle Lasten eines Basisfalls wirken gleichzeitig. Für einzelne Windrichtungen, Innendruckvarianten, asymmetrische Schneebilder und alternative Nutzlaststellungen jeweils eigene Fälle wählen. In einer Stellung die gleichzeitig wirkenden Felder unter demselben Fall erfassen. Unterschiedliche Windfälle untereinander und unterschiedliche Schneefälle untereinander als Alternativen gruppieren oder ausschließen.
5. Mit **Rechenbericht speichern** werden Ansatz, Lastfall, Empfänger, Revisionsbezug und Zwischenergebnisse im Feld `loadDerivations` ausgegeben. Der Fachentwurf speichert auch offene Eingaben. Das Verfahren beurteilt keine bauaufsichtliche Geltung und erteilt keine Bemessungsfreigabe.

## Modelle und Einheiten

**Schichten** umfassen die tatsächlichen Dicken in m und die Wichten in kN/m³. Die Summe der Produkte ergibt die Last pro tatsächlicher Fläche in kN/m². Bei enthaltenem tragendem Eigengewicht das entsprechende Feld aktivieren. Dann ist ein zusätzlicher Ansatz aus der Wichte des Empfängers gesperrt. Gleiche Quellen und überlagerte Lastansätze werden auf demselben Empfänger geprüft. Die Software kann unterschiedliche Bezeichnungen für dieselbe physische Last auf mehreren Objekten nicht zuverlässig erkennen.

**Nutzung** erfordert Kategorie, ggf. nationale Untergruppe, Stellung und charakteristischen Wert. qk wirkt vertikal auf den Grundriss. Eine lokale Einzellast Qk bekommt einen eigenen Fall und einen globalen Angriffspunkt in m. Randabstände, Aufstandsflächen, örtliche Effekte und erforderliche weitere Stellungen fachlich bestimmen. Keine automatische Ermittlung des ungünstigsten Lastorts. Reduktionen erst in der Kombinationsrechnung prüfen.

**Schnee** wirkt vertikal auf die Horizontalprojektion. Die Grundlast ist sk × Ce × Ct × μ. Für eine Schale liefert ihre Normale die Neigung und den Projektionsfaktor. Bei Stäben die Dachneigung gesondert angeben, die horizontale Einzugsbreite mit der horizontal projizierten Stablänge kombinieren. Die deutsche Automatik folgt DIN EN 1991-1-3/NA:2019-04, Gleichungen NA.1 bis NA.3 mit Sockel nach Bild NA.2, einschließlich der Erhöhung für 1a und 2a. Sie gilt im Programm für 0 bis 1500 m. Standort, Zonenzuordnung, Ausnahmen und höhere örtliche Werte prüfen. Maßgebende örtliche Werte lassen sich direkt eintragen. Für Österreich sk und μ aus den Projektunterlagen übernehmen. Die Regelform für deutsche Flach-, Pult- und einzelne Satteldachflächen verwendet Tabelle NA.1 mit NA.5, einschließlich der kleineren Dachgrundrissabmessung. Für ein Satteldach beide Dachseiten getrennt modellieren und alle relevanten Stellungen einschließlich der asymmetrischen mit den zugehörigen Formbeiwerten eingeben. Für deutsche horizontale Flachdächer mit Grundwert μ = 0,8 lässt sich in einer Zone die gewöhnliche Verwehung an einem Aufbau oder Höhensprung aktivieren. Grundlage sind EN 1991-1-3 Abschnitte 6.2 und 5.3.6 sowie DIN EN 1991-1-3/NA:2019-04, einschließlich NA.9 bis NA.11. Höhe, Wichte und die gesamte verfügbare Strecke ab Hindernis angeben. Bei einem Höhensprung zusätzlich beide Dachbreiten und den fachlich ermittelten Gleitanteil eintragen. Prüfe Vordachbedingungen und alpine Region. Der Verlauf fällt über die begrenzte Länge 2h zwischen 5 und 15 m linear zum Grundwert. Kürzere Dachstrecken schneiden das Profil ab. Für andere Fälle die vollständigen Formbeiwerte und betroffenen Längen direkt eintragen. Außergewöhnliche Schneelasten sind gesondert zu prüfen.

**Wind** benötigt Standort, Anströmrichtung, Geländekategorie, äußere und innere Bezugshöhen über Gelände, Außennormale und zugehörige Druckbeiwerte. Positive Nettowerte wirken entgegen der äußeren Einheitsnormalen. Für Sog kehrt sich die Richtung um. Die Normale eines Stabs steht senkrecht zur Achse. Die Einzugsbreite bezeichnet die wirksame Fläche pro m Stab. Der Ansatz lautet qp(ze) × cpe − qp(zi) × cpi. Die beiden Böengeschwindigkeitsdrücke in kN/m² lassen sich gemäß nationalem Verfahren direkt einsetzen. Nur wenn im Projekt zulässig, das logarithmische Profil wählen. Dieses berechnet für z = max(Bezugshöhe, zmin) bis 200 m

- vb = vb,0 × cdir × cseason
- vm = kr × ln(z/z0) × co × vb
- Iv = kI / (co × ln(z/z0))
- qp = (1 + 7 Iv) × ρ × vm² / 2000 in kN/m² für ρ in kg/m³ und vm in m/s.

Keine automatisch angesetzten nationalen Geländeparameter, Gebäudezonen, aerodynamischen Beiwerte, dynamischen Strukturbeiwerte oder Reibungsanteile. Tragwerksdynamik, offene Bauwerke, besondere Topografie und weitere erforderliche Lastbilder gesondert behandeln.

## Teilzonen

Bei ebenen Flächen sind rechteckige Zonen entlang der angezeigten lokalen Achsen möglich. Null liegt beim jeweiligen kleinsten Projektionswert der Kontur. Die erste Konturkante definiert x. Die Zonen ersetzen den Grundwert auf ihrer Nettofläche. Für Nutzung qk, für Schnee das gesamte μ und für Wind cpe an den beiden Rändern eingeben. Gleiche Randwerte erzeugen eine konstante Last. Unterschiedliche Werte erzeugen einen linearen Verlauf entlang der gewählten Achse. Überschneidungen sind gesperrt. Öffnungen und Außenkontur werden durch das bestehende Netz berücksichtigt.

Die Rechnung schneidet jede Zone mit jedem betroffenen Schalendreieck. Auf den Teilpolygonen integriert sie die Differenz zur Grundlast mit den linearen Formfunktionen. So bleiben Resultierende und erstes Flächenmoment auch bei einem Zonenrand durch eine Zelle erhalten. Die Resultierende wird mit der geometrischen Vorberechnung abgeglichen. In der gespeicherten Lastzeile ist bei Zonen der Vektor der Richtungsfaktor für diese Integration. Für die tatsächlichen Werte siehe die Herleitung und die Randlasten im Bericht.

## Quellen und Anwendungsgrenzen

Erste Eurocode-Generation. Der deutsche Schneeanhang wurde lokal im Primärtext geprüft. Für die übrigen nationalen Ausgaben dienen die Verzeichnisse als Ausgabenbeleg. Die standortbezogenen Vorgaben und Tabellenwerte sind projektspezifisch mit Abschnitt und Ausgabe zu dokumentieren.

- Deutschland. [DIBt-Zuordnungen](https://www.dibt.de/de/wir-bieten/technische-baubestimmungen/), [Nutzlasten](https://www.dinmedia.de/de/norm/din-en-1991-1-1-na/135067321) mit [A1](https://www.dinmedia.de/de/norm/din-en-1991-1-1-na-a1/230111919), [Schnee](https://www.dinmedia.de/de/norm/din-en-1991-1-3-na/301647243), [Wind](https://www.dinmedia.de/en/standard/din-en-1991-1-4-na/379080426).
- Österreich. [Nutzlasten](https://www.austrian-standards.at/de/shop/onorm-b-1991-1-1-2020-12-01~p2557478), [Schnee](https://www.austrian-standards.at/de/shop/onorm-b-1991-1-3-2022-05-15~p2870247), [Wind](https://www.austrian-standards.at/en/shop/onorm-b-1991-1-4-2023-04-01~p2882487).
- [JRC-Handbuch, Kapitel 5, Abschnitt 3.3](https://eurocodes.jrc.ec.europa.eu/sites/default/files/2021-12/handbook4.pdf#page=129) als unabhängige Rechenkontrolle für das Windprofil. Die Parameter des dortigen Beispiels sind keine deutschen oder österreichischen Vorgabewerte.

Für Laststellungen über die gesamte Hülle, die Randeinleitung überdeckter Öffnungen und den Vergleich mit den tatsächlich angesetzten FE-Lasten siehe [Lastbilder](Lastbilder.md).
