# Checklist simulátoru 15T na lince 9

**Další milník je jedna celá služba od výběru v hlavním menu po předání vozu na protější konečné.** Hráč si vybere směr, převezme stojící 15T, odveze cestující přes všech 38 zastavení a dostane výsledek jízdy. První průchozí verzi postavíme ve směru Sídliště Řepy → Spojovací. Pro uzavření milníku ověříme i opačný směr.

Kontrola kódu ve worktree `codex/tram-15t` dne 28. 12. 2026 zahrnuje i rozpracované změny. Zaškrtnutí znamená, že daná část v kódu existuje. Herní zkoušky celé trasy mají vlastní položky níže. Priority a podmínky dokončení jsou návrh pro další vývoj.

## Co už lze použít

- [x] **Nástup do služby z nástupiště.** Hráč nastoupí jako cestující a u stojící 15T na devítce převezme řízení klávesou J nebo přes kartu. Zůstává stejné vozidlo, poloha a zpoždění. Předání klávesou E kontroluje stání, dveře a vzdálenost do 9 m od označníku. Viz [offers_duty, start_duty a leave_manual](../rust/crates/sop-core/src/trams.rs) a [nativní obsluha](../rust/crates/sop-native/src/native_tram_main.rs).
- [x] **Oba směry a jízdní doby.** [Tabulka linky 9](../rust/crates/sop-core/src/trams/manual/line9.rs) má 38 zastavení na směr. Porovnání názvů a pořadí s oběma místními soubory `praha_now/lines.json` v `public/data` a bance `native-beta-1fc762a18d6a` dalo shodu 76 ze 76. Jde o kontrolu dat, průjezdnost celé trati ještě vyžaduje zkoušku.
- [x] **Odchylka od jízdního řádu.** [Timing](../rust/crates/sop-core/src/trams/manual/timing.rs) při převzetí odvodí výchozí minutu z času, zbývajícího pobytu a zpoždění. Pak používá pevné jízdní doby a ukládá poslední odchylku odjezdu i přes půlnoc. Chybí výběr konkrétního odjezdu a historie za celou jízdu.
- [x] **Řízení a obsluha cestujících.** [Řadič](../rust/crates/sop-core/src/trams/t15.rs), [dohled EMA](../rust/crates/sop-core/src/trams/t15/ema.rs), [zatížení](../rust/crates/sop-core/src/trams/t15/load.rs), [napájení](../rust/crates/sop-core/src/trams/t15/electrical.rs) a [šest dveřních portálů](../rust/crates/sop-core/src/trams/manual/doors.rs) už poskytují fyziku, blokování rozjezdu, výstrahu a opakování zavírání. Služba počítá obsloužené a vynechané zastávky i čas nad limitem.
- [x] **Kabina a zvukový základ.** Existují [ovladače](../rust/crates/sop-render/src/tram_service/cab/layout.rs), [živé pohledy zrcátek a kamer](../rust/crates/sop-render/src/tram_service/mirrors/monitors.rs), [zvuky kabiny](../rust/crates/sop-native/src/audio/tram/cab.rs) a [místní simulace DORIS](../rust/crates/sop-core/src/trams/t15/dispatch.rs). [Test pultu](../scripts/rust-tram-pilot-drive.mjs) kontroluje 108 ovladačů. Přesnost vůči skutečnému vozu sledují [reference 15T](tram-15t-references.md).
- [x] **Krátký pilot.** [Jízdní zkouška](../scripts/rust-tram-duty.mjs) vybírá šest zastavení Anděl → Národní třída. Ověřuje předání vozu. Zachovat jako rychlou regresní zkoušku.

## P0 · Služba od menu po konečnou

| Směr v současných datech | Výchozí nástupiště | Výstupní nástupiště | Pořadí v poli od nuly | Jízdní doba podle tabulky |
| --- | --- | --- | --- | --- |
| Na Spojovací | Sídliště Řepy C | Spojovací B | 0–37 | 55 min |
| Na Řepy | Spojovací A | Sídliště Řepy L | 38–75 | 56 min |

