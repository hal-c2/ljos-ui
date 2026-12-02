# Car cockpit

A cockpit for Svala GT, a made-up car: an instrument cluster above an
infotainment touchscreen, in a dark neon look with a light one beside it.

```sh
mise run dev examples/car-cockpit/Main.ljos
```

## What it shows

- **Cluster.** Speed and power dials, the gear (P R N D), range and charge,
  the turn signals and hazard lights, warnings, and a driving-assist view:
  a 3D scene of the road ahead, an asphalt surface with its markings
  painted on, bending and leaning into its corners, with cross streets,
  traffic lights, zebra crossings, limit signs, lamp posts, trees and
  houses by it, filled and fading with distance; the traffic in its lanes,
  oncoming and overtaking; the car it follows in brackets; the lane it holds
  lit; and this car, seen from behind by a camera that chases it. The limit
  it has read, the gap and the next turn are in a band below the scene.
- **Car.** The car in 3D, from `assets/car/` (a Blender script; see its
  README). Tap a part on the car, or its button at the side, to open or close
  the doors, frunk, trunk or charge port. A car that is locked, out of park
  or moving keeps them shut and says why, and shifting out of park closes
  them. Arrow keys choose a part and Space opens it.
- **Climate.** Both temperatures, linked or apart, the fan, seat heating,
  defrost, heating or cooling.
- **Media.** Invented tracks, play, pause and skip, and a visualiser that runs
  only while music plays.
- **Navigation.** A map drawn in code, the route ahead with its rounded
  corners and the next turn, following the car. The status bar names the
  street the car is on.
- **Settings.** Dark, light or as the system; the glow on or off; kilometres or
  miles; °C or °F; the simulated drive and the hazard lights.

## How it is made

- `Cockpit.ljos` is everything the car is. The pages only read it and call its
  functions, so a test or an agent drives the car through the same doors a
  finger does (`features/examples/car-cockpit.feature`).
- `logic/road.ts` is the one world every view shows: the route with its
  corners rounded, its junctions with lights or crossings, the limit and the
  name of each street, and the traffic. In D the car keeps to the limit,
  slows for corners and red lights, signals before it turns and keeps its
  distance; the other cars hold their lanes and never overlap, from a seed,
  so a drive is the same every time. The assist, the map and the status bar
  read it, so they always agree. The assist is a `View3D` whose unit is the
  metre: `road.ts` builds the road, its paint, the houses and the trees as
  triangle meshes in three bands by distance, and posts and rails as lines;
  it places every car on the road, and puts the camera on the road 12 m
  behind this car and 3.4 m up, looking at it. Where each car is drawn
  and how large then comes from that camera alone. The scenarios ask the
  view where it draws points of the scene (`mapFrom3DScene`) and check that
  this car sits in its lane low in the view, that every car's wheels are on
  the road and inside the view, and that cars shrink with distance at the
  scale of their lanes.
- The rest of `logic/*.ts` holds the other typed rules: power and range, the
  media library, the map, climate units, the dials' geometry and the icons.
- The 2D pages are written in the Ljós dialect. `CarModel.qml`,
  `CarScene.qml`, `ChaseView.qml` and `WallClock.qml` are QML as Qt writes it:
  the first three because the 3D scenes use `QtQuick3D`, the last because it
  reads the local time from `Date`. `CarModel` is the car itself, rigged; the
  car panel and the cluster each look at it with their own camera.
- The glow is `Neon.ljos` on 2D (neon edges, the dials' arcs and needles, the
  active control) and the scene environment's glow on 3D (the car's light
  strips, the lane the assist holds and the lit lamps). Text is never blurred. Settings → Glow turns both off.

## Nothing runs at rest

Parked, with the music paused, the cockpit does no work. The drive steps once
a second only while the car is in gear or still rolling. Between steps the
assist carries the road on frame by frame, but only while the car is in gear
or rolling and the assist is shown (waiting at a red light, the lights and the
cross traffic still move); with reduced motion it still moves, and leans less. The
player counts
only while it plays, the visualiser runs only while it plays and is shown, and
the clock wakes once a minute, on the minute. Turn **Simulated drive** off and
a car in gear stays where it is.

Everything here is original: the car, its name, the icons, the map, the
streets and the music.
