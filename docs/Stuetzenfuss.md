# Stahlstützenfuß mit Fußplatte und Verankerung

STRUCT ordnet einer Stahlstütze ein Fußdetail zu. Für jede ständige und vorübergehende STR-Kombination aus dem Gesamtmodell zeigt die Fachseite die zugehörigen Kräfte und Momente, die aktive Druckfläche, die Beanspruchung jedes Ankers sowie die maßgebenden Vergleiche an Stahl und Beton. Ein Klick in die Draufsicht wählt den Anker aus. Der Schnitt zeigt Einbindetiefe und Betonränder.

Die Ergebnisse sind für die technische Prüfung bestimmt. Ein berechneter Ausnutzungsgrad unter 100 % gibt das Detail nicht frei.

## Anwendung am Gebäude

1. Im System eine einzelne senkrechte I/H-Stütze mit hinterlegtem Stahlprofil und einem Lager am unteren Ende anlegen. Der Knoten liegt an der Oberkante der Stahlplatte. Die Stützenrichtung darf von oben nach unten verlaufen.
2. Einwirkungen einschließlich Eigengewicht zuordnen, Land, Region und erste Eurocode-Generation wählen und das Tragwerk bestätigen und rechnen.
3. Auf der Seite **Stützenfuß** die Stab-ID wählen. Die vorgeschlagenen Abmessungen anpassen. Platte und Profil haben getrennte Werkstoffdaten mit Dickenbereich. Das Lochbild liegt mittig auf der Platte, zwei Anker je Reihe außerhalb der beiden Flansche.
4. Rechteckigen Sockel mit vier Randabständen ab Plattenmitte, Beton, Mörtel, Bettungsansatz und Bewehrung eintragen. Das Modell ist auf gerissenen bewehrten Normalbeton C20/25 bis C50/60 ohne Fasern begrenzt.
5. Produkt und Montage wählen. Beim einbetonierten HPM L die ETA-Größe wählen. Für einen nachträglich montierten, drehmomentkontrollierten Spreizanker sind alle produktabhängigen Kennwerte einzugeben. Die Auswahl muss zur konkreten Betongüte, Einbindetiefe und Montage passen.
6. Nationale Festlegungen, Geltung, Materialnachweise, Ausführungsplan, Steifigkeit, Kontakt und Montage mit Fundstellen angeben. Die letzten beiden Bestätigungen setzen eine vorgelagerte Prüfung der tatsächlichen Voraussetzungen voraus.
7. Eingaben an den Gebäudelauf binden. Den maßgebenden Fall und die weiteren Kombinationen einschließlich der offenen Punkte prüfen.

Eine geänderte Bemessung, ein abweichendes Lastmodell, eine andere Reaktionsfolge oder ein neuer Systemstand verliert die bisherige Ergebnisbindung. Rechenfehler, unzulässige Ankerdaten und uneindeutige Lagerzuordnung sperren die jeweilige Stütze. Andere Stützen desselben Projekts bleiben auswertbar.

## Normen und Geltung