- [ ] **1. Volba služby.** Přidat do [hlavního menu](../rust/crates/sop-app/src/start.rs) položku pro tramvaj. Nabídnout linku 9, směr, výchozí čas a stručné zadání. Využít stávající volbu počasí a [spuštění hry](../rust/crates/sop-native/src/native_start_screen_main.rs). Návrat z výběru zachová dosavadní uloženou hru.
- [ ] **2. Přistavení a převzetí.** Najít nebo naplánovat vhodný odjezd v existujícím provozu. Ověřit nástupiště, směr, typ a dostupnost vozu. Převzít jedinou 15T cestou `start_duty`, bez ručního hledání tramvaje, krádeže, testovací uložené pozice či druhého vozu na témže spoji. Při nedostupnosti nabídnout další odjezd nebo návrat.
- [ ] **3. Jasný začátek a konec.** Uložit identitu spoje, směr, první a poslední zastavení a výchozí čas. Rozlišit čekání na odjezd, jízdu, obsluhu konečné, dokončení a předčasné ukončení. [Stávající mise Tram](../rust/crates/sop-core/src/tram_mission.rs) vyhodnocuje pět různě pojmenovaných zastávek. Její splnění nesmí ukončit ani odměnit celou devítku.
- [ ] **4. Průběh jízdy.** Ukázat příští zastávku, cíl, plánovaný odjezd, odchylku a postup. Vést záznam po zastaveních podle směru a indexu. Nákladové nádraží Žižkov má dvě po sobě jdoucí zastavení stejného názvu. Opakované otevření na jednom nástupišti započítat jen jednou. Při chybějícím `Timing` výslovně řešit nesoulad trasy před startem.
- [ ] **5. Průjezdnost celé linky.** Prověřit výhybky, křížení, přednost, návěsti, provoz a načítání města v obou směrech. Zaznamenat a odstranit místa s blokací, propadem vozu nebo chybným nástupištěm. [Lokální řešení křížení](../rust/crates/sop-core/src/trams/crossing.rs) funguje nezávisle na signalizaci.
- [ ] **6. Konečná a předání.** Po zastavení na cílovém nástupišti umožnit výstup a bezpečné uzavření dveří. Dokončit službu bez nutnosti přejet označník. Dnes se index zastávky cyklicky posouvá dál a `Timing::leave` přidává na obrat minutu. Výsledek zachytit před `leave_manual`, které zahodí stav řízení. Vrátit tentýž vůz do provozu právě jednou.
- [ ] **7. Výsledek.** Ukázat obsloužené a vynechané zastávky, dochvilnost, překročení rychlosti a incidenty. Na poslední zastávce hodnotit příjezd, nevyžadovat odjezd. Rozlišit řádné dokončení, jízdu s chybami a předčasné předání. Nabídnout pokračování pěšky nebo návrat k výběru služby.
- [ ] **8. Ověření přes [game-lock](../scripts/game-lock.mjs).** Rozšířit pilot o start přes skutečné menu a celý směr odvozený z dat. Projet všechna zastavení běžnými vstupy bez teleportace nebo přímých změn stavu. Uchovat krátký protokol a vybrané snímky lokálně, průběžně mazat vlastní dočasné výstupy.

### Podmínky převzetí milníku

- [ ] Sídliště Řepy → Spojovací za běžného denního provozu, 38/38 zastavení, 0 vynechaných, bez kolize a bez překročení rychlosti.
- [ ] Spojovací → Sídliště Řepy se stejnými kontrolami, včetně dvojice na Žižkově a správné výstupní hrany. Alespoň jednu celou jízdu zopakovat za deště nebo za tmy.
- [ ] Ověřit i nedostupný vůz, předčasné předání, vynechanou zastávku, opakované dveře, pauzu a nový start po dokončení. Výsledek se nikdy nepřičte dvakrát.
- [ ] Po předání zůstává jediný původní vůz s automatickým řidičem. Hráč může bezpečně pokračovat a původní uložená hra zůstala dostupná.

## P1 · Další provozní funkce

- [ ] Ukládání a obnovení aktivní služby včetně spoje, času, dveří a hodnocení. [Současný formát](rust-tram-driving.md) po načtení obnovuje hráče pěšky.
- [ ] Rozšířit tramvajové návěsti, preferenci a fyzické kontakty výhybek podle zjištění z obou jízd. Závady blokující dojezd řešit už v P0.
- [ ] Navázat protisměr, obrat, pobyt na konečné a střídání řidiče. Dále doplnit výjezd z vozovny a zatažení.
- [ ] Výuková služba, mimořádnosti, poruchy a úkoly od dispečinku. Využít současný panel, DORIS a simulované ochrany.
- [ ] Kalibrace trakce, brzd a spotřeby vůči měření. Ověřit zvuk pohonu, obsluhy dveří a srozumitelnost hlášení po celé trase.
- [ ] Uzavřít vizuální kontrolu kabiny, materiálů, odrazů a použitelnosti za tmy. Ověřit výhled řidiče, pohled chodce i běžnou kameru shora. Závady bránící bezpečné obsluze mají přednost v P0.

## P2 · Rozšíření po devítce

- [ ] Další linky a typy vozů s vlastní fyzikou a kabinami.
- [ ] Výluky, odklony, náhradní trasy a delší směny s více spoji.
- [ ] Mapování fyzických řadičů a specializovaných periferií.
