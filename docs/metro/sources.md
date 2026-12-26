# Zdroje a jejich meze

[Wiki](README.md) · [Inventura](network.md) · [Příklad použití](namesti-miru.md)

## Co z čeho přebírat

| Zdroj | Použití | Na co si dát pozor |
|---|---|---|
| [PID / ROPID, GTFS](https://pid.cz/o-systemu/opendata/) | Uzly uvnitř stanice, návaznosti, úrovně, vstupy, počty schodů, jízdní řády | Krátká platnost. Nástupní body mohou být schematické. Jedna vazba může zastupovat několik zařízení. |
| [Specifikace GTFS Schedule](https://gtfs.org/documentation/schedule/reference/#pathwaystxt) | Význam směru, typu cesty a počtu schodů | Záporný počet vyjadřuje sestup ve směru záznamu. Pro počet stupňů použít absolutní hodnotu. Index patra není výška v metrech. |
| [OpenStreetMap](https://www.openstreetmap.org/#map=19/50.0753/14.4391) · [indoor tagging](https://wiki.openstreetmap.org/wiki/Simple_Indoor_Tagging) | Osy chodeb, průběh schodů, eskalátory, koleje, půdorys nástupiště | Úplnost se mění. Různé hodnoty level a layer nespojovat podle stejného čísla. |
| [IPR Praha](https://geoportalpraha.cz/) · DTM DI | Vrstvy JVF `OsaKolejeSpecialniDrahy` a `OsaSpecialniDrahy` | Rozlišit osu celé dráhy a konkrétní kolej. Kontrolovat příznak neúplnosti, přesnost a souřadný systém v každé dávce. |
| [ČÚZK DMR 5G](https://ags.cuzk.cz/opendata/) a herní terén | Výška ulice a okolí jednotlivých vstupů | Výšky porovnávat ve stejném referenčním systému a na stejném místě. |
| [Metroskop](https://metroskop.cz/stanice) | Vizuální porovnání hloubek, rozmístění a možných nesrovnalostí | Model čerpá také z OSM a PID. Shoda dvou odvozených modelů není nezávislé měření. |
| [DPP](https://www.dpp.cz/) a městské zdroje | Stav provozu, rekonstrukce, historické a architektonické údaje | Rozlišit datum publikace, datum snímku a cílový stav hry. Ověřit konkrétní linku. |

Podmínky použití evidovat pro každý skutečně převzatý podklad. [Projektové kredity](../../README.md) uvádějí PID, IPR a výškopis. Pro [OSM](https://www.openstreetmap.org/copyright) evidovat původ dat a před distribucí posoudit výstupy podle ODbL. U fotografií, nahrávek a uměleckých děl ověřit práva zvlášť. Odkaz na prohlížeč sám o sobě nedokládá právo převzít jeho model.

## Reprodukce inventury

Výchozí archiv v hlavním checkoutu je `pipeline/.cache/pid/PID_GTFS.zip`, platnost 24. 11. až 7. 12. 2026. V samostatném worktree cache obvykle chybí. Z kořene worktree spusť s Pythonem 3.10+ a cestou k příslušnému archivu následující příkaz.

```sh
python docs/metro/inventory.py pipeline/.cache/pid/PID_GTFS.zip
```

Skript přepíše pouze `network.md`. Přes `level_id` spojí zastávky s úrovněmi, seskupí je podle předpony PID před L a přiřadí cesty podle obou konců. Při nejednoznačném názvu nebo vazbě přes dvě skupiny se zastaví. Před přijetím změn porovnej platnost, množinu ID a změny počtů. Při změně formátu ověř předpoklad seskupení. Ruční poznámky patří do karet.

Výchozí kontrolní součet počtů je 58 skupin, 174 úrovní, 338 vstupních bodů a 1 532 vazeb. Z nich je 807 pěších, 245 schodišťových, 138 eskalátorových, 100 výtahových a 242 tarifních. Nepřenášet tyto součty jako pevné podmínky na další vydání.

## Kde začít v kódu

- [build_metro.py](../../pipeline/build_metro.py) vytváří jízdní síť a vstupy. Porovnej výstup s kompletní sadou úrovní, zvlášť během výluk.
- [structures.py](../../pipeline/structures.py) vyhledává podzemní cesty, aby se nekreslily nahoře. Pro interiér potřebujeme jejich geometrii před odfiltrováním. Pro Náměstí Míru byly použity `pipeline/.cache/osm/centrum_{1,2}_0.osm`.
- [di_tracks.py](../../pipeline/di_tracks.py) ukazuje čtení dopravních dat. V `pipeline/.cache/dtm/DI/` jsme zkontrolovali archivy s datem 20260930. Čtení výšek metra bude samostatný krok generátoru.
