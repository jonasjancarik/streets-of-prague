# Pražské metro · pracovní wiki

[Plán 051](../../plans/051-walkable-metro.md) určuje pořadí prací. Tady evidujeme, co víme o skutečných stanicích, odkud údaje pocházejí a jak je převádíme do hry.

| Otázka | Kam se podívat |
|---|---|
| Jaké podklady už máme pro konkrétní stanici? | [Přehled 58 stanic z PID](network.md) |
| Kde získám data a jak je aktualizuji? | [Zdroje, omezení a reprodukce](sources.md) |
| Co dělat, když nesedí poloha nebo hloubka? | [Rekonstrukce geometrie](reconstruction.md) |
| Jak vypadá vyplněná karta? | [Náměstí Míru A](namesti-miru.md) |
| Jak založit další stanici? | [Šablona karty](template.md) |

## Stav k 26. 12. 2026

**Průchozí prototyp má jedna stanice.** Tabulka PID popisuje dostupnost dat. Ostatní stanice v ní zatím nemají potvrzenou průchozí geometrii.

Pro první srovnání vybrat I. P. Pavlova (U190), Kobylisy (U675), Bořislavku (U157), Vyšehrad (U527) a Můstek (U1072). Pro jízdu přidat Jiřího z Poděbrad (U209) a Muzeum (U400). Můstek s pěti úrovněmi a 132 propojeními je vhodný zátěžový test. Na Náměstí Míru má PID pro tři fyzické eskalátory jedinou vazbu. Oba případy vysvětlují, proč samotný počet vazeb nestačí k určení geometrie.

## Jak přispět

Zkopíruj šablonu do souboru se jménem stanice bez diakritiky, například `jiriho-z-podebrad.md`, a odkaž na něj odsud. Pro přestupní stanici použij jednu kartu s oddíly pro jednotlivé linky a přestupy. K údajům přidej zdroj, datum a případné rozpory. Historické fotografie odděl od současných a návrhy budoucích staveb od otevřených prostor.

Do wiki patří stručný závěr, popis místa a odkaz na originál. Zdrojové archivy zůstávají v cache. Lokální snímky a protokoly ukládej do `screenshots/metro/` nebo `docs/evidence/metro/`. V repozitáři musí jít porozumět závěru i bez nich.
