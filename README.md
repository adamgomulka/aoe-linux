# Clay & Crown

A real-time strategy game of the Late Bronze Age for Linux and macOS, written in Rust. Lead one of
eight real peoples of the eastern Mediterranean from a single palace to the Age of Great
Kings, by land and by sea. Then see whether they outlast the collapse that ended it.

![A Cypriot harbour town, with fishing boats](docs/town.jpg)

The peoples, soldiers, ships and disasters rest on the history of about 3000 to 1150 BC,
with Eric H. Cline's *1177 B.C.* and *After 1177 B.C.* as the main sources.
[The history behind the game](docs/history.md) says what is attested, what is debated and
what was simplified.

It is an original game in the tradition of the classic 1990s historical strategy games.
Its code, models, maps, interface, sounds and music were all made for it. It is not
affiliated with any other game and contains nothing taken from one.

## Play

You need one of these:

- Linux with a Vulkan graphics driver and a processor from 2013 or later (AVX2).
- A Mac with Apple silicon.

### Download

The [releases page](https://github.com/adamgomulka/aoe-linux/releases) has the game ready to play.

- **Mac**: open the `.pkg`. It is not signed with a paid Apple certificate, so macOS stops it the first time.
  Go to *System Settings → Privacy & Security*, press *Open Anyway* beside its name, and open it again.
- **Linux**: unpack the `.tar.gz` and run `./install.sh` in it, or start `./clay-and-crown` right there.
  It needs a system from 2022 or later (glibc 2.34).

### Build it yourself

This takes a current [Rust](https://rustup.rs) (tested with 1.101). Linux needs no development packages, and a
Mac needs Apple's command line tools (`xcode-select --install`).

```sh
./install.sh            # build, and add the game to your applications
```

Or run it straight from the source folder:

```sh
cargo run --release
```

On a Mac `install.sh` puts `Clay & Crown.app` in the Applications folder of your own home. For the one
that everybody uses, run `PREFIX=/Applications ./install.sh`.

`./install.sh --remove` takes the game out again and leaves your saves alone.

### Learn to play

![The first lesson: the king asks for firewood, and an arrow points to the trees](docs/lesson.jpg)

**The King's Letters** teaches the game in about ten minutes. You are Himuili, the new governor of
a small town on the Hittite frontier. The king writes with one task at a time, a line at the foot
of the screen says how to do it, and an arrow shows where. Nothing attacks until you are ready.
The title page offers it to anyone who has not played before, and it stays on the Stories page.

### Three ways to win

- **Conquest.** Destroy every rival.
- **A Great Temple.** Raise one in the Age of Great Kings and hold it for eight minutes.
- **Endurance.** Be the strongest people still standing when the collapse is over.

### Stories

![Hittite chariots reach the wall of shields around the pharaoh's camp](docs/qadesh.jpg)

Besides open matches there are stories. Five are battles or seasons that really happened, with
goals, people who speak, and events that come when they came. The voyage to Crete is made up
around a real merchant and a real cargo, and the end of Pylos around the lists its scribes left:

| Story | When | You are | What you must do |
|---|---|---|---|
| **The Road through Aruna** | 1479 BC | Thutmose III | Slip through the hills to Megiddo, win the battle, take the city |
| **The Battle of Qadesh** | 1274 BC | Ramses II | Hold the camp against the chariots until help comes |
| **Copper for Crete** | About 1260 BC | The ships of Sinaranu, a merchant | Take copper aboard on Cyprus, and bring it past pirates and through a storm to Crete |
| **The Last Days of Ugarit** | About 1190 BC | King Ammurapi | Bring your people away by sea before the city falls, and the king after them |
| **Watchers on the Coast** | About 1180 BC | King Enkhelyawon of Pylos | Guard a long coast with small watches, call up rowers from the towns, and leave by ship |
| **The Eighth Year** | 1177 BC | Ramses III | Stop the Sea Peoples by land and at the river mouths, and settle the families in their ox-carts |
| **Over Mount Kashiari** | About 1114 BC | Tiglath-Pileser I | Beat five kings and live off the plunder |

Each can be played at three levels, and ends with what is known of how it really went. Your king
fights well and must not fall, so keep him behind his men. Dragging a box round your army leaves
him out of it, so that he does not charge with the rest. Hold Ctrl as you drag to take him along.

![Rain and white water around ships that lie in a cove](docs/storm.jpg)

![The palace of Pylos burns at nightfall](docs/pylos.jpg)

### First steps

1. Select settlers and right-click berries, trees, clay pits or copper veins.
2. Build Houses before you run out of room, and keep the Palace training settlers.
3. Plant Fields before the berries and gazelles run out. On a shore, build a Harbour and fish.
4. Raise two different buildings of your era, then advance at the Palace.
5. Match your army to theirs: spears stop chariots, chariots run down archers, archers wear
   down infantry, swords cut through spears, and rams and siege towers break walls.

### Peoples

| People | Strengths | Own unit | In the collapse |
|---|---|---|---|
| **Egyptians** | Food and fields | Nubian Bowman, a rapid archer | Struggle |
| **Hittites** | Cheaper chariots, trained faster | Three-man Chariot, armoured in scales | Fall hardest |
| **Mycenaeans** | Faster building, cheaper ships | Panoply Bearer, who shrugs off arrows | Fall hard |
| **Minoans** | Fast ships, fishing, cheap Harbours | Great Shield, who needs no copper | Fall hard |
| **Cypriots** | Copper, barter, metal crafts | Ingot Ship, a trader that brings home the most | Flourish |
| **Canaanites** | Timber and trade | Maryannu, a chartered bowman in the lightest chariot | Flourish |
| **Assyrians** | Armour and plunder | Sapper, who undermines walls | Hold firm |
| **Babylonians** | Fields, faster learning | Physician, who mends the wounded | Hold firm |

Egypt's Royal Guard are Sherden in horned helmets, sea raiders taken into the king's service.

A Physician looks after wounded people and animals nearby without being told. Send him with an
army by attack-move and he stops for whoever is hurt, or right-click someone to have them seen to.

**Standing orders.** An army sent by attack-move marches as one body, the fast waiting for the
slow. Soldiers can patrol between two places, or hold their ground and strike only what comes
within reach.

**Taking cover.** Right-click your own Palace or a Watchtower to send people inside. Nobody there
can be hurt, wounds mend, and the building shoots more arrows. Press B to sound the alarm:
settlers and caravans close by run for the nearest door. Press it again to send them back to
what they were doing. A Palace holds twenty and a Watchtower six. Horses and machines stay out.

In place of the War Chariot, Mycenaeans and Minoans have the Chariot Warrior, who rides to the
fight and steps down to strike.

Matches have up to five computer rivals at three skill levels, on six kinds of land and
three map sizes.

### Playing together

![The table before a match: two players, two computer kings, and the terms](docs/table.jpg)

Up to six players can share a match on one network, each on their own machine, as rivals or as
allies against computer kings. Choose *Play Together*, then either host a match or join one that is
listed. If the list stays empty, type the address shown on the host's screen.

- The host picks the land and the terms, and sets the speed. Anyone can pause and go on.
- Press Enter to write to the others. Tab chooses between everyone and your allies. Hold Alt and
  click the land or the map to show your allies a place; Space takes them there.
- Everyone needs the same version of the game. A different one is refused at the door.
- When someone leaves, a computer king takes over their people. When the host leaves, each of the
  others can play on alone, and saves made in such a match open as matches against computers.
- On a Mac, allow the game to find devices on your network when the system asks.
- The host's firewall must let guests in: TCP port 47115, and UDP port 47116 on every machine
  that wants to see the list. On Fedora and
  Red Hat systems that is `sudo firewall-cmd --add-port=47115/tcp --add-port=47116/udp`, until the next restart.

The game listens only while it hosts or while the *Play Together* page is open. Messages are not
encrypted, so play with people you trust, on a network you trust.

### The sea

![Two raiders' ships, a Merchantman, a Galley and a fishing boat at a harbour](docs/ships.jpg)

A Harbour launches four ships: the **Fishing Boat**, the **Merchantman**, which carries ten
people or trades abroad, the **Galley**, full of archers, and the **Boarding Ship**, which grapples and boards.
Right-click a Merchantman to go aboard, then right-click dry land to go ashore.

Two lands are made for ships: the **Middle Sea**, with everyone around one shore, and the
**Broken Isles**, where each people has an island.

### Trade

![Laden caravans reach a Cypriot market while two Ingot Ships lie off the harbour](docs/trade.jpg)

Three or four roads lead out of every land, some by sea, each to a country known for one thing:
food, timber, or copper and tin. A stone and a flag mark where they leave, and the map shows them.
A Merchants' Quarter sends out **Caravans**, and an empty Merchantman trades from a Harbour.
Choose a road with the buttons, or right-click its end. Merchants then go back and forth by
themselves. The longer the road, the more they bring.

Merchants are unarmed. Whoever kills one on the way home keeps the goods, so guard your roads and
watch your rivals'.

### Kings and treaties

![A king's envoy brings the offer of a treaty](docs/letter.jpg)

With two rivals or more, one of them can become your brother. Build a Merchants' Quarter, since
envoys travel with the merchants, then click a rival's name in the score list to send gifts or
offer a treaty. Gifts win a king over; killing his people and robbing his merchants does the
opposite. Kings write to you too, most of all when they fear somebody stronger.

Brothers do not fight, share what they see, open their gates to each other and win together, and
their merchants earn more. Each king may have only one. A treaty can be called off, which ends the
peace 45 seconds later and is held against you everywhere.

While you have a brother, you can also close the roads to one rival at a time. For four minutes
their merchants bring home 30% less, but the treaty adds nothing to your trade or your brother's
until the ban is over. Computer kings can do the same to you.

The New Game menu can also put one or two rivals on your side from the start, or do away with
treaties.

### The collapse

![Sea Peoples in feathered crowns and horned helmets come ashore](docs/raiders.jpg)

Two minutes after the first people becomes Great Kings, or by the 47th minute whatever
happens, the troubles start. They strike everyone and last thirteen minutes:

| Minute | Trouble | What helps |
|---|---|---|
| 0 | **Drought** shrinks every harvest but fish | Fishing Boats |
| 1 | **Famine**: people eat from your stores, and the hungry grow restless | Full stores, Granaries |
| 2 and 8 | **Raiders**. The Sea Peoples land, the second time by land as well where they can. Assyria and Babylonia are raided overland instead | Walls, towers, Galleys |
| 3½ | **The roads are cut**: arms and barter cost more, and merchants bring less | Arming early |
| 4 to 11 | Three **earthquakes** | Stone Footings, repairs |
| 6 to 12 | **Revolts**, as strong as the unrest | Feeding your people |

Until then a shower passes over the land now and then. After the first trouble it never rains again.

Until the roads are cut, a Merchants' Quarter brings tin and makes bronze arms 15% cheaper.
How hard the troubles strike follows how each people really fared. *Collapse: Never* in the New Game
menu turns it all off.

### The Archive

![The Archive, open at the Chariot, with a team walking on the stage beside the page](docs/archive.jpg)

The Archive on the title page describes every soldier, ship, building, craft and people, and each
trouble of the collapse. Its figures come from the game's own rules: what a unit is worth, whom it
beats and who beats it. Below them stands what is known of the real thing, how sure that is, and
whose work it follows. Select anything during a match and press F2 to read about it.

### Controls

| Input | Action |
|---|---|
| Left click, drag | Select; double-click selects all of a kind; Ctrl + drag takes the king too |
| Right click | Move, gather, attack, build, board, land, set the rally point; on the building itself, clear it |
| Shift + order | Queue orders; train five at once |
| Q W E R T, A S D F G, Z X C V | Command buttons, by position on the grid |
| A, then click | Attack-move with soldiers |
| Z, then click | Patrol between here and there |
| X | Hold ground |
| B | Sound the alarm; again for all clear |
| D | Outrunners and Galleys explore by themselves |
| F, then click | Set everyone aboard ashore |
| Arrows or screen edge, wheel, middle drag or Alt + drag | Move, zoom, pull the view |
| \[ and \], Home or \\ | Turn the view; reset it |
| Ctrl + 1 to 9, then 1 to 9 | Make a group; recall it |
| `.` and `,` | Next idle settler or fishing boat; next band of soldiers standing idle |
| H, Space | Your Palace; the latest alarm |
| Delete | Destroy what is selected |
| Click a rival's score | Send gifts, offer a treaty or close the roads |
| Enter; Alt + click | Write to the other players; show allies a place, on the land or the map |
| P, + and - | Pause; change game speed |
| F5, F9 | Quick save, quick load |
| F1, F2 | Help; look up what is selected in the Archive |
| F8, F12 | Hide the interface; save a picture in `~/Pictures/Clay & Crown` |
| F3, F11 | Frame timings, fullscreen |
| Esc | Cancel, or open the menu |

On a Mac, Command does the work of Ctrl, Option that of Alt, and the key marked *delete* that of
Delete. The F-keys work with fn held, and each has a stand-in that needs none:

| On a Mac | Instead of | Action |
|---|---|---|
| Command + S, Command + L | F5, F9 | Quick save, quick load |
| Command + ?, Command + I | F1, F2 | Help; look up what is selected in the Archive |
| Command + U, Command + P | F8, F12 | Hide the interface; save a picture |
| Command + T, Command + F | F3, F11 | Frame timings, fullscreen |
| Option + drag | Middle drag | Pull the view, with a Magic Mouse too |

A Magic Mouse gives a right click once *Secondary click* is on in System Settings, under Mouse.
Command + Q saves the match before it quits, and *Continue* on the title page takes it up again.

During a match the pointer stays inside the window or the screen, so that pushing it against an edge
always moves the view, also with several monitors. Any menu (Esc) lets it go, and so does switching to
another program. *Settings → Keep pointer in the game* turns this off. On a Mac it needs macOS 13.2 or later.

### Watch it again

![A match being watched again, with the time bar and the choice of eyes](docs/again.jpg)

**Watch Again** on the page of results shows the whole match from its beginning. So does **Past
Matches** on the Load Game page, which keeps the last 20 you played to the end, stories and matches
with others included. Click the time bar to go to any moment, watch at half to eight times the
speed, and look through the eyes of any people or see everything at once. A match loaded from a save
is shown whole as well. `,` and `.` go back and on by half a minute. What is kept is the land at
the start and every order since, so a match can be shown only by the version that played it.

### Options

```
clay-and-crown [--window] [--no-rt] [--software] [--mute]
clay-and-crown bench [width height [percent]]   time a large battle without a window, with the land
                                                drawn at that part of the resolution
clay-and-crown sound FILE.wav                   write every effect and a minute of music
```

Settings are kept in `~/.config/clay-and-crown/settings`, and saves in
`~/.local/share/clay-and-crown/saves`. On a Mac both are in `~/Library/Application Support/Clay & Crown`.
The game also saves by itself every three minutes. Past matches are in `matches` beside them.
Every file carries a fingerprint of itself, so a damaged one is reported and not opened. A save from
a version that kept its saves in another way is listed but left alone.

## Hardware

The game is tuned for a 12-core Haswell Xeon with a GeForce RTX 3070 on a 4K screen:

- **Ray-traced sunlight and ambient shade** on the card's RT cores, through Vulkan ray
  queries, with a denoiser.
- **GPU-driven drawing.** A compute shader culls every model, and the whole scene is then
  drawn with one indirect call.
- **All processor cores.** The rules run in parallel stages that give the same result
  whatever the number of threads. The build targets Haswell (AVX2 and FMA); change
  `.cargo/config.toml` for an older processor.

Measured with `clay-and-crown bench` at 3840×2160 with ray tracing on, six computer
players, 516 units and 320 buildings:

| View | Median frame | 99th percentile |
|---|---|---|
| Close | 10.6 ms (94 frames/s) | 15.3 ms |
| Normal | 11.0 ms (91 frames/s) | 15.6 ms |
| Farthest | 11.1 ms (90 frames/s) | 14.2 ms |

One step of the rules takes 0.4 ms on average, against a budget of 50 ms. The slowest frames
are those that also run a step late in a big match. The benchmark waits for the card
after each frame, which the game itself does not, so play is a little smoother than this.

Cards without ray tracing use a shadow map instead, chosen automatically. `--software`
draws on the processor, which works but is far too slow to play. There is no such thing on a Mac.

### On a Mac

The graphics of an M1 can trace rays, but far too slowly for play (14 frames/s at best at 2240×1260),
so a Mac starts with the shadow map. *Settings → Render resolution* says how finely the land is drawn
before it is stretched over the screen. *Automatic* keeps it near 2240×1260 pixels, which is half the
width and height of a 24-inch iMac. The interface and the pointer always use every pixel.

The same battle on an M1 iMac at 4480×2520 (`clay-and-crown bench 4480 2520 50 --no-rt`), median frame:

| View | Land at 50% | 75% | 100% |
|---|---|---|---|
| Close | 11.3 ms (89 frames/s) | 15.8 ms (63) | 21.0 ms (48) |
| Normal | 14.1 ms (71 frames/s) | 18.9 ms (53) | 25.8 ms (39) |
| Farthest | 17.5 ms (57 frames/s) | 21.7 ms (46) | 28.8 ms (35) |

One step of the rules takes 0.1 ms.

## Development

| Path | Contents |
|---|---|
| `crates/sim` | The rules: deterministic, whole-number arithmetic, no graphics |
| `crates/sim/src/fall.rs` | The collapse |
| `crates/sim/src/story/` | The stories and the first lesson |
| `docs/history.md` | What each part of the game rests on |
| `crates/game/src/client` | Menus, heads-up display, orders, saves, past matches, the lesson's hints, the Archive |
| `crates/game/src/render` | Renderer (wgpu, on Vulkan or Metal) and models built in code |
| `crates/game/src/net.rs` | Matches over a network |
| `crates/game/src/audio.rs` | Synthesised effects and music, and in `audio/` the way to the loudspeakers of each system |
| `crates/game/src/shell.rs` | Window, swap chain, benchmark |

```sh
cargo test --release --workspace            # rules and play-through tests
cargo clippy --release --workspace --all-targets
packaging/release.sh       # what people download, for the system it runs on, into target/download
```

The play-through tests drive the real game with mouse and keyboard events, and need a
Vulkan device, or a Mac. `CC_SHOTS=folder` keeps the pictures they take. `CC_SOFT=1` runs them
without a graphics card, which takes many minutes instead of about forty seconds.

`cargo run --release -p cc-sim --example arena` plays matches between computer players and
prints who won, how, and what the collapse did to each. Use it to check the balance.

The rules advance only through player commands and always give the same result for the same
commands. Shared matches and *Watch Again* rest on that: only orders are sent or kept, and a
fingerprint of the world shows whether everyone still has the same one. Lands are drawn with
fractions, but only with sums, products, quotients and square roots, which come out the same on every
machine: use `sin` and `cos` from `cc_sim::math`, never the ones of the library. The test `lands` compares
them with numbers written down once for all systems, so Linux and macOS can play together.

`CC_WILD=200` before the tests named `wild` and `monkey` plays that many matches with orders and
key presses at random, and opens that many worlds with damaged saves, to look for crashes.

The typefaces are Marcellus and Alegreya Sans, both under the SIL Open Font License
(see `assets/fonts`).