| Bereich | Grundlage |
|---|---|
| Stahl | [DIN EN 1993-1-8 im Niedersächsischen Ministerialblatt 37 j/2012](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=77), insbesondere Tabellen 3.4, 6.2 und 6.6 sowie Abschnitte 3.10, 4.5, 6.2.2, 6.2.4 bis 6.2.6. Für Nettoquerschnitte gilt [EN 1993-1-1 Abschnitt 6.2.3](https://www.niedersachsen.de/download/80808/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37h.pdf#page=55). |
| Beton | [DIN EN 1992-1-1 Abschnitt 6.7](https://www.niedersachsen.de/download/80807/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37g.pdf#page=125) und [EN 1992-4:2018 mit deutschem Anhang im Niedersächsischen Ministerialblatt 23 a/2021](https://www.niedersachsen.de/download/170408/Nds._MBl._Nr._23a_2021_vom_21.06.2021_Anlagenband_1.pdf#page=76). |
| Deutschland | [DIN EN 1992-4/NA:2019-04](https://www.dinmedia.de/de/norm/din-en-1992-4-na/301820610) übernimmt bei 4.4.2.2(2) die empfohlenen Faktoren. Die Eingabe beschränkt γc der Verankerung auf 1,50 für die betrachtete Bemessungssituation. [DIN EN 1993-1-8/NA:2020-11](https://www.dinmedia.de/de/norm/din-en-1993-1-8-na/325675793) ist inzwischen ersetzt. Für Projekte der ersten Generation sind Anwendbarkeit, Faktoren und Mindestnahtdicke anhand der eingeführten Ausgabe zu belegen. |
| Österreich | [ÖNORM EN 1992-4:2019-04-01](https://www.austrian-standards.at/de/shop/onorm-en-1992-4-2019-04-01~p2466606) gemeinsam mit [ÖNORM B 1992-4:2021-08-15](https://www.austrian-standards.at/de/shop/onorm-b-1992-4-2021-08-15~p2590178), [ÖNORM EN 1993-1-8:2012-03-01](https://www.austrian-standards.at/de/shop/onorm-en-1993-1-8-2012-03-01~p1924763) und [ÖNORM B 1993-1-8:2015-11-01](https://www.austrian-standards.at/de/shop/onorm-b-1993-1-8-2015-11-01~p2166052). Die öffentlich verifizierten Angaben identifizieren die Ausgaben. Für nationale Zahlenwerte und Verfahrensregeln verlangt die Anwendung einen projektspezifischen Beleg. |
| Einbetonierter Anker | [DIBt, ETA-02/0006 vom 07.08.2026](https://www.dibt.de/pdf_storage/2026/ETA-02%210006%288.06.01-273%2126%29.pdf), insbesondere Anhänge A2–A4, B1–B3, C1 und C2. Die [Produktseite des DIBt](https://www.dibt.de/de/service/zulassungsdownload/detail/eta-020006) führt die Ausgaben. |

Der Eingabebereich der Sicherheitsbeiwerte ist bewusst auf einen Ausschnitt der ständigen und vorübergehenden Hochbausituation begrenzt. Die Eingabegrenzen sind keine Aussage zur Verwendbarkeit anderer Werte im jeweiligen Land. Die Länderwahl prüft die Systemzuordnung. Eine Fundstellenangabe ist kein automatischer inhaltlicher Nachweis ihres Texts.

## Kräfte und Kontakt

Die Zuordnung verlangt einen eindeutigen Lagerknoten am unteren Stützenende ohne mittragende Schale, weiteren Stab oder starren Arm. Lagerfesthaltungen und Federn müssen mit dem Modell übereinstimmen. Jede der sechs globalen Reaktionskomponenten wird mit der gewichteten Summe der Basisreaktionen verglichen. Lokale Achsen sind u in Flanschrichtung und v in Richtung der Profilhöhe. Das Kreuzprodukt u × v zeigt nach oben. Die Fußlast ist die Gegenwirkung zur Lagerkraft.

Druck N ist positiv. Die Last am oberen Plattenrand wird auf die untere Plattenfläche transportiert. Dabei ändern sich die Biegemomente um −t Vv und +t Vu. Die Nahtgruppe verwendet die Lasten an der Oberkante. Der Kontaktansatz arbeitet mit einer affinen Verschiebung w über der Plattenfläche. Der Anteil unter Druck ergibt p = max(0, Ec · w / hB). Die Anker wirken ausschließlich bei negativer Verschiebung mit T = max(0, −Es As w / (hef + t + g)). Die Bettungstiefe hB begründet die projektseitige Nachgiebigkeit. Es gilt Es = 210 000 MPa. Die Federansätze sind Modellannahmen und müssen zur Einbausituation passen.

Die Pressfläche besteht aus den um die Ausbreitungsbreite c erweiterten Gurt- und Stegflächen. Ihre Überschneidungen werden einmal gezählt. Überstände jenseits der Plattenkante und die umschreibenden Quadrate der Ankerlöcher entfallen. Jedes Rechteck wird an der Nulllinie geschnitten. Über die entstehenden Polygone werden die Flächenmomente bis zum zweiten Grad direkt integriert. Ein gedämpftes Newton-Verfahren bestimmt die drei Unbekannten mit wechselnder Druckzone und wechselnden Zugankern. Der Nachweis erfordert Gleichgewicht von N, Mu und Mv. Singuläre, numerisch instabile oder nicht konvergierte Fälle werden verworfen. Die Kontaktberechnung kann vollständigen Druck, zweiachsigen Teilkontakt, reinen Zug und einen unbelasteten Fuß unterscheiden.

Die Ausbreitungsbreite folgt aus t √(fy / (3 fjd γM0)). Für den Druckwiderstand wird keine Erhöhung aus einer größeren Lastverteilungsfläche beansprucht. Die Rechnung verwendet βj = 2/3 unter den Mörtelbedingungen des Abschnitts 6.2.5(7) und begrenzt die höchste örtliche Pressung. Bei Mörtel begrenzt dessen Druckfestigkeit geteilt durch γC den Ansatz zusätzlich. Bei unmittelbarer planebener Auflagerung verbleibt dieselbe Abminderung als Rechenannahme. Die Spannungsverteilung aus dem Kontaktmodell ergänzt die normative Komponente. Teilflächenquerzug und die Krafteinleitung in das Fundament bleiben eigene Nachweise.

Bei zentrischem Druck werden beide Flansche und der Steg ohne Überschneidungen angesetzt. Sobald ein Biegemoment auftritt, entfällt der zusätzliche Stegstreifen. Die beiden Gurtflächen sind an der Mittellinie begrenzt. Davon unabhängig ermittelt STRUCT die Kräfte der beiden Seiten aus N und Mu nach [EN 1993-1-8 Abschnitt 6.2.8 und Tabelle 6.7](https://www.niedersachsen.de/download/80828/Nds._MBl._Nr._37_2012_vom_30.10.2012_Anlagenband_37j.pdf#page=108). Der Abstand des Druckpunkts zur Mitte beträgt (h − tf) / 2, der Abstand der Zugreihe die Hälfte des Ankerrasters in v. Aus dem Gleichgewicht ergeben sich zwei Druckkräfte, zwei Zugkräfte oder ein Paar aus Druck und Zug. Das vermeidet eine Division durch N bei reiner Biegung.

Die Druckseite wird durch den kleineren Widerstand aus Gurtpressfläche und elastischem Stützenquerschnitt begrenzt. Für den Stegzug gilt eine untere Abschätzung mit der kleineren Breite aus angeschweißter Platte und T-Stummel. Für den Schubeinfluss wird der ungünstige Wert ω₂ aus Tabelle 6.3 verwendet. Der Spannungsanteil der schwachen Achse und eine Schubhülle aus Querkräften und Torsion mindern die rechnerische Spannungsreserve. Diese Zusatzannahmen betreffen die Anwendung auf zweiachsige Fälle. Die ausgegebene Momentengrenze bezieht sich auf die Lastgerade im N/Mu-Diagramm bei festgehaltenen übrigen Schnittgrößen. Eine vollständige räumliche Momenten-Rotations-Kennlinie folgt daraus nicht. Kann die Stütze schon unter gleichmäßigem Druck der Klasse 4 angehören, bleibt dieses Kräftepaar offen. Die elastischen Ankerlasten aus EN 1992-4 werden getrennt ermittelt.

## Stahl und Verankerung

Die acht wirksamen geraden Kehlnähte folgen den beiden äußeren und vier inneren Flanschkanten sowie beiden Stegseiten. Ausrundungen und Endabzüge entfallen. Flächen, erste und zweite Momente werden an der Nahtwurzel gebildet. Die aus Druck oder Zug, Biegung, Querkraft und Torsion überlagerte Resultierende wird an allen Linienenden im vereinfachten Verfahren verglichen.

Die überstehenden Ankerreihen werden als getrennte T-Stummel behandelt. Die wirksamen Längen aus kreisförmigen und geradlinigen Fließmustern begrenzen das Fließmoment. Die Dehnlänge entscheidet zwischen den Modi mit und ohne Abstützung. Bei ungleichmäßigem Zug wird zusätzlich mit dem doppelten größeren Ankerzug je Reihe gerechnet. Die Berechnung dokumentiert die elastische Streifenhülle und die Verformung eines Kragstreifens relativ zum Ankerweg. Der Hinweis bei 10 % ist eine interne Modellwarnung. Falls zusätzliche Hebelkräfte möglich sind oder die Steifigkeit fraglich ist, sind die Grundwerte für die Anker mit einer verformbaren Platte und tatsächlicher Abstützung nachzurechnen.

Die Querkraft wirkt ohne Reibungsanteil an vier gleichen Ankern. Torsion wird entsprechend den Ortsvektoren und dem polaren Moment der Ankergruppe aufgeteilt. Die Stahlseite zeigt Zug, Abscheren, Lochleibung, Durchstanzen, Blockversagen und Nettostreifen. Für Lochleibung und die beiden Plattenrichtungen verwendet das Programm zusätzliche ungünstige Summen. Für den Stahlquerschnitt des Ankers wird ergänzend zur ETA ein reduzierter Scheransatz mit 0,5 und der kleinere Widerstand aus EN 1993-1-8 Abschnitt 6.2.2(7) verglichen. Diese Zusatzvergleiche ersetzen keine produktbezogene Leistungserklärung.

Für die Verankerung ermittelt STRUCT die einander beeinflussenden Anker aus den projizierten Flächen. Deren Vereinigung wird einzeln an allen vier realen Sockelrändern beschnitten. Auch drei aktive Anker ergeben ihre tatsächliche L-förmige Überdeckung. Die Exzentrizität folgt aus geometrischem Mittelpunkt und Lastschwerpunkt der wirksamen Anker in beiden Richtungen. Günstige Erhöhungen aus Druck, Bauteildicke, Randbewehrung und verkürzten Ausbruchkörpern bleiben unberücksichtigt.

| Nachweis | Auswertung |
|---|---|
| Ankerzug und Herausziehen | Einzelanker mit η aus ETA und gegebenenfalls Begrenzung am kreisförmigen Kopf nach Gl. (7.11). |
| Kegelförmiger Ausbruch | Aktive Zuganker nach Gl. (7.1) bis (7.7) mit projizierter Fläche, Randabstand, dichter Bewehrung und beiden Exzentrizitäten. |
| Spalten | Für HPM L verlangt die ETA Spaltbewehrung mit wk ≤ 0,30 mm. Der Querschnitt wird nach Gl. (7.22) für beide Richtungen verglichen. Für Spreizanker gelten die Befreiung über Randabstände oder Gl. (7.23) und (7.24) mit ψh,sp = 1. |
| Lokaler Betonausbruch | Für Kopfbolzen an jedem betroffenen Rand mit c ≤ 0,5 hef nach Gl. (7.25) bis (7.30). |
| Stahl bei Querlast | Gl. (7.35), gegebenenfalls Hebelarm nach Abschnitt 6.2.2.3 mit αM = 1 und Gl. (7.37) bis (7.38). |
| Rückwärtiger Betonausbruch | Gl. (7.39a). Bei Torsion oder gegenläufigen Komponenten kommt ein Einzelvergleich mit virtuellen Rändern in den halben Achsabständen hinzu. |
| Betonkantenbruch | Jeder belastete Rand nach Gl. (7.40) bis (7.48) mit Aufteilung normal und parallel gemäß Abschnitt 6.2.2.2. Bei Torsion ist die zusätzliche Hülle gesondert zu prüfen. Am nahen Rand mit Hebelarm ist der Nachweis außerhalb von 7.2.2.5(1) und bleibt offen. |
| Interaktion | Stahl je Anker nach (7.54), bei Hebelarm direkt nach (7.37). Die höchsten nichtstahlbezogenen Ausnutzungen bei Zug und Querlast derselben Kombination gehen in (7.55) ein. |

Die HPM-L-Auswahl enthält die fünf Größen 16, 20, 24, 30 und 39 in allgemeiner Montage auf bewehrtem Beton unter trockenen Innenraumbedingungen. Der Werkstoffansatz ist auf die B500B-Variante begrenzt. Montagezustand, Verdichtung, Bohrungen, Überstand, Anziehdrehmoment, Deckung, Abstände und konstruktive Details sind am Originalprodukt und Plan zu prüfen. Bei mechanischen Spreizankern muss der hinterlegte Datensatz die zutreffenden Mindestabstände als zusammengehörige Werte einschließlich der ETA-Nebenbedingungen abbilden. Die in der Eingabe dokumentierten Nachweise für Untergrund, Montage, Rissbreite und Steifigkeit werden vorausgesetzt. Für ein reales Projekt gehören DIN oder ÖNORM, Teilnummer, Ausgabejahr und Abschnitt in jede der drei Normangaben.

Nicht erfasst sind geneigte oder ausgesteifte Füße, mehrteilige Fußplatten, Abstandsmontage, eingebettete Platten, Verbund- und Hinterschnittanker, unregelmäßige oder benachbarte Gruppen, Schubknaggen, Rückhängebewehrung zur Widerstandserhöhung, Sonderlöcher, Ermüdungs-, Brand- und Erdbebenfälle. Anschlussrotation, Gebrauchszustand einschließlich Ankerbewegungen, Montage, Korrosionsschutz, Dauerhaftigkeit und weiterführende Beton-, Fundament- und Baugrundnachweise sind gesondert zu führen.

## Bericht und Referenzfälle

Das Schema `kionov.column-base/1` enthält `members` mit Stab-ID, Anschluss-ID, Eingaben, Berechnungsstand und Kombinationen. Bei einer Sperre nennt `blocked` den Grund. Bei offenen Einzelverfahren steht `partial` auf wahr und `utilization` entfällt. `peakCalculatedCheck` bezeichnet dann ausschließlich das Maximum der berechenbaren Vergleiche. Bei unvollständiger Kantenrechnung, möglicher Zusatzabstützung oder fraglicher Plattensteifigkeit bleibt die Betoninteraktion leer. `designApproved` ist stets falsch.

In jedem Fall enthält `wirkung` die Originalreaktion, die örtlichen Kräfte und die Kombinationsfaktoren. `kontakt` liefert die Polygone mit Pressungen in ihren Eckpunkten, die Resultierenden und Gleichgewichtsreste. Unter `stahl` stehen Platten-, Naht- und Stützenkomponenten. `verankerung` enthält die projizierten Flächen, Gruppen und einzelnen Betonkanten. Die Zeilen in `pruefungen` weisen Bemessungseinwirkung, Widerstand, Einheit, Ausnutzung und Normstelle aus.

Die beiden gespeicherten synthetischen Fachentwürfe enthalten eine drei Meter hohe HE 200 B auf 340 × 420 × 45 mm Stahlplatte mit vier HPM 20 L im Raster 140 × 300 mm. Beide benutzen ein gerissenes C30/37-Fundament, 8 mm Mörtelbett, wirkungsbezogene Einbindetiefe 223 mm und vier STR-Kombinationen. Die aus der Normausgabe zu prüfenden Landeswerte und die Belege sind in beiden Fällen ausdrücklich als Rechenkontrolle gekennzeichnet.

| Datei | Lasten am Stützenkopf in kN | Größter Vergleich | Druck und Summe der Ankerzugkräfte in diesem Fall |
|---|---|---|---|
| `Stuetzenfuss-DE.json` | G = (0, 0, −145), Q = (3,8, −0,4, 0) | ULS_STR-008, Nahtgruppe 35,81 % | 195,908 kN und 0,158 kN |
| `Stuetzenfuss-AT.json` | G = (0, 0, −78), Q = (−3,6, 1,5, 0) | ULS_STR-007, Kontaktpressung 5,848 MPa und 51,60 % | 94,225 kN und 16,225 kN |

Das österreichische Modell kehrt die Eingaberichtung der Stützenachse um und enthält einen nahen Betonrand. Der Vergleich prüft auch den lokalen Betonausbruch. Die drei gebündelten Modulprüfungen decken zusätzlich eine analytisch vorgegebene dreieckige Pressungsverteilung über der halben Platte, reinen Druck, reinen Zug, Torsion, die Überdeckung der Ausbruchflächen, die Gleichgewichtsbedingungen der Komponenten, eine mechanische ETA-Eingabe und Sperren bei geänderten oder unzulässigen Angaben ab.

Der gezielte Test `stuetzenfuss::tests::projektstand_de_at_und_ausgabe` erzeugt die Beispiele auf Wunsch mit der Umgebungsvariable `STRUCT_STUETZENFUSS_ORDNER` in einem vorhandenen absoluten Zielordner und liest beide wieder ein. Vorhandene gleichnamige Beispiele werden geschützt.
