# Streets of Prague

A top-down driving sandbox set in today's Prague, in the spirit of the early GTA games.
Every street, building, tram line, parked car and hill comes from open data and is
rendered with wgpu. This branch builds the native and WebAssembly games from Rust.

**Play it at [play.streetsofprague.com](https://play.streetsofprague.com)**, in a recent
browser on a computer, a tablet or a phone.

![Red roofs, streets and a tram around St Nicholas Church in Malá Strana, seen straight down from above in the game](site/media/og.jpg)

## What's in it

- The whole city of Prague as it is today, with IPR Praha's 3D buildings, bridges,
  terrain and photographed landmarks.
- Traffic and pedestrians, with trams, buses and the metro running to the real
  timetables. You can ride the trams, the metro and the Petřín funicular,
  and walk through all 58 metro stations.
- Police who chase you when you misbehave, fire engines for burning cars, ambulances,
  taxis, dustcarts, and small jobs that pay.
- The sun follows Prague's real time of day. There are four seasons, changing weather
  (or the real weather in Prague, if you like), and lamp-lit nights.
- English and Czech, keyboard and mouse, touch controls and game controllers.

## Running it yourself

Install Rust 1.100.1 and Node.js 24. From the repository root, download the
Újezd map once and start the native game.

```sh
node scripts/download-map.mjs ujezd
cd rust
cargo run --locked --release -p sop-native
```

On Windows you can also run `./scripts/rust.ps1 run --locked --release -p sop-native`
from the repository root. See the [handbook](docs/handbook.md) for the browser
host, tests and offline map pipeline.

A few links in `docs/` and `plans/` point into `docs/evidence/`: test captures and
logs that are kept locally and aren't published.

## Contributing and licence

[CONTRIBUTING.md](CONTRIBUTING.md) says how to get started, test a change and send it.
The code is free software under the [GNU Affero General Public License v3.0](LICENSE):
if you run a changed version for others to play online, offer them its source too.
The map data, sounds and other material from outside keep their own licences, listed
below.

## Credits

The game credits the map's sources in the corner of the screen (**Credits** opens the
list, with the licences), and the build writes the full licence texts of the bundled
libraries to `dist/licenses.txt`.

