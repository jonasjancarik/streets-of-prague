# Checklist simulátoru 15T na lince 9

**Milník pro linku 9 zahrnuje službu od volby v hlavním menu po předání vozu na protější konečné.** Hráč si vybere směr, převezme stojící 15T, odveze cestující přes všech 38 zastavení a dostane výsledek jízdy.

Stav ve worktree `codex/tram-15t` k 30. 12. 2026. Zaškrtnuté body v oddílu P0 označují hotové části implementace. Úplné herní zkoušky mají samostatný seznam podmínek převzetí. [Návod](rust-tram-driving.md) uvádí ovládání a příkazy k ověření.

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

Bod 5 zůstává otevřený. Při zkouškách s provozem zůstala tramvaj stát za vozidly v těchto místech.

| Zkušební jízda | Obslouženo | Poslední průjezd a místo zastavení |
| --- | --- | --- |
| Spojovací → Sídliště Řepy, den | 14/38 | Projela Biskupcovou a obsloužila Hlavní nádraží. Zastavila 353 m před Jindřišskou. |
| Spojovací → Sídliště Řepy, noc a déšť | 1/38 | Zastavila 28 m za výchozí zastávkou směrem na Kněžskou luku. |
| Sídliště Řepy → Spojovací, den | 18/38 | Projela kolem vozovny Motol. Zastavila za taxíkem 221 m za Újezdem, 586 m před Národním divadlem. |

Při obou denních zkouškách hra během stání zaznamenala událost `wreck`. Při ověřování průjezdnosti zkontrolovat také kolize kolem stojící soupravy.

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
