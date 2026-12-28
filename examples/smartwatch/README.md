# Kestrel, a smartwatch

The software of a made-up watch, written in the Ljós dialect. It is laid out for
two screens: a round one of 454 × 454 pixels and a rounded square of 410 × 502.
Every screen lays itself out for the shape it is given. There is also a 3D model
of the watch, with the live software as the texture of its screen.

```sh
ljos run examples/smartwatch/Main.ljos       # the watch, round
ljos run examples/smartwatch/Showcase.ljos   # the watch in 3D, on a turntable
```

The same files run with no window system and no script engine, drawn by a renderer
made for small machines: on a microcontroller (`device/`, in the firmware of
`examples/esp32s3-qemu`) and on a Linux machine with a screen (`panel/`).

```sh
ljos run examples/smartwatch/Main.ljos --tier panel   # how it looks there, in a window
# On the machine itself, from a console; a desktop has the display to itself.
cargo run --profile small --manifest-path examples/smartwatch/panel/Cargo.toml
```

## Wearing it

| On the watch      | Here                                      |
|-------------------|-------------------------------------------|
| Swipe and tap     | Drag and click                            |
| The crown, turned | The mouse wheel                           |
| The crown, pressed| Return                                    |
| The side button   | Escape or Home: wakes the watch, goes home|

From the face:

- **Swipe up:** notifications.
- **Swipe down:** quick settings.
- **Swipe left:** the launcher.
- **Swipe right:** back.
- **Hold the face:** switches to the other face.

### Screens

- **Two faces.**
  - *Pulse* is analogue. It shows the date at three, the move ring at nine and the heart rate at six.
  - *Grid* is digital, inside the three activity rings, with the next event.
- **Notifications:** a list and the message itself, which can be dismissed or all cleared.
- **Heart:** the heart rate with a chart of the last forty samples, simulated and the same on every run, and the day's rings.
- **Workout:** an outdoor run that counts time, heart rate, distance and calories, and can be paused, resumed and ended.
- **Timer:** set with the crown. Its ring runs down as it counts.
- **Stopwatch:** tenths of a second and laps.
- **Music:** four invented tracks. The crown is the volume.
- **Quick settings:** do not disturb, always on, and glow (the bloom).
- **Launcher:** six apps round a ring and one in the middle. The crown moves through them.

## At rest

Left alone for fifteen seconds, the watch sleeps:

- **With always on:** it shows the always-on face. This face is dim outlines with no second hand, and it drifts a few pixels every minute against burn-in.
- **With always on off:** the screen goes dark.

Asleep, any touch wakes it: a tap, a hold, or the start of a swipe.

Asleep, the only thing that runs is the clock, which wakes once at the start of each minute. Awake, the same rule holds:

- A second hand ticks only while it is on screen.
- The heart is sampled only on the screens that show it.
- A countdown has one wake: its end.

A running workout, stopwatch or track counts from the time it started, never from ticks, so it keeps its time while the screen sleeps.

## The look

- **Dark only:** the screen is OLED, so black is off.
- **Neon is kept for what matters:** only the lit ring, the hands and the highlighted control glow. *Glow* in quick settings turns the bloom off.
- **Reduced motion:** a screen does not slide in: it is in place at once and fades in, as Ljós does with every movement. The heart beats with its glow instead of its size, and the 3D watch turns five times slower, even when it is asked for while the watch is already turning. Nothing that tells you something changed is lost.
- **Contrast:** `ljos audit Main.ljos --touch` finds no contrast errors at either size.

## The files

| File | What it is |
|---|---|
| `Main.ljos` | The display: timers, keys, crown, the bezel mask |
| `Watch.ljos` | Everything the watch is; the screens only read it and call its functions |
| `WallClock.ljos` | The time of day, a binding on `Clock.now`: the minute asleep, the second while one shows |
| `Pages.ljos` | The screens and the swipes between them |
| `Face*.ljos`, `AmbientFace.ljos` | The faces |
| `*Page.ljos`, `Note*.ljos`, `Launcher.ljos`, `QuickSettings.ljos` | The other screens |
| `logic/*.ts` | Typed TypeScript: navigation, the simulated body, dial geometry, music, notifications |
| `Showcase.ljos`, `WatchScene.qml`, `Strip.qml` | The 3D watch |
| `device/`, `panel/` | The watch without a window system: the crate a board's firmware links, and the program for a Linux screen |
| `assets/watch/` | The model, and the Blender script that builds it (`assets/watch/README.md`) |

`features/examples/smartwatch.feature` holds the example to this README.
