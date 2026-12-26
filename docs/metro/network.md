# Síť metra podle PID

[Wiki](README.md) · [Zdroje a postup obnovy](sources.md)

Platnost GTFS od 20261124 do 20261207 (RRRRMMDD). Vstupy jsou body typu 2. Úrovně zahrnují povrch, pokud jej PID uvádí. Poslední čtyři sloupce počítají záznamy pathways, nikoli fyzická zařízení. Celkem zahrnuje i chodby a tarifní hranice. Nula znamená, že v této verzi chybí příslušný záznam.

| Stanice | Uzlové ID | Úrovně | Vstupy | Schody | Eskalátory | Výtahy | Celkem |
|---|---|---:|---:|---:|---:|---:|---:|
| Anděl | U1040 | 3 | 7 | 5 | 4 | 2 | 34 |
| Bořislavka | U157 | 3 | 10 | 6 | 1 | 4 | 31 |
| Budějovická | U50 | 3 | 7 | 5 | 5 | 2 | 34 |
| Chodov | U52 | 3 | 8 | 4 | 0 | 3 | 20 |
| Dejvická | U321 | 3 | 9 | 8 | 2 | 3 | 35 |
| Depo Hostivař | U1071 | 1 | 1 | 0 | 0 | 0 | 5 |
| Flora | U118 | 3 | 7 | 6 | 1 | 0 | 16 |
| Florenc | U689 | 6 | 6 | 5 | 7 | 3 | 72 |
| Hlavní nádraží | U142 | 4 | 10 | 4 | 4 | 2 | 46 |
| Hloubětín | U135 | 3 | 7 | 4 | 1 | 1 | 24 |
| Hradčanská | U163 | 3 | 8 | 7 | 3 | 1 | 25 |
| Háje | U286 | 3 | 3 | 2 | 2 | 1 | 20 |
| Hůrka | U1154 | 2 | 3 | 1 | 0 | 1 | 14 |
| I. P. Pavlova | U190 | 3 | 5 | 4 | 3 | 2 | 23 |
| Invalidovna | U655 | 2 | 1 | 0 | 1 | 0 | 7 |
| Jinonice | U685 | 2 | 2 | 0 | 1 | 0 | 8 |
| Jiřího z Poděbrad | U209 | 3 | 6 | 5 | 3 | 2 | 26 |
| Karlovo náměstí | U237 | 5 | 10 | 10 | 11 | 2 | 54 |
| Kačerov | U228 | 2 | 4 | 1 | 1 | 0 | 13 |
| Kobylisy | U675 | 4 | 10 | 8 | 2 | 1 | 35 |
| Kolbenova | U75 | 2 | 1 | 0 | 1 | 1 | 13 |
| Křižíkova | U758 | 3 | 3 | 1 | 1 | 0 | 11 |
| Letňany | U1000 | 3 | 8 | 8 | 3 | 5 | 30 |
| Luka | U1007 | 2 | 5 | 1 | 0 | 1 | 15 |
| Lužiny | U258 | 2 | 3 | 1 | 0 | 1 | 12 |
| Ládví | U78 | 3 | 8 | 7 | 2 | 3 | 37 |
| Malostranská | U360 | 3 | 1 | 0 | 2 | 0 | 8 |
| Muzeum | U400 | 6 | 7 | 9 | 7 | 2 | 68 |
| Můstek | U1072 | 5 | 21 | 22 | 20 | 4 | 132 |
| Nemocnice Motol | U306 | 2 | 6 | 3 | 2 | 2 | 24 |
| Nové Butovice | U602 | 3 | 5 | 3 | 0 | 1 | 20 |
| Nádraží Holešovice | U115 | 2 | 6 | 2 | 1 | 1 | 23 |
| Nádraží Veleslavín | U462 | 4 | 7 | 5 | 3 | 4 | 26 |
| [Náměstí Míru](namesti-miru.md) | U476 | 3 | 4 | 4 | 1 | 0 | 12 |
| Náměstí Republiky | U480 | 4 | 9 | 7 | 9 | 0 | 38 |
| Národní třída | U539 | 3 | 3 | 0 | 2 | 2 | 19 |
| Opatov | U106 | 3 | 6 | 2 | 3 | 2 | 20 |
| Palmovka | U529 | 3 | 9 | 7 | 6 | 2 | 38 |
| Pankrác | U385 | 3 | 6 | 4 | 4 | 1 | 27 |
| Petřiny | U507 | 3 | 3 | 1 | 1 | 2 | 16 |
| Pražského povstání | U597 | 3 | 3 | 3 | 1 | 0 | 10 |
| Prosek | U603 | 3 | 10 | 9 | 2 | 9 | 41 |
| Radlická | U957 | 2 | 1 | 1 | 0 | 1 | 10 |
| Rajská zahrada | U818 | 3 | 7 | 4 | 0 | 0 | 28 |
| Roztyly | U601 | 2 | 2 | 1 | 0 | 1 | 9 |
| Skalka | U953 | 4 | 7 | 6 | 0 | 1 | 22 |
| Smíchovské nádraží | U458 | 4 | 9 | 14 | 2 | 2 | 46 |
| Staroměstská | U703 | 3 | 3 | 3 | 1 | 0 | 10 |
| Stodůlky | U1140 | 4 | 6 | 4 | 1 | 1 | 29 |
| Strašnická | U713 | 2 | 3 | 1 | 0 | 1 | 10 |
| Střížkov | U332 | 3 | 8 | 7 | 2 | 10 | 49 |
| Vltavská | U100 | 3 | 7 | 5 | 1 | 2 | 17 |
| Vysočanská | U474 | 3 | 6 | 3 | 4 | 3 | 34 |
| Vyšehrad | U527 | 2 | 2 | 2 | 0 | 0 | 15 |
| Zličín | U1141 | 2 | 1 | 1 | 0 | 1 | 8 |
| Černý Most | U897 | 3 | 8 | 2 | 0 | 4 | 35 |
| Českomoravská | U510 | 2 | 3 | 0 | 1 | 0 | 9 |
| Želivského | U921 | 3 | 7 | 7 | 3 | 0 | 19 |
| **58 stanic** | | 174 | 338 | 245 | 138 | 100 | 1532 |
