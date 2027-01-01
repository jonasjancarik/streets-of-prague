# Checklist simulátoru 15T na lince 9

**Milník pro linku 9 zahrnuje službu od volby v hlavním menu po předání vozu na protější konečné.** Hráč si vybere směr, převezme stojící 15T, odveze cestující přes všech 38 zastavení a dostane výsledek jízdy.

Stav ve worktree `codex/tram-15t` k 31. 12. 2026. Zaškrtnuté body v oddílu P0 označují hotové části implementace. Úplné herní zkoušky mají samostatný seznam podmínek převzetí. [Návod](rust-tram-driving.md) uvádí ovládání a příkazy k ověření.

V kořeni tohoto worktree spustí `node scripts/rust-tram-play.mjs` nativní hru s místní mapou, běžným provozem a zvukem. Vyber **Řídit tramvaj → Převzít řízení**. Při úklidu ponech profil `.night/tram-profile`. [Volba dat a spustitelného souboru](rust-tram-driving.md#interactive-worktree-launch) je popsaná v návodu.

## Co už lze použít

- [x] **Nástup do služby z nástupiště.** Hráč nastoupí jako cestující a u stojící 15T na devítce převezme řízení klávesou J nebo přes kartu. Zůstává stejné vozidlo, poloha a zpoždění. Předání klávesou E kontroluje stání, dveře a vzdálenost do 9 m od označníku. Viz [offers_duty, start_duty a leave_manual](../rust/crates/sop-core/src/trams.rs) a [nativní obsluha](../rust/crates/sop-native/src/native_tram_main.rs).
- [x] **Oba směry a jízdní doby.** [Tabulka linky 9](../rust/crates/sop-core/src/trams/manual/line9.rs) má 38 zastavení na směr. Porovnání názvů a pořadí s oběma místními soubory `praha_now/lines.json` v `public/data` a bance `native-beta-1fc762a18d6a` dalo shodu 76 ze 76. Kontrola dat je nezávislá na průjezdu městem.
- [x] **Odchylka od jízdního řádu.** [Timing](../rust/crates/sop-core/src/trams/manual/timing.rs) při převzetí odvodí výchozí minutu z času, zbývajícího pobytu a zpoždění. Pak používá pevné jízdní doby a ukládá poslední odchylku odjezdu i přes půlnoc. Celá služba navíc uchovává časové odchylky po nástupištích.
- [x] **Řízení a obsluha cestujících.** [Řadič](../rust/crates/sop-core/src/trams/t15.rs), [dohled EMA](../rust/crates/sop-core/src/trams/t15/ema.rs), [zatížení](../rust/crates/sop-core/src/trams/t15/load.rs), [napájení](../rust/crates/sop-core/src/trams/t15/electrical.rs) a [šest dveřních portálů](../rust/crates/sop-core/src/trams/manual/doors.rs) už poskytují fyziku, blokování rozjezdu, výstrahu a opakování zavírání. Služba počítá obsloužené a vynechané zastávky i čas nad limitem.
- [x] **Kabina a zvukový základ.** Existují [ovladače](../rust/crates/sop-render/src/tram_service/cab/layout.rs), [živé pohledy zrcátek a kamer](../rust/crates/sop-render/src/tram_service/mirrors/monitors.rs), [zvuky kabiny](../rust/crates/sop-native/src/audio/tram/cab.rs) a [místní simulace DORIS](../rust/crates/sop-core/src/trams/t15/dispatch.rs). [Test pultu](../scripts/rust-tram-pilot-drive.mjs) kontroluje 108 ovladačů. Přesnost vůči skutečnému vozu sledují [reference 15T](tram-15t-references.md).
- [x] **Krátký pilot.** [Jízdní zkouška](../scripts/rust-tram-duty.mjs) vybírá šest zastavení Anděl → Národní třída. Ověřuje předání vozu. Zachovat jako rychlou regresní zkoušku.

## P0 · Služba od menu po konečnou

| Směr v současných datech | Výchozí nástupiště | Výstupní nástupiště | Pořadí v poli od nuly | Jízdní doba podle tabulky |
| --- | --- | --- | --- | --- |
| Na Spojovací | Sídliště Řepy C | Spojovací B | 0–37 | 55 min |
| Na Řepy | Spojovací A | Sídliště Řepy L | 38–75 | 56 min |

- [x] **1. Volba služby.** [Hlavní menu](../rust/crates/sop-app/src/start.rs) nabízí ve městě s tramvajemi [výběr devítky](../rust/crates/sop-app/src/start/line9.rs), směru, odjezdu, ročního období a počasí. Nabízené časy začátku jsou herní. Jízdní doby mezi zastávkami vycházejí z [jízdních řádů](tram-15t-references.md#journey-times-on-the-service-terminal). Zpět vrátí původní kartu hry.
- [x] **2. Přistavení a převzetí.** [Spuštění](../rust/crates/sop-native/src/native_start_screen_main.rs) ověří trasu, provoz a výchozí polohu. [Dispečink](../rust/crates/sop-core/src/trams/line9.rs) rozestaví stávající spoje před prvním vykreslením města. Jednu 15T přidělí řidiči přes `start_duty` 30 sekund před odjezdem. Při nedostupnosti lze zvolit jiný odjezd nebo se vrátit.
- [x] **3. Začátek a konec.** `Trip` rozlišuje nástup, jízdu, obsluhu konečné, připravenost k předání, přejetí výstupní hrany a tři druhy výsledku. Nese identitu vozu, směr, první a poslední zastavení a čas odjezdu. [Mise Tram](../rust/crates/sop-core/src/tram_mission.rs) na pět různě pojmenovaných zastávek běží samostatně.
- [x] **4. Průběh jízdy.** [Panel](../rust/crates/sop-native/src/native_tram_main.rs) ukazuje cíl, příští zastávku, plánovaný čas, odchylku a postup. Čítač bere opakované otevření jen jednou. Nákladové nádraží Žižkov má vlastní indexy 29 a 30 (D, B) a v protisměru 45 a 46 (A, C). Chybějící `Timing` nebo prohozená dvojice zastaví výběr před převzetím.
- [ ] **5. Průjezdnost celé linky.** Prověřit výhybky, křížení, přednost, návěsti, provoz a načítání města v obou směrech. Zaznamenat a odstranit místa s blokací, propadem vozu nebo chybným nástupištěm. [Lokální řešení křížení](../rust/crates/sop-core/src/trams/crossing.rs) funguje nezávisle na signalizaci.
- [x] **6. Konečná a předání.** Na výstupní hraně [cestující](../rust/crates/sop-native/src/native_tram_passengers.rs) postupně vystoupí. Při zavřených dveřích a stojícím voze stačí E. Brzda drží soupravu u označníku. Výsledek vzniká při vrácení před uvolněním řízení. [Testy](../rust/crates/sop-core/src/trams/line9/tests.rs) kontrolují konečnou v obou směrech i jednorázové vrácení původní tramvaje.
- [x] **7. Výsledek.** [Výkaz](../rust/crates/sop-native/src/native_line9.rs) rozlišuje dokončení, jízdu s chybami a předčasné předání. Ukazuje obsloužená a vynechaná zastavení, dochvilnost, čas nad limitem a incidenty. Na poslední zastávce hodnotí příjezd. Čtyři stránky uvádějí časové odchylky jednotlivých zastavení. Z přehledu vede šipka vlevo na provozní údaje s dobou jízdy, vzdáleností, počty cestujících, odběrem a rekuperací. Po předání lze pokračovat pěšky nebo vybrat další službu.
- [x] **8. Ověření přes [game-lock](../scripts/game-lock.mjs).** [Pilot](../scripts/rust-tram-duty.mjs) startuje přes [skutečné menu](../scripts/rust-tram-line9.mjs). Jede běžnými vstupy bez přesunu vozu či přepisu času a provozu. Ukládá místní protokol a zvolené snímky. Výsledky jízd se sledují níže.

### Podmínky převzetí milníku

- [ ] Sídliště Řepy → Spojovací za běžného denního provozu, 38/38 zastavení, 0 vynechaných, bez kolize a bez překročení rychlosti.
- [ ] Spojovací → Sídliště Řepy se stejnými kontrolami, včetně dvojice na Žižkově a správné výstupní hrany. Alespoň jednu celou jízdu zopakovat za deště nebo za tmy.
- [ ] Ověřit i nedostupný vůz, předčasné předání, vynechanou zastávku, opakované dveře, pauzu a nový start po dokončení. Výsledek se nikdy nepřičte dvakrát.
- [ ] Po předání zůstává jediný původní vůz s automatickým řidičem. Hráč může bezpečně pokračovat a původní uložená hra zůstala dostupná.

### Kolejiště a průjezdnost

[Kontrola kolejí](rust-tram-driving.md#line-9-track-and-clearance) na nativní mapě prošla oba směry po 25 cm, celkem 34,94 km. V každém vzorku našla obě kolejnice. Ve výšce trati nebyl žádný sloupek značky blíž než 1,8 m od osy. Největší změna výšky mezi sousedními vzorky klesla ze Spojovací z 12,5 na 3,3 cm a z Řep z 12,8 na 3,8 cm.

Příprava kolejí pro vykreslení prošla na všech 84 dílech trasy v obou místních mapách. Včetně výhybek vozovny Motol se na nativní mapě vešla do 7,03 MiB z povolených 8 MiB. Webové mapě chybějí podklady pro rozmístění značek u parkovišť, proto pro ni výsledek kontroly sloupků neplatí.

Na dvou místech v Praze se sice shodovaly osy navazujících úseků, ale mezi konci jednotlivých kolejnic zůstávala mezera. Na Andělu měřila v prosincové mapě až 77 cm, na Pankráci 57 cm. Pokud se v bodě setkají právě dva konce a nejde o prudkou vratnou zatáčku, vykreslení nyní používá v místě spoje stejný příčný směr pro obě dvojice kolejnic.

Při nové přípravě mapy kontroluje `di_tracks.py` také posun dráhy po přichycení k zaměřené ose. Z 57 146 různých poloh bodů v podkladu se změnilo 23, včetně spoje dvou úseků na Andělu. Výhybky zůstaly na původním místě. Po výpočtu křivek a zaokrouhlení na centimetry zmizely tři úseky nulové délky a pět úseků mířících zpět. Na Andělu se změna směru zmenšila z 64,39° na 0,02°. Touto konkrétní odbočkou jezdí linky 12, 15 a 20. Zkoušky služby devítky níže používaly původní data.

Přímo na lince 9 směrem k Jindřišské vznikl v prosincovém podkladu na úseku `477083005` šest centimetrů dlouhý krok zpět. Po přichycení k ose se v uzlu `13063264536` náhle měnil směr o 144,22°. Po opravě se směr mění o 2,84° jako v původním zákresu. Kontrola přípravy tras před změnou a po ní se stejnými vstupy zachovala všech 37 variant linek a 2 551 zastavení v původním pořadí. Všech 120 průjezdů dotčenými úseky mělo shodné koncové body v trase i v podkladech kolejí. Délka obou směrů devítky včetně smyček se zkrátila o 10 cm.

Před úpravou provozu se všechny tři zkušební jízdy s běžnou hustotou aut zastavily. Automatická kontrola ukončí jízdu, když se tramvaj za 150 sekund neposune ani o metr.

| Zkušební jízda | Obslouženo | Poslední průjezd a místo zastavení |
| --- | --- | --- |
| Spojovací → Sídliště Řepy, den | 14/38 | Projela Biskupcovou a obsloužila Hlavní nádraží. Zastavila 353 m před Jindřišskou. |
| Spojovací → Sídliště Řepy, noc a déšť | 1/38 | Zastavila 28 m za výchozí zastávkou směrem na Kněžskou luku. |
| Sídliště Řepy → Spojovací, den | 18/38 | Projela kolem vozovny Motol. Zastavila za taxíkem 221 m za Újezdem, 586 m před Národním divadlem. |

Při obou denních zkouškách hra během stání zaznamenala událost `wreck`.

### Provoz na trati

[Změny chování řidičů a chodců](rust-tram-driving.md#reproducing-the-pilot) zachovávají přednost, semafory, kolize a kontrolu dveří. Řidiči při křížení hlídají prostor pro průjezd tramvaje včetně rohů karoserie. Samotná délka čekání nespustí odklizení auta.

Během úprav dojela noční jízda ze Spojovací za deště do Řep se všemi 38 zastaveními, bez překročení rychlosti a bez hlášené kolize. Za motocyklem před Hlušičkovou jí ale průjezd 18 m trval přes 12 minut. Výkaz služby uvádí příjezd do Řep o 13 min 11 s později. Údaj +852 s v posledním vzorku pultu ještě patří odjezdu z Blatin. Po úpravě řízení projela jednostopá vozidla touto zatáčkou při fyzikální zkoušce za sucha i za mokra bez vjezdu do kolejí.

Při denní jízdě z Řep obsloužila tramvaj všech 38 zastavení, nepřekročila rychlost a z Kněžské luky odjela o 13 s později. Čas příjezdu na Spojovací se do výkazu neuložil. Pět zdržení za vozidly zabralo dohromady 137 s, nejdelší 39,6 s. Vůz byl na konečné předán, ale kvůli dvěma hlášením `wreck` jízda nesplnila podmínky převzetí. První kolize na Poštovce vedla k testu rozjezdu po načtení sousední ulice. Druhá nastala u západního vjezdu na most Legií.

Jako zdržení za vozidlem se tu počítá souvislá jízda rychlostí do 0,6 m/s po dobu alespoň 5 s s vozidlem v dráze tramvaje. Nezapočítává se obsluha zastávky, čekání na čas odjezdu ani posledních 9 m před zastavením.

### Příčiny dlouhého stání

Do prvního souboru z 30. 12. patří 26 dokončených pokusů o celou službu od `1798641807703-2428` do `1798665444250-5132`. V průběhu se měnil kód. Dvě jízdy dojely na konečnou, jednu ukončil zámek dveří, jednu limit přípravy kolejí a 22 kontrola postupu. Z těchto 22 se osm zastavilo na příjezdu k Jindřišské, Vodičkově nebo Lazarské.

Tabulka přiřazuje každý z 22 případů jediné hlavní překážce. Poslední sloupec uvádí koncovky místních záznamů `tram-duty`. U jízd bez záznamu rozhodování řidičů jde o odhad podle polohy, poškození a směru jízdy. Obsazený výjezd na konci čekání sám o sobě nedokazuje, že byl obsazený už při vjezdu.

| Hlavní překážka | Počet | Co bylo vidět | Koncovky záznamů |
| --- | ---: | --- | --- |
| Trasa nebo zatáčka | 6 | Tři osobní auta ve vyhrazeném pruhu u Biskupcovy, smyčka aut na Spojovací a dvě neproveditelná odbočení svozu. | 2428, 1432, 6800, 24436, 2760, 8936 |
| Obsazený výjezd | 4 | Na Senovážném náměstí dvakrát, dále na Poštovce a u obratu ve Vodičkově zůstalo za odbočením další vozidlo. | 27884, 7800, 6060, 24996 |
| Vůz po kontaktu | 4 | Řidič po nárazu zůstal v cestě u Biskupcovy, na cestě od Újezdu, v Lazarské nebo ve Vodičkově. | 25968, 25508, 11412, 15768 |
| Chodci | 4 | Autobus u ostrůvku na Olšanském náměstí, dodávka před Lazarskou, dvojice aut u Vozovny Žižkov a svoz před přechodem ve Spálené. | 19108, 1424, 18160, 25036 |
| Vzájemné čekání | 2 | Šikmo stojící sedan a tramvaj na Spojovací. U Jeseniovy se potkal autobus 133 s protijedoucím svozem na vyhrazeném pásu. | 5520, 5132 |
| Ostatní | 2 | Motorka v Motole ztratila záběr zadního kola. U dodávky ve Vodičkově chybí podrobný záznam řízení. | 25900, 22016 |

Další pokus z Řep (`1798665766112-19420`) skončil po 18 zastaveních před Národním divadlem. Na mostě Legií si dvě auta vybrala otočku, protože při načtení prostředního dílu mostu ještě chyběl výjezd na nábřeží. [Test obou směrů](../rust/crates/sop-core/src/routing/route.rs) ověřuje, že řidič před vjezdem do takové otočky znovu zkontroluje dostupné výjezdy.

Při křížení trati teď [řidiči porovnávají své trasy](../rust/crates/sop-core/src/traffic/rail_crossing/entry.rs). Ve volném prostoru za kolejemi se musí vejít celý vůz. Při střetu dvou zamýšlených jízd má přednost ten, kdo už nemůže bezpečně zastavit. Potom rozhoduje doba čekání na volný průjezd a při shodě číslo vozidla. Kdo čeká na červenou nebo má cestu zablokovanou, přestane si průjezd nárokovat.

### Hlášení překážky dispečerovi

Při službě na devítce zastavit před havarovaným autem a nechat zavřené dveře. Když stejný vůz s řidičem alespoň minutu stojí v dráze tramvaje, na panelu se objeví výzva. V nabídce DORIS zvolit **Dopravní dispečer** a počkat na spojení. Dokud je překážka na místě, běží odpočet 45 s. Odtah proběhne během krátkého zatmavení. Při odjezdu auta zásah odpadá. Před rozjezdem znovu zkontrolovat trať a návěstidlo.

Hra takto pomáhá jen při službě bez incidentu a mimo prostor zastávky. Čekání v běžné koloně, na chodce nebo na červenou pokračuje podle situace v ulici. Souhrn služby rozliší přijatá hlášení, skutečné odtahy a omluvené sekundy. Časy s hvězdičkou zůstávají skutečné. Omluva zmírní hodnocení zpoždění, jen dokud ho řidič nedožene. Předčasné odjezdy a jiné přestupky se hodnotí dál.

Dvě zkoušky dispečinku na sestavení `3bf80cec56d1` proběhly mimo přejímací sérii.

- Ze Spojovací v 8.05 (`1798701477021-9656`) se u Panské potkaly dva vozy odbočující vlevo. Běžná kolona neumožnila ohlásit odtah. Jízda skončila po 15 zastávkách, celkem 246 s v provozu, nejdéle 232,8 s před Václavským náměstím.
- Z Řep v 16.30 (`1798702197267-18064`) začalo u Lipanské pršet. Před Olšanskou zůstal v profilu tramvaje havarovaný pickup. Po 61 s řidič odeslal hlášení přes panel DORIS, vůz byl odtažen a tramvaj znovu jela. Výkaz eviduje jedno přijaté hlášení, jeden odtah a 108 omluvených sekund. Následující čekání u popelářského vozu před Nákladovým nádražím Žižkov ukončilo jízdu po 29 zastávkách. Dvanáct zdržení trvalo celkem 320,55 s, nejdelší 150,4 s. Zkušební řidič používal příliš dlouhý odhad karoserie. V uložené scéně se po ověření skutečného obrysu dá projet krokem.

### Měření dalších jízd

Při nové zkoušce celé služby se v `duty.json` nebo `incomplete.json` uloží otisk hry `binary_sha256` a přehled `traffic_holds`. Počítá se každý interval, v němž tramvaj jede nejvýše 0,6 m/s a provoz ji omezuje na nejvýše 0,6 m/s nebo má nařízené čekání na průjezd. Měří se herní čas mezi rozhodnutími řidiče mimo posledních 9 m před zastavením. Měření nezahrnuje výměnu cestujících ani vyčkávání na jízdní řád. Zahrnuje i krátké pauzy a právě probíhající blokaci. Dřívější odhad ze vzorků proto není přímo srovnatelný.

Při opakování porovnat tři jízdy v každém směru se stejným otiskem hry, včetně noční jízdy za deště. Uvést i nedokončené pokusy, součet sekund `total_s`, nejdelší čekání `longest_s` a následující zastávku `before`. Jakékoli přijaté hlášení, odtah nebo omluvené čekání vylučuje jízdu z úspěšné série. Zkouška dispečinku s `--report-obstruction` patří mimo sérii.

[Kontrola série](../scripts/rust-tram-series.mjs) čte celý úsek místních záznamů mezi dvěma zadanými jízdami včetně obou krajních. Porovnává otisk hry, název datové banky a otisk jízdního řádu. V každém směru lze zvolit 08:05, 16:30 (`--afternoon`) a 22:30 za deště (`--wet-night`). [Postup měření](rust-tram-driving.md#full-working-test) popisuje i kontrolu příjezdu na konečnou.

### Průběžné zkoušky při úpravách provozu

Všechny čtyři pokusy ukončila kontrola postupu. Žádný neměl vynechanou zastávku, hlášený incident řidiče tramvaje ani překročení rychlosti. Časy jsou v herních sekundách. Celkové čekání může překročit 150 s i při jediné překážce, když tramvaj nejprve popojíždí.

| Záznam | Začátek otisku | Odkud a kdy | Obslouženo | Čekání celkem | Nejdelší | Další zastávka |
| --- | --- | --- | ---: | ---: | ---: | --- |
| 30268 | `623384a09523` | Spojovací 08:05 | 6/38 | 149,6 | 149,6 | Biskupcova |
| 11752 | `623384a09523` | Řepy 08:05 | 19/38 | 190,2 | 149,6 | Národní třída |
| 1920 | `5c79fd59e764` | Spojovací 08:05 | 2/38 | 202,0 | 202,0 | Chmelnice |
| 11304 | `5c79fd59e764` | Spojovací 22:30 | 1/38 | 150,0 | 150,0 | Kněžská luka |

Na Biskupcově vjel sedan přes první kolej, ale za další výhybkou už se nedokázal vyhnout tramvaji. Při jízdě z Řep se po 14 s rozjela fronta na mostě Legií. Další překážkou byl svoz u nároží Mikulandské. Před Chmelnicí zůstal svoz přes trať při výjezdu z ulice V Jezerách. V noční jízdě stálo za Spojovací kombi opřené o bok autobusu.

Ve verzi `3bda0fb54b83` couvalo stejné kombi od boku zastaveného autobusu. V noci tak první zdržení trvalo 20,8 s a další měřené čekání už nebylo. Příjezd na konečnou byl 4 s po plánu. Ráno se objevily dva jiné problémy. V Jungmannově čekal sedan na volný výjezd, ale předním rohem už zasahoval do průjezdného prostoru. Ze Štefánikovy se svozový vůz při odbočování na náměstí 14. října nedostal za koleje.

| Záznam | Odkud a kdy | Obslouženo | Čekání celkem | Nejdelší | Před zastávkou | Nejvíc cestujících |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| 19292 | Spojovací 22:30 | 38/38 | 20,8 | 20,8 | Kněžská luka | 14 |
| 21336 | Spojovací 08:05 | 17/38 | 150,6 | 150,6 | Lazarská | 18 |
| 7584 | Řepy 08:05 | 15/38 | 150,0 | 150,0 | Arbesovo náměstí | 20 |

V žádné z těchto tří jízd nebyl hlášen incident, vynechaná zastávka ani překročení rychlosti. Obě nedokončené jízdy se počítají jako neúspěšné.

Dva další pokusy v 08:05 skončily po 150 s bez postupu. Oba byly bez překročení rychlosti, bez incidentu tramvaje a bez vynechané zastávky do místa přerušení.

| Záznam | Začátek otisku | Odkud | Obslouženo | Čekání celkem | Nejdelší | Před zastávkou | Nejvíc cestujících |
| --- | --- | --- | ---: | ---: | ---: | --- | ---: |
| 13464 | `59cf4172baad` | Spojovací | 14/38 | 155,8 | 150,4 | Jindřišská | 11 |
| 21148 | `9d984383c304` | Řepy | 17/38 | 157,0 | 150,4 | Újezd | 13 |

Před Jindřišskou zůstal letištní autobus po několika rozjezdech v odbočení z Opletalovy čelem u sloupku a zádí přes trať. O kus dál se u rozvětvení kolejí na Senovážném náměstí potkala dvě protijedoucí auta. Při plynulé jízdě se v testu bezpečně minula. Po zastavení jednoho vozu u výhybky se zaklínila.

Z Řep tentokrát projela tramvaj za Andělem bez čekání na svoz. Na náměstí Kinských se asi 30 m před tramvají střetla dodávka se SUV. Oba řidiči zůstali ve vozech. Řidiči SUV bránila v rozjezdu dodávka a za zády měl autobus.

Při [opakování těchto situací ve fyzice](rust-tram-driving.md#reproducing-the-pilot) projel autobus po třech dalších zastaveních kolem sloupku s rezervou alespoň 1,76 m. Sedan u výhybky držel svou stranu a minul protijedoucí auto o 38 cm. U nehody nejdřív couvla dodávka. Po jejím zastavení vyjelo SUV a nejbližší roh obou vozů zůstal 1,94 m od osy koleje. Tyto zkoušky se do počtu celých směn nepočítají.

V [jízdě v reálném čase](rust-tram-driving.md#reproducing-the-pilot) z Anděla na Národní třídu obsloužil vůz 413 všech šest zastávek bez překročení rychlosti a incidentu. Hra při převzetí rozjeté 15T počítá s 56 lidmi kvůli odhadu hmotnosti. Na Andělu po výměně cestujících odjelo 58 lidí. Celá služba přes nabídku začíná prázdným vozem. Špičky obsazenosti z těchto dvou režimů proto nelze přímo srovnávat.

Další čtyři jízdy na `b409f2785547` měly stejnou verzi hry. Časy jsou v herních sekundách a zahrnují i krátké pauzy. Do konce měření neměla žádná jízda vynechanou zastávku ani překročení rychlosti.

| Záznam | Odkud a kdy | Obslouženo | Čekání celkem | Nejdelší | Před zastávkou s nejdelším čekáním | Nejvíc cestujících |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| 26628 | Spojovací 08:05 | 14/38 | 151,2 | 151,2 | Jindřišská | 12 |
| 25716 | Řepy 08:05 | 16/38 | 149,8 | 149,8 | Švandovo divadlo | 24 |
| 19460 | Řepy 16:30 | 17/38 | 7,8 | 3,4 | Blatiny | 17 |
| 28720 | Řepy 16:30 | 38/38 | 379,8 | 123,4 | Václavské náměstí | 30 |

Ráno zůstala v obou směrech tramvaj déle než 150 s bez metru postupu. Při měření čekání záleží i na tom, kdy rychlost klesla na 0,6 m/s. Proto může být naměřená doba o něco kratší. Na Senovážném náměstí se autobus po dlouhé pauze rozjel ze zatáčky a zastavil podruhé proti tramvaji. Na Arbesově náměstí odbočilo taxi doleva před protijedoucí dodávkou. Střet obou aut nastal dřív, než k nim tramvaj dojela.

První odpolední spoj dojel za Švandovo divadlo. Asi 179 m před Újezdem ukončila jízdu kontrola fyziky. Jeden uvolněný předmět měl rychlost 281,91 m/s. V tomto záznamu chybí druh předmětu i směr jeho pohybu.

Při opakování vůz dojel až na Spojovací a řidič ho předal. Celkem nastoupilo i vystoupilo 76 cestujících, nejvíc jich jelo za Lipanskou. Před Hlavním nádražím hra zaznamenala jeden incident. Tramvaj stála na stejném místě přinejmenším 69 s. Při průjezdu protijedoucí linky 26 se před kabinou posunul svozový vůz, jízdní kolo a motorka. Jízda tak neprošla závěrečnou kontrolou. Odchylka 131 s na pultu patří k odjezdu z Kněžské luky. Výsledný čas příjezdu na Spojovací se v tomto záznamu neuložil.

Po úpravách [samostatné zkoušky](rust-tram-driving.md#reproducing-the-pilot) ověřují vyhýbání autobusu na Senovážném náměstí, přednost dodávky na Arbesově náměstí a větší odstup před havarovaným svozem v Opletalově. U posledního případu se zatím podařilo zopakovat rozhodnutí o brzdění. Další průběh nehody zůstává neověřený.

### První série na jednom sestavení

Šest po sobě jdoucích jízd na `8fa5b8015cfc` se stejnou mapou a ovládáním. Každý směr se jel ráno, za deště v noci a odpoledne. Všechny pokusy proběhly bez zásahu dispečera. Do přerušení nebyla žádná vynechaná zastávka, překročení rychlosti ani incident. **Žádná jízda nedojela na konečnou.**

| Záznam | Odkud a kdy | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou s nejdelším čekáním | Nejvíc cestujících |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| 1372 | Spojovací 08:05 | 14/38 | 155,2 | 150,2 | Jindřišská | 4 |
| 11584 | Řepy 08:05 | 23/38 | 160,2 | 149,8 | Jindřišská | 19 |
| 10732 | Spojovací 22:30 | 14/38 | 149,8 | 149,8 | Jindřišská | 6 |
| 19512 | Řepy 22:30 | 18/38 | 153,8 | 150,6 | Národní divadlo | 15 |
| 16120 | Spojovací 16:30 | 19/38 | 77,4 | 75,2 | Lazarská | 21 |
| 30704 | Řepy 16:30 | 19/38 | 262,6 | 150,2 | Národní třída | 15 |

Tři přerušení před Jindřišskou měla různé příčiny. Ve směru od hlavního nádraží stálo proti tramvaji nejprve kombi po nárazu, při noční jízdě autobus AE před levým odbočením. Z druhé strany zůstala dodávka napříč kolejemi při odbočování do Politických vězňů. V ulici už ležel na boku svozový vůz. Jeho převrácení záznam nezachytil. Na mostě Legií se zase řidič malého auta po kontaktu neuměl vrátit do provozu na mostovce.

Odpoledne na Lazarské se auto stojící před chodcem rozjelo. Pokus 16120 přerušila až za Národní třídou příprava světa. Simulace nepostoupila po dobu 15 s skutečného času přes 81 připravených kolizních dlaždic. V opačném směru se před Národní třídou nejdřív uvolnil sedan, potom zastavil cyklista před chodci na přechodu ve Spálené. Po 150 s bez postupu o metr skončil i tento pokus.

Následné fyzikální testy využívají zaznamenaná místa a rozměry vozidel. Úspěch jednotlivého manévru se do počtu dokončených služeb nezapočítává.

### Ověření průjezdu po úpravách

| Záznam | Sestavení | Odkud a kdy | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Incidenty | Nejvíc cestujících |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: |
| 24184 | `4bd42adceb88` | Spojovací 08:05 | 38/38 | 417,4 | 154,8 | 2 | 22 |
| 27064 | `e7089da9df10` | Řepy 08:05 | 28/38 | 270,6 | 149,2 | 0 | 27 |

V pokusu 24184 tramvaj dojela na Sídliště Řepy se zpožděním 189 s. Čas 251 s na pultu patří k odjezdu z Blatin. Vůz se podařilo předat, nikde nepřekročil rychlost a po cestě nastoupilo i vystoupilo 56 cestujících. Jízdu vyřadily dva střety. V oblouku za Ohradou zůstala v cestě zadní část pickupu, v Opletalově roh autobusu. Pro další jízdy testovací řidič kontroluje i vybočení článku mezi podvozky a za nimi.

Nejdelší čekání bylo na mostě Legií před Újezdem. Popojíždění o zhruba 1,5 m stačilo k tomu, aby se nespustila pojistka po 150 s bez postupu o metr. Čekání v záznamu zůstává celé. Před Vodičkovou stálo v cestě přes dvě minuty auto po nárazu.

V pokusu 27064 se před Národním divadlem rozjela kolona po 56 s a později po dalších 20 s. Před Olšanskou zůstal stát autobus po nehodě. Jeho zadní část zasahovala do cesty devítce, přední část mířila ke koleji patnáctky. Zkoušku zastavila pojistka po 150 s bez postupu o metr. Součet čistého stání nezahrnuje dojíždění k překážce. Do přerušení jízdy nebylo žádné překročení rychlosti ani vynechaná zastávka. Oba pokusy používaly odlišná sestavení a nemohou potvrdit opakovatelnost.

### Další tři pokusy ve všední den

Hra `b20a3cea166e`. Všechny pokusy skončily předčasně, do přerušení bez incidentu, překročení rychlosti a vynechané zastávky. Do vyhodnocení opakovatelnosti patří i tyto neúspěchy. Mezi pokusy se změnila délka záznamu uvolněných předmětů.

| Záznam | Odkud a kdy | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou s nejdelším čekáním | Nejvíc cestujících |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| 21468 | Spojovací 08:05 | 13/38 | 9,0 | 8,6 | Viktoria Žižkov | 10 |
| 18184 | Spojovací 22:30, déšť | 15/38 | 251,0 | 152,4 | Václavské náměstí | 12 |
| 29256 | Řepy 08:05 | 18/38 | 152,6 | 152,6 | Národní divadlo | 18 |

Po zastavení u Viktorie Žižkov odmítla fyzika další krok. Poražená značka v Seifertově propadla vozovkou a dosáhla rychlosti 282 m/s směrem dolů. Záznam nezachytil začátek pádu. Při zkoušce na stejném místě dokázal ležící značku protlačit vozovkou průjezd tramvaje.

V noci stál u Panské cyklista za havarovaným taxi. Při zkoušce na skutečné křižovatce nově vyčká před odbočením a po uvolnění Panské zahne doprava. Při jízdě z Řep se u vjezdu na most Legií zaklínila dodávka. Stejnou chybu po odbočení z Janáčkova nábřeží se podařilo zopakovat i bez dalších vozidel.

### Druhá série na jednom sestavení

Ve všech šesti jízdách běžela stejná verze hry `533a40294d88` a řízení `4f7a98bbeb4d` se stejnou sítí `7a03cd482`. Zkouška před přidáním odtahu. Bez incidentů tramvaje, vynechaných zastávek nebo překročení rychlosti do okamžiku ukončení. Jen jeden spoj dojel.

| Záznam | Odjezd | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Nejvíc cestujících |
| --- | --- | ---: | ---: | ---: | --- | ---: |
| 14900 | Spojovací 08:05 | 15/38 | 160,8 | 150,2 | Václavské náměstí | 7 |
| 18648 | Řepy 08:05 | 31/38 | 532,0 | 325,8 | Kotlářka | 23 |
| 4980 | Spojovací 22:30, déšť | 16/38 | 173,0 | 151,2 | Vodičkova | 19 |
| 23900 | Řepy 22:30, déšť | 38/38 | 39,4 | 15,4 | Motol | 23 |
| 12832 | Spojovací 16:30 | 14/38 | 183,6 | 151,0 | Jindřišská | 15 |
| 27656 | Řepy 16:30 | 2/38 | 281,6 | 180,2 | Slánská | 3 |

Z Řep v noci vystoupil na Spojovací poslední ze 49 cestujících. Příjezd byl 21 s před plánem. Ranní tramvaj z Řep projela Kotlářkou po dlouhém čekání na auto. Před Biskupcovou se za jízdy zastavila příprava fyziky pouličních lamp. Tato chyba se počítá jako nedokončená služba. V ostatních čtyřech případech zůstalo v cestě vozidlo. U Panské to byly taxíky po nárazu, ve Vodičkově svoz v otočce, na Senovážném náměstí autobus AE a na Makovského malé auto po nehodě.

### Třetí série na jednom sestavení

Šest jízd se shodnou hrou `b2d4fc8a0f67`, řízením `083fa6736a84` a mapou `7a03cd482`. Všech šest bez vynechané zastávky, překročení rychlosti a zásahu dispečera do okamžiku ukončení. Jen první dosáhla konečné a po předání vozu měla zpoždění při příjezdu 92 s.

| Záznam | Odjezd | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Incidenty | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 3648 | Spojovací 08:05 | 38/38 | 336,6 | 148,6 | Jindřišská | 0 | 22 |
| 3520 | Řepy 08:05 | 18/38 | 320,0 | 151,4 | Národní divadlo | 0 | 17 |
| 6344 | Spojovací 22:30, déšť | 20/38 | 171,4 | 149,6 | Újezd | 1 | 16 |
| 29320 | Řepy 22:30, déšť | 18/38 | 174,6 | 174,6 | Národní divadlo | 0 | 13 |
| 17736 | Spojovací 16:30 | 12/38 | 150,2 | 149,6 | Viktoria Žižkov | 0 | 15 |
| 27368 | Řepy 16:30 | 18/38 | 149,8 | 149,8 | Národní divadlo | 0 | 21 |

Čtyři spoje zastavilo vozidlo u mostu Legií. Na levém břehu odbočoval svozový vůz z Vítězné do úzké ulice a dodávka z Janáčkova nábřeží po odbočení mířila zpět do křižovatky. Na pravém břehu narazil taxík při vjezdu na most. SUV při odbočování z mostu zůstalo v cestě tramvaji. Incident při noční jízdě ze Spojovací nastal už dřív, když se v Jungmannově zařadilo malé auto před tramvaj. U Sladkovského náměstí čekal taxík na odbočení za dvěma vozy v cílové ulici. Kontrola této série proto neprošla.

### Čtvrtá série na jednom sestavení

Šest jízd se shodnou hrou `73bf62a18e28`, řízením `083fa6736a84` a mapou `7a03cd482`. Zahrnuje nové spojovací oblouky a vjezd na most Legií. Pozdější opravy křižovatek a fronty na přechodu v ní ještě nebyly.

| Záznam | Odjezd | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Incidenty | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 29704 | Spojovací 08:05 | 13/38 | 4,6 | 4,6 | Biskupcova | 0 | 13 |
| 20344 | Řepy 08:05 | 18/38 | 451,8 | 255,8 | Národní divadlo | 0 | 18 |
| 16304 | Spojovací 22:30, déšť | 1/38 | 149,6 | 149,4 | Kněžská luka | 0 | 1 |
| 18040 | Řepy 22:30, déšť | 23/38 | 36,8 | 36,8 | Národní divadlo | 0 | 16 |
| 5348 | Spojovací 16:30 | 18/38 | 152,0 | 151,0 | Národní třída | 0 | 10 |
| 26544 | Řepy 16:30 | 23/38 | 205,8 | 201,2 | Jindřišská | 0 | 24 |

Ranní jízdu ze Spojovací zastavila kontrola posádky sanitky po požáru. Při cestě z Řep se u odbočení z Masarykova nábřeží převrátila dvě auta. Nočnímu spoji ze Spojovací stál už při odjezdu v cestě kombík po srážce s autobusem. Při opačné jízdě zastavila hru kontrola pohybu odhozeného koše ve Vodičkově. Odpoledne vázl provoz před Národní třídou kvůli frontě lidí na přechodu. Poslední spoj stál v Jindřišské za sedanem, který se při obracení na kolejích potkal s dodávkou přijíždějící z Růžové. Žádný ze šesti spojů nedojel na konečnou. Do ukončení jízdy všechny obsloužily zastávky v pořadí, bez překročení rychlosti a bez zásahu dispečera.

### Pátá série na jednom sestavení

Šest jízd se shodnou hrou `fe8f4d0a54e3`, řízením `083fa6736a84` a mapou `7a03cd482`. Zahrnuje opravy posádky sanitky, odjezdu od Spojovací, přechodu na Národní třídě a volby trasy z Panské. Následné úpravy rozdělených ulic a přednosti při křížení s průběžným pruhem v těchto jízdách ještě nebyly.

| Záznam | Odjezd | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Incidenty | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 29832 | Spojovací 22:30, déšť | 5/38 | 0,0 | 0,0 | — | 0 | 2 |
| 30608 | Řepy 16:30 | 38/38 | 457,8 | 114,0 | Národní divadlo | 0 | 22 |
| 29968 | Spojovací 16:30 | 17/38 | 339,0 | 115,2 | Olšanské náměstí | 0 | 22 |
| 7776 | Řepy 08:05 | 18/38 | 150,2 | 150,2 | Národní divadlo | 0 | 14 |
| 8348 | Spojovací 08:05 | 34/38 | 12,6 | 10,2 | Újezd | 0 | 20 |
| 8440 | Řepy 22:30, déšť | 18/38 | 151,6 | 151,6 | Národní divadlo | 0 | 4 |

Z Řep v 16:30 dojela tramvaj na Spojovací se zpožděním 266 s. Nejdelší čekání způsobila srážka dvou protijedoucích aut na Národní. Ostatní pokusy skončily předčasně. Nočnímu spoji ze Spojovací přestala hra odpovídat u Vozovny Žižkov. Odpoledne zablokovala Vodičkovu auta od Jungmannovy. Ranní jízdu z Řep zastavila kolize u Šeříkové. V opačném směru se před Hlušičkovou zastavila simulace při přípravě fyziky lamp. Noční spoj z Řep čekal proti SUV u semaforu na Národní. Zastavení simulace se do čekání v provozu nepočítá. Žádná jízda nevynechala zastávku, nepřekročila rychlost, nezaznamenala incident řidiče tramvaje ani nevyužila pomoc dispečera.

### Šestá série na jednom sestavení

Šest jízd se shodnou hrou `1355352e6a95`, řízením `5881467f91d9` a mapou `7a03cd482`. Zahrnují úpravy přednosti na křížení, jízdních pruhů na Národní a přípravy lamp pro fyziku. Hra v této sérii ještě obsahuje původní polohu značky u Olšanské.

| Záznam | Odjezd | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Incidenty | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 14388 | Spojovací 08:05 | 9/38 | 247,2 | 247,0 | Olšanská | 0 | 5 |
| 10952 | Řepy 22:30, déšť | 38/38 | 0,0 | 0,0 | — | 0 | 23 |
| 12508 | Spojovací 22:30, déšť | 2/38 | 149,8 | 149,8 | Chmelnice | 0 | 2 |
| 24128 | Řepy 08:05 | 38/38 | 123,2 | 102,8 | Národní divadlo | 1 | 22 |
| 14200 | Spojovací 16:30 | 16/38 | 285,8 | 283,0 | Vodičkova | 0 | 13 |
| 10412 | Řepy 16:30 | 21/38 | 162,6 | 150,6 | Vodičkova | 0 | 24 |

Noční jízda z Řep splnila podmínky a dojela o 20 s dříve. Ranní tramvaj ze stejné konečné dorazila s předstihem 16 s, ale před Andělem zaznamenala střet se sedanem spadlým z mostu u Bertramky. Před Národním divadlem čekala na dodávku, která se nakonec sama rozjela.

Čtyři spoje skončily předčasně. Ráno u Olšanské zůstal hatchback opřený o značku. V noci u Chmelnice zasahoval do trasy zadní převis popelářského vozu odbočujícího z ulice Na Jarově. Oba odpolední spoje uvázly před Vodičkovou, každý na jiném místě. Ze Spojovací bránila v jízdě otáčející se hlídka u Václavského náměstí, z Řep pickup od Jungmannovy.

Žádná jízda nevynechala zastávku, nepřekročila rychlost ani nevyužila pomoc dispečera. Jedna čistá jízda ze šesti pro převzetí milníku nestačí.

### Sedmá série na jednom sestavení

Šest jízd se shodnou hrou `a33ebb05f8dc`, řízením `63add1f46afc` a mapou `7a03cd482`. Sestavení zahrnuje posun značky na Olšanské, opravu pruhů na mostě u Bertramky a výběr odboček podle poloměru otáčení. Vzájemné čekání na Českobrodské se řešilo až po sestavení hry.

| Záznam | Odjezd | Obslouženo | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Incidenty | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 24104 | Spojovací 08:05 | 1/38 | 149,6 | 149,6 | Kněžská luka | 0 | 1 |
| 29984 | Řepy 22:30, déšť | 38/38 | 35,6 | 14,4 | Národní třída | 0 | 17 |
| 29448 | Spojovací 22:30, déšť | 38/38 | 2,4 | 2,4 | Újezd | 0 | 15 |
| 17140 | Řepy 08:05 | 38/38 | 196,8 | 108,6 | Národní divadlo | 0 | 20 |
| 20740 | Spojovací 16:30 | 5/38 | 150,8 | 150,4 | Ohrada | 0 | 7 |
| 2776 | Řepy 16:30 | 23/38 | 189,4 | 151,8 | Jindřišská | 0 | 22 |

Obě noční jízdy v dešti dojely. Z Řep měla tramvaj v cíli náskok 20 s, ze Spojovací zpoždění 10 s. Při výměně cestujících ve spoji 29984 bylo uvnitř na okamžik 17 lidí, při odjezdech nejvýše 16. U dokončených jízd proto tabulka zohledňuje i počítadlo ve voze.

Ranní spoj z Řep přijel o 30 s dříve. Na Újezdě ale dvakrát přes minutu čekal na stejnou kolonu. Ze Spojovací zůstalo na Českobrodské kombi stát kvůli odbočujícímu sedanu za sebou. Odpoledne ze Spojovací uvízlo před Ohradou auto odbočující přes koleje. Čekalo na cyklistu, který stál před jeho výjezdem. V opačném směru zadržela devítku za Václavským náměstím tramvaj linky 6. Před jejím čelem zůstal chodec.

Všech šest jízd mělo do ukončení nulový počet incidentů, vynechaných zastávek, překročení rychlosti i hlášení dispečerovi. Podmínku dokončení tří služeb v každém směru tato série nesplnila.

### Chodci a zablokované odbočky na různých sestaveních

Všechny jízdy použily stejné řízení `f42c1f6e0b2c` a trasu `7a03cd482`. Během každé jízdy zůstaly počty vynechaných zastávek, incidentů hráče, překročení rychlosti i hlášení dispečerovi na nule. Do cíle dojely tři ze sedmi. Pro posouzení opakovatelnosti je potřeba dalších šest jízd na jednom sestavení.

| Sestavení | Záznam | Odjezd | Zastávky | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Příjezd (s) | Nejvíc ve voze |
| --- | --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| `51ea75bcd456` | 27940 | Spojovací 08:05 | 38/38 | 57,6 | 41,2 | Jindřišská | +36 | 24 |
| `81a09be7e3bd` | 12068 | Spojovací 08:05 | 5/38 | 150,8 | 150,8 | Ohrada | — | 3 |
| `81a09be7e3bd` | 17860 | Řepy 22:30, déšť | 38/38 | 0,0 | 0,0 | — | -6 | 20 |
| `52a186918227` | 27164 | Spojovací 08:05 | 15/38 | 0,0 | 0,0 | — | — | 7 |
| `500503986c20` | 7936 | Spojovací 08:05 | 18/38 | 844,2 | 234,4 | Jindřišská | — | 10 |
| `500503986c20` | 2096 | Řepy 22:30, déšť | 38/38 | 24,0 | 16,2 | Vodičkova | -17 | 27 |
| `500503986c20` | 27972 | Spojovací 22:30, déšť | 5/38 | 255,6 | 255,6 | Ohrada | — | 5 |

V jízdě 27940 se mezi Spojovací a Nákladovým nádražím Žižkov u žádného sledovaného chodce neobjevily dva metry souvislé chůze podél kolejí. Pět pozdějších případů vedlo ke kontrole kontaktu s bokem tramvaje, mostů a hranic mapových dlaždic. V jízdě 17860 se jediný podezřelý chodec nacházel o 6,3 m výš než tramvaj v podjezdu. Ve třech jízdách na `500503986c20` byl nejdelší souvislý pohyb chodce podél trasy v pásu do 1,65 m od její osy 1,38 m.

V jízdě 12068 stála auta před Ohradou kvůli poražené značce z rohu ulice Na Vápence. Jízdu 27164 ukončila chyba `actual medical car`. V testu se stejná chyba projevila při dohledávání vlastní vyhořelé sanitky. V jízdě 7936 blokoval průjezd autobus AE, který při odbočování z Opletalovy vyjel na chodník. Později se po pádu značky na Lazarské zastavila tři auta a cyklista. V jízdě 27972 zůstal při odbočení z Rečkovy na Hartigovu stát popelářský vůz u lampy.

Na Lazarské ústí krátký obousměrný úsek do širší křižovatky. Hra odvozovala šířku pruhu ze šířky křižovatky, a vedla tak auta přes obrubník. Po opravě zůstávají středy obou pruhů od sloupku obytné zóny nejméně 2,39 m. Při odbočení cyklisty se navíc v místě přechodu asfaltu v dlažbu projevila 5 mm široká spára se schodem 12 cm. Po srovnání spáry cyklista projel všech 14 variant bez poškození. Na Rečkově popelářský vůz při všech 32 zkouškách projel kolem lampy a trakčního sloupu bez kontaktu. Zkoušky zahrnují jízdu za mokra, rozjezd po zastavení i různá místa přechodu na fyzikální simulaci vozidla.

Po úpravě řízení nákladních aut a autobusů odjela tramvaj v 08:05 ze Spojovací a do Řep dorazila se zpožděním 40 s (sestavení `d49bfe59878f`, záznam 18360). Obsloužila všech 38 zastávek bez měřeného čekání v provozu, střetu, překročení rychlosti či hlášení dispečerovi. Na trase nastoupilo 61 cestujících, ve voze jich bylo nejvíc 24. Kontrola zachytila 553 chodců v půdorysu trati. Jediný delší souběh byl na cestě více než 6 m nad kolejemi u Hlavního nádraží.

### Šest jízd na stejném sestavení po opravě spojů kolejnic

Na sestavení `3b6b0b9ee083` se stejnou mapou, trasou a řízením nedojela žádná ze šesti jízd. U pěti jízd se tramvaj za 150 s neposunula ani o metr. Jízdu 18292 zastavil limit fyziky kvůli poražené značce hluboko pod povrchem. Ve všech šesti záznamech zůstaly počty vynechaných zastávek, incidentů hráče, překročení rychlosti i hlášení dispečerovi na nule.

| Záznam | Odjezd | Zastávky | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Příjezd (s) | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 24748 | Spojovací 08:05 | 14/38 | 150,2 | 150,2 | Jindřišská | — | 12 |
| 18292 | Řepy 22:30, déšť | 20/38 | 0,0 | 0,0 | — | — | 26 |
| 29764 | Spojovací 22:30, déšť | 14/38 | 152,2 | 152,2 | Jindřišská | — | 6 |
| 29708 | Řepy 08:05 | 23/38 | 309,8 | 157,6 | Jindřišská | — | 26 |
| 20348 | Spojovací 16:30 | 12/38 | 150,0 | 150,0 | Viktoria Žižkov | — | 13 |
| 29548 | Řepy 16:30 | 13/38 | 162,0 | 151,0 | Bertramka | — | 9 |

Při ranní jízdě 24748 musela devítka zastavit 360 m před Jindřišskou. V Opletalově stál cyklista před kolejemi. Kvůli němu zabrzdil odbočující popelářský vůz, který ještě zadní částí zasahoval do trati. Do vozu narazila jiná tramvaj. Oba případy možné chůze podél kolejí při této jízdě byly na stejné cestě nad tratí u Hlavního nádraží.

Za deště zůstal u Senovážného náměstí prázdný autobus vedle hořících aut. Při jízdě 29764 zbývaly k jeho boku místy jen centimetry. V opačném směru při jízdě 29708 se osobní auto při otáčení ve slepé ulici dostalo z vozovky až na koleje. Odpoledne už před příjezdem devítky došlo na Seifertově i u výjezdu z Erbenovy ke střetu auta s jinou tramvají. V obou případech zůstal řidič v autě.

### Průjezdy po střetu a volba trasy

- **Jindřišská.** Konec slepé ulice je přes šest metrů od trati, ale otáčecí oblouk při jízdě 29708 vedl až 77 cm od osy koleje. Při kontrole 25 481 směrových úseků poblíž pražských kolejí vyšlo 16 takových nebezpečných otoček. Běžný provoz s možností volby se jim vyhne už na poslední odbočce. Na zadané trase zůstává ulice dostupná.
- **Seifertova.** Při přehrání situace z jízdy 20348 mohl řidič vycouvat do svého pruhu. Kontrola ověřuje oba pruhy, koleje, volnou dráhu celého vozu i okolní provoz. Na suchu i za mokra zůstalo při míjení auta a tramvaje nejméně 1,33 m mezi karoseriemi.
- **Erbenova.** Při jízdě 29548 zůstalo obsazené auto po střetu na přejezdu bez aktivní simulace kol. Opakované zjištění téže překážky před stojící devítkou vrátí vůz do simulace kol. Samotné zjištění nedává povel k rozjezdu. Test s chodcem ve výjezdu průjezd odmítá. Při volném výjezdu na suchu i za mokra řidič přejel obě koleje bez dalšího poškození. Po zastavení bylo od karoserie k nejbližší **ose koleje** 1,72 m při požadovaných 1,70 m.

### Kde může začít jízda auta u kolejí

Před zařazením do provozu hra zkontroluje celou karoserii včetně převisu, vybranou odbočku a prostor pro zabrzdění. Na souběžné koleji navíc porovná polohu a očekávaný průjezd tramvaje ve stejné výšce. Pokud volba čekala na načtení mapy, kontrola se opakuje. Pravidlo nebrání pozdějšímu průjezdu přes koleje.

Na mapě `1fc762a18d6a` bylo v okolí kolejí 16 749 vhodných úseků dlouhých aspoň 12 m. Pro hatchback jsem na každém zkusil pět poloh. Z 83 745 možností prošlo 79 113. Nezávislá kontrola na 15 řezech karoserie našla 2 688 zásahů do příčných kolejí, z nich neprošel žádný. Na souběžných kolejích bez přítomné tramvaje prošlo 2 669 z 3 138 poloh. U Galandovy na rozhraní dvou dílů mapy nevyhovovala ani jedna z deseti poloh v obou směrech. Ze starého záznamu střetu před odjezdem z Řep nelze určit, kde auto vzniklo.

- **Opletalova.** Na oblouku dlouhém 1,90 m zůstával bod trasy pod zadní částí popelářského vozu až 16,6 m za autem. Po zohlednění převisu vůz přejel navazující úsek dlouhý 0,41 m při všech čtyřech okamžicích převzetí fyzikou na suchu i za mokra. Za křižovatkou byl rozdíl vždy menší než metr.
- **Ostrovní.** Při volbě mezi výjezdy už řidič nemůže při odbočení z kolejí do úzké obousměrné ulice počítat s dalším pruhem. Volně jedoucí vůz při opakování 48 pokusů na mokru minul sloupek nejméně o 4,35 m. Původně jej srazil pokaždé. Samotné propadnutí značky při jízdě 18292 se nepodařilo zopakovat. Zkouška ověřuje volbu trasy, příčina propadnutí zůstává otevřená.

### Šest jízd po kontrole vjezdu aut na trať

Všech šest jízd proběhlo na stejném sestavení `9bc10751346b`, s řízením `f42c1f6e0b2c` a trasami `7a03cd482a0f`. Dojely obě noční jízdy. Podmínky splnila jen jízda 22132 z Řep. V opačném směru narazila před Kavalírkou dodávka do boku zadního článku devítky. Ve výsledku je jeden incident. Žádná jízda nevynechala zastávku, nepřekročila rychlost ani nepoužila pomoc dispečera.

| Záznam | Odjezd | Zastávky | Čekání celkem (s) | Nejdelší (s) | Před zastávkou | Příjezd (s) | Nejvíc ve voze |
| --- | --- | ---: | ---: | ---: | --- | ---: | ---: |
| 16644 | Spojovací 08:05 | 14/38 | 150,2 | 150,2 | Jindřišská | — | 8 |
| 22132 | Řepy 22:30, déšť | 38/38 | 0,0 | 0,0 | — | +3 | 26 |
| 10848 | Spojovací 22:30, déšť | 38/38 | 0,0 | 0,0 | — | +59 | 16 |
| 8616 | Řepy 08:05 | 15/38 | 150,8 | 150,8 | Arbesovo náměstí | — | 15 |
| 25832 | Spojovací 16:30 | 14/38 | 255,2 | 150,6 | Jindřišská | — | 16 |
| 18000 | Řepy 16:30 | 18/38 | 149,8 | 149,6 | Národní divadlo | — | 18 |

Při jízdě 16644 zůstalo na trati auto po střetu na Senovážném náměstí. Při jízdě 8616 za Andělem stál na protější straně ulice po kontaktu s jinou tramvají popelářský vůz. Roh karoserie zasahoval do průjezdného profilu.

Při jízdě 25832 čekala devítka 104,6 s už na přejezdu za Spojovací. Druhý ze dvou autobusů popojel za prvním na koleje, aniž měl místo za nimi. Před Jindřišskou pak zůstala proti odbočujícímu sedanu. Při jízdě 18000 zastavilo zkušební řízení před Národním divadlem kvůli SUV na komunikaci o 5,33 m níž. Čekání v tabulce zahrnuje i tuto chybu zkušebního řízení. Nezahrnuje vyčkávání na čas odjezdu.

Ve 29 069 pozorováních pohybu chodců v pásu trati se jediný souběh delší než 2 m objevil u Hlavního nádraží. Chodec 1716 při jízdě 22132 šel po cestě 6,09 až 6,20 m nad kolejemi. Ve všech třech jízdách ze Spojovací byla kontrola až po obě zastávky Nákladové nádraží Žižkov bez nálezu.

### Opakované zkoušky na místech z předchozí série

U Spojovací přední autobus linky 109 krátce zrychlil nad 3 m/s, ale za přejezdem musel znovu zastavit. Před opravou vjel zadní vůz ve všech deseti zkouškách do pásu kolejí. Když před vjezdem zkontroloval i konec rozjíždějící se kolony, zastavil nejméně 2,05 m od osy nejbližší koleje. Po uvolnění výjezdu oba autobusy pokračovaly. Každý z pěti okamžiků převzetí autobusu fyzikou se zkoušel za sucha i za mokra.

Ve Štefánikově dokázal popelářský i běžný nákladní vůz při volném prostoru za sebou poodjet šikmo dozadu. V osmi zkouškách za sucha a mokra zůstala karoserie na konci manévru alespoň 1,84 m od osy koleje. Zkouška s návěsem, překážkou za vozem nebo neprůjezdným povrchem vyžaduje zamítnutí manévru.

Na mostě Legií se při přehrání zastavení z jízdy 18000 podařilo odlišit SUV pod mostem podle úrovně vozovky, výšky kol a polohy karoserie. U nakloněného auta nebo neúplných údajů zůstává původní bezpečnostní rezerva.

Na Senovážném náměstí se při přechodu mezi dvěma úseky pruhu změnil směr, podle kterého se počítal boční odstup auta. Sedan při rychlosti 6 m/s poskočil o 91 cm zpět. Když fyzika převzala řízení právě v tomto kroku, dostala rychlost 54,2 m/s dozadu. Ve všech šesti kombinacích karoserie a povrchu pak auto do 0,7 s zasáhlo místo zaparkované řady. Zkouška porovnává polohy karoserií se záznamy zaparkovaných vozů a nesimuluje jejich poškození.

Po opravě se boční odstup mění plynule. V témže kroku jel sedan 5,33 m/s dopředu. Při převzetí v daném kroku, o krok dřív nebo o krok později projelo všech 18 kombinací bez poškození, s odstupem od zaparkované řady přes 26 m. Kratší poskok zmizel také při odbočení do Opletalovy.

### Kdy je za odbočením volno

Při odbočení přes koleje rozhoduje místo pro celou karoserii včetně zadního převisu. Na konci krátké spojovací křivky může ještě zbývat druhá kolej. U tramvaje v běžném provozu se sleduje skutečná trasa nejvýše po následující zastávku. Při 48 km/h výhled 45 m pokryl jen 3,4 s, nyní dosáhne na 120 m. U tramvaje řízené hráčem se počítá i s průjezdem kolem označníku.

| Místo | Co se v místní zkoušce měnilo | Výsledek |
| --- | --- | --- |
| Basilejské náměstí | Načasování příjezdu tramvaje linky 7 při odbočování autobusu 133, povrch a okamžik převzetí fyzikou | Ve 195 pokusech včetně kontrolních jízd bez tramvaje vyjel autobus z křižovatky. Nejmenší odstup od tramvaje byl 89 cm. |
| Hartigova a Na Hlídce | Dvě protisměrná odbočení vlevo, obsazená i volná trať, dvě možné trasy policejní hlídky | Ze 120 dvojic odjely vždy oba vozy. Po prvních 5 s strávily současně v klidu nejvýše 2,65 s celkem. |
| Senovážné náměstí před Jindřišskou | Brzdění z jízdy 25832 i plynulý průjezd. Stejná situace s místním výběrem překážek a se všemi články tramvaje v dohledu | Ve 160 dvojicích a dalších 216 dvojicích po 50 ms se shodla doba průjezdu i nejmenší odstup. Odstup byl alespoň 76 cm. |
| Plzeňská u Motola | Autobus 180 stojící na červené v poloze z jízdy 8616 i příjezd z větší vzdálenosti | Všech 104 pokusů skončilo průjezdem za poslední kolej. Nejmenší odstup byl 41 cm. |

Odstupy se měří v půdorysu vůči každému ze tří článků 15T po 1/60 s. V těchto zkouškách má tramvaj předepsaný pohyb. Spolehlivost celé směny ověřují samostatné jízdy.

Na mírném oblouku před Spojovací se brzdná dráha počítá podél pruhu. Kolmá vzdálenost rohu nárazníku od koleje by byla příliš krátká a autobus 109 by si předčasně vynutil přednost. Při odbočení kombíku do Učňovské strávil autobus 3,35 s pod rychlostí 0,3 m/s. Když začínal o 5 m dál, projel první bez zastavení. Všech 24 variant včetně mokré vozovky a devíti různých okamžiků převzetí fyzikou skončilo bez poškození. Nejmenší odstup mezi vozidly byl 9,85 m.

### Obsazenost při odjezdu z konečné

V pěti dřívějších jízdách se podařilo obsloužit všech 38 zastávek. Sestavení se lišila a některé jízdy měly incident. Pro počty cestujících se započítává i taková jízda, když záznam obsahuje každou výměnu včetně výstupu na konečné.

| Záznam | Odjezd | Z fronty | Mimo frontu | Celkem nastoupilo | Nejvíc ve voze | Za zastávkou |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| 1428 | Řepy 08:05 | 39 | 34 | 73 | 27 | Václavské náměstí |
| 24184 | Spojovací 08:05 | 39 | 17 | 56 | 22 | Anděl |
| 28720 | Řepy 16:30 | 36 | 40 | 76 | 30 | Lipanská |
| 5992 | Spojovací 22:30 | 15 | 26 | 41 | 19 | Anděl |
| 19292 | Spojovací 22:30 | 17 | 17 | 34 | 14 | Švandovo divadlo |

Z každého záznamu `service` v `pilot.jsonl` se bere `people.queued_on`, rozdíl `people.on - people.queued_on` a stav `load.aboard` po výměně. V každé jízdě vystoupilo právě tolik lidí, kolik nastoupilo. Osm cestujících mimo frontu nastoupilo najednou jen v jednom ze 185 zastavení s možností nástupu. [Výběr cestujících](../rust/crates/sop-native/src/native_tram_passengers.rs) ale losuje i menší počty. Před změnou limitu má smysl měřit, kolik lidí skutečně čeká na spoj a kolik jich zbude u dveří. [Fronta na nástupišti](../rust/crates/sop-native/src/native_stop_waiting.rs) je společná pro víc linek a cílový počet čekajících je nejvýše deset.

Pro srovnání začátku ranní služby posloužilo 25 jízd s odjezdem v 8.05, které dokončily aspoň deset zastavení. Započítáno je prvních deset výměn z konečné včetně. Jde o místní záznamy od `1798641807703-2428` do `1798702197267-18064` z různých sestavení.

| Směr | Jízd | Z fronty | Mimo frontu | Zastavení bez nástupu | Průměr ve voze po desátém zastavení |
| --- | ---: | ---: | ---: | ---: | ---: |
| Ze Spojovací | 11 | 68 | 20 | 52 ze 110 | 4,7 |
| Z Řep | 14 | 83 | 29 | 55 ze 140 | 4,4 |

Při ranních blokacích se ve 32 uložených scénách `blocked-*.json` objevilo 81 front, které obsluhuje i devítka. V `stop_waiting.queues` bylo napříč oběma směry celkem 390 čekajících. Devítku mělo vybranou 54 z nich a ve 41 frontách ji nečekal nikdo. Vzorek pochází z míst zdržení a nezachycuje každé nástupiště při příjezdu. Při dalším ladění má smysl zaměřit se na počet čekajících na jednotlivé linky. Zvýšení limitu pro nástup u dveří samo o sobě nezaplní prázdné nástupiště.

Při převzetí rozjeté služby ve městě vychází počáteční [zatížení](../rust/crates/sop-core/src/trams/t15/load.rs) z hmotnosti vozu řízeného hrou. Výchozích 56 lidí proto nelze srovnávat s počtem skutečných nástupů při jízdě z konečné.

### Krátké zkoušky služby

Při každé zkoušce se porovnaly původní bajty automaticky uložené hry před spuštěním služby a po předání nebo návratu do nabídky. Ve všech čtyřech případech zůstaly stejné. [Postup zkoušek](../scripts/rust-tram-line9.mjs) používá vlastní profil a běží přes [game-lock](../scripts/game-lock.mjs).

| Volba pro `rust-tram-duty.mjs` | Ověřené chování |
| --- | --- |
| `--line9=out --menu-check=live` | Hra běžela v reálném čase. Z hlavního menu se řidič dostal do kabiny v Řepích. Během pauzy stál čas a výkaz se nezměnil. Předání bez obsluhy první zastávky ukázalo 0/38. |
| `--line9=out --menu-check=unavailable` | Při záměrně nedostupném modelu v testovacím profilu zůstala zachována volba odjezdu a šlo se vrátit k nabídce uložené hry. |
| `--line9=back --early --again` | Na Spojovací se řidič vzdal služby ještě před prvním otevřením, gamepadem prolistoval výkaz a znovu nastoupil do stojícího vozu na výchozím nástupišti. |
| `--line9=out --miss` | Po opakovaném otevření v Řepích, projetí Blatin a předání na Slánské výkaz uváděl dvě obsloužená zastavení a jedno vynechané. Hráč pokračoval pěšky. Stejná 15T s automatickým řidičem se rozjela k další zastávce. |

### Stav kabiny při přechodu na celé jízdy

- **Hotové pro službu** jsou tvar a materiály pultu, ruční řadič, výškově stavitelná podnožka s pedály, sedadlo, sluneční clona, pravé madlo a vysílačka. Fungují jízdní displej EMA, terminál APEX, dveřní skupina včetně výstrahy, osvětlení, stěrače, topení, ovládání výhybek a jejich kontrolky. Jde o herní model sériové 15T s [přehledem zdrojů a odhadů](tram-15t-references.md).
- **Hotová a ověřená ve hře** jsou obě živá zrcátka, pohled do každého z nich a zpět, seřízení skel, déšť a vyhřívání. Ve dne i za deště v noci prošla kontrola 108 ovladačů, osmi kamer a návratu z kabiny. Test potvrzuje reakce ve hře. Funkce bez doloženého podkladu zůstávají omezené.
- **Rozpracované a pozastavené** jsou poslední úpravy roztečí, obrub, popisků a kontrolek čtyř dveřních tlačítek podle snímku U5. V testu podle detailu U5 se průměrná kvadratická odchylka středů snížila z 23,1 na 4,6 px. U 46 bodů v širších záběrech mírně stoupla z 13,71 na 13,99 px. Dosavadní herní zkoušky předcházejí této úpravě. Význam neoznačeného zeleného prvku pod volbou zrcátek zůstává nedoložený. Rozměry podle fotografií a doby odezvy nejsou výrobní údaje.

### Kontrola kabiny a předání

Obě zkoušky proběhly přes [diagnostickou frontu](../scripts/game-lock.mjs) při rozlišení 1920 × 1200 s vysokou kvalitou grafiky. Kontrolují i pohled chodce a běžný pohled shora.

| Začátek zkoušky | Co ověřuje | Výsledek |
| --- | --- | --- |
| Anděl za světla | Převzetí přijíždějící 15T z běžného provozu, 108 ovladačů, oba pohledy do zrcátek a osm kamer | Stejný vůz převzal zpět automatický řidič, bez incidentu a překročení limitu |
| Spojovací A za tmy a deště | Výběr služby v hlavním menu, stejných 108 ovladačů, vyhřívání zrcátek, krátké popojetí a předání na téže hraně | Jedno obsloužené zastavení i po opakování dveří, výkaz předčasného předání, návrat pěšky, původní automatická pozice beze změny |

Rozmístění porovnáváme s [fotografiemi pultu](tram-15t-references.md#matching-the-photographed-desk) a [rozměry zrcátek](tram-15t-references.md#exterior-mirrors). Při držení okrajového pohledu se řidič otočí k příslušnému zrcátku. Test sleduje skutečný odraz, pohyb motorku v průběhu stisku a návrat po uvolnění pohledu. V noční zkoušce kleslo po zapnutí vyhřívání simulované množství vody na zrcátkách z 1,00 na 0,20. Rychlost schnutí je odhad pro hru.

## P1 · Další provozní funkce

- [ ] Ukládání a obnovení aktivní služby včetně spoje, času, dveří a hodnocení. [Současný formát](rust-tram-driving.md) po načtení obnovuje hráče pěšky.
- [ ] Rozšířit tramvajové návěsti, preferenci a fyzické kontakty výhybek podle zjištění z obou jízd. Závady blokující dojezd řešit už v P0.
- [ ] Navázat protisměr, obrat, pobyt na konečné a střídání řidiče. Dále doplnit výjezd z vozovny a zatažení.
- [ ] Výuková služba, mimořádnosti, poruchy a úkoly od dispečinku. Využít současný panel, DORIS a simulované ochrany.
- [ ] Kalibrace trakce, brzd a spotřeby vůči měření. Ověřit zvuk pohonu, obsluhy dveří a srozumitelnost hlášení po celé trase.
- [x] Vizuální kontrola kabiny, materiálů, odrazů a použitelnosti za tmy proběhla z pohledu řidiče, chodce i běžné kamery shora. [Průběh zkoušek](#kontrola-kabiny-a-předání) je uveden výše.

## P2 · Rozšíření po devítce

- [ ] Další linky a typy vozů s vlastní fyzikou a kabinami.
- [ ] Výluky, odklony, náhradní trasy a delší směny s více spoji.
- [ ] Mapování fyzických řadičů a specializovaných periferií.
