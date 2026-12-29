# I asked coding agents to port my game to Rust. Then I had to find out which one was in charge.

*Streets of Prague, a work in progress · 22 December 2026*

On the evening of 18 December, nearly three weeks into the port, I opened a side chat and typed this.

> btw i am tired and lost track. which thread is the main one?

I got two links back. One went to the main development thread. The other went to the thread in charge of coordinating it. I was talking to a third thread, which had just been checking whether the coordinator had got a specialist to fix the automated tests.

I’d set this up myself.

## The first evening was very encouraging

Streets of Prague is a browser game I’ve been building in TypeScript and Three.js. You can walk around Prague, get in a car, drive a tram shift or hail a taxi. If you get stuck behind a taxi, there’s a fair chance it’s trying to get somewhere too.

On 29 November I asked Codex about porting the game to Rust with a custom engine, probably using wgpu. I wanted better performance in third person on a PC. I also wanted to keep open the possibility of running the new engine in a browser.

At 4:53 that afternoon we had a Rust viewer that could load a piece of Prague. At 7:17 we had a rudimentary version of walking and driving. By 8:22 we had our first performance results.

Two hours later I went back to the chat where we’d worked out the plan and asked whether we could do the later stages in parallel, in separate Git worktrees. By then, in the implementation chat, I’d gone from asking for stage one to asking for **ALL the remaining stages**.

That’s how the thread called “Implement Rust port phase 1” ended up in charge of practically everything.

## Adding people to a project of one

We had about 68,000 lines of TypeScript across 331 files. That count leaves out Three.js and all the things the browser had been doing for us. Even getting a Windows build onto another machine meant figuring out which bits of the city to pack with it.

For a while the arrangement was one main Codex thread and three Codex workers. Each worker could have its own checkout of the code. The main thread could review their commits, put them together and run the game. I asked if we could give Claude some work too. Via the command line it took on Windows packaging, and later we had Claude working on graphics and UI in separate checkouts.

The packaging job is roughly how I’d imagined the whole thing working. Claude got as far as a list of assets, a packager, some checks and a local preview before hitting its usage limit. A Codex worker could pick up what was on disk and carry on.

By 6 December, Git knew about 279 worktrees. That included the old ones. I mention this mostly to explain why “can we delete some stuff?” became a recurring part of developing the game.

The harder thing to share was the one PC on which I wanted to play it. Several agents could write code at once. They could also all decide it was time to compile Rust, launch a copy of Prague and measure how fast it ran.

## I built myself a dashboard

In a side chat I asked for a little HTML page showing what was done, what was in progress and what nobody had started. Then I asked for totals. Then I noticed materials and visual effects were hard to find in the totals and asked for those to be split out.

I kept asking how much longer the port would take.

Consider a tram shift. There’s code for opening the doors. The player can open the doors. The game credits the stop. You finish the route, get paid, save, quit and come back tomorrow with the right amount of money. At which point do you tick the box marked “tram”?

Eventually I wanted three separate answers for each feature. How much still needs writing? How much is written but unreachable in the game I can download? How much can I already play, even if nobody’s checked it properly?

At one point we had 71 entries with a breakdown of the work. Of those, 67 had an estimate for verification. **Zero had an estimate for implementation.**

We’d got quite good at estimating how long it would take to check the work once we’d done it.

## Please stop helping for a bit

On 8 December I was watching an automated test. A car was driving along at 3 km/h. I’d already asked if we could run tests at ten times normal speed. Now I was sitting there watching this car creep down the road, wondering how much of the last week had gone into variations on this scene.

The next day I asked the agents to save their work and stop. I wanted one fresh thread working alone until I could start the game, play, save, quit and reload reliably.

There was a very specific reason to try this. In one run we’d managed to make 115 requests to advance the simulation without advancing it a single tick. An agent could spend the afternoon adding things to the world that I was still waiting to enter.

Going solo didn’t settle the testing question. In one four-hour stretch we counted 13 optimized builds and 45 test scenarios. For about 69% of that time, a build or a scenario was running. The agent could work during some of it. I couldn’t just multiply four hours by 0.69 and claim we’d found nearly three hours to save.

We tried a six-hour experiment. Spend longer wiring up missing features between full builds, run smaller checks along the way, then try several actual journeys in the same build. We kept going overnight. The catch was that we’d have to count the following morning’s repairs against the night’s progress.

One result I particularly liked came from the tram. An earlier run had timed out at the fifth stop with four stops credited. A later one finished the shift, paid out 474 Kč exactly once and restored the same balance of 10,428 Kč twice.

That’s the sort of thing I want an agent doing while I’m asleep.

## The taxi that failed its test

