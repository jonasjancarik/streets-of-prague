# Native manual tram driving

## Line 9 · Škoda 15T duty

### Interactive worktree launch

With a release build and the prepared native city already on disk, run
`node scripts/rust-tram-play.mjs` from the worktree root. The [launcher](../scripts/rust-tram-play.mjs)
finds a single `.codex-attachments/native-beta-<hash>` bank and prefers
the local `.night/sop-native` executable, then `rust/target/release/sop-native`
(with `.exe` on Windows). Use `node scripts/rust-tram-play.mjs BANK EXE`
to select a matching pair explicitly. Append `--dry-run` to check paths
without opening a window. The city requires the prepared bus, traffic
and tram model banks, the streamed Prague map and timetable shards.
The small Újezd download alone does not include them.

This starts the ordinary main menu with sound and a persistent profile
in `.night/tram-profile`. Keep that directory when clearing build files.
The launcher joins [game-lock](../scripts/game-lock.mjs) as a game until
the window closes. The [automated route test](#full-working-test) uses
the same city settings with a separate throwaway profile and controls.

### From the main menu

In the streamed native city with trams enabled, choose **Missions**.
Pick a direction, departure, season and weather. **Take the cab** opens
the first-person view on the departure platform 30 seconds before the
booked minute. Use **Back** or **Esc** to return to the first
page. In Czech the actions are **Mise**, **Převzít řízení** and **Zpět**.

| Working | First platform | Last platform | Calls | Journey |
| --- | --- | --- | --- | --- |
| To Spojovací | Sídliště Řepy C | Spojovací B | 0–37 | 55 min |
| To Sídliště Řepy | Spojovací A | Sídliště Řepy L | 38–75 | 56 min |

On wider posters the [duty slip](../rust/crates/sop-render/src/hud_poster_trip.rs)
shows eleven calls, including both stops at Nákladové nádraží Žižkov.
The numbers are their positions in the full 38-stop working. The times
come from the same clock table as the in-cab APEX. Changing direction
or departure refreshes the slip. On narrow screens the menu keeps the
departure controls and omits the print.

The departure choices are game start times. [The timing data](tram-15t-references.md#journey-times-on-the-service-terminal)
supply the intervals. The [dispatcher](../rust/crates/sop-core/src/trams/line9.rs)
checks the stop order, platform codes and service frequency, phases the
existing slots for line 9 and assigns one to a 15T before the city is
published. The driver takes that seat through the usual duty path. There
is no passenger fare, extra train or takeover. The separate five-stop
Tram mission does not run on this duty.

Start the first passenger exchange with **X**. Use the departure countdown,
the mirror on the platform side and the door lamps before pulling away.
Each working has 38 calls. At Nákladové nádraží Žižkov serve **D then B**
towards Spojovací, **A then C** towards Řepy. The two calls have distinct
positions in the log even though their names match.

Signs list all services throughout the day. People waiting for a tram
choose among lines with a scheduled car in the current fleet. When a
line stops running, its remaining queue disperses. Nobody inherits a
different line because its position on the sign changed.

On a menu working, [passenger destinations](../rust/crates/sop-native/src/native_tram_destinations.rs)
are assigned when people enter the tram. The game favours short journeys
but a passenger may ride to the terminus. These are simulated choices.
They do not estimate observed passenger volumes. A missed call carries
its alighters forward to the next exchange. At most seven alighters are
reserved in the city crowd at a time. The doors wait for further groups
until everyone due has reached the platform.

At the last stop let the whole saloon alight and prove the doors closed.
The car stays braked. Press **E** to hand the car back. The log measures
departures at the first 37 calls and arrival at the last. The simulation
counts a call as on time from 30 seconds early through 60 seconds late.
Misses, incidents and time above the limit are separate. A handover at
an earlier platform closes the run early. If you drive through the
unserved terminus, the card marks the overrun and shows the next safe
handover point. Its platform belongs to the opposite direction and
cannot replace the missed stop. Use the left and right arrows
to read the four pages of calls. From the summary, **Left** goes directly
to the operating totals. Distance and time cover the full period at
the controls, including standstill. The desk trip reset has no effect
on this record. The car counts actual boarding events, peak load and
passengers remaining at relief. The two energy bars compare imported
and returned kWh at the line on the same scale. Net draw is their
difference. These readings come from the simulated electrical model.

Choose **Enter** to walk away or **M**
to select another duty.

On a gamepad, RT and LT control power and braking. A applies emergency
braking, Y rings the bell, R3 operates the doors and X hands the tram
back. In the results, use the D-pad to page, A to walk away and Y to
open the next duty.

This standalone session protects the normal autosave, including after
continuing on foot. Return to the ordinary start menu to resume normal
saving. An active terminal working cannot yet be saved and resumed.

### Taking over in the street

Board a **stopped 15T on line 9** with **E** and press **J** before departure.
When you are close enough to an open door, the platform card advertises
relief on that car. Once aboard, you can also click **Start duty** on the
passenger card or use D-pad right. The offer expires at departure.
This puts you on the existing scheduled run. The same vehicle keeps its line,
direction and place in traffic. The driver change is free and legal. Switches
follow the scheduled route. **F** still starts the separate free-drive mode.

* Use **X** at a platform to serve passengers. Press **X** again for the
  three-second departure warning. The warning repeats if boarding is still
  in progress. During closure each portal checks for people independently.
  An obstruction reverses the affected door. Its indicator turns amber and the
  card gives the door number, counting from the front. Traction stays locked
  until all six doors are closed. After three distinct obstructions the
  affected door stays open. Check the threshold and press **X** or the
  red close button to give another warning and retry.
* Hold **W** for power, release to coast and hold **S** to brake. **Space**
  applies emergency braking and **Q** rings the bell.
* Stop with the front within nine metres of the target. The card shows
  signed distance, track speed and served or skipped stops. Pass the marker
  by more than nine metres without serving it and the stop counts as missed.
* To hand back the run, press **E** at a stop with the doors fully closed.
  If you inch forwards and stop within the same nine-metre window you can
  still hand over. Opening again does not count a second service.

The [controller](../rust/crates/sop-core/src/trams/t15.rs) uses estimated
force curves. A new menu working starts empty at 43.8 t. A street
relief assumes 56 passengers (48 t in total). Each
completed boarding or alighting changes the mass by 75 kg, between 43.8
and 58.8 t. Reopening at the same stop keeps the previous exchange. See
`load.aboard` and `load.mass_kg` in the controller snapshot. Tractive effort,
hill holding, adhesion and map supervision share that mass.
The controller blends electric and mechanical braking,
limits wheel force with weather wetness and adds a separate rail brake
under emergency demand. The native physics snapshots provide the rise
between the rear and front sections. Without both heights the track is
assumed level. The existing speed ceiling and gap protection still apply.
Inspect `trams.runtime.manual.t15` in diagnostics for the handle, force
components in newtons, grade as a ratio and adhesion limit flag. On duty,
`ema` reports limit, target and approach ceiling in m/s, distance to that
restriction in metres and the active intervention. Compare `handle` with
`effort` for the difference between lever demand and the commanded force ratio.
Acceleration there is the drive model output before obstacle correction.

The two green bars marked **SÍŤ** and **BAT** follow the simulated line
and battery voltages. At the collector, power includes climate, lighting,
charging and the drive. The electrical brake can return power to a
receptive line. Magnetic and disc brakes cannot. Use
`panel.electrical` for line current (negative on return), voltages, charge
fraction and the separate `drawn_kwh` and `returned_kwh` counters. These
are model estimates for the current duty. With the collector down,
the battery supplies low-voltage consumers. The amber undervoltage light
and an audible alert precede the automatic cut below 18 V.

**VÝHYBKA 0 and I.** Both caps work from the press and inhibit traction.
Hold 0 to keep line draw and regeneration off while retaining a voltage
reading. I requests a change of branch in free driving. A continuous
two-second press trips that contact. The red pilot goes dark, traction
stays inhibited while the cap is held and 0 remains usable. After the
five-second reset release and press I again. These durations are
[game estimates](tram-15t-references.md#control-functions). Each press
makes at most one selection. On a scheduled working the car follows
the booked branch. The map does not identify individual EOV pickups.

### 15T desk

See the [15T reference index](tram-15t-references.md) for individual cab views, control groups and handbook pages.

The [model](../rust/crates/sop-render/src/tram_service/cab.rs) uses the
2021 service-car photographs for the folds, finish and switch positions.
The display and the simulated responses draw on the 2012 DPP handbook.
Dimensions are estimates. In first person, look towards a wing and press
and release the same control. The bell moves with the handle. In the cab,
scroll up for up to 3× magnification around the direction of your gaze
and back down for the full windscreen. Scrolling further down from the
normal position pulls the eye up and back for an overview of both wings,
similar to the photographs taken over the seat. The switches and controller
still work. A second pullback moves just behind the upholstered headrest,
as in [the photograph over the chair](https://www.usporne.info/wp-content/uploads/2021/12/tramvaj-skoda-15t-ovladani7.jpg).
The third stop looks down past the right side of the seat, as in
[car 9326](tram-15t-references.md#view-from-the-door-of-car-9326).
At a standstill, click the black right armrest to fold it down or back up.
The yellow tab raises the seat, the red one lowers it. Look down at the
right edge of the cushion to see both. There are two 20 mm steps either
side of centre. This is a playable interpretation of the photograph.
Adjusting the seat moves the driving eye with the cushion. The wider
views stay put so you can watch the adjustment.
Lower the blind with the lower sunshade key under the mirror controls.
Scroll up to return to the seat. Each direction stops at the normal
driving position before starting the other movement. A new shift
starts seated. The seated sight line is fitted to the
[ČVUT measurements](tram-15t-references.md#view-over-the-nose).
Check the space just in front of the tram with camera 5.

* **Left wing.** At takeover the desk is energised and in drive. Change
  the supply only at rest. To simulate a cold start, first select ZAPNUTO
  and VYPNUTO, then BATERIE VYP. If the heating elements are hot, the fan
  finishes its cooldown before the battery disconnects. The game caps
  this delay at 30 s. Holding VYP for five seconds overrides it in game.
  Hold **BATERIE ZAP for five continuous seconds** while parked. Releasing
  early or sliding off the key cancels the hold. The central display runs
  a 60 s self-test, then shows the gauges. Select ZAPNUTO, then TRAKCE.
  A normal shift handover skips this sequence. The cab HUD shows the hold,
  cooldown and startup times in simulation seconds.
  The upper K key opens the cab door when stopped with the controller
  parked, the lower one closes it. Look right to use the amber button on
  the rear door pillar. A second press reverses the moving leaf. The red
  passenger close button or tipping the controller to the right closes
  the cab as well. If only the cab is open this does not release the
  holding brake on a slope. Traction stays blocked until the door seats. The footrest has five positions. Each of
  the three heating circuits has its own ten-minute timer in the game.
* **Door cluster** on the right, top row. Green opens all doors at a stop
  or cancels an active warning. Pressing red starts the warning. Keep it
  down, or keep the master controller tipped to the right, to prolong
  the warning beyond the three-second minimum. Let go to allow closure.
  On the lower row, green selects just the first passenger door and
  yellow releases doors on demand. A second release is on the left bend
  of the right grab. **Hold the side button for half a second** without
  sliding off. The button inside the grab announces the stop. In scheduled
  service, the platform queue matches the line and stop sign. People
  request their nearest entrance and board through open pairs. Walk-ups
  are selected from the platform side of the six portals. Both groups
  share the 200-person capacity. A repeated release at the same stop
  leaves the passenger count intact.
  The game distributes alighters across the sections because it does not
  track individual seats. With automatic mode enabled each released door
  waits for its own passengers, gives a warning and closes independently.
  The simulation uses three quiet seconds and three warning seconds.
  Press yellow during closure to reopen the remaining pairs. Released
  doors have a yellow border on the car diagram. An unused release
  flashes the red closing lamp and displays **UVOLNĚNÍ DVEŘÍ**. Red, a
  sideways tip or a request for power cancels that unused release.
  No passenger group is created twice at the same stop.
  Free driving keeps the original grouped door behaviour.
* **Master controller** on the left. Press the right end for the bell.
  The left end flashes the headlamps or cancels an active high beam.
  Drag the barrel forward (up the screen) for power and back for braking.
  Release to coast. The lever sits back in park. A small forward movement
  holds the intermediate position. This powers up to 5 km/h or maintains
  the speed on entry above 5 km/h, with coasting on descents. The LCD
  speed selector can also brake on a descent. A short pull back applies
  just enough brake to hold speed downhill. A full pull is the service
  brake. Pull past it to apply the two stages of track brakes.
  A flick to the right
  acknowledges an active vigilance warning, cancels the speed selection
  in motion, closes open doors at rest or releases the hold on a
  descending grade. Each gesture does one of these. Keyboard braking,
  loss of focus and changing vehicles drop the pointer command.
  The amber wheel symbol on the right wing lights
  when the simulated adhesion limit is reached. The right pedal also
  rings the bell. Press SKLUZ or the left pedal for a short sand pulse.
  A braking slide can start the sanders automatically. Yellow effort bars
  show intervention. The three pairs on the vehicle outline turn green
  while feeding and yellow on low supply. The six outlets share a simulated
  stock. Pulse length, capacity and wet-rail improvement are estimates.
* **Vigilance.** After two minutes moving without a change of controller
  command or a limiter key, an alert gives ten seconds to respond. The
  bell and indicators do not count. After automatic service braking, wait
  for a complete stop and press **S** to park before powering up.
* **Brakes.** The lower rail key I requests a short two-bogie pulse. The
  upper one II uses both pairs. The right red mushroom latches emergency
  braking. The left rescue switch rings the bell and uses mechanical and
  rail brakes independently of the electric brake. Once stationary, click
  the same cap again to simulate the twist release. After the left rescue
  switch also select ZAPNUTO, then TRAKCE. Its separate circuit
  needs battery power. Space stays momentary.
  C clears the display page and speed selection. Both latches survive C.
* **Mirrors.** Select L or P next to the directional pad to trim that side.
  Tap an arrow for a small correction or hold to run the motor. L is left
  and P is right. Sliding off the key or releasing it stops the repeats.
  The simulated motor takes 0.12 s per step with a 0.32 s delay before
  repeat. These are play timings estimated for fine adjustments.
  Each mirror follows the front car and keeps its horizontal and vertical
  adjustment when the driver looks away or switches camera programmes.
  The rear camera sits behind the curved glass at a virtual viewpoint
  derived from the driver's eye and the four corner rays. Raising the seat
  tilts the central ray towards the ground behind the tram. Rain beads on the two
  mirrors independently of the wiper. Use the mirror heater on the
  left wing to clear them gradually. Fresh drops continue to form in rain.
  Look out each side window to see the image on its arm. At a normal
  forward field of view two additional edge insets help with blind spots.
  Hold either inset with the mouse or a finger to look at the mounted
  mirror. Release to return to the previous view. Looking down or
  zooming into the controls clears these insets. A glance turns the
  head at the current seat height and leaves the mirror setting alone.
  A selected camera preview remains on the central LCD while the two
  insets stay live. The first frame after a head turn or channel change
  draws all three views into the two existing targets. This costs one
  extra camera pass on that frame and 480 bytes of separate projection
  data. Then the mirrors refresh together, alternating with the LCD.
  Holding an inset returns the relevant mirror to full target
  resolution. Its aim and the selected camera survive the turn.
* **Grab handle.** Click the upper lip near the left end of the right
  grab to press the duplicate announcement key inside the opening. It
  shares the stop and power logic of the speaker button on the panel.
* **CCTV.** Look up to see the two monitors above the windscreen. The
  initial view is AUTO4, with eight feeds split across two screens. The
  door-side views (1–3) and saloon views (6–8) follow the individual cars.
  Camera 4 shows the left flank. Camera 5 looks down just ahead of
  the nose. To check the blind area on both screens, select 5 on each
  with the L and P keys. The render targets are shared with the mirrors.
  The split updates one pair per frame, so all eight views refresh over four
  frames. Channels 6–8 look along the three aisles. Each figure belongs to
  one moving section. The handrails and yellow ticket validators across
  from each doorway stay with that same section through curves. Validators
  are scenery. The number in `trams.render.saloon_figures` follows
  `load.aboard`, including exchanges at the doors. Seating, coats and
  postures are representative. The game tracks a headcount on board and
  keeps pedestrian identities on the platform.
* **Camera keys.** At up to 5 km/h, key 7 cycles AUTO1 through AUTO4.
  AUTO1 and AUTO2 choose a pair based on speed and door state. AUTO3
  remembers separate choices when stopped, serving passengers, leaving
  at up to 2 km/h and running. Use 9 (L) or 0 (P) to advance the channel
  on the corresponding monitor. Outside AUTO3 this switches to manual.
  The LCD shows the programme on key 7 (Kvad for the eight-way split)
  and lights each active camera symbol on the vehicle outline. Switching
  off the overhead monitors also extinguishes those symbols.
  At rest, 8 (DISP) cycles cameras on the driving display. C, a departure
  command or another camera selection restores the instruments. The
  programme defaults, lens positions and fields of view are estimates.
* **Points.** The 0 and 1 keys on the right wing cut power briefly. In
  free driving they select through running or a different branch at the
  next switch. A duty follows the booked route. There is no simulation of
  the current through an overhead switch contact.
* **Speed.** Keys 1 through 6 below the LCD select 10, 15, 20, 30, 40 or
  50 km/h. Press the active key again to clear. Above 5 km/h keys 7 and 8
  step the selection up and down by 5 km/h within 5–55. The governor can
  brake above the selection and never requests power. Yellow marks the
  selection, blue the route limit and red the 60 km/h vehicle ceiling.
* **Electronic map (EMA).** On duty the blue badge means the cab has a
  position on the booked route. The blue tick is the lowest fixed limit
  under the entire 31.1 m tram. It moves to a higher limit when the tail
  has cleared the restriction. The yellow tick remains your own selection.
  The map can trim traction or brake before a lower limit. It never
  accelerates for you. The light edge on the badge during a brake command
  is a game cue. Free driving can branch off the line and has no map lock.
  See [the DPP article](tram-15t-references.md#electronic-map-and-the-main-display).
  The simulation uses the game's track coordinate and speed profile.
  It estimates a braking curve from grade, adhesion and available drives.
  It can request additional mechanical braking if the predicted entry
  speed under full electric braking still exceeds the limit by more than
  5 km/h. Neither the service log nor the map grants extra stopping power.
  The model excludes RFID readers, temporary restrictions and track lubrication.
* **Display.** The first top key inverts the LCD. The next two display
  and adjust the alert level and toggle the information page. Keys 7 and 8 above the
  glass cycle backlight level and toggle automatic brightness. The yellow
  status LED stays on independently of automatic brightness. The green LED
  below it flashes in response to a press on the LCD bezel. At rest,
  press F, select a row with the bezel arrows and press E on the bezel.
  The four rows open the sander inventory, a live camera, drive status
  and saloon heating / ventilation. The camera arrows wrap between feeds
  1 and 8 without changing the overhead programme. On the camera page,
  keys 7 and 8 raise and lower the brightness of both overhead monitors.
  Level zero blanks the monitors. The central preview stays on and the
  mirrors keep working. F returns to the highlighted row and E returns
  to the gauges. At rest the dot key cycles through daily kilometres,
  outside temperature, the alarm and the normal display. The upper
  counter measures whole kilometres since relief. The lower counter
  shows tenths, with the last digit in amber. E on the daily page
  zeros only this lower counter. Moving returns to the gauges.
* **Alarm.** The arrows change the proposed time by one minute. E
  accepts the setting. A small amber bell beside the clock stays lit
  until the alert. To cancel, return to that time and press E again. The alert sounds once when the vehicle clock reaches the
  selected minute. C silences it without cancelling a speed setting.
  It times out after eight seconds. Switching the station off clears it.
  The controls and timing are estimates. This is separate from vigilance.
* **Drive groups.** In TRAKCE the third F page is read-only. For a practice
  isolation, stop, select ZAPNUTO and open that page. Choose a motor pair
  A1 through D2 with the bezel arrows. Bottom key 5 disconnects or restores
  the pair. Three through seven isolated axles require HP1 confirmation with
  bottom key 8 after each change. Return to the gauges and select TRAKCE.
  Red axle marks remain visible while driving. The normal trip counters
  give way to a drive-status strip. The dot key still shows trip distance.
  The game caps speed at 40 km/h with 3–5 pairs out, 20 km/h with 6–7
  and prevents motion with all eight out. Disconnected pairs supply
  neither torque nor electric braking. Disc brakes cover the shortfall
  in an emergency or with at least three pairs out. This exercise condenses
  the real diagnosis and HP cabinet switch onto the F page.
* **APEX.** Tap the next stop or Menu for the following stops in this
  direction. Tap the destination for a larger sign. Tap the same field
  again to return. The number matches the exterior fleet number. Vyhlaš
  and both physical announcement keys show a visual cue and give a
  short confirmation tone. Route fields stay linked to the active duty.
* **Journey times.** On line 9 the duty card and APEX show the planned
  local minute at the current platform. The clock on the right shows
  actual game time. On the home page the time turns green for the last
  15 seconds and amber when overdue. Warnings take priority. Menu shows
  this and up to three further times in the same direction. Two platforms
  with the same name can have different times.

  The game schedules cars by frequency. On relief it takes the current
  clock plus remaining dwell, subtracts the inherited delay and rounds
  up to a minute. Subsequent offsets follow the [DPP stop posters](tram-15t-references.md#journey-times-on-the-service-terminal),
  with one simulated minute to turn round at either end. Later delays
  stay visible. A departure time is guidance only. A different stop
  sequence disables the times. In `trams.runtime.manual.duty.timing`,
  `departure_minute` is measured from midnight and `last_delta_s` is
  negative for an early departure. This samples the last pull-away after
  passenger service once the tram leaves the platform window.
* **Simulated radio.** Tap Dispečer, then Dopravní for traffic, Vlakový
  for the vehicle or Provozní for service regulation. The terminal shows
  a pending request, then the assigned channel, stop, clock and fleet number.
  The left Tíseň key immediately takes priority over an ordinary call and
  leaves the brakes alone. Ukončit ends the call and Zpět closes the menu.
  Allow 1.5 seconds for assignment and 45 seconds for automatic release in
  the simulation. No microphone, voice conversation or network is involved.
* **Passenger intercom.** Look below the service terminal to the left of
  the climate keys. A passenger may call for help after the third failed
  attempt to close a doorway in the same section. The number beside the
  black handset flashes from 1 to 3, counted from the front. The alert
  repeats after one minute. Click the handset to answer and click it
  again in its raised position to hang up. Waiting sections ring in
  numerical order. TEST lights all seven segments. This is separate
  from the radio and the white microphone beside it is a visual fitting.
* **Lower right rack.** Under the APEX the seven climate keys are power,
  mode, blower, vent direction, recirculation and two temperature keys.
  Automatic mode accepts ±4 °C. With the climate system off or air being
  recirculated, the inner edge of the glass can mist up. Fresh air and
  glass heat help clear it. The game estimates ambient temperature from
  season, time of day and weather. The saloon thermostat is separate.
  The emergency lamp selection arms the panel indicator. The guarded
  isolators and grounding controls are visual fittings.
* **Collector.** Use the two SBĚRAČ switches at rest. The game blocks
  power until the shoe reaches the wire again. Watch the line voltage
  column or change to the exterior view. RESET OIS briefly restarts
  the APEX without changing the route, traction or passenger count.
* **Sound.** The driver's switches, treadles, turn relay, warning pulses,
  intercom, sand, wiper motor and cab blower are generated in the native Trams mixer.
  The blower follows the simulated fan speed, including its run-down. The desk
  volume key controls electronic alerts. The passenger door signal and
  mechanical sounds remain on the main Trams fader. The swish follows the
  blade across the windscreen. These are designed effects, independent
  of the existing recorded fleet clips.
* **Lights.** The +/− pair left of the LCD changes indicator intensity
  separately from the backlight. TEST lights the lenses for two seconds.
  The adjacent keys control hazards and rear fog light. Select exterior
  lights below, high beams and turn signals on the right wing, and cab
  illumination on the left. The street lighting system renders the pools
  and markers when night lighting is active.
* **Visibility.** Use the two sunblind keys under the mirror pad to move
  the hem in four steps. Sunlight reaches the desk through the windscreen
  and side windows. The moving hem, header, window posts and red lip
  shade the controls, with street shadows sampled outside the car.
  The wiper selector has intermittent, off, slow
  and fast settings and a single sweep. Wash requests three strokes. The motor parks
  the blade after finishing the current cycle. The pane uses the crank angle
  and time since the last pass to clear droplets and let them accumulate
  again. Wash operates the pump. A single wipe leaves the pump off.

The [artwork](../assets/tram-15t/paint.mjs) and millimetre positions feed
the same generated control table used for geometry and pointer picking.
Rebuild the one-channel print and tables with
`node assets/tram-15t/bake.mjs`. Unassigned legends are scenery. The
line terminal, camera modes, brake pulses and message pages use game logic.
The game models electrical interlocks without a full electrical network.

Test with `node scripts/rust-worktree.mjs cargo test --release --locked -p sop-core --lib trams::t15`.

### Full working test

Use the same native binary and city bank as for the short pilot below.
The runner joins the diagnostic queue through `scripts/game-lock.mjs`,
opens a private profile and uses the real start menu. A prior autosave
is optional. It is checked byte for byte and is never loaded for driving.

```sh
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --menu-check=live --prior=FOOT_SAVE
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --menu-check=unavailable --prior=FOOT_SAVE
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --early --again --prior=FOOT_SAVE
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --miss
node scripts/rust-tram-duty.mjs BANK --line9=back EXE --desk --wet-night --hd --graphics=high --clean
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --again
node scripts/rust-tram-duty.mjs BANK --line9=back EXE
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --wet-night
```

For a series, use `--graphics=high --headless --decisions` with each
direction. Start at 08:05 by default, add `--afternoon` for 16:30 and
use `--wet-night` for the 22:30 departure in rain. Keep the executable
and city data fixed. The game lock is released after each service.

```sh
node scripts/rust-tram-series.mjs FIRST_RUN LAST_RUN
```

Pass the first and last directory names from `docs/evidence/tram-duty`.
The comparison includes every run in between. Keep short probes outside
that range. It fails on an unfinished or repeated record, a different
binary, driver scripts, bank name or timetable, an incident, overspeed
or a missed stop. A dispatch drill or any reports, tows or excused time
also fail the series. Older runs without explicit assistance counts or a
driver digest can be displayed but cannot certify a series.
It requires three clean workings each way, including day and night in
both directions. The table shows peak occupancy and terminal arrival
relative to schedule in seconds. If handover fails after service at the
terminus, the comparison keeps the recorded arrival from the last
`service` event. Older failures can lack this field. The last departure
shown in the cab belongs to the previous stop.

The driver records the time spent at or below 0.6 m/s under a traffic
restriction of at most 0.6 m/s or an explicit wait for traffic. The last
9 m before each stop, exchanges and timetable waits are excluded. Both
reports (`duty.json` and `incomplete.json`) include the executable
and timetable hashes, `pilot_sha256` for the control scripts, and
`traffic_holds` with the longest delay and the following stop.

When the cab offers help, select **DORIS → Traffic dispatch** and wait
for the radio connection. A stationary, occupied crash car must physically
overlap the next 16 m of the leading section's path on the same level.
The tram must have stopped with the doors secured, over 10 m short of
the next stop, without a recorded incident. The offer appears after 60 s.
Dispatch watches that same vehicle for another 45 s after connecting.
Movement cancels the tow. A short fade covers removal by the ordinary
scene and vehicle retirement code. The driver still checks the track and
signals and starts the tram.

The summary separates accepted calls, completed tows and seconds of
verified waiting. Times marked with an asterisk keep the actual timetable
deltas. The punctuality score discounts only the remaining delay, capped
at each departure by the lateness still outstanding. It never excuses an
early departure. For a separate cab drill add `--report-obstruction` to
a full working. This tries the first available call via the desk buttons.
It does not create an accident or change the no-progress deadline.
A drill can finish without ever getting an offer. Check `assistance`
in the result and the `report` and `dispatch` events in `pilot.jsonl`.

Both `--menu-check` runs use ordinary menu actions and the real clock
with `--mute` and a private test port. They omit `--scripted`. The live
check waits for the clock to advance in the cab, pauses, resumes and
hands the car back. The unavailable check requests a missing model cache
in the test directory, verifies the warning and retained departure,
then backs out to the original menu. The installed bank stays intact.
The longer drives use fixed simulation steps and pointer input.

The menu runs include the native street-life preset with buses, platform
queues, refuse collection and emergency vehicles. The city bank needs
`bus-service-v1.bin` and the matching timetable files. The runner looks
for the latter in the bank and falls back to `public/data/praha_now`.
It uses stop sign artwork when the bank includes `stop-bank-v2`.
Pass `--city` to a short pilot to use the same options.

For visual checks append `--hd --graphics=high`. The first switch sets
a 1920 × 1200 window. The second uses the game's own launch override
for this session. With no override, Auto may lower the internal image
size and the number of detailed people at the scripted 5 Hz cadence.
Each exchange in `pilot.jsonl` and the final `duty.json` includes the
street snapshot. Compare the active crowd and traffic, road and cycle
poses, parking registry, bus and tram rosters, ambulance rigs and
refuse rounds separately from the detailed figures drawn near the
camera. The rosters include vehicles outside the camera. The snapshot
also records actual frame and step counts, resident physics tiles,
suspended posts and standing-tree query cost.

The early check exercises pause, handover at the first platform and
another launch. Every fresh working checks for empty service counters
and an unmarked log. Runs that finish on the street take a few steps
on the platform and wait out the AI driver's relief dwell. They verify
that the sole original car has resumed automatic operation and the
closed record is unchanged. The separate `--miss` drill reopens the doors at the
first stop, passes the second without serving it and hands over at the
third. It requires two served calls and a single miss with no recorded
departure. Use `--desk` with either direction to exercise the 108
controls on a fresh 15T at the starting platform. The low-speed handle
check moves the car a short distance. Relief is on the same platform
and should record one served stop. `--clean` hides the in-cab overlay
for those photographs. Without `--line9`, the street test still waits
for a tram in traffic before taking the seat.

Full runs follow the entire working. The test driver reads the same
limits, tram sections and road actors on every approach. It uses normal
drive inputs and pointer actions. A
[lane survey](../scripts/rust-tram-clearance.mjs) samples the mapped
street lanes every metre. It allows cruising up to 46.4 km/h on clear
track when the timetable, physical braking distance and EMA permit.
The driver keeps the ordinary precaution for adjacent traffic at turns,
junctions and gaps in coverage. It only discounts a distant straight
parallel lane when the car is moving steadily on separate pavement.
At an overpass such as Slánská, the pilot checks the actual height of
the leading section against both the road surface and the car pose. It
allows for the cab length, a 14% slope ahead and a 45 cm margin. A
vehicle on a clearly separate deck is recorded as `otherDeck`. Missing
data, loose bodies and uncertain clearances retain the ordinary braking
checks. This filter has no effect on the live traffic or physics.
In run `1798559931992-12504`, the level 1 motorbike on Slánská
at 166.47 m and a car in the other lane could keep renewing the
two-lane reservation above the tram at 161.41 m. Elevated queues
already clear of the cab at its current position no longer renew this
advance reservation. Each vehicle still limits approach speed until
the full grade envelope clears at its own distance.
When two opposing streams cross a few metres apart, the driver remembers
both approaches and holds outside the near lane until both are clear
for 1.6 seconds. On the curved approach to Slánská, stopping behind a
taxi on the far side previously left the middle car across the turn
needed by the head of the same queue. A `box` observation records the
two positions and the last conflict on the game clock. A private
`pilot.jsonl` records stops, passenger loads, energy, nearby vehicles
and incidents. During a long hold, `queue` records identify the walkers
within each stopped tram's first clearance probe on its own route. They
include displaced vehicles within 5 m and flag any that tram is pushing.
The driver also scans physical cars after they leave the traffic list.
A `displaced` record keeps the first loose pose above 0.12 m/s for each
city slot and generation. It includes the earlier parking position when
known, the attitude of the chassis and occupancy. Add
`slanska-west,slanska-hill,slanska-platform,slanska-cab` to `--stills`
to inspect the slope from Řepy, from overhead and from the seat. The
[parking brake](rust-native-parking.md) stays applied to stationary parked
cars when they enter the active physics scene. Optional `spalena-in` and
`spalena-crossing` views cover the crossing between Národní třída and
Lazarská from the cab and from overhead in either direction.
From Spojovací, use `--stills=cab,spojovaci-exit,luka-in,luka-sign,strazni-in,strazni-sign,ohrada-in`
to inspect the ballast, the clearance around posts and the platform edge.
On the same working, `legii-east,legii-west,kavalirka-in,postovka-in,motol-in`
show the deck joints and paved crossings. The pilot saves a view only
when the tram reaches its location.
The driver never changes a traffic signal,
a vehicle or a pedestrian to resolve a queue.
On a completed test, `duty.json` contains the platform
log, the hash of the line bank and the save comparison. The full run
also records actual stop offsets, exchange duration, waiting and walk-up
passenger counts, weather, elapsed steps, streaming waits and a track survey.
The driver checks the number of assigned future alightings against the
controller's load and the saloon count. Logs retain up to 4 MiB at the
start (8 MiB with `--decisions`) plus the last 1 MiB in `run-tail.log`
if the opening file fills. The survey checks the bogie
pairs against the line polyline just before and after the service update.
It compares each body with the parked rental bikes at the same elevation.
Possible geometric overlaps appear as `check-bike` samples and are
separate from incidents reported by the game. It counts nearby road
and pedestrian heads separately. These heads do
not represent a tram signal. A persistent wait leaves a small
`readiness.json` with the last outstanding query. The night check
starts in rain at 22:30. Weather may change during the run. At stops the
driver checks the glass, wipers and timed heaters. Use `--stills=cab,stop-14,bridge,stop-37,finished` to limit
extra screenshots. Menu and handover pictures are recorded separately.

### Running the same city without a window

Use the native executable built from this worktree for both sides. The
line 9 runner acquires [game-lock](../scripts/game-lock.mjs) before it
starts the process. Do not wrap it in another lease.

```sh
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --graphics=high --headless --again
node scripts/rust-tram-duty.mjs BANK --line9=back EXE --graphics=high --headless
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --graphics=high --headless --wet-night
```

The optional `--prior=FOOT_SAVE` protects a copy of an existing autosave
through every test. Use `--decisions` for traffic probes. A still or a desk
inspection needs the windowed driver. The headless executable requires
`--stream --mute --scripted --test-port PORT`, supplied by this runner.
It retains a virtual viewport of the requested size for the camera, menu,
pointer coordinates, demand calculations and quality settings. It creates
no OS game window, swap chain or presentation thread. The wgpu adapter
and the real city resources are still required. Uploads and completion
callbacks participate in admitting the next physics step. The device
submits outstanding writes without drawing a game frame.

On Linux the winit event loop still needs a Wayland or X11 connection.
On a build host without a desktop, run the same Node command under
`xvfb-run -a` with a working Vulkan driver. For a container use
`--init` so that the X server can signal readiness to its parent.
A software adapter can exercise the simulation. Use a visible hardware
run for frame timings.

The driver sends normal menu and cab commands. It advances the game's
fixed clock on demand, without waiting for wall time. The ordinary
streaming, entity activation, physics, traffic, crowd, transit, passenger
and service owners advance the same way as they do with a display.
If a worker needs more time, the driver continues the outstanding step
and counts only completed credits. It never writes a position, clears a
queue or replaces an actor to get through a blockage.

On ordinary headless journeys the pilot can request `brief_tram_drive`
with a Step between stops. Status still refreshes the world. The reply
omits scenery inspection and avatar drawing data. It retains the full
crowd count, local walking poses and identities, road traffic, loose
vehicles, nearby trams, the sealed rigid bodies and the driver's probes.
Stops, menu interactions, failures, ground waits, recording and replay
use full observations.
An older server can always send a full reply.

Each service event includes cumulative `trackWalks` counts. Match moving
walkers by slot and generation at adjacent observations less than a
second apart. Within 1.65 m of the published line, follow steps within
30 degrees of the track axis. Record the longest displacement in metres
and emit `check-track-walk` once per walker at 2 m, up to 32 examples.
The count continues after the example limit. Inspect the map and elevation
at each suspect position. The service path can deviate from the static
rails, and another road can pass above or below it. The survey sends no
commands and has no effect on the score.

For a paired comparison under a single `scripts/game-lock.mjs` lease, use

```sh
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --graphics=high --compare --miss
```

This launches the displayed game first, then a fresh headless instance
with its own profile. The driver keeps up to 80 MiB of compressed reference
observations in memory. A simulation mismatch saves the divergent state
and its reference if cached. State digests continue past the cache limit.
Only the list of retired traffic source IDs is sorted for hashing. It
represents a Rust `HashSet`. Vehicle order and contacts remain significant.
For a match, `comparison.json` in the second directory includes both
elapsed driving times, their raw ratio and a second ratio subtracting the
cost of recording that reference cache. Queueing, startup and the walk
after handover are outside both driving times.

To run the same comparison with separate leases, run the following in
order. Replace
`RUN_ID` with the last directory name printed by the first command.

```sh
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --graphics=high --record --miss
node scripts/rust-tram-duty.mjs BANK --line9=out EXE --graphics=high --headless --replay=RUN_ID --miss
```

Both sides use the same initial time, starting-place draw, session seed,
city, quality preset and native publication gate. The gate includes
acknowledgement of live bus destination image work, since a pending
caption can postpone a bus constructor and its random draws.
Both ask for at most
12 steps per request so a 250 ms wall budget does not normally split
their publications. Every actual split and reason is retained. The
ordinary long tests use the game's full allowance of up to 120 ticks.
After boarding, the driver saves
the accepted actions and grouped state digests in `controls.jsonl`.
It verifies the independent driver's next decision before sending
the recorded action. Only input goes back to the game. Compare the
physical ticks, random draw order, world steps, poses, controls,
collisions, weather, passengers and duty at each logical request,
including the initial state in `initial.json.gz`. A handful of compressed
snapshots at increasing intervals support field comparisons without
recording the city every tick. Every accepted 1/60 s
step records the applied controls and random stream receipt, plus five
[read-only motion samples](../rust/crates/sop-native/src/native_replay_motion.rs)
for the world, road vehicles, pedestrians, trams and parking. Each
sample hashes the actual post-refresh values before JSON conversion.
The public group diff reports `firstDifferentStep` and `stepGroups`
even for a movement that cancels out before the next checkpoint. Use
a single build for both sides. The compact motion hashes are diagnostic
and their format can change between Rust versions.
These samples include intermediate replies to a long request even when
the other process split it differently. `first-difference.json` reports the first
difference even in presentation or streaming metadata. A simulation
difference stops replay. A disagreement over a command stops it before
the command can be sent and leaves `first-input-difference.json`.
Use `--witness=NUMBER` with either run to save compressed public observations
before and after a particular command. Use the zero-based command number
from the report. Matching public snapshots cannot certify hidden solver
or worker state.

The `driving` section of `duty.json` reports fixed steps, simulated
seconds, wall time and presented frames from boarding to relief. It
includes driver decisions, IPC, observers and any streaming waits during
the drive. Process startup through boarding is reported separately.
Time in the diagnostic queue, inspecting the debrief and the walk after
handover are excluded. Compare wall times over the same completed
interval. The ratio of game seconds to elapsed seconds is a separate
measure of how fast each configuration ran.
The `phases` subsection sums available native per-batch timings and
counts readiness waits. Tick, refresh and audio are separate intervals
inside `work_wall_ms`. The inner Status call follows the batch. Its
refresh and projection are included in `status_wall_ms`. Validation and
reply enrichment then run under the outer timer. The last
`outer_status_wall_ms` replaces its intermediate sample. Socket I/O,
JSON encoding and decoding, pilot work and other gaps still count toward
`driving_ms`. A run interrupted after boarding writes `incomplete.json`
with the failure and the accepted step count at the interruption.
This trace can explain a blockage but cannot count as a completed trip
or a successful replay.

### Headless timing reference

Before compact replies, the 08:05 day service from Řepy ran 108,049
consecutive 60 Hz steps in 898.197 s with zero presented frames.
The 1,800.817 s interval includes a blocked approach to Lazarská after
20 stops. It is an interrupted run. Local evidence is
`tram-duty/1798548598741-25060/incomplete.json` under `docs/evidence`.
The reverse service reached 14 stops in 93,637 steps before a queue at
Senovážné náměstí (`1798548904591-30820`). Both used High and ordinary
traffic on a Core Ultra 5 225F, GeForce RTX 5060 Ti 16 GB and 32 GB RAM.

| Direction | Real time multiple | ms/step | Tick | Refresh | Audio | Status | Outer | Wait | Remainder |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| To Spojovací | 2.005 | 8.313 | 4.006 | 1.133 | 0.003 | 0.080 | 1.499 | 0.087 | 1.505 |
| To Řepy | 1.999 | 8.336 | 4.352 | 1.199 | 0.003 | 0.070 | 1.289 | 0.067 | 1.357 |

All component costs are wall milliseconds per completed step, including
the cost of retries. The 10× target allows 1.667 ms for the entire step.

### Between-stop replies and memory pressure

A driving command still completes the normal 60 Hz callbacks. Only a
successful between-stop reply in an ordinary headless run may use the
smaller projection. The driver receives the active road traffic,
positions and levels of nearby people and sealed tram transforms. The native
reply retains the ridden vehicle and every tram within 200 m on both axes
from the driven middle section, in fleet order. The three lookout queries
use radii of 181, 110 and 85 m from this same point. Only occupied slots
in the contact arrays are sent. `actors_total` counts the complete fleet.
This filter runs after the simulation. The two departure tests compare
each retained row against the full service and check all other fields.
As of c983e9f30 walking poses are selected in a square extending 144 m
on each axis from the same middle section. This covers the 7 m survey at
each of the three section centres and the probes one metre beyond a
nearby tram (110 + 16.55 + 1.70 m). Both the active count and the order
of retained people are preserved. On 14 saved full traffic states the
same walking survey and stationary probes produced identical results
for all 42 sections and 37 stationary probes with 3,328 of 6,083 poses.
The simulation and its physics contacts still use the full population.
A failed validation restores full tram, crowd and physics reports. Recording,
paired checks, departure controls and exchanges use the regular responses.
The transit clock is read directly from the tram owner even during a
partial frame. Asking for the bus, ferry and funicular times no longer
serializes the fleet three more times.

Two early runs with the smaller crowd replies (before the clock and
physics changes) illustrate how much the section of line matters.

| From | Last call | Steps | Simulated s | Elapsed s | Multiple | Outer ms/step | Local run |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| Spojovací | Václavské náměstí | 93,457 | 1,557.617 | 735.178 | 2.119 | 0.813 | `1798553236153-15324` |
| Sídliště Řepy | Poštovka | 61,695 | 1,028.250 | 356.337 | 2.886 | 0.723 | `1798553332914-35296` |

Both runs presented zero frames. The first reached 16 calls but the
first door remained obstructed on call 16. The second stopped waiting
for CPU tile (35, 56) before Kotlářka. The OS reported 2.65 GiB available
and the memory policy had a pending smaller budget. A single headless
sample in each drive used about 2,100 MiB of dedicated GPU memory, with
1–2% peak engine usage at the time of sampling. Process working sets
reached 5,210 MiB and 4,586 MiB respectively by those observations.
Neither row measures a full trip or a controlled before/after comparison.

The paired Slánská check in `1798553487144-35316` and
`1798555427124-35316` matched all sampled motion and input hashes up to
and including step 9,160. Command 581 then reported 64 vs 74 streamed
tiles, a different navigation revision and different memory charges for
walking and police routing. This fails the comparison even though the
simulated poses still match. The clock used for OS memory samples is
wall time. A concurrent build can affect the two runs differently.

The repeat on `4f08e7731` ran after compilation, with no build in this
worktree during either drive. Both sides used the same executable,
High, seed, clock, protected save, inputs and street simulation. The
deliberate missed-stop drill ends early at Slánská. It does not satisfy
the 38-stop acceptance test.

| Matched drive | Run under `docs/evidence/tram-duty` | Frames | 60 Hz steps | Wall seconds | Simulated / wall |
| --- | --- | ---: | ---: | ---: | ---: |
| Rendered | `1798555699204-27100` | 974 | 9,664 | 94.058 | 1.712 |
| Headless replay | `1798556997478-27100` | 0 | 9,664 | 93.396 | 1.725 |

All 603 control and state checkpoints and 9,664 individual step samples
matched on the simulation fields. Cache accounting differed at 603
checkpoints and view state at two. Neither run altered the saved game.
The raw time ratio was 1.007. Subtracting the 3.551 s spent retaining
reference observations gives 0.969. Full replay therefore showed no
reliable speedup from dropping the window alone. The headless run still
executes both fixed steps and picture preparation used for readiness.

With ordinary reduced replies on that build, the trial from Řepy to a
blocked crossing before Krematorium Motol reached 4 stops. It took
139.305 wall seconds for 27,826 steps (3.329×). From Spojovací the trial
reached 10 stops including both calls at Nákladové nádraží Žižkov. It
took 337.525 seconds for 54,229 steps (2.678×). The outer status cost
fell to 0.301 and 0.380 ms/step respectively. The game tick alone took
3.146 and 3.904 ms/step. The two `incomplete.json` files are in
`1798555692640-20272` and `1798555695914-25224`.

For a closer look at reply cost, three High builds ran the same
`--line9=out --headless --miss` drill with `SOP_NATIVE_CPU_SPANS=1`.
All reopened at Řepy, deliberately passed Blatiny, served Slánská
and handed vehicle 81 back to the AI. These use live driver decisions
and a fresh city on each run. They cover comparable track and work,
with slightly different numbers of ticks. Use the paired run above
for equal inputs.

| Replies | Run | Steps | Simulated s | Wall s | Simulated / wall | Outer ms per timed reply | Tick ms per step | Refresh ms per step |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Full | `1798552619842-44256` | 9,946 | 165.767 | 80.344 | 2.063 | 19.684 | 4.110 | 1.084 |
| Reduced between stops | `1798557027132-19692` | 10,060 | 167.667 | 64.710 | 2.591 | 5.547 | 4.112 | 1.120 |
| Reduced with local tram poses | `1798562057768-11420` | 13,618 | 226.967 | 79.066 | 2.871 | 4.136 | 3.899 | 1.004 |

On the second run, 0.382 ms per step went to those replies and another
0.697 ms per step remained outside the named timings. The bounded log
tail covers just 51 ticks around handover. There the world step averaged
3.97 ms, including 1.92 ms in city traffic. The R2 prepare and solve
spans averaged 0.86 and 1.03 ms. Parking selection (0.26 ms) sits inside
R2 preparation. Adding nested spans double counts work. Even the tick
alone exceeds the 1.667 ms budget for 10× at 60 Hz.

The third trial used c2755c80c. It spent about 58 simulated seconds
waiting for a car before Slánská. The longer wait affects the overall
rate, so compare the 4.136 ms per reply directly. Outer status took
0.273 ms per step. Over the final 52 ticks the game world took 3.83 ms,
including 1.78 ms for city traffic. R2 preparation and solving accounted
for 0.85 and 1.05 ms, with 0.25 ms of parking selection within preparation.

### Line 9 road checks after the collision response change

The `c54c677cb` executable (SHA-256 prefix `DD0326815864`) used High
and the ordinary city roster. Both failed attempts kept their
`incomplete.json`, `pilot.jsonl` and game log. Neither reached handover.

| Start | Run | Served | Last served | Steps | Simulated s | Wall s | Simulated / wall |
| --- | --- | ---: | --- | ---: | ---: | ---: | ---: |
| Řepy C | `1798557075732-16500` | 15/38 | Anděl A | 99,031 | 1,650.517 | 532.834 | 3.098 |
| Spojovací A | `1798557078660-24484` | 10/38 | Olšanská A | 55,234 | 920.567 | 337.804 | 2.725 |

The first run carried 21 people after Anděl (28 on, 7 off).
Stops showed up to 1,200 active people, 38 active road agents, 4,689
parked vehicles and 321 trams. Two seated drivers cleared the rails
before Slánská. A slow turn across the track at Poštovka still caused
a long wait. Before Arbesovo náměstí the standing-tree preflight refused
a 7.863 m sweep for a stationary detached prop. The global primary
speed was 182.71 m/s. The last logged tram speed was 7.83 m/s.
The refusal identifies neither the fast vehicle nor its cause.

The return run passed Biskupcova and served consecutive calls 45 and
46 at Nákladové nádraží Žižkov (A and C). It stopped 123.99 m short
of Olšanské náměstí. The bus across the rails and an MPV initially
yielded to walkers at the split crossing, then to each other.
Both runs recorded zero overspeed and no incident notice up to the
failure. Neither had a missing required tile at a served stop.

On the same executable, the paired Slánská drill in
`1798558239369-27688` and `1798559763351-27688` again matched all 603
simulation checkpoints and 9,664 per-step samples. Residency differed
at all checkpoints and view at two. Displayed time was 93.233 s
(974 frames) and replay 92.177 s (0 frames). Their raw ratio was 1.011,
or 0.975 after removing the reference observation cost.

For a detached prop the initial contact estimate still uses its own
translation, twice its angular speed, the 2.5 × primary speed term and
0.25 m clearance. When there is no Original body, the primary term can
come from a car anywhere in the active set. If this alone would refuse
the step, the engine first builds **all** the original expanded boxes.
It follows overlaps from every detached prop back through every
reachable car, including chains through stationary cars. Only a
vehicle disconnected from that entire set can drop out of the speed
estimate. Every vehicle, prop and contact candidate remains present.
The recalculation uses the row scratch before sorting and is charged to
the same 65,536-unit work budget. Missing capacity, non-finite motion,
any remaining sweep above 5 m or a connected excessive impulse still
refuses the step. The regression uses the observed speed and two test
layouts. The original refusal did not retain the geometry needed to
prove that this particular vehicle was disconnected.

On the approach to Jindřišská in `1798713458754-18040`, a bin in
Vodičkova (row 24268, tile 57_61) had a linear speed of 211.63 m/s
and an angular speed of 47.12 rad/s. Applying the usual 2 m rotation
radius gave a sweep of 5.782 m. Before refusing the step, the engine
can use a tighter upper bound for a cuboid, the half diagonal plus
the distance of its centre from the body's centre of mass. With the
real bin model this passes the 5 m check at the recorded velocities.
The test retains both speed terms and rejects a faster translation
or a large offset. The initiating impulse is still unknown.

In run `1798692855450-21468` the 5 m guard rejected a detached
traffic sign falling at 282 m/s in Seifertova. The log identified the
object after it had already left the road. It did not capture the
initiating contact. A replay uses that sign from 63_63, the adjacent
road in 64_63 and a passing three-section tram. A fallen sign can be
thicker than the space below the tram. Sustained pressure could drive
its centre below the one-sided surface, even with continuous collision
detection. Two extra Rapier solver iterations apply to the component
in contact with a detached sign. The sign keeps its geometry, mass,
body identity and impact response. The global time step and the 5 m
limit stay unchanged. `actual_seifertova_sign_stays_on_the_road_after_detaching`
exercises both a new scene and repeated tram arrivals with
`SOP_PRAGUE_DATA` set to the service map.

A later Řepy departure on the same c54c677cb binary
(`1798558984377-10368`) reached Vodičkova B, 22/38 stops, with
41 boarding, 20 alighting, no reported incident and no overspeed. It served
Anděl, Arbesovo náměstí, Švandovo divadlo, Újezd, Národní divadlo and
Národní třída in sequence. The service's own
`trip.calls` measured these offsets against the scheduled **departure**.
The pilot sample after closing can precede physical departure.

| Call | Arrival (s) | Departure (s) |
| --- | ---: | ---: |
| Anděl A | +9 | +19 |
| Arbesovo náměstí A | +41 | +51 |
| Švandovo divadlo A | +26 | +36 |
| Újezd B | +17 | +27 |
| Národní divadlo A | +1 | +11 |
| Národní třída A | −30 | +44 |
| Lazarská B | +45 | +54 |
| Vodičkova B | +33 | +43 |

The run cleared Spálená and Lazarská. A single missing tile was
reported at Vodičkova. The clock kept advancing. The pilot stopped for a
refuse truck queued behind a hatch 94.91 m short of Václavské náměstí.
The 120,487 steps took 897.595 s for 2,008.117 s simulated (2.237×).
The four process samples spanned 3,981–5,803 MiB working set and
2,096–2,352 MiB dedicated GPU memory. CPU time rose from 150.92 s to
1,082.94 s over the 592 s sample interval.

The 253 bus regression uses the turn from the Poštovka crossing onto
Plzeňská. A three-second braking request followed by a restart exposed a
front corner caught on a roadside barrier. The driver looks through the
turn using the front overhang. For a sharp left onto a multi-lane one-way
road the driver looks ahead from the nose, even when starting from rest.
At Poštovka the rear reference could miss the 3.2 m corridor at the
beginning of the connector and leave the steering target behind the bus.
After the incoming lane ends, the inside edge of a turning bus can also
reach that corridor. The adjacent arc must still be closer, ahead and
aligned with the bus. The route advances from the rear reference.

The [253 tests](../rust/crates/sop-physics/src/engine/bus_service_tests.rs)
use the ordinary steering, tyres, road mesh and route. They measure
body clearance from two signs and a lamp through the turn and after
braking in the bend. The original captured restarts separately check
the gap to a waiting hatch.

A separate test starts a sedan on Plzeňská with only the first
navigation tile loaded. A physical driver's projection stops at
the end of the last known lane. Without an exit the car could try
to steer back to that point. The driver now brakes before the junction
and checks for a legal exit as neighbouring roads load. The test holds
the car for two seconds and then loads the rest of the junction. The
same car continues along Plzeňská. A reserved bus lane cannot release
the wait.

On most Legií, loading tile `53_61` before the two banks can make a
U-turn appear to be the only way off the bridge. In the Řepy run
`1798665766112-19420` two cars followed this connector at the eastern
end and the pilot stopped before Národní divadlo after 18 calls.
A driver on the incoming lane checks for a newly loaded continuation
before following a fallback reversal. The check covers both banks.
It preserves explicit itineraries, a turn already in progress and
the driver's position.

The separate 176 service test selects its actual line and Švandovo
divadlo call and loads the approach roads from the game bank.

Two ordinary runs on 365523683 used the same menu departure and High
setting with 60 Hz simulation and zero draws. Both triggered the physical
progress watchdog. The times below cover driving.

| From | Run | Served | Last call | Steps | Simulated s | Wall s | Rate |
| --- | --- | ---: | --- | ---: | ---: | ---: | ---: |
| Spojovací A | `1798559913766-34604` | 14/38 | Hlavní nádraží A | 83,611 | 1,393.517 | 580.096 | 2.402× |
| Řepy C | `1798559931992-12504` | 3/38 | Slánská A | 24,703 | 411.717 | 128.164 | 3.212× |

Both incomplete duty records showed zero missed calls, zero incidents
and zero overspeed seconds. The inbound train exchanged passengers at
both Nákladové nádraží Žižkov platforms (two boarded at A and one alighted at C), cleared
Olšanské náměstí and stopped 307 m short of Jindřišská. Three oncoming
cars queued opposite the train on Senovážné náměstí. Outbound the pilot
reserved a crossing under a bridge. With that captured traffic the
corrected lookout initially held, then allowed 3.27 m/s at the same
location while still marking three individual conflicts.

With executable c2755c80c the Slánská comparison
(`1798561170579-15696` and `1798563186274-15696`) matched all 660
simulation checkpoints, pilot commands and all 9,850 per-step samples.
Residency differed at 660 checkpoints and view at two. For 164.167 s
simulated, the display took 95.849 s (983 frames) and the headless
replay 90.684 s (zero frames). The raw ratio was 1.057 and the ratio
net of observation-cache time 1.016. Both used full responses. The traffic and
installed tile states here already differed from c54c677cb at index 31.
The first differing driver command between builds was at index 202.
Rendering parity was measured within each build.

Two fresh day runs on this executable with the bridge approach fix
(b073902c4) ended at separate road blockages. Both had zero skipped
calls, incidents, overspeed and rendered frames.

| Start | Local incomplete run | Served | Next stop | Steps | Simulated s | Wall s | Rate |
| --- | --- | ---: | --- | ---: | ---: | ---: | ---: |
| Řepy C | `1798562861293-26996` | 2/38 | Slánská | 16,696 | 278.267 | 89.273 | 3.117× |
| Spojovací A | `1798562888062-39816` | 3/38 | Strážní | 22,441 | 374.017 | 121.032 | 3.090× |

West of Slánská a seated driver stopped on the far side of the crossing
about 21 m from the tram nose. The previous 17 m search ended short of
the car. At Strážní the van turning right behind a stationary sedan
repeatedly lost sight of the obstruction. The slow-driver record shows
the van advancing from (1230.02, 3652.96) to (1226.23, 3644.40) in
156 s, still requesting 1.79 m/s in the last sample.

The next run from Řepy, `1798564405339-12976`, passed the Slánská
overpass, Motol, Anděl, Arbesovo náměstí and Újezd. The queue before
Národní divadlo moved again. With 19/38 served and 403.7 m left to
Národní třída the game stopped advancing for 15 wall seconds. At the
last readiness sample (clock 117303.267) the game reported
`world_preparing`, all 81 collision tiles ready, no required tile missing,
no pending job, no explicit R2 consumer hold and no memory pressure
flag. This does not identify which subsystem deferred the tick.
No skipped stops, incidents or overspeed were recorded. There were
23 boardings, 14 alightings and 9 passengers still aboard. The peaks
were 1,200 people, 38 active road vehicles, 4,689 parked cars and 321
trams. This was the same c2755c80c executable as the two shorter runs.

| Ordinary High run from Řepy | 60 Hz steps | Simulated s | Wall s | Rate | Tick ms/step | Refresh ms/step | Outer ms/reply | Total ms/step |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| `1798548598741-25060` | 108,049 | 1,800.817 | 898.197 | 2.005× | 4.006 | 1.133 | 20.491 | 8.313 |
| `1798564405339-12976` | 109,995 | 1,833.250 | 729.046 | 2.515× | 4.114 | 1.216 | 5.360 | 6.628 |

Both ran without drawing. At the latter rate 1,800 s takes about
716 s. The target is 180 s. These are similar-duration live runs
with different traffic histories and other work on the host. For the
second process two samples 372 seconds apart showed 608 CPU seconds
used, working sets of 3,010 and 5,731 MiB, and dedicated GPU allocations
of 2,100 and 2,352 MiB. Busy GPU engines peaked at 3% and 0% at those
two instants.

The shared driver changes in 201a30b1e were checked with real street
tiles and R2 tyre motion. The road obstacles in these two isolated tests
are fixed inputs. In Vodičkova the queued refuse lorry ended with 0.35 m
between the rear corner and a 2.50 m wide tram, with a minimum 0.31 m
between road collision circles. At Senovážné náměstí the sedan passed
all three stationary tram sections in 2,297 ticks with a minimum
separating gap of 0.844 m. The crossing test west of Slánská checks
both track polylines, the 1.7 m rail margin, and an extra 0.35 m of
paved braking room. These checks do not replace the live routes.

### Line 9 on the separate Mac checkout

The last Windows route on c983e9f30, `1798565655231-17052`, served
14/38 from Spojovací. Both Nákladové nádraží Žižkov platforms,
Olšanská and Hlavní nádraží were served, then a queue on Senovážné
náměstí held the tram 352.7 m short of Jindřišská. The independent
High comparison on that build, `1798565674779-40700` and
`1798566344416-40700`, matched all six groups at 9,850 fixed steps
for 660 commands. Over 164.167 simulated seconds the window drew 983
frames in 92.822 s and the headless process drew none in 92.768 s.
All 660 differences in residency and the two in view were outside
the driving observations. These timings include the full audit.

Subsequent line 9 tests use the Mac over SSH. Use an isolated target
and the native executable from `cargo build --release --locked --offline
-p sop-native --bin sop-native` through `scripts/rust-worktree.mjs`.
Keep the checkout at the recorded commit for the entire lease. From
that checkout use `node scripts/rust-tram-duty.mjs "$BANK" --line9=out
"$EXE" --headless --graphics=high --decisions` or switch to
`--line9=back`. The script takes the Mac game lock. Keep test
`SOP_NATIVE_PUBLIC/data/praha_now` and `SOP_NATIVE_TRAM_BANK` from
the same export and provide the matching `trams.glb` and
`car-drivers.glb` at the test public root. The other local
`lines.json` has 11,162 points and 12,193 edges in the rail graph.
The test bank expects 11,163 points and 12,181 edges.

Initial M5 results at c983e9f30, all High, 60 Hz and zero frames.
Wall time covers the driving interval. Only the intentional miss
drill ended in a handover.

| Local evidence | From | Steps | Simulated s | Wall s | Rate | Last observation |
| --- | --- | ---: | ---: | ---: | ---: | --- |
| `1798565869101-24583` | Řepy | 28,006 | 466.77 | 71.19 | 6.56× | 6/38, detached prop sweep at Motol |
| `1798565991460-24955` | Spojovací | 36,748 | 612.47 | 99.42 | 6.16× | 6/38, queue 91.75 m before Biskupcova |
| `1798566118018-25405` | Řepy | 9,712 | 161.87 | 27.92 | 5.80× | Intentional miss, 81 returned to service on Slánská |
| `1798566530254-26839` | Řepy | 49,684 | 828.07 | 114.55 | 7.23× | 8/38, 253 bus beside hatch on Plzeňská |
| `1798566550622-26935` | Spojovací | 45,652 | 760.87 | 120.82 | 6.30× | 6/38, stopped hatch 106.77 m before Biskupcova |
| `1798567077036-30630` | Řepy | 46,966 | 782.77 | 105.40 | 7.43× | 8/38, damaged bus next to parked cars before Poštovka |

These are separate traffic histories. The rates apply to those
intervals only. At Biskupcova the driver treated a stopped 3.90 × 1.75 m
hatch as a 4.70 × 1.90 m car. With a 1.25 m tram half-width the actual
horizontal clearance on the straight was about 23 cm. The driver
now requires two observations of a braked compact car, an upright
body, room for both bogies over the straight and a 20 cm reserve
before creeping at a target of 0.75 m/s. Moving traffic, uncertain
poses and bends retain the standard check. The collision shapes and
responses in the world are unchanged.

### Separate crossing and route tests on the M5

Use `pilot.jsonl` for what the driver saw, `blocked-N.json` for the
fleet and signal state after a standstill, and `incomplete.json` for
elapsed time on failed runs. All five intervals below used the normal
day service with High detail and zero rendered frames. None reached
handover. Elapsed time excludes startup.

| Local evidence | Start | Stops | Steps | Simulated s | Elapsed s | Rate | Last observation |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| `1798567860784-33545` | Spojovací | 35 | 202,180 | 3,369.67 | 806.46 | 4.18× | After Hlušičkova, two damaged cars in contact. One earlier incident near Kněžská luka |
| `1798569387334-37870` | Řepy | 18 | 100,114 | 1,668.57 | 331.55 | 5.03× | Queue at the far end of Most Legií, 136.65 m short of Národní divadlo |
| `1798570721974-42531` | Spojovací | 1 | 11,533 | 192.22 | 20.41 | 9.42× | A 195 bus waiting across a tram queue before Kněžská luka |
| `1798571144995-44146` | Řepy | 8 | 53,224 | 887.07 | 127.75 | 6.94× | A second 253 and a waiting estate at Poštovka |
| `1798571692390-46186` | Spojovací | 6 | 32,218 | 536.97 | 89.39 | 6.01× | Passed Kněžská luka, then a turning SUV between Ohrada and Biskupcova |

On the 35-stop run a 108,000-step interval between two timestamped
traffic decisions took 426.005 s for 1,800 s of simulation. That is
4.23×, well short of the 180 s target. A short wait on the outskirts
costs much less per step than moving through the centre.

The start at Spojovací selected the kerb on Českobrodská at 54 m
along the street. That put the bike at (2356.79, 3576.49) on the
other track. In the last run the same selection process found a
clear stretch at 41 m, with the bike at (2373.22, 3567.35). Both
the hatch and the bike kept their original constructor draw ranges
30,006–30,008 and 30,008–30,009. The check runs before spawning
the vehicles and leaves saved vehicle placement alone.

The Poštovka test with an external obstacle cleared the waiting
hatch. Registering its driver on the outgoing Plzeňská edge instead
reproduced the standstill. A rear-axle preview point still overlapped
a car beside the bus. The driver now checks the front axle and the
lateral gap before creeping forward. The same 253 cleared the held
car after 1,786 steps with 0.203 m minimum separation between oriented
body rectangles. This is a fixed-car regression test. The moving
queue still needs the full duty run.

### Turns and bridge approaches on line 9

At Motol the connector for bus 174 on Šafránecká turned back towards
the junction just before the exit. The two tangents met about six
metres beyond the end of the lane. The turn generator now checks the
intersection from both ends. On a shallow movement it can use a cubic
curve with short handles that keep every segment moving forward. On
offset turns it can use more of the approach or exit, leaving room
for the adjoining junction. Turning loops keep their own geometry.

Run `cargo run --release -p sop-core --example junction_audit -- MAP`
from `rust` with the directory containing the tiled map. This enumerates
neighbouring directed edges before vehicle, access and routing decisions.
On the Prague test map 14,595 tiles supplied 95,504 distinct lanes and
155,608 possible connections, excluding immediate returns. Both trim
settings had zero reversed end segments on forward chords.

At Spojovací the turn from Českobrodská into Učňovská went 0.73 m
backwards along the exit tangent. Extending just the exit moved the
problem to the other end. When one change cannot work or both ends
point backwards, balance the forward projections on the two tangents
and borrow space from both lanes. Keep at least 0.25 m between turns.
Check the new headings before accepting the join.

On that same map the number of connections without a forward chord
fell from 749 to 225 with regular trimming and from 656 to 223 with
main-road trimming. Across the two settings 535 distinct lane pairs
gained a forward chord and none lost one. Eleven improved regular
connections had a previous endpoint or midpoint within 20 m of
line 9. A forward chord alone does not establish that a given vehicle
has room to make the turn.

When a junction turns back past 90°, estimate its radius from the
arc length and heading change. Blend from the ordinary 4.5 m/s
limit at 90° to a nominal yaw rate of 0.75 rad/s at 112.5°.
The resulting limit stays within 2.4–4.5 m/s before the usual
driver variation. Hairpins keep their separate path and speed rules.
The rail check budgets the extra time in the bend, then allows
acceleration on exit.

On the 115° turn into Učňovská the quicker hatchback's target
fell from 5.38 to 3.28 m/s. Switching to tyre contact by position
keeps the comparison on the same piece of road as arrival times
change. Of 32 trials with the two small cars, eight takeover
positions and the dry and wet surfaces, seven wet trials stalled
before the change. All 32 cleared afterwards without damage.

Append `--offsets` to print one JSON line per unresolved connection and
trim setting. Entry and exit contain map coordinates and heading in
radians. The totals go to standard error. The audit keeps the complete
graph in memory so it can also compare opposing lanes across tile edges.

On Národní the two directions of a divided street cross near the split.
A driver entering from a two-way street now joins the outbound lane where
the two directions have separated. The opposing stop line stays in place.
On this map the check changed two connections at each trim setting, one
at each end of the divided section. The unresolved connections were
unchanged. At the theatre the two MPVs touched and stayed blocked in
all six dry replays. In 28 wet and dry replays with different handoff times the
minimum body gap was 1.69 m. At the other end 42 replays cleared the
oncoming vehicle with at least 0.39 m to spare.

At Opletalova a 3.75 m one-way street had a 6.91 m fitted carriageway
with the first sample 4.58 m to the left of the mapped lane. A taxi
turning right and a car coming straight across the tracks were both
aiming at an oncoming AE bus. The loader uses the original kerbs when
an older single-lane fit exceeds the survey width limit and starts more
than a lane to the left. Short links, parking, level changes and variable
sections retain their own paths. The two bus positions from the afternoon
duties were tested with a taxi, hatchback and sedan. All 30 wet and dry
approaches cleared the waiting bus within 22 s with at least 0.84 m
between the bodies.

The physical replay at Motol hands control to the rigid body at five
stations in dry and wet conditions. The Karmelitská minibus also tests
centre continuity through the entire turn. A separate folded street
keeps the early handoff check for an error inside a surveyed lane.

On the approaches to most Legií, a van merging from Janáčkovo nábřeží and an SUV leaving
for Masarykovo nábřeží test opposite ends of offset turns. For the
collection truck on Vítězná the usable width between kerbs matters
even on two-way streets. A sole legal exit is still available.

At the eastern bank the road collision surface ended about 36 cm below
the bridge deck at a rail. The clipped road and the deck now use the
same approach profile, including the adjoining traffic lane where the
deck is wide enough. A triangle test samples both rails and the quay
below. When the rigid body first takes over a moving road vehicle, its
vertical velocity follows the incoming road plane. Existing physical
states retain their own velocity. At Sladkovského náměstí the refuse
truck also has to restart uphill. The driver asks for more throttle
to overcome gravity. Braking, reversing and the force limit still use
the existing vehicle controls.

### Why a driver can still block a shared lane

A car released after a collision keeps its driver unless that driver
actually leaves. A stopped car across the tracks can try a checked
forward or reverse manoeuvre. On Vodičkova the lane itself follows
the track. For a minor impact there, after an eight-second standstill,
a seated driver on all four wheels can resume regular Traffic control.
The current R2 solve must show no contact. The road must align within
the driver's lane on the same deck. The controller receives the same
body, city ID, pose, damage and wheel readback. A refused transfer
preserves the original row, including its place in the loose-body list.

On Lazarská a minor impact left a westbound MPV between the two
lanes, facing a stationary eastbound tram. After twelve seconds the
driver may return to the right if the tram is still waiting at least
12 m back. This requires two opposing lanes on the same surveyed road,
no parking, a clear physics readback and room to rejoin before the
next junction. The driver steers back under normal traffic control.
The [physics test](../rust/crates/sop-physics/src/engine/traffic_rail_tests.rs)
measures clearance against all three sections of the stopped tram.

A sedan on Vodičkova was facing a stopped tram with one corner
only 4 cm from its side. A seated driver who has waited twelve
seconds may reverse up to six metres at 0.55 m/s to pull clear.
This needs a straight track, at most half a metre of lateral
movement, a paved path and room for the entire car. People, traffic,
poles and approaching trams can stop the manoeuvre at any step.
The test repeats the recorded position on dry and wet roads.

Before a sharp turn into a one-way street a collection driver estimates
how much space the truck needs between the kerbs. The tangents at each
end of the planned turn give the radius that fits the shorter approach.
The outside front corner and inside flank of the 9.6 m rigid truck must
fit with 15 cm to spare on each side. The estimate uses the surveyed
road width when available. It can change a choice only if the driver
has another usable street.

This covers a short turn into Palackého and a long street with a tight
entrance at Mikulandská. The test drives a sedan around the latter turn
and the truck straight ahead with the same draw. At V Jezerách the
second turn is compulsory and the truck cannot straighten between turns.
The driver checks both before entering the median. On Táboritská the
driver can continue along the divided road instead of turning back
across the tramway at Lipanská.

The following High runs used ordinary traffic and no drawn frames.
They all stopped early. The issue column describes the last obstacle
or error. The timing excludes startup.

| Local run | From | Calls | Steps | Simulated s | Wall s | Rate | Issue |
| --- | --- | ---: | ---: | ---: | ---: | ---: | --- |
| `1798573093286-50834` | Spojovací | 16 | 98,509 | 1,641.82 | 332.65 | 4.94× | Seated Mini 233 m before Vodičkova |
| `1798573725169-52618` | Řepy | 23 | 145,705 | 2,428.42 | 495.61 | 4.90× | Seated small van before Jindřišská. One reported collision near Újezd with the cab at rest |
| `1798574343251-54812` | Spojovací | 16 | 97,765 | 1,629.42 | 357.05 | 4.56× | SUV across the track on the approach to Vodičkova |
| `1798575337397-57939` | Řepy | 18 | 100,252 | 1,670.87 | 287.89 | 5.80× | The first transfer implementation used a player return reservation and failed before Národní divadlo |
| `1798576154491-60570` | Spojovací | 10 | 61,585 | 1,026.42 | 171.21 | 6.00× | Bus 175 behind an estate stopped at a signal post before Olšanské náměstí |
| `1798576356741-61181` | Řepy | 22 | 120,046 | 2,000.77 | 380.50 | 5.26× | The closed tram at Vodičkova still counted as dwelling when a van blocked its departure |
| `1798577029275-63169` | Spojovací | 10 | 53,431 | 890.52 | 149.17 | 5.97× | Bus yielded to a pedestrian beside the same junction. Still short of a metre at the cutoff |
| `1798577417837-64492` | Řepy | 22 | 121,360 | 2,022.67 | 379.43 | 5.33× | Clearance requested, two stopped drivers side by side at the Školská lane join |
| `1798578204835-67324` | Spojovací | 14 | 84,043 | 1,400.72 | 256.83 | 5.45× | Passed Olšanské náměstí. The 150 s test cutoff fired during a restart before Jindřišská |

In the second run, 108,000 steps from the first timestamped traffic
decision took 300.822 s, or 5.98×. A later overlapping interval of
the same length took 386.540 s. Traffic, direction and residency
vary between runs. Neither interval demonstrates a 10× speedup.

For the two later 22-call runs the earliest logged 108,000-step
windows took 346.052 s (step 9,361) and 323.036 s (step 1). They
cover different portions of the trip. None of the five new attempts
recorded a missed call, a cab incident or a speed violation at the
point of failure. AI trams can still nudge road traffic. In the last
run tram 301 displaced an oncoming sedan at Senovážné náměstí.

The driver had restarted at 1.02 m/s when that last check failed.
The monitor now allows up to three further seconds to complete
the metre only while advancing at 0.15 m/s or more. A stationary
tram still fails at 150 seconds. The 15-minute leg limit remains.
All steps count toward the actual delay. At a platform, clearance
requests can start after service, closing and door interlocks,
before the first movement. The terminus hold stays in force.

The short driving replies omit wheel pictures and paint for both
traffic and loose four-wheel bodies. They retain the full transform,
identity, braking, linear velocity, yaw rate and damage. Six full
snapshots showed 37–69 KiB of these two fields per reply. Actual elapsed time
also depends on city simulation and streaming.
Recording, replay and full failure snapshots keep both fields.

### Matched input check on macOS

At `246fb5824` the windowed run `1798570552527-41462` and headless
run `1798570637660-41462` each executed the same 631 commands and
9,820 steps through the deliberate Blatiny miss and Slánská handover.
All per-step simulation samples matched. The comparison reported
residency differences on all 631 records and view differences on two.
The earlier headless recording `1798568821810-36065` also matched the
new commands and simulation samples after the crowd query change.

The window drew 956 frames in 58.22 s of driving. The headless run
drew zero in 49.17 s. The ratio was 1.18× between modes, or 3.33×
against simulated time in headless mode. The earlier headless timing
was 46.66 s. Recording the detailed witnesses on this short route
does not demonstrate a speed gain from the crowd change.

### Checking a standing-tree contact refusal

A finished run keeps the most expensive sampled query in
`duty.json` under `track.route.treePeak`. Its body count, work and
position refer to the same observation. This samples the driver's
decisions and stops. A failed physics step can fall between samples.

For a native `sop_physics::standing` refusal, retain the log containing
the `query` field and the matching city bank. The following PowerShell
example replays the swept bounds against the original Source tiles.

```powershell
$env:SOP_PRAGUE_DATA = (Resolve-Path BANK/praha_now).Path
$env:SOP_TRAM_STANDING_QUERY = (Resolve-Path docs/evidence/tram-duty/RUN/run.log).Path
node scripts/rust-worktree.mjs cargo test --release --locked -p sop-physics --lib -- arbesovo --ignored --nocapture
```

Choose `run-tail.log` if it contains the refusal. The replay compares
the ordered result to testing every tree and shrub in those tiles.
On the Arbesovo náměstí recording it checks all 28,065 pivots in 32
tiles against 75 swept bodies. Scoping the wrapping grid to the actual
extents of each group reduced detailed candidates from 2,715 to 580
and work from 68,403 to 25,786 within the existing 65,536 limit.
Both scans found the same six contacts. The replay uses the original
standing population because the log omits earlier falls.

### Support on long runs

The next failure, after Olšanské náměstí, filled all 49 collision tiles
with 62 loose objects along the line. The native streaming pass can now
disable a settled, isolated fallen sign, street lamp or overhead line pole
in Rapier beyond 550 m. It stays in the same 160-object arena, at its actual
pose, with the original identity, damage and collider. A sign may borrow a
free slot up to its 128-entry roster limit. Reaching the 375 m return radius
or approaching with any remote actor requests the floor through the normal
support barrier before integration. Other props, awake bodies and groups
within 3 m of each other stay live. Ordinary sleeping bodies still need their
floor. No support or shape budget changes.

The duty receipt stores complete samples at the highest observed number of
collision tiles, suspended posts and physical props in `track.route.sourcePeak`,
`postPeak` and `propPeak`. The `stream_posts::` CPU tests cover all 62
isolated positions on separate tiles, a refused wake, an approaching actor
away from the camera and a real second contact after removing and restoring
the floor.

With `--decisions`, a service also keeps four recent samples of detached
street furniture from full replies, at least six simulation seconds apart.
A physics refusal or a lost connection saves them in `road-objects.json`
next to `incomplete.json`. These samples are for diagnosis only. A refusal
at the 5 m sweep bound logs the object type, source tile and row, body
handle, pose centre and velocity components at the failed step. Compare
the handle across samples to distinguish sustained falls from impacts.
No commands are replayed and the sweep bound stays in force.

### Line 9 track and clearance

The [route test](../rust/crates/sop-world/tests/tram_line9_ground/spojovaci.rs)
uses the native map and follows both directions at 25 cm intervals, including
the turn at Spojovací. It checks for a rail on each side, follows the finished
street surface under embedded rails and compares the heights under both bogies.
It reports the largest change in height and pitch in each direction. A change
of 6 cm or 0.5° in one step fails the test. A signpost closer than 1.8 m to
the centreline fails unless it is more than 3.5 m above or below the track.
These are game regression limits. A separate test runs the native projection
worker for embedded rails on every tile along the route, including the
turnouts at Motol depot. It also checks separately projected track beds on
older maps. Maps with `bed_gravel` draw the ballast in the road surface.
Use the full working to check moving traffic and passenger exchanges.

At Olšanská a give-way sign at the edge of tile `69_62` moved eight
metres across the tracks. The old search mistook empty results outside
its clipped road polygons for a free verge. A hatchback caught the
post on the paved crossing in `69_63` and held the 08:05 tram for 247 s.
The original post was already 2.23 m from the tram centre line, so
checking the tram's width alone could not catch the error.

When moving posts away from rails, require road, wall and ground
coverage at the destination. Also check up to two metres along the
kerb in the other direction. Keep the sign's original orientation.
The two-tile test checks the give-way plate and its physical post,
the old position on the road and clearance on the new side of the tracks.

Set `SOP_PRAGUE_DATA` to the native `praha_now` directory containing
`index.json`, `lines.json` and `tiles/`. The sign check requires assembled
parking data (`technicalLots`) on tiles with surveyed parking. A web map
without that layer cannot run the full clearance check.

```sh
node scripts/rust-worktree.mjs cargo test --release --locked -p sop-world --features landmark-assets --test tram_line9_ground -- --ignored --nocapture --test-threads=1
```

### U Bulhara underpass

The two tracks curve through the [underpass beneath Wilsonova](tram-15t-references.md#line-9-through-u-bulhara).
The 17 December native map stops drawing the rails at the mouths and
leaves part of the track towards Řepy outside the tunnel. Loading those
specific two incomplete tiles restores the surveyed rail strips and floor
boundary from the later Prague map in memory. Both recognised editions use
one fitted vertical profile under both tracks and on the approaches.
Ordinary terrain, the upper road and the elevated Wilsonova decks continue
to use their own levels. These are game map heights, with no claim to a
measured track gradient.

To repeat just the underpass check with another map, change `SOP_PRAGUE_DATA`
and add `line9_wilsonova_both_directions` after `--ignored` in the command above.

The check follows both directions with the real support tracker, checks four
rail heads across the tile boundary and pitches a section on a seven metre
wheelbase. It checks the collision mesh every metre and samples the rails
at 10 cm intervals across each portal. Include
`wilsonova-approach,wilsonova-in,wilsonova,wilsonova-out,wilsonova-depart,wilsonova-overhead` in the
`--stills` list of a full working to check the moving camera and the view
from above. These captures leave the tram on its route. The duty receipt
keeps the largest absolute bogie slope, its sign, the section index and the
corresponding front position in `track.sections`, keyed by stop index.

The 17 and 19 December maps passed all three ground spacing settings. The
largest floor discrepancy at the four portals was 2.8 mm over the sampled
points. The two longer runs, including the uphill street, peaked at 15.8 mm
of discrepancy and 7.98% longitudinal grade over a seven metre wheelbase.

To inspect boarding in a physical mirror, add `glance-stop-14-platform`
to the same list. This presses the right inset during the exchange at the
zero-based call 14 (Anděl towards Spojovací), then releases it. Add
`doors-stop-14` and `return-stop-14-platform` to keep the view before the
turn and the first frame back. The observation fits into the normal dwell.

### Ambrožova garden before Biskupcova

The same command loads tile `71_65` first as a visual page, then with the
public Ambrožova model and collision data. The embedded site manifest supplies
the planting plan on both pages. Waiting for the model used to insert nine
plants and move slot 24 about 86 m from its original root. The test snaps a
tree, refines the page and checks the exact identity, pivot and angle of the
fallen tree and the state of all its neighbours. Only standing roots can
change elevation. An incompatible placement still blocks publication.

### Reproducing the pilot

Run `node scripts/tram-line9-pilot.mjs BANK/praha_now/lines.json` to print
the six outbound stops from Anděl to Národní třída, right-side portal
positions in local metres, speed profile and branches in the shared graph.
Nodes with multiple outgoing edges are route choices in this data set.
They have not been surveyed as individual physical switches.
Append `out` or `back` to audit the full working, including the first
six portals on the loop behind the Řepy marker. `nearby_signal_sites`
lists junctions with at least one road or walk head within 16 m of the
centreline. Their phases govern road traffic and pedestrians. The bank
does not supply a separate tram signal plan. Branch counts depend on the
particular bank. On the route, `track` records distance, maximum speed
and elevation statistics from the three sealed collision bodies.
`check-rail` retains suspicious height changes for visual review.

For the native test, use `node scripts/rust-tram-duty.mjs BANK FOOT_SAVE [EXE]`.
BANK contains praha_now and both native caches. FOOT_SAVE is a hand save or autosave on foot
near the Újezd platform. The tested starting point is the autosave under
`docs/evidence/rust-tram-passenger-smoke/1796221694176-19416/profile/`.
Append `--next-stop` to drive on to Národní divadlo and hand the train back.
The runner
copies it to a new profile, takes the benchmark lease via game-lock.mjs,
walks to the platform and waits for a scheduled 15T. Screenshots, logs
and the isolated save go to docs/evidence/tram-duty.

To measure the same relief in a normal window, run

```
node scripts/rust-tram-duty.mjs BANK FOOT_SAVE EXE --live-pilot --graphics=high
```

The test puts a copy of the foot save on platform A at Anděl and waits
for a scheduled 15T. Keep the game focused. The driver uses the native
clock and ordinary controls, including door interlocks. The game holds
the last throttle and brake request for at most 750 ms between polls.
Changing cab, scene or focus cancels it. This mode needs a working audio
device. It leaves the original profile alone.

The driver logs boarding, progress and the five drive intervals to
`live.jsonl`. Its single cab picture is taken at the first platform.
`live.json` reports frame times per leg and overall from the native
`frames.json`. The intervals start after the doors close and end when the
tram stops. They include traffic holds. Door operation and waiting at
platforms are outside the timed intervals. Check elapsed time against
the number of completed world and physics steps as well as the frame
time percentiles. A frame that presents the same world twice can hide
a simulation stall.

A High window at 1280 × 800 on an RTX 5060 Ti completed the relief on
car 413 in run `1798677140217-29312` (build `9d984383c304`). The
driver served all six platforms and handed the car back at Národní
třída without a notice or overspeed. The first 15T arrived after over
16 minutes of real time. Waiting for the train and all platform stops
are excluded from the following figures.

| Next stop | Intervals | Median (ms) | p95 (ms) | p99 (ms) | Max (ms) | Longest pause in world updates (ms) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Arbesovo náměstí | 5,604 | 16.68 | 17.97 | 19.88 | 23.68 | 17.31 |
| Švandovo divadlo | 2,472 | 16.67 | 18.16 | 21.91 | 30.41 | 17.24 |
| Újezd | 2,317 | 16.70 | 17.88 | 18.58 | 25.48 | 14.33 |
| Národní divadlo | 9,903 | 16.68 | 17.74 | 18.44 | 32.51 | 82.76 |
| Národní třída | 5,022 | 16.64 | 18.17 | 21.53 | 33.32 | 83.82 |
| All five legs | 25,318 | 16.67 | 17.93 | 19.53 | 33.32 | 83.82 |

The five legs took 422.275 s of wall time at 59.956 FPS. World and
physics each advanced by 25,313 steps. No frame exceeded 50 ms, but
the last two legs showed brief pauses in world updates. The profiler
marked 351 ms of fixed-step waits, split between R1 source or bin data
(183 ms) and pending collision geometry (168 ms). It marked missing
required tiles in 1,141 frames. None of the 21 held frames had this
flag. The two longest physics pauses began at frames 85,577 and
88,128, about 220 m and 10 m before Národní třída respectively. A
third started at frame 81,983 near Národní divadlo (83 ms).

The first report exceeded the Node.js string limit after handover.
The measured counters above were recovered from the complete 850 MB
trace, the logged drive windows and the service counters. The test
now reads native trace arrays one row at a time.

For a normal passenger run, append `--route`. The driver uses the door
keys at all six stops, observes the speed profile and returns the same
vehicle at Národní třída. If early it keeps the doors open until the
departure warning. The test checks the six scheduled minutes, each
pull-away and any time spent over the limit. The trace also records police heat, takeovers
and road incidents. A new police report during the run fails the check
even if the search has ended by the last stop. The scripted driver projects
visible traffic and short turning movements onto the upcoming track.
It reads both the car and two-wheel pose lists. On an incident it also
records bodies transferred out of traffic near the three sections. It
allows for the gradient and controller travel on descents and waits for
the tail of a turning car to clear the rails. It eases off when catching
up with a braking rider on the right or watching a bicycle turn back
across the track. For side streets it looks up to 3.2 seconds ahead,
allowing for a slow car picking up speed and possible contact behind
the cab. If an overtaking car cuts in, service braking continues. The
emergency estimate credits up to 0.3 seconds of its forward movement
under hard braking while the car is pulling away. The pilot uses a small
release margin for an emergency stop against the same vehicle. The trace
identifies the cause with `brakeNow` on individual vehicles. An imminent
collision inside the estimated service
braking distance calls for the same space-bar brake available to the
player, logged as `emergency`. Check the lookahead
with `node --test scripts/rust-tram-lookout.test.mjs`. Physical drivers
approaching an opposing tram use its section heading, including when it
stands still, to steer away within the available road width. Cars also
check the next left turn for an approaching tram and wait for its tail
before crossing either track. The estimate uses the length of the
diagonal to the nose and allows for slowing into a tight turn. From a side street, a driver still
outside the rail envelope compares the time needed to cross with the
arrival and clearance of each moving tram section. The ordinary obstacle
checks still apply to stopped vehicles.

Before entering a transverse tram crossing, the
[road driver](../rust/crates/sop-native/src/native_traffic_rail_queue.rs)
also checks for room to leave it. The check follows the planned lane
and its junction connectors to the far track and reserves the length of
that vehicle plus 1.5 m. It looks for a stop line or a slow body on
that lane at the same height. A van can need to wait where a hatchback
fits. A car already across the first rail still uses the normal collision
checks. There is no new stop request partway across. The regression uses
the two rails and the queue on Olšanská in tile `67_62`. The lane angle,
waiting distances and braking curve are estimates for the game.

The test driver also leaves turning room on a tight bend when a car is
entering the tracks. This came from a left turn at Ohrada, where the car
was yielding to the tram and the tram had stopped inside its turning
path. This rule only adjusts the driver's requested brake.

The [entry order](../rust/crates/sop-core/src/traffic/rail_crossing/entry.rs)
only applies to drivers who are ready to move. A gap between rail
bands must fit the whole vehicle plus 1.5 m. A truck and a bike
can therefore see different places to wait. Both sides of the body
are checked on bends. In a tight gap the driver also checks for a
queue at the next entrance. A red light in the exit or a slow body
in the lane can still hold the driver regardless of priority.

When two approaches overlap on the same deck the road drivers
compare their planned paths from the previous simulation tick.
Drivers who can still brake yield to those too close to stop normally.
Otherwise the first ready driver goes first, with the vehicle ID
breaking ties. A driver blocked by a signal, tram or other road user
stops requesting priority. Vehicles already sharing one lane use
ordinary following distances. No part of this decision changes a
vehicle's position or disables a collision.

At a junction like Spojovací, ordinary drivers avoid a triangle
of three links under 12 m each when they have another legal exit.
At Opletalova the approach and the return carriageway look like a
normal turn at their endpoints. At the trimmed endpoints used for
steering, the same turn requires a hairpin on Senovážné náměstí.
Drivers use the trimmed angles to avoid that loop when possible.
Scheduled routes keep their turns.

At Václavské náměstí the driveable part of Vodičkova ends at the
platform. The return lane starts on the rails. When that lane is
the only way out, ordinary cars can leave the street but new through
traffic takes another available exit. The check uses the current
road graph and two rail samples along the return lane. It keeps
the sole route available and rechecks the exits as tiles load.

The same check applies to collection rounds. In run
`1798697165012-4980` a 9.6 m truck stopped at (−2898.98, 2427.67) in
the middle of a 177° turn across the platform at Václavské náměstí.
Waiting passengers were directly in front of it. A truck can no longer
start a round towards that return lane. On the way in, the last legal
exit into Palackého takes priority over a forced U-turn on the rails,
even though the entrance is narrow. On the way out, the truck can
still drive straight on along Vodičkova. Tests cover both directions
on the real map and check that the left turn clears in dry and wet
conditions without damage. The route test also checks an existing
round extended after the rail data loads, a sole way out and a busway.

At Jeseniova a northbound refuse truck met a southbound 133 bus
on the reserved alignment in run `1798665444250-5132`. Collection
rounds exclude dedicated busways when starting and extending a route.
The scheduled bus keeps its own path.

On short two-way streets with no fitted kerbs, an estimated centre
more than 3.5 m from the mapped
line can put a bus on an island. The road graph then uses the kerb
distances from both directions where available. The Olšanské náměstí
test checks the two recorded waiting positions and the next lane.

At Národní třída a walker was over 3.5 m from the start of a diagonal
crossing. A walker already in the road up to 4.5 m from that point can
retreat towards their own pavement if a car has stopped nearby. The
route must leave space for other walkers and clear the traffic and
fence checks. A pedestrian waiting on the pavement stays off the road.

On Spálená a stationary tram ahead of a crossing held a queue of
walkers in the exit lane of a turning refuse truck. They were too
far from the truck to react to its bumper. Walkers already in the
road can step back towards their own kerb when a tram has stopped
within 7 m on that crossing. They must have a clear path, with room
to join the queue on the way back. The truck waits until its lane
is clear.

At náměstí Kinských a driver waiting for an exit can still obstruct
a tram with the corner of the bumper. The queue checks both corners
and moves the stopping point up to 2 m back on a skew crossing.
This only affects an existing hold. Before a left turn across the
tracks the driver checks the next two seconds of oncoming traffic,
up to 18 m. A bend through a second set of points at Biskupcova
needs enough space for the whole car beyond the next rail entry.
Before entering the first track the driver also checks where a moving
tram will meet the road connector. The check uses all three sections
and follows the next 45 m of the tram route. The driver needs space
beyond the entire crossing and time for the rear to leave the path of
each approaching tram. A stopped tram occupies its current footprint.

A driver can still stop too far forward when the exit fills during
the approach. At Jungmannova a sedan waiting to turn onto Vodičkova
kept its front corner in the path of a stopped tram. After 2.5 seconds
of continuous yielding, an ordinary driver may back up at 0.55 m/s if
only the nose projects into the crossing. The tram must be facing the
obstruction. Each step checks the surface under the rear bumper and the
approach of other road users over the next second. A blocked rear exit
or a red signal prevents the manoeuvre. The original crossing hold
still controls forward travel. The regression starts with the sedan and
SUV at their recorded positions and adds a pedestrian approaching the
rear bumper. The sedan waited for the pedestrian before reversing.
It left 0.33 m between its front corner and the swept path in dry and wet
conditions, with no damage to either car.

Near Kotlářka a hatchback held the tram for 325.8 s while waiting
on a short piece of Plzeňská between two junctions. Its front corner
initially overlapped the tram by 0.55 m. The route stored this straight
stretch as a connector with a change of heading of only 0.024 rad.
A driver can now use the same short reverse there if the route stays
aligned with the body over the entire withdrawal, including the rear
bumper. The replay starts on that exact connector. The car backed
less than a metre and left 0.37 m of clearance on both wet and dry roads.

A hatchback on Makovského before Slánská had stopped across the
tracks with a second car 2 cm behind. A straight exit ran over the
far kerb. If straight travel and the existing manoeuvres are unavailable,
an occupied crash car can try a shallow forward curve. It needs paved
support through the turn and the braking overrun, with clearance
from all tracks. Only a stationary follower already braking behind the
rear bumper can overlap the launch margin. Its physical body remains
in the collision solve. In the two-car replay the hatchback stopped
2.21 m clear of the nearest track centre on both wet and dry asphalt
without further damage. The test starts before the queue reaches the
opposite side of the crossing.

Sometimes the narrow turn is the only exit. At the end of Štefánikova,
a collection truck has to turn left onto náměstí 14. října. The tram
tracks continue straight through a pedestrian zone. On sharp left turns
the truck now extends the steering preview by the distance from its
route reference to the front axle. Braking and priority still use the
same route. The regression checks the swept body against the six sign
posts on both kerbs. In the dry approach the closest clearance went
from 0.12 m to 1.56 m. The wet approach and both standing starts also
cleared the posts by at least 1.56 m.

At Spojovací a sedan approaching at an angle could stop with 1.5 m
to the cab but a bumper corner on the tram's path. The crossing check
uses the width of the moving tram through the bend. As the tram slows
to a stop the driver holds outside that width if a tram circle already
overlaps the driver's lane. The test on the mapped approach waits for
the obstruction to clear and verifies the sedan then crosses.

A different night run started with an estate car against the side of
a bus beyond the first crossing. Projecting the long bus on the car's
two axes made the reverse path look occupied. For a stopped driver in
a collision the straight reverse check also tests the other body's axes.
One axis must already separate the bodies within the contact tolerance
of 2.5 cm, and backing up must widen that gap by at least 0.5 m per
metre. Both the actual heading and the planned direction must open the
gap. The driver checks this on every step, alongside the full road,
pedestrian, tram and vehicle checks. In the repeated wet run the estate
reversed at about 0.7 m/s. The tram got moving again after about 21 s.

At náměstí Kinských, an SUV and a small van stopped after a side
impact. The SUV faced the van with a bus close behind it. If both exits
are blocked after 12 s, the other seated driver can use the same
clearance request to reverse up to half a vehicle length. The move
must open the first driver's forward exit and pass the same checks
for road, moving traffic, pedestrians and approaching trams. Only
one driver moves. After the reverse the first driver must check the
crossing again. The physics test starts with both damaged vehicles at
their recorded poses. In dry and wet conditions the nearest corner of
either vehicle ended 1.94 m from the nearest track centre.

For the left turn from Opletalova, the airport bus driver now looks
farther ahead by the lane offset on a wide two-way exit. The test
starts at the measured halt, repeats three more stops and limits the
queue to 1.8 m/s in the bend. The nearest point of the body stayed at
least 1.76 m from the outside sign post in both dry and wet conditions.

At the Senovážné turnout, the two directions of traffic briefly share
a surveyed centreline. A branching rail used to cancel the running
offset even though both parallel tracks continued. A car waiting there
now keeps its side within the available road width. It cannot start a
new lateral move over the turnout. A sedan restarting opposite a hatch
cleared it by 0.38 m in the paired physics test.

A long vehicle leaving a side street can reach the same pair of tracks
while its rear axle still follows the connector. As the bus straightens,
it starts following the right-hand track within the surveyed kerbs.
The clearance check projects both axes of the body and allows for the
front overhang during steering. The Senovážné test keeps all three
sections of the opposing 15T at their recorded poses. In four approaches
(dry and wet, with and without a queue stop), the bus cleared the tram
by at least 0.77 m and its right front corner stayed at least 0.32 m
inside the road. Starting instead at the later, blocked pose, the driver
stays put for ten seconds and leaves only once the gap opens.

At Arbesovo náměstí a taxi turned across an oncoming van. Physical drivers
now check the left-turn path against oncoming traffic before pointing
the nose into the other lane. The test starts both vehicles with their
recorded positions and velocities. They collided after 1.97 seconds
before this check. On dry and wet roads, the taxi now waits for the van
and both leave the crossing within ten seconds.

In run `1798681831191-28720`, the cab was stationary before Hlavní
nádraží. A refuse truck across Opletalova shifted as the opposing line 26
tram advanced. A bicycle and motorcycle moved towards the cab. The game
reported a wreck at simulation time 320936.87. The front section still
had exactly the same pose as at 320933.87. This counts as an incident.

The test driver now leaves space for the overhang of a displaced bus or
truck to swing across the track. Against the initial truck and bicycle
poses, the stationary limit on the actual line changes from 11660.63 m
to 11656.94 m. This measures the braking decision. The subsequent impact was not replayed.
Physical contacts and incident reporting remain enabled. Long stops also
record the drivers, the active clearance request and any automated tram
pushing those vehicles in the `queue` samples of `pilot.jsonl`. A missing
vehicle on release does not establish how the queue cleared.

An estate after a contact on Senovážné náměstí had its nose over
the kerb on the wrong side of a street with two tracks. It could not
go forwards. A seated driver in that position can reverse into the
running lane on the right. First check that the street has no turnout
or parking strip along the manoeuvre and the driver can rejoin the
road there. The tyre path and body corners must stay on the road.
Only the part already over the kerb can withdraw over the old footprint.

A car arriving from behind has to be able to stop before the manoeuvre
begins. The driver has priority over that strip until stopped in the
lane. The host checks for people, vehicles, poles and trams throughout.
The original estate retains its body, wheels, damage and identity.
The dry and wet tests measured a 1.09 m gap to the stationary tram
as the estate passed.

An eastbound AE bus had to turn left towards Opletalova. The two
tracks bend together before the turn. Projecting the tram along its
current heading misses the conflict. Road users now check up to 45 m
of the approaching tram's own route, including the case where the rear
axle is still on the previous connector. This preview influences only
the speed request. A stationary tram occupies its actual sections.

In the test the tram continues around the bend at 5 m/s or accelerates
out of Hlavní nádraží. Before the change the projected bodies overlapped
by 1.62 m in the dry, constant-speed case. With the new check the bus
waits for all three sections and completes the turn. The minimum
separation was 0.55 m dry and 0.57 m wet across the two approaches.

At the exit the bus can span both a connector shorter than two
metres and the following short lane. The old final tangent pointed
back towards the junction. Even with that fold removed, the driver
could aim too far behind the front axle. The controller checks the
actual exit while the rear overhang still spans it. The exit must
face the right way and be closer laterally. Only the route reference
advances.
The driver looks across the short link on approach and keeps a full
wheelbase of preview while straightening on a narrow two-way exit.

The separate test without an oncoming tram follows the bus past both
crossing posts and onto the next street segment. The 16 approaches
cover dry and wet roads, four speed limits and either zero or three
stops on the bend. The minimum clearance to the posts was 0.92 m.
The outer corners and side at both axles and at the centre stayed on
the road. At a crawl the front corner came within 25 mm of the kerb.

At Olšanské náměstí the rear of a bus after a collision blocked line 9.
Driving straight would take the front corner into the path of line 15.
After twelve seconds, if no straight exit is possible, a seated driver
may move forward a quarter of a vehicle length in a shallow bend. The
rear axle follows a curve on the road at up to 0.55 m/s. The driver
has to open the existing gap and finish outside every rail corridor.
The same checks for people, obstacles and other trams apply throughout.

The regression uses the first and last recorded poses, a walker in the
exit and the complete set of tram paths. On dry and wet roads, after
the walker cleared, the bus stopped at least 2.56 m from the centre of
line 9 and 2.43 m from the centre of line 15. It stayed in the junction
as a damaged vehicle.

On most Legií a stopped mini with a seated driver had all four tyres on
the correct bridge deck. Previously only a ground-level driver could
resume. A bridge restart now requires the car and waiting tram to have
the same direction, one mapped span under the full length of the car,
and matching support and road levels. The original owner, contact
checks, eight-second wait and stopped vehicle checks still apply.
Bridge drivers get no reverse manoeuvre, side step or ground hint.
The dry and wet tests start from the recorded pose on level 1 and
reject the wrong deck, mismatched road support and wrong heading.

At the other end of most Legií a van turning right from Janáčkovo
nábřeží kept steering back toward the junction after driving past it.
A car finishing a sharp turn can now project onto the adjacent exit
when that link is shorter than its body. The bend must be exhausted,
the exit closer and ahead, and the vehicle facing along it with its
body still overlapping the 3.2 m corridor. Only the route position
changes. Steering, speed and the actual body still come from the
normal controller and physics. The dry and wet tests include a van,
pickup and sedan, plus mirrored cases for wrong headings, excessive
distance and links longer than the vehicle.

At Senovážné náměstí a van had left its turn through the middle of
Opletalova and was trying to steer back to a point ten metres away.
The last link between junctions is 1.24 m long. The connector onto
Senovážné runs backwards by nearly five metres along both lane
headings. Ambient traffic and collection rounds now prefer a usable
exit to such a connector. Explicit routes and sole continuations stay
available. On a short central link with a large lateral offset, allow
space on the outgoing lane for the through movement. With both
adjoining tiles loaded, a van and a sedan continued down Opletalova
at 8.7 m/s without body damage on dry and wet roads.

Before Olšanská in `1798702197267-18064` the pickup reported by
the driver had a second car resting against its rear bumper. Reversing
would have pushed the hatchback into the queue. The original forward
check treated the overlap of their safety margins as a blocked exit.
A driver can now pull away from a single stationary braked follower
after a rear impact. Straight and gently curved exits use the same
longitudinal gap check. The bodies stay in the physics solve, and
any other obstruction still prevents starting.

In the Pitterova replay the two braked cars start at the positions
saved when the call became available. The pickup moves forward across
the tracks and stops with its body 2.33 m from the nearest track
centreline in dry and wet conditions. Neither car takes further damage.
The test uses the recorded road and fixed neighbour positions. It does
not recreate the original impact or guarantee an exit in moving traffic.

A driver approaching a left turn across the opposite tram track checks
the exit for a stopped, detached vehicle on the same level. While still
on the approach, ordinary drivers and riders without an assigned route
may take a clear right turn with a legal onward link. Each check follows
the actual rounded connector and the exit needed for the full body.
The raw arms meet in the centre of the crossing and can both appear
blocked even when the right turn is clear. If both exits are blocked,
the driver holds before the turn and checks again. Signals, pedestrians
and closer stops still apply. A cruising taxi can take the same free
turn as a private car. Buses, booked cabs and assigned routes keep
their destinations. In the Jindřišská replay a small van originally
turned towards a toppled refuse truck in Politických vězňů. From a
reconstructed approach the van waits for a pedestrian in Panská, then
takes that street with more than six metres to spare from the wreck
in both dry and wet conditions. The recording starts after the truck
overturned and does not establish how it got there. A second replay
puts a disabled taxi at the mouth of Politických vězňů. A cyclist and
a motorcyclist both wait for the pedestrian before turning right, with
at least 1.9 m clearance in both conditions. The third case follows
a free cab turning left towards a disabled taxi at the same junction
in run `1798696179283-14900`. It waits at the entrance while a person
crosses Panská, then takes the open right turn. This test reproduces
the choice available to the following driver. It does not establish
why the first taxi crashed.

At Panská two drivers can approach the junction along opposite tram
tracks and both turn left. In run `1798701477021-9656` a refuse truck
heading for Politických vězňů and a mini bound for Panská met nose
to nose. Both started inside the rail envelope, so neither qualified
as a new entry. A driver leaving a shared track to the left now
checks the same exit and joins the same queue as a crossing driver.
Once the front enters the turn, the driver continues to mark the
remaining path until the route reaches the outgoing lane. This cannot
override another stop or force either vehicle to accelerate.

The two-tile replay uses the real turn connectors with ten approach
spacings in dry and wet conditions. Releasing priority when the nose
entered the junction still led to contact in all seven initial dry
cases. With priority through the turn both drivers cleared in all
twenty runs, with more than three metres between their bodies.

The native traffic snapshot supplies the same admission check for
crossings, a left turn from a shared track and a bend that brings
the side of the car into the tram's path. The check follows the road
connector through the entire body length beyond the rails. It compares
the expected entry and clearance times with all three tram sections
and the next 45 m of the tram route. A stationary tram occupies its
current sections only. The junction queue keeps its existing order,
with vehicles already clearing the turn first, then the earliest
ready request and finally the stable vehicle identity.

Jungmannova tests a car turning onto Vodičkova across a tile seam.
The inside of the car enters the swept path even where the centre
stays outside. The taxi on Národní tests the opposite situation.
The tram rounds a curve from Spálená before its current heading would
intersect the taxi. Both drivers have to wait and finish their turns.
At Biskupcova the driver approaching on the bend waits 4.8 s for the
near tram and 10.7 s for one 22 m further back. With 30 m more room
the car passes without stopping. The minimum separation is 0.83 m.
A separate test starting closer to the first rail also permits the
intermediate approach.

At Národní divadlo the turn from Masarykovo nábřeží crosses about
19 m of points before reaching most Legií. The old queue check
required a nearly straight path for a crossing longer than 17 m.
In `1798712383976-20344` two sedans overturned at the blocked turn.
The replay keeps a vehicle at the far exit for 15 s, then opens it.
The refuse truck and both sedans wait before the rails and complete
the turn without damage at three physics handoff points on dry and
wet roads. It tests admission and departure, independent of the
cause of the original rollovers.

At Spojovací a bus from Českobrodská slowed for an estate turning
towards Učňovská, then accelerated when the estate's nose crossed
the first rail. They collided about 13 s after the start of the
night service, before departure. Keep a committed path in the
priority check until the bumper reaches its end, one body length
and a clearance margin beyond the last rail. A different driver,
deck, heading away from the turn or departure from the path releases
the claim. In a reconstruction using line 109 for the observed bus
movement, arrival order decides who goes first. The replay covers
the route controller alone and dry and wet handoffs to R2.

The live 22:30 start in rain confirms the difference. With
`73bf62a18e28` the two vehicles were both in post-impact motion
13.15 s into the service. With `cdc4216a794d` their initial paths
matched. The bus slowed below 0.3 m/s for about a second and
accelerated again once the estate had passed. Neither entered
post-impact motion during the observed encounter.

By Hlušičkova the 08:05 run stopped because the proposed lamp
cohort would exceed the 32-slot admission limit. The earlier recording
does not show how many lamps were still upright. New readiness reports
record retained bodies, their centres and detachment state.

Check the swept oriented box inside each vehicle's world-aligned
search rectangle. This excludes empty corners when a vehicle is
parked or moving at an angle. Keep two fixed steps of motion, the
angular allowance, two metres of preparation space and all physical
supporters. Apply the same geometry to standing posts and new offers.
Posts pinned by contact still renew their ownership even when the
vehicle has moved away. A genuine overflow still holds the simulation.

At the ends of the divided section of Národní the two surveyed
one-way centre lines run together. Two MPVs met head-on by the
theatre. Later, with the exit already separated in the test fixture,
the SUV waiting at the westbound light still overlapped the passing
15T by 8.5 cm. Measure the signed width of both approaches at equal
distances from the split. If less than 2.7 m separates the lanes,
extend the junction only as far as the first 3.2 m gap within 18 m
and one third of the lane. This applies to shallow through movements
on a single level. The incoming red signal holds drivers on the last
usable portion of the approach. New vehicles must fit and be able to
stop there as well.

Over 155,608 lane pairs, this changed four joins at the two ends of
the divided street for each of the 7 m and 11 m trim settings. The
number of forward connectors with a reversed entry or exit remained
zero. In the actual red signal replay, with dry and wet roads and four
physics handoffs, the closest approach to the passing tram was over
1 m. The MPV regression checks the last red step, release on green
and both exits without contact. The northern tile supplies the outer
wheels of the most distant starting position.

Run `1798727835131-24128` recorded a collision on Plzeňská under
the flyover at Bertramka. The sedan was waiting on a deck at 26.77 m,
over seven metres above the tram. Two of the recorded sedans rolled
off in a replay from rest with no tram present. A kerb estimate
from the outside of the ramp put the nominal lane 3.205 m from the
axis of a 7.5 m deck.

On a one-way bridge with several lanes and no fitted path, keep
any inward correction. When shifting outwards, use only the room
needed on the opposite side. The resulting offset at Bertramka
is 1.875 m. A narrower left verge on Ústecká still needs a 15 cm
correction.

On the service map, 180 directed links changed. A geometry check
compared six points on a 4.8 by 2.0 m rectangle at one-metre
intervals along the mapped axis. It skipped the first and last
three metres and required the axis to be on the matching deck.
The old lanes put at least one point off the deck in 1,101 of
14,379 samples across 24 links. All six points were on the deck
in every sample after the change. Junctions, collisions and steering
require separate driving tests.

For the traffic controller, each group of seven circles now carries
the frozen height of that tram section. The boarding lane uses the
middle section. Missing height data keeps the existing conservative
checks. The source snapshot stays planar.


The road replay above the tram covers dry and wet handoffs.
At the original rail height of 19.4 m the sedan must keep driving
on the deck without damage. Lifting the same tram to the lane height
must still stop the sedan.

The same run later spent 102.8 s behind a small van on Národní.
Its front bumper pivoted about a traction pole at the kerb. Removing
the pole from a test scene allowed the van through. With the pole
from the actual tile, eight of ten approaches stalled. Two others
had already passed through the post before the physics handoff.
The overwide survey put the end of the approach outside the road.
When a divided exit returns more than a lane to the left, begin the
merge earlier on the approach as well. Limit new arrivals to that
part of the approach where the full body still fits. The test checks
the actual pole and the whole body at each step, including the part
before the handoff. This prevents a strike. It does not release a van
already wedged against the post.

At Olšanské náměstí a bus stopped for a person waiting on the island.
On a multi-lane approach where the mapped road fits on both sides,
an extra lane in one kerb estimate can shift the path towards the
island. Keeping the mapped axis gave at least 1.21 m clearance across
seven handoffs on both dry and wet roads. Test the connector actually
driven as well as the lane leading into it.

At Na Jarově a refuse truck remained across the tracks as it tried
to turn left out of the median. On a two-way link the reverse lane
does not count as another way out. Look through the link if the
truck cannot straighten before it turns again. When neither option
fits, compare the extra width the truck needs. On the two approaches
to this junction that selects a straight movement from Hartigova and
a direct right from Na Jarově.

A police patrol also has a choice of route while cruising. In
`1798730753233-14200` a patrol turned back on shared tracks by
Václavské náměstí. The replay now takes Palackého when the rail
data is available. The patrol still uses police admission and the
separate handoff for a chase.

In `1798732386751-10412` a pickup trying to turn left from Jungmannova
stopped with its tail in the path of line 9. On this approach eight
of thirteen pickup handoffs and eleven of thirteen van handoffs
stalled. A sedan made the same turn in all thirteen cases.

For a freely chosen sharp turn, estimate the available radius from
the two lane tangents, allowing an extra lane of lateral movement
and the straight road between junctions. If that still falls short
of the vehicle's turning radius, apply the same random draw to the
legal alternatives that fit. Preserve assigned routes, sole exits
and turning loops. In the same 39 dry replays the pickup and van
turned right, the sedan turned left and all three cleared the rails
without damage.

At Spojovací the car in front can still have a rear corner across
the rails when a follower commits to the crossing. In
`1798735682449-24104` the estate on Českobrodská stopped for a sedan
behind it and the sedan braked for the estate. The reservation bent
towards Spojovací and looked like crossing traffic. Use the holder's
position from the start of the tick. If it is behind the leader's
rear bumper and its path follows the same lane here, let ordinary
following control the gap. This leaves crossing and oncoming
movements, signals, and actual obstacles in force. Both vehicles
cleared in 28 dry and wet replays with the same or different exits.

In `1798756196930-12068` the zone sign for Na Vápence stood in
the lane on Hartigova. A taxi stopped behind the fallen post, a
Mini stopped behind the taxi and an SUV turning left blocked the
tram. The road polygons used to place the sign ended at a tile
edge in mid-lane. A search that reaches that edge now looks up
to 8 m from the source on the signed side for the nearest verge
clear of buildings and tracks. Both the exact road polygons and
the traffic mask must leave the centre and 35 cm on each axis
clear. If no such site exists the worker skips the sign. Here
both signs keep their direction on the same corner.

The 70 tiles sampled around line 9 contain 1,806 sign records
apart from island markers. The survey flagged 44 possible edge
cases. The original worker placed 42, including 35 on the road
across a tile edge. The new worker kept 30 and recovered one
missing sign. Eleven of the twelve dropped signs were on the
road. The remaining one marked a crossing in tile 22,55. All
31 retained locations passed the clearance check on both the
beta and December 23 maps.

A review at eye height found the new post standing on the red
warning studs at the crossing. Reserve the lowered kerb and the
80 cm guidance strip when choosing a site. Of the 31 signs, 12
shared nine positions on crossing approaches. Both maps kept
all 31 clear of the approaches after this change.

A blocked exit needs a separate check even when the approach has
enough space for a vehicle length beyond the last rail. If the route
turns more than 45° within that distance plus 1.5 m, allow room for
the tail to line up with the outgoing lane. In 24 wet and dry
replays the SUV waited before the crossing in all 20 tight queues
and cleared it in all four with room beyond the turn. All resumed
after the Mini left. The smallest measured gap to a passing 15T
section across both tracks while waiting was 2.32 m.

At Ohrada the hatch in `1798740509606-20740` was braking for the
bicycle on Hartigova. The bicycle yielded to the hatch's reserved
exit. If a driver on the crossing has stopped for another vehicle's
body, let that vehicle leave. Keep the reservation for everyone else.
This uses the previous tick, so reversing the update order gives the
same result. The test replays the two recorded poses and a reconstructed
reservation on the actual junction, with and without a red light. The
gap to the bicycle's forward circle was 1.435 m.

At Újezd the centre of a one-way lane falls between two tracks.
When both kerbs are measured, and the pavement, parking, vehicle
overhang and local rail directions allow, follow the right track.
Keep making that move across a straight connector aligned with the
outgoing lane. The test replays both positions of the opposing tram
from `1798738459488-17140`. With four handover times on dry and wet
roads, the three cars cleared in 16 of 16 trials, up from 2 of 16.
The smallest gap to the tram was 0.50 m.

A through lane may be alongside the rails or on them, without a
new crossing request. Drivers entering from the side now also check
moving traffic on both sides of the rails. All observed body circles
count. The earliest conflict along the turn determines the stop
position, even if it is in the lane before the first track.

A fast car crossing the exit can leave before the turning driver
arrives. For each crossing circle, compare its clearance time plus
0.45 s with the earliest arrival of the approaching bumper at the
conflict or first rail, whichever comes first. The Olšanská case
allows a clearing car at 6 m/s but holds for its rear seven metres
farther back. The slow queue check still applies at 3 m/s or less.

At the Pitterova crossing on Olšanská a hatchback stopped against a
give-way sign in run `1798724749308-14388`. Moving the post clear
of the rails had put it four metres into a neighbouring tile, on
a paved crossing outside the road mask used to place the sign.
Only move a post to a point covered by the mask. Include the first
two metres back along the kerb in the search. The sign now stays
beside its original track, over 2.2 m from the centre.

The map test checks the actual post and both tiles. A separate
driving test measures the swept body against both post positions
with a 10 cm allowance. It reproduces an overlap at the original
position and checks at least 1.75 m of clearance at the new one
for seven handoffs on both dry and wet roads.

Once a vehicle commits, through drivers check their own curved
route against its path over their braking distance. They see the
same previous step as the other crossing approaches. On Plzeňská an
angled bumper reached the crossing with one corner first. A taxi
braking there must still warn the hatchback approaching from the
right while its bumper moves across the entry line. The warning
cannot release the taxi's brakes.

The reconstructions cover the merge from Jungmannova onto Vodičkova,
the left turn from Šeříková onto Vítězná and the crossing at Bertramka.
With the next graph tile loaded, 21, 14 and 30 dry arrival and handoff
combinations respectively cleared with minimum body separation of
1.14, 1.10 and 3.76 m. The permanent regressions run 12 of these and
nearby combinations in both dry and wet conditions, checking both
exits, vehicle damage and at least 25 cm of separation at every step.

In Jindřišská the turn back at Růžová was visible one lane too
late. On the way from Panská, Nekázanka splits the shared street
but only supplies incoming traffic. When an ordinary driver has a
choice, look along the next four consecutive shared lanes for a
forced turn back on the tracks. Recheck the exits of the loaded
graph at each choice. A new through route makes the street usable
again. A service route and a driver already on the last street can
still take the turn. On tile 58_63 the old rule selected that dead
end in 34 of 100 evenly spaced routing draws. The replay also tests
ordinary vehicle creation on both approaches.

The service test driver also checks the corners of a 15T section
against a slow or stopped road vehicle. It samples the chord between
the two bogies every ten centimetres of track and checks separating
axes for both bodies. The old 4.70 m estimate missed a 5.90 m pickup
at Ohrada. A length correction alone still released the brake while
the outside of the bend was occupied. The same check covers the tail
of a 12 m bus turning into Opletalova. The regressions include both
the recorded pose and a clear exit. This is a brake input from visible
traffic, independent of the game's damage and incident reports.

The driver can also overestimate a vehicle's length. At Olšanská
in run `1798702197267-18064` it stopped for 150 s beside a braked
9.60 m refuse truck, using the moving heavy vehicle estimate of
11.60 m. A driver already at walking pace can now use the truck's
actual body only after observing the same braked pose for two seconds.
Project the full tyre-to-roof box, check the track under both bogies
for the whole pass and require at least 25 cm of clearance. Keep the
ordinary stop for a rolling approach towards the track, a turning
truck, an uncertain transform or a second obstruction. Replaying the
recorded street snapshot allows at most 0.75 m/s past this nose.
This is a test driver correction. It changes no right of way in play.

At a crowded crossing a pedestrian can be stationary in the road
even after passing the signal. The headway controller approaches
zero speed as the queue closes. On a ground-level footway, a walker
waiting near their own kerb can step back beside the queue if road
traffic is stopped. Check the entire retreat for other people and
obstacles, then check every step. Only resume at the start of the
crossing after physically reaching the pavement. Signals and traffic
are checked again there.

The Spálená replay uses the recorded road mask and positions of the
cyclist and fourteen walkers. The route cursor and queue order are
inferred from the spacing. With the other walkers held still, the
pedestrian steps back at up to 1.25 m/s, stays clear of the queue and
waits at the kerb when the bike occupies the vacated space.

The mini in `1798714370879-5348` waited for a pedestrian about
5.3 m along the diagonal crossing at Národní třída. The crossing
node is behind the kerb. A walker already in the road can now look
back up to 6 m along the footway for that node. Beyond the usual
search area they must still be within 1.5 m of the crossing axis,
return along it and reach clear pavement within a 4.5 m walk.
The test uses the half-metre road mask, the mini and eight nearby
walkers, with the route cursor estimated by projection. It checks
both observed positions and keeps the opposing tram path occupied
for the first 1.5 s. The pedestrian waits, then walks to the kerb.

On Vodičkova a sedan stopped 13.37 m from the nose of a tram and
obstructed it for more than two minutes before resuming. The car
straddled the centre line but was only 1.74 m from its lane centre.
An opposing tram could prompt a return from more than two metres
away, while a car closer to its lane needed a tram behind it. The
new check also recognises a car projecting at least a quarter of its
width over the centre, subject to consistent projections on both
lanes of the same surveyed street. The driver still needs a free
body and room to steer. In the replay the sedan passes the waiting
tram with 2.13 m clearance dry and 2.12 m wet.

At Hlušičkova the last bend before Plzeňská starts inside the
incoming lane. Physical two-wheelers slow to a target of at most
4.5 m/s for a sharp bend and look through
the short link while steering. The wet and dry tests check the wheel
path against the rails in the map.

At Motol a motorcycle could hang on its chassis between the wheels
at the crossing. The rounded collider extended to 8 cm from the road.
The lowest rigid fittings in the detailed model sit 18.2 cm above
it. The collision shape now ends at 18 cm. The tyres still use both
suspension rays and the rear wheel supplies all drive force.

The departure warning uses the driven tram until the last moving
door closes. At Biskupcova the passenger exchange had ended while
two people were still standing in the rear beam. They can now step
clear during a reversal. The beam and traction interlock stay active.

Add `--decisions` to include slow or stopping road users in `run.log`.
Filter the JSON lines on `target == "sop_native::tram_lookout"` and compare
the simulation clock and vehicle ID with `pilot.jsonl`. Drivers within 30 m
of the player are sampled every 60 controller updates, those 30–56 m away
every 180 updates. The second band covers a queue beyond the front of a
long tram. Each record includes the vehicle kind, whether it is running
a bus service, the current connector turn, the incoming steering target, the chosen
blocker, speed requests before and after the traffic signal, the distance
to a queue stop on approach to rails (`rail_queue`) and any crossing brake.
This samples the live decision and cannot steer or move a car.

At rail crossings, nearby automated trams look for the path of a
moving staffed car up to 36 m ahead of its nose and through its rear
section. If they can still stop, they leave space before entering that
path. A car already crossing can finish. At a platform the claim ends
at the stopped car. Parallel tracks retain normal following rules.
This is a local traffic rule in the simulation. It does not model a
Prague signalling installation. The native test
`actual_line9_t15_clears_andels_triple_crossing_without_ghosting`
runs lines 9, 10 and 15 on their mapped track through Anděl at 60 Hz.

To combine the cab tests and the whole run, append `--pilot`. The runner sets the starting
coordinates of the isolated foot save to Anděl A, preserving clock and traffic
settings. It waits for the scheduled 15T, exercises all 108 controls using
pointer events, drives with throttle and brake inputs and serves each of
the six stops before handing the vehicle back. The trace in `pilot.jsonl`
includes battery contact times, energy readings, passenger transfers, vehicle mass, door operations,
station errors, departure times, vehicles beside
all three sections, track positions and waits of nearby trams and time
spent over the speed limit. Both runs fail if
a new road incident is reported or the overspeed counter increases.
The approach log in `arrivals.jsonl` records line 9 vehicles, boarding
opportunities, and the number of pedestrian steps yielding to a tram.
Walkers use the same path samples as the train's braking queries, including
the tight curve just beyond Anděl. Their crossing route remains active.
At Anděl two short footways meet over the tracks. Their local normals
point in opposite directions. Independent walkers in a stream on 2–3.5 m
footways keep to their right through the join when the measured space
allows. They pace a slower leader instead of cutting through the
oncoming stream. The [crossing test](../rust/crates/sop-core/tests/crowd.rs)
uses both arrival orders, three starting lane patterns and 20 walkers.
The signal, single-file and moving tram checks still apply.
If a stopped hatchback blocks the nearer side of a stopped tram, a walker
holding its first probe can [follow the car](../rust/crates/sop-core/src/crowd/trams.rs)
until a lateral step is clear. The Spálená test puts both walkers, both
trams and the hatchback back at the positions from a stalled run before
Lazarská. It checks every step at 30 and 60 Hz. A moving car, an approaching
tram or blocked ground prevents starting this manoeuvre.

The [person contact](../rust/crates/sop-core/src/trams/person.rs) keeps
a continuous side at the two joints. On the outside ends it uses a 1.60 m
flat with 0.45 m corners inside the 2.50 m envelope. In the 15T bank the
widest section between 0.30 and 2.10 m above rail, 4.88 m forward of the
leading physics origin, has a half-width of about 1.12 m on the body and 1.19 m on the compact model. A full semicircle
left only 0.70 m there. The Slánská regression places a fleeing walker at
the observed shoulder and checks the first outward push. These are game
collision dimensions shared by all three-part trams. The diagnostic waist
sample against a rectangular physics box can also flag free space outside
the rounded skin. It is separate from the game's incident counter.

When a pedestrian steps aside near a tram, check the candidate step
against that same continuous outline. The seven obstacle circles per
section leave small gaps at the joints. At Václavské náměstí three people
tried to walk into those gaps and contact resolution cancelled each step.
The regression replays the two pairs of trams, including both bends, with
nine walking directions per person. All 27 walks clear the first probe
without touching either car. A person already touching the side can
move away, and a tram on a separate deck does not block the step.

Ambient walkers use the tram centreline even between services. Road
traffic checks 1.65 m to either side. A walker keeps another 0.25 m
clear for shoulder width and bends where the service route differs
slightly from the mapped line. Both queries check the deck and use
the adjacent rail geometry at tile cuts. The Biskupcova and Ohrada
tests cover a walker right on the margin and one whose closest rail
segment was just across the tile boundary.

A kerb on the track bed sends a walker to nearby pavement. Short walk
edges sometimes end at the last rail. Check both approaches and the
other pavement before accepting a new walker.

A crossing needs both a transverse route and an actual step across
the track. Before entering, look for a gap in traffic and a clear
route past the last rail. Check fixed barriers every 40 cm until
there is room to land. When two walkers approach from opposite sides,
check the space to the right of the person waiting on the far side,
including the gap in traffic on that diagonal.

Keep the chosen direction across opposite map tangents. A pause or a
change of edge on the crossing cannot turn the rails into a waiting
area. Pass a neighbour diagonally where possible. If a queue closes
the way or two people meet head on, each person can take up to 60 cm
of side steps over the whole crossing, preferring their right. Check
the gap to other people even on the last step. Someone in front of a
moving tram less than 2.5 seconds away can jog clear. Traffic lights,
obstacles, closing doors, collisions and the tram's brake checks still
apply.

The Spojovací regression uses the paths and lights at Učňovská. A
separate test covers the short Chmelnice crossing and the Ohrada fork.
In four dense one-minute trials on the first kilometre, 26 of 1,588
walkers used to travel at least 2 m along the rails and 84 started
inside the band. With the new checks both counts were zero and 576
crossings spanned more than 5 m. Four people waited longer than a
second in the band, up to 3.47 s. The same test with one walker in
seven kept 88 crossings and no such waits.

With the wider strip to Ohrada included, all 5,248 walks stayed below
2 m of consecutive travel along the track. A separate set of 15,420
starting positions tested both directions and different offsets. None
started within 1.90 m of the track. The trials use the actual crowd and
signal simulation with no road or tram traffic. A moving-tram test
checks both the pace and the jogging animation.

At Anděl some mapped links lie entirely in the junction. If every
ordinary starting position is on the rails, look for a mapped footway
on the same level within 32 m. Use its nearest clear point off the
road and keep that path for the first step. A streamed choice can wait
for ground data without drawing a new person or choosing a street
added during the wait. This fallback applies to initial placement
and relocation. It never advances a walking person across traffic
or changes where a rider lands after a collision.

A separate line 9 survey sampled 14,089 positions on walking routes
within 12.5 m of the line, at roughly 3 m intervals. Twelve combinations
of direction, side and lane gave 169,068 proposed starts. The original
initial population accepted 1,222 points in the track band that routine
offscreen maintenance already rejected. With the fallback, none started
in the band. In 12 seconds of individual walking with traffic lights
and no vehicles, 240 of those 1,222 entered the band. None walked 2 m
along it or waited a full second on the rails. The installed-map test
`andel_scatter_starts_off_the_track_even_when_the_entire_link_is_on_it`
compares the two population paths on three links at that junction.

The native crowd reads a cached view of the current streamed tiles
during a step. Forward the rail query there as well as during spawn.
A test of the underlying tile alone missed this distinction. In the
08:05 game from Spojovací a walker on Hartigova stayed within 32 cm
of the rail axis over a two-metre sample. At both ends the city saw
the rail while the crowd view returned none. Reproduce this with
`SOP_ACTUAL_PRAHA` set to the Prague data directory and run
`cargo test --release -p sop-native --bin sop-native -- streaming::crowd_grid:: --include-ignored`
from `rust`. The two views must agree on both the tangent and the side,
and both samples must remain clear one level higher.

The next full Windows run from Spojovací (08:05, build `51ea75bcd456`,
driver `f42c1f6e0b2c`, lines `7a03cd482`) served all 38 stops. It
had no incidents, missed stops, overspeed or dispatch calls. The four
traffic holds totalled 57.6 s. The longest lasted 41.2 s before
Jindřišská. Arrival in Řepy was 36 s late. The tram carried up to 24
people, with 62 boardings. The driver handed back the original car
and returned to the street.

The track check flagged five of 572 walkers in the clearance band,
all beyond Žižkov. Two walked along the lower track in the U Bulhara
underpass. Both the quick cell test and the exact tangent query now
include the rails on the requested deck. A road above an underpass
and the path under most Legií stay open.

The other three moved along the sides of trams on lines 9, 2 and 10
at Hlavní nádraží, Národní třída and Krematorium Motol. A tram can
reach the second track after a walker has started across the first.
If a stride would hit its side, a collision removes the transverse
motion and leaves the person sliding along the car. Walkers now
check each stride. They turn back if there is space behind them
and resume once clear. In 15 variations with stationary and moving
cars the contact solver corrected 104–360 strides per trial before
the change and none after it. All walkers crossed after the tram left.

The survey stores adjacent rail segments only on tiles that have
rails of their own. At a tile edge, check the available adjoining
pages on the same level too. This matters when a kerb, or even a
corner of a bridge footway, extends into the clearance band. Among
23,760 candidate placements at five edges, the number within 1.65 m
of a neighbouring rail fell from 1,276 to zero. The two line 9
sites had no such placements in either test. The changes came at
Kolbenova, Černokostelecká and a bridge footway.

The follow-up run from Sídliště Řepy at 22:30 in rain
(`1798756728826-17860`) completed all 38 stops six seconds early.
It recorded no traffic holds, incidents, overspeed or assistance.
Of 648 walkers in the projected track band only one triggered
review. The walker followed the upper street at U Bulhara, over
6 m above the lower line. Check height as well as plan position
when reviewing a flagged walk.

This is a scripted, muted correctness run with live traffic. The `--route`
and `--pilot` runs start duty with J. The cab test clicks the duty offer
using the current passenger card's on-screen rectangle. Use `--desk`
to position the isolated foot save at Újezd for a shorter test of all 108
controls and handover, or combine
`--desk --pilot` to perform the same test at Anděl. Add `--hd` for 1920 × 1200
captures and `--clean` to omit the HUD from the PNGs only.
To compare the seat, shade and desk in morning light, `--desk --summer-light`
sets the isolated profile to 07:00 on day 172 with clear skies.
Use `--stills=cab,over-seat,beside-seat` to retain selected frame names.
On the Anděl walk, add `relief-wait` to this list to keep one frame if
a train stops outside a scheduled dwell for at least 45 seconds near the
platform. The live approach log also records which tram or vehicle it is
waiting for. Capturing that frame adds no input steps or camera move.
All other shots still go through the renderer and reuse a single
`checkpoint.png` and its JSON in the new run directory. Below 3 GiB
free, the runner automatically limits stored frames to a short list
unless an explicit selection was given. The logs are always retained.

For a separate lighting and wiper check, `--desk --wet-night` sets rain and 20:35 in the
isolated foot save before launching the game. It still has to find a live
15T on the schedule. `--route --wet-night` uses that same weather for all
six stops. The pilot turns on windscreen and mirror heat, dipped headlights
and continuous wiping, then parks the blade before handover. The regular
`--route` test keeps the original weather and time.

## Free driving

Ordinary **E** boards the genuine scheduled tram. **F** takes that same Source
`TramId` off its timetable, releases its actual driver through the shared Crowd,
leaves PID and reports the Source theft crime. **W/S/Space** accelerate, brake
and brake hard; **A/D** select the next real switch, **X** operates doors at an
actual stop, **Q** rings the bell and **E** leaves, including a rolling exit.
Physical remains the sole handling mode.

The open track uses all 37 actual routes: 11,163 distinct nodes and 12,181
directed edges. Scheduled replacement and detached logical actors remain
Graph-backed; 442 is the prepared scheduled maximum, not a detached-ID cap.
Source control runs once before the existing `Service.update` placement phase.
Rapier retains the same three collision parts and sole Source motion authority.
The original front street section supplies driver Eye; no invented cab offset
is accepted. Taking over suppresses its seated donor while the player drives.

Passengers use the same people, full IDs, navigation, FigureKit and retirement
witnesses. The local profile retains eight ordinary/mission/ejection places
and adds eight lifetime-tagged tram places for the driver and up to seven
Source alighters. Mounted admission remains seven. This is not global city
population or circulation completion. Later waves may wait as unconsumed
commands; stale targets are cancelled, existing people keep updating, and
no actor is evicted or rerolled. Once an actual birth has chosen missing
support, `TramDoors` retains the consumed Source prefix, linear Population and
navigation hold. Resume skips Traffic, earlier actors and clocks, then runs
the remaining tram/Crowd/contact/tail phases once. Pause/GPU recovery preserves
these CPU owners; semantic reset cancels them.

Source saves retain the existing Foot geography/heat/ticket format, including
while driving a tram. They do not persist a tram association or introduce a
fake road vehicle. The normal scene restore recreates service and foot state.

Focused CPU evidence exercises the actual line 9/T15, all five authored driver
anchors, 900 throttle ticks, a selected complete three-part Rapier step and
rolling exit on a 1 MiB stack. A separate shared-Crowd check retains eight
ordinary people plus the driver/seven alighters and verifies held choices,
model readiness, credits and retirement. Actual Praha Home configuration is
checked in both physics modes. Device appearance, live switches, fare/crime
interaction, Source saves and broad memory/performance remain acceptance gates;
the existing failed receipts are unchanged.

Root owns the ordinary device observer:

```powershell
node scripts/rust-tram-passenger-smoke.mjs --drive --rapier-r2 --all-services `
  --binary=<combined-frozen-executable> --near-traffic-cache=<actual-bank> `
  --tram-model-cache=<actual-tram-services-v2.bin>
```

It reuses the real Újezd walk/line 9 T15 boarding/ticket/pause flow, then observes
F, the shared driver and X wave, cab Eye/top, bell and 20 m of manual drive,
Source save, rolling E, menu reload and a fresh process. R2's complete required
terrain/static union must be ready; the observer does not waive support or
collision limits. Native haptic output and global circulation/density remain
separate required work.

Late Source car/tram contacts retain their existing Contacts cursor when the
actual car footprint is temporarily absent. The witness stores at most two full
body keys, canonical poses/dimensions and the sealed owner/sequence; it pins no
World or GPU resource. Only the exact current readiness region becomes mandatory
residency. It does not reserve a Source cook worker or advance a movement clock.

This also works for a zero-rider batch: loading support is not an ejection and
requires no invented rider token. Resume revalidates the same body, clears only
its support hold, then delivers the original contact once. Rider-choice support
can coexist with this body support under the same prefix; cancellation clears
both. GPU recreation preserves CPU state, while a semantic reset discards it.

The focused CPU replay uses the R31 SUV83:g2/tram401 pose and canonical SUV
geometry on analytic NativeKnown support. It checks the missing tile 51_62 footprint,
three unchanged retries, no RNG/birth/lease/clock replay, one contact and duplicate
rejection. Real terrain and ordinary-control acceptance remain with the existing
line 9 observer. The failed R31 receipt 1796328263417-21808 remains failed.

R32 finite-contact admission also follows retained finite bodies. The captured
Sedan 39:g1 remained finite outside the player's primary square, while its real
Moto 7:g2 collision peer was still a kinematic proxy. The resulting legacy relay
launched the Moto to 106.25 m/s. The roster now closes over contact-reachable
canonical leases in the same Traffic/Motion/Police/Medical order before solving.
It retains the existing road/responder caps and refuses an oversized local union;
this is not a global density qualification or a wider standing-sweep allowance.

A Motion-owned bare/ejected cycle can enter through a narrow SourceLoose import.
Its actual matrix, velocity, tip/fall and lease survive the transfer into the
existing finite controller; ordinary player/mounted admission stays unchanged.
An admitted rider's later ejection keeps that same body. One full-ID canonical
support witness lives in the existing pre-solve R2 prefix, revalidates the body on
retry and requests its exact readiness footprint. It holds no World/GPU owner and
reset uses the existing prefix cancellation. The retained 184 B witness and 184 B
transactional slot are explicitly included in the R2 record invoice.

The focused CPU check uses the captured pair/velocities with real profile/lease
factories and analytic ground. Contact closure admits 7:g2 beside retained 39:g1;
the finite pair reaches 21.63 m/s rather than the old 106.25 m/s proxy relay, preserves
both masses and the same body through Source rider release/tip. A separate narrow
import check rejects mounted or already externally owned cycles. Full-ID/pose
support retries and slot-reuse rejection are covered. This is a CPU authority
check; ordinary line 9/manual-F acceptance still uses the existing combined
observer. R32 failed receipts 1796332225888-25716 and 1796332274312-24536 are preserved.
The current production R2 record formula is 18,853,065 B, up 368 B from the preserved
R32 layout. Its same-map aggregate is 19,101,660 B of 19,922,944 B, leaving 821,284 B;
actor, shape and contact capacities are unchanged. This measured fit does not
qualify larger future local unions or alter the standing sweep guard.
