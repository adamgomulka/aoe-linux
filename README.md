# Clay & Crown

A historical real-time strategy game for Linux, written in Rust. Lead a people from a
single hearth through four eras: gather, build, raise armies, and outlast your rivals.

![A battle between two bronze-era armies](docs/battle.jpg)

Clay & Crown is an original game in the tradition of the classic 1990s historical
strategy games. Its peoples, eras, units, maps, models, interface, sounds and music were
all made for it. It is not affiliated with any other game and contains nothing taken from
one.

## Play

You need Linux with a Vulkan graphics driver, a processor from 2013 or later (AVX2), and
a current [Rust](https://rustup.rs) to build it (tested with 1.101). No development packages
are needed.

```sh
./install.sh            # build, and add the game to your applications
```

Or run it straight from the source folder:

```sh
cargo run --release
```

`./install.sh --remove` takes the game out again and leaves your saves alone.

### The goal

Destroy every rival, or raise a Monument in the Crown Era and defend it for eight minutes.

1. Select settlers and right-click berries, trees, clay pits or metal veins.
2. Build Dwellings before you run out of room, and keep the Hearthhall training settlers.
3. Plant Fields before the berries and elk run out.
4. Raise two different buildings of your era, then advance at the Hearthhall.
5. Match your army to theirs: spears stop riders, riders run down archers, archers wear
   down infantry, blades cut through spears, and rams and stone throwers break walls.

| People | Strengths | Own unit |
|---|---|---|
| **Oshari**, People of the Reed Rivers | Food and fields | Reedbow, a rapid archer |
| **Velmar**, Wardens of the Deep Wood | Timber and building | Thornguard, who shrugs off arrows |
| **Kethrun**, Smiths of the High Veins | Clay, metal and armour | Hammerer, breaker of walls |
| **Tamrek**, Riders of the Long Grass | Cheaper, faster riders | Windrider, a mounted archer |

Matches have up to five computer rivals at three skill levels, on four kinds of land and
three map sizes. There is no multiplayer yet.

### Controls

| Input | Action |
|---|---|
| Left click, drag | Select; double-click selects all of a kind |
| Right click | Move, gather, attack, build, set the rally point |
| Shift + order | Queue orders; train five at once |
| Q W E R T, A S D F G, Z X C V | Command buttons, by position on the grid |
| A, then click | Attack-move with soldiers |
| Arrows or screen edge, wheel, middle drag | Move, zoom, pull the view |
| \[ and \], Home | Turn the view; reset it |
| Ctrl + 1 to 9, then 1 to 9 | Make a group; recall it |
| `.`, H, Space | Next idle settler; your Hearthhall; the latest alarm |
| Delete | Destroy what is selected |
| P, + and - | Pause; change game speed |
| F5, F9 | Quick save, quick load |
| F3, F11 | Frame timings, fullscreen |
| Esc | Cancel, or open the menu |

### Options

```
clay-and-crown [--window] [--no-rt] [--software] [--mute]
clay-and-crown bench [width height]     time a large battle without a window
clay-and-crown sound FILE.wav           write every effect and a minute of music
```

Settings are kept in `~/.config/clay-and-crown/settings`, and saves in
`~/.local/share/clay-and-crown/saves`. The game also saves by itself every three minutes.

![A riverside town](docs/town.jpg)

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
players, 383 units and 252 buildings:

| View | Median frame | 99th percentile |
|---|---|---|
| Close | 10.0 ms (100 frames/s) | 16.7 ms |
| Normal | 10.1 ms (99 frames/s) | 13.9 ms |
| Farthest | 10.2 ms (98 frames/s) | 14.0 ms |

One step of the rules takes 0.35 ms, against a budget of 50 ms.

Cards without ray tracing use a shadow map instead, chosen automatically. `--software`
draws on the processor, which works but is far too slow to play.

## Development

| Path | Contents |
|---|---|
| `crates/sim` | The rules: deterministic, whole-number arithmetic, no graphics |
| `crates/game/src/client` | Menus, heads-up display, orders, saves |
| `crates/game/src/render` | Vulkan renderer (wgpu) and models built in code |
| `crates/game/src/audio.rs` | Synthesised effects and music |
| `crates/game/src/shell.rs` | Window, swap chain, benchmark |

```sh
cargo test --release --workspace            # rules and play-through tests
cargo clippy --release --workspace --all-targets
```

The play-through tests drive the real game with mouse and keyboard events, and need a
Vulkan device. `CC_SHOTS=folder` keeps the pictures they take. `CC_SOFT=1` runs them
without a graphics card, which takes about nine minutes instead of eight seconds.

The rules advance only through player commands and always give the same result for the same
commands, so lockstep multiplayer could be added without changing them.

The typefaces are Marcellus and Alegreya Sans, both under the SIL Open Font License
(see `assets/fonts`).