By mid-December I was letting more agents back in. First I asked one to read the code and check the dashboard while the developer carried on working. Then we split off UI, missions and navigation. The chat I’d opened to recover a lost side conversation ended up coordinating the four development threads.

Which brings us back to the evening I lost track of who was in charge.

There’d been a string of failed taxi tests. I asked what had failed *first*.

One test had checked for the passenger’s appearance before the rendering data was ready. In another the automated driver couldn’t get close enough for boarding. Another had trouble opening the taxi menu. In one run the taxi got stuck in traffic. In the same build, walking 50 metres away before calling a taxi got us a ride and a successful payment.

I’d be quite interested in fixing a junction where taxis regularly get stuck. I’d be less keen to change how taxis drive because a robot playing my game had trouble pressing a button.

So we gave a specialist the job of improving the tests. The first comparison covered 27 attempts at taking a taxi, driving a tram and walking. The old tests reported eight successes in thirteen attempts. The new ones managed five in fourteen. And of the two tram runs the old tests counted as successes, only one had all the evidence we’d asked for.

I’d asked for faster, more reliable tests. For the moment I’d acquired two sets of tests.

## Why does boarding a train require moving pedestrians?

That was another side-chat question. On the S9 from Praha-Vršovice to the main station, the game could freeze for over twenty seconds as you boarded. It was waiting to put people on streets you might never see from the train.

As you travel, the game reuses pedestrians, finding new places for them to walk. To decide whether a path is any good, it needs to know where the walls are. What if that part of Prague hasn’t loaded yet?

The Rust version could hold up the whole simulation while it waited for the map. We had agents investigating how to get that information to the pedestrians more efficiently.

Then I asked why I didn’t remember this being a problem in the TypeScript game.

There’s a little comment in the original pedestrian code. If we don’t have the walls yet, we treat the area as solid and look again in a few seconds. A passer-by can wait. The train can go.

I asked the team to bring that behaviour back for the ordinary street crowd. I still want the platform under the player’s feet to be there and the passengers you interact with to work. I’m prepared to see fewer people out of a train window for a bit. Even on the bridge at Výtoň, where, on second thought, you actually get a pretty good look at the street.

That distinction was worth more to me than another round of cache tuning. I knew what I was willing to give up for a smooth ride. I’d never thought to put it in the porting plan.

## Can I have my PC back?

By 22 December I had a Windows build I wanted to spend some time playing. There was just the small matter of getting a turn on the PC.

> after you're done with the next step could you pause for a moment so i can play the latest version?

It replied, “Paused. The machine is yours.”

It had asked Claude to stop too.

## How much memory does a bicycle need?

On a roughly 960-metre drive along Wilsonova at 1080p High, we’d gone from 118 to 188.5 frames per second. Both builds were Rust, running on the same PC. On the earlier run the picture kept redrawing while the simulation stood still for at least 50 milliseconds on 26 occasions. On the later run it didn’t happen once.

On a separate 1.3-kilometre drive in that same build, the game averaged 177 frames per second and the simulation stopped three times.

I knew very little about Rust going into this. By now I’d read an awful lot of progress updates about managing memory. I opened another chat and asked whether we’d made a good technical decision in the first place.

The agent went through the performance thread’s work and came back with a story about a parked sedan and four bicycles.

The physics engine needed to know what those vehicles could bump into on a particular street. Preparing that information ahead of time would take about 73 MiB of temporary memory. We had about 4.6 GiB to spare under the engine’s hard limit. The job would even fit under the lower target we tried to stick to in normal use.

Except we’d also written a rule saying that after taking the job, we had to have another 384 MiB left under that lower target. So we put it off. By the time the vehicles needed the street, the whole simulation had to wait for it.

Rust can work out when to free a piece of memory. It has no opinion on how early to prepare a street for four bicycles. We’d supplied that opinion ourselves.

The performance agent had already changed the reserve rule by the time we were discussing what to do next. What interested me was how often the same sort of problem seemed to come up. We’d find a reason the engine had thrown something away too soon, then add a rule telling it when to keep it. I wanted someone to look at the whole collection of rules and ask which ones we could delete.

So I asked the reviewer to have the performance thread finish its experiment, write a handover and pause. We’d keep the current build for comparison. The next job would be to work out what absolutely had to be ready for the next physics step, what we’d probably need soon, and what could wait. A good test would be to drive for half an hour through parts of Prague we hadn’t visited yet. I still want to know what happens on that drive.

I’d originally asked for a fresh thread to do this. Then, a moment later, I changed my mind.

> or maybe do not start a new one, you are well positioned to take over since you already know the context

So if you’re wondering which thread is taking over as the main one, it’s the one I opened to get a second opinion.
