# Pražské metro · pracovní wiki

[Plán 051](../../plans/051-walkable-metro.md) určuje pořadí prací. Tady evidujeme, co víme o skutečných stanicích, odkud údaje pocházejí a jak je převádíme do hry.

| Otázka | Kam se podívat |
|---|---|
| Jaké podklady už máme pro konkrétní stanici? | [Přehled 58 stanic z PID](network.md) |
| Kde získám data a jak je aktualizuji? | [Zdroje, omezení a reprodukce](sources.md) |
| Co dělat, když nesedí poloha nebo hloubka? | [Rekonstrukce geometrie](reconstruction.md) |
| Jak vypadá vyplněná karta? | [Náměstí Míru A](namesti-miru.md) |
| Jak založit další stanici? | [Šablona karty](template.md) |

## Stav k 27. 12. 2026

**Všech 58 stanic je průchozích.** Vznikají z jednoho popisu, který skládá [generátor](reconstruction.md). Automatický test projde každou dostupnou cestu z každého vchodu ke každé koleji a zpět. Vzhled podle fotografií mají stanice zapsaný v [metro_styles.json](../../pipeline/metro_styles.json), nakolik ho snímky dokládají. Rozměry, které zdroje neuvádějí, jsou odhad.

**Východy prošla i samotná hra.** Dne 27. 12. vyšla ze všech 58 stanic každým schodištěm a dveřmi, celkem 284krát, a pokaždé skončila na ulici. Výtahy v téhle zkoušce nejsou, zkouší je automatický test. Stanici projdeš příkazem `node scripts/rust-metro.mjs --exits --at 50.075104,14.437344,200 --out docs/evidence/metro/miru`, kde `--at` je místo v ulici poblíž stanice.

| Karta | Proč zrovna tahle stanice |
|---|---|
| [Náměstí Míru](namesti-miru.md) | Měřítko kvality |
| [I. P. Pavlova](ip-pavlova.md) | Nízký strop a husté sloupy |
| [Kobylisy](kobylisy.md) | Jeden velký klenutý prostor |
| [Bořislavka](borislavka.md) | Moderní povrchy |
| [Vyšehrad](vysehrad.md) | Denní světlo a výhled |
| [Můstek](mustek.md) | Dvě linky a přestup |
| [Muzeum](muzeum.md) | Dvě linky a přestup |
| [Jiřího z Poděbrad](jiriho-z-podebrad.md) | Sousední stanice pro první jízdu |

Ostatní stanice kartu zatím nemají.

## Jak přispět

Zkopíruj šablonu do souboru se jménem stanice bez diakritiky, například `jiriho-z-podebrad.md`, a odkaž na něj odsud. Pro přestupní stanici použij jednu kartu s oddíly pro jednotlivé linky a přestupy. K údajům přidej zdroj, datum a případné rozpory. Historické fotografie odděl od současných a návrhy budoucích staveb od otevřených prostor.

Do wiki patří stručný závěr, popis místa a odkaz na originál. Zdrojové archivy zůstávají v cache. Lokální snímky a protokoly ukládej do `screenshots/metro/` nebo `docs/evidence/metro/`. V repozitáři musí jít porozumět závěru i bez nich.