- Façade plaster by Amal Kumar, CC0 via [Poly Haven](https://polyhaven.com/a/plastered_wall).
- Cobblestone paving by Charlotte Baglioni, CC0 via [Poly Haven](https://polyhaven.com/a/cobblestone_pavement).
- Street asphalt by Sergej Majboroda and Jenelle van Heerden, CC0 via [Poly Haven](https://polyhaven.com/a/asphalt_04). Seat fabric by Rob Tuytel, CC0 via [Poly Haven](https://polyhaven.com/a/fabric_pattern_05).
- Map data © [OpenStreetMap contributors](https://www.openstreetmap.org/copyright), ODbL.
- The countryside past the map's edge: OpenStreetMap data as vector tiles in
  [Protomaps](https://protomaps.com/)' basemap layout (ODbL), and ground heights from
  Mapzen's [terrain tiles](https://registry.opendata.aws/terrain-tiles/), kept as open
  data at AWS ([their sources](https://github.com/tilezen/joerd/blob/master/docs/attribution.md):
  SRTM, EU-DEM produced using Copernicus data and information funded by the European
  Union, and others).
- Borough numbers on street plates use simplified [RÚIAN district polygons from ČÚZK](https://ags.cuzk.gov.cz/arcgis/rest/services/RUIAN/MapServer/9).
- Tram and metro timetables: [PID / ROPID](https://pid.cz/o-systemu/opendata/), CC BY 4.0.
- 3D buildings, bridges and terrain: datový podklad ©
  [IPR Praha](https://geoportalpraha.cz/data-a-sluzby/clanky-a-projekty/3D-model), CC BY.
- Landmarks, and the roof and wall colours: photorealistic 3D model of Prague, datový
  podklad © [IPR Praha](https://geoportalpraha.cz/data-a-sluzby/clanky-a-projekty/3D-model/3D-mesh), CC BY.
- Carriageways and parking bays: Digitální technická mapa kraje, datový podklad ©
  [IPR Praha](https://geoportalpraha.cz/data-a-sluzby/28A24EB4-5EE8-436E-B0BB-357025258211), CC BY.
- Where the tram, railway and funicular tracks lie: the surveyed track axes of Digitální technická mapa kraje
  (transport infrastructure, DI), datový podklad © [IPR Praha](https://geoportalpraha.cz/), CC BY.
- Outdoor stairs: the stairway outlines and their surveyed edges in Digitální technická mapa kraje,
  datový podklad © [IPR Praha](https://geoportalpraha.cz/), CC BY.
- Paid-parking sections and occupancy: [TSK Praha](https://zps.tsk-praha.cz/).
- Detailed paid-parking strips: TSK data published by [IPR Praha](https://gs-pub.praha.eu/arcgis/rest/services/dop/placene_parkovani/MapServer/6), CC BY 4.0.
- Street lamps, manhole covers, storm drains and traffic-light poles: the surface marks
  of the archived utility map (DTMP_CUR_TMISZNAK_B), datový podklad ©
  [IPR Praha](https://geoportalpraha.cz/), CC BY.
- Lawns, meadows, flower beds, shrubs and hedges on city-managed land: vegetation
  elements (OPK_CUR_OPK_SMZ_VP_P and _B), datový podklad ©
  [IPR Praha](https://geoportalpraha.cz/), CC BY.
- Unmapped ground: orthophotos and the digital surface model ©
  [IPR Praha](https://geoportalpraha.cz/), CC BY 4.0; older surface model DMP 1G ©
  [ČÚZK](https://geoportal.cuzk.cz/), CC BY 4.0.
- Terrain beyond the city survey uses resampled [DMR 5G © ČÚZK](https://geoportal.cuzk.gov.cz/Default.aspx?lng=CZ&mapid=8&menu=302&metadataID=CZ-CUZK-DMR5G-V&mode=TextMeta&side=vyskopis), [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Tram sounds: [Freesound](https://freesound.org), nearly all CC0; the motor's whine is
  [tramvaj nova prujezd nabrezi MS](https://freesound.org/s/621068/) by ozvuk,
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- City sounds: [Freesound](https://freesound.org); the Old Town crowds are
  [Prague, Staro Mesto, City Center](https://freesound.org/s/212034/) (parts 1 and 2)
  by vonfleisch, [CC BY 3.0](https://creativecommons.org/licenses/by/3.0/), the traffic
  [Prague Atmo Traffic from 5th floor](https://freesound.org/s/94309/) by aUREa,
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/), the rest CC0.
- Crash sounds: [Freesound](https://freesound.org), most of them CC0; the heavy metal
  crash is [metal crash 4 heavy](https://freesound.org/s/121658/) by Halleck and the light
  bumps [Soft Impact Foley on Side of 1990 Volvo 240 Sedan](https://freesound.org/s/636498/)
  by j_soundeffects, both [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- Recorded car engine: three recordings of a
  [Hyundai Kona](https://freesound.org/s/845607/) by KVV_Audio,
  [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/).
- People close up in first person: the [Microsoft Rocketbox](https://github.com/microsoft/Microsoft-Rocketbox)
  avatars and animations, © 2020 Microsoft, MIT; repacked as GLB by
  [CodePawl](https://huggingface.co/datasets/codepawl/rocketbox-avatars-glb).
- Drawing: [three.js](https://threejs.org/) (MIT); map projections:
  [proj4js](https://proj4js.github.io/proj4js/) (MIT).
- Native audio: Chromium/Blink DynamicsCompressor and UpSampler/DownSampler
  (© 2011/2013 Google), and Chromium SincResampler (© 2012/2015 The Chromium Authors), under the
  [BSD terms and full notices](docs/rust-audio-notices.txt).
- Maps on the start screen and in the developer panel:
  [MapLibre GL JS](https://maplibre.org/) (BSD-3-Clause) with
  [OpenFreeMap](https://openfreemap.org/)'s vector tiles of OpenStreetMap
  ([OpenMapTiles](https://openmaptiles.org/) schema); address search by
  [Nominatim](https://nominatim.org/).

Every sound clip is listed with its recording, author and licence in
[`public/audio/SOURCES.md`](public/audio/SOURCES.md). The models, facade parts,
portraits and reflections, and how they were made, are in
[`assets/SOURCES.md`](assets/SOURCES.md).
