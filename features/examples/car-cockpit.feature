# Sources:
#   examples/car-cockpit/README.md (what the cockpit does)
#   docs/ARCHITECTURE.md (principle 6: 0 % CPU when idle)
#   docs/DIALECT.md (`t` strings, reduced motion)
# The example is written in the Ljós dialect: Qt has nothing to compare it with.

@ljos-only
Feature: The car cockpit example
  `examples/car-cockpit` is an instrument cluster above a touchscreen for
  a made-up car. Everything the car is lives in one object, `car`; the
  pages only read it and call its functions. These scenarios load the
  example as it ships and drive it the way a driver does: by its
  buttons, by name.

  The test window is 400 pixels wide, so each scenario makes the cockpit
  as wide as it, 400 by 225; the cockpit scales itself to its size, as it
  does in any window.

  Background:
    Given the files of the example "car-cockpit"

  Rule: The car's doors, frunk, trunk and charge port open from the car page

    Background:
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the user clicks the "button" "Car"

    Scenario Outline: Tapping a part opens it, and tapping it again closes it
      When the user clicks the "button" "<button>"
      Then the property "<part>" of "car" is true
      When the user clicks the "button" "<button>"
      Then the property "<part>" of "car" is false

      Examples:
        | button      | part       |
        | Left door   | doorLeft   |
        | Right door  | doorRight  |
        | Frunk       | frunk      |
        | Trunk       | trunk      |
        | Charge port | chargePort |

    Scenario: An opening part swings through the way between shut and open
      When the user clicks the "button" "Trunk"
      And 150 milliseconds pass
      Then the property "trunk" of "carPanel" is at least 0.05
      And the property "trunk" of "carPanel" is at most 0.95
      When 1 second passes
      Then the property "trunk" of "carPanel" is 1

    Scenario: Locking the car closes everything that is open
      When the user clicks the "button" "Left door"
      And the user clicks the "button" "Frunk"
      And the user clicks the "button" "Unlocked"
      Then the property "locked" of "car" is true
      And the property "openCount" of "car" is 0

    Scenario: A locked car keeps its doors shut and says why
      When the user clicks the "button" "Unlocked"
      And the user clicks the "button" "Left door"
      Then the property "doorLeft" of "car" is false
      And the property "refused" of "carPanel" is "The car is locked. Unlock it to open anything."

    Scenario: A moving car keeps its doors shut and says why
      When the property "speed" of "car" is set to 30
      And the user clicks the "button" "Right door"
      Then the property "doorRight" of "car" is false
      And the property "refused" of "carPanel" is "Stop the car first: nothing opens while it moves."

    Scenario: A car out of park keeps its doors shut and says why
      When the user clicks the "button" "N"
      And the user clicks the "button" "Left door"
      Then the property "doorLeft" of "car" is false
      And the property "refused" of "carPanel" is "Shift to P first: nothing opens out of park."

    Scenario: Leaving park closes everything that is open
      When the user clicks the "button" "Trunk"
      And the user clicks the "button" "Frunk"
      And the user clicks the "button" "R"
      Then the property "openCount" of "car" is 0

  Rule: With reduced motion nothing on the car moves, and the change still shows

    Scenario: With reduced motion a door is open at once, and the camera stays where it is
      Given the system setting "reduced motion" is true
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the user clicks the "button" "Car"
      And the user clicks the "button" "Right door"
      Then the property "doorRight" of "carPanel" is 1
      And the property "yaw" of "carPanel" is 38

  Rule: The car model is a button of its own, named apart from the buttons beside it

    Scenario: The model says which part it is on, and the part's button keeps its name
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the user clicks the "button" "Car"
      Then the accessibility tree has a "button" named "Car model: Left door"
      And the accessibility tree has a "button" named "Left door"

    Scenario: Pressing the model works the part it is named after
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the user clicks the "button" "Car"
      And the user clicks the "button" "Trunk"
      Then the accessibility tree has a "button" named "Car model: Trunk"
      When an assistive technology asks the "button" named "Car model: Trunk" to press
      Then the property "trunk" of "car" is false
      And the property "doorLeft" of "car" is false

  Rule: The gear selector sets the gear, and the drive runs only in gear

    Background:
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225

    Scenario Outline: Choosing a gear shows it
      When the user clicks the "button" "<gear>"
      Then the property "gear" of "car" is "<gear>"

      Examples:
        | gear |
        | R    |
        | N    |
        | D    |
        | P    |

    Scenario: Parked, no timer of the drive runs
      Then the property "gear" of "car" is "P"
      And the property "running" of "drive" is false
      And the property "running" of "player" is false

    Scenario: In drive the car picks up speed each second
      When the user clicks the "button" "D"
      Then the property "running" of "drive" is true
      When 3 seconds pass
      Then the property "speed" of "car" is at least 5

    Scenario: With the simulated drive stopped, a car in drive stays where it is
      When the property "simulate" of "car" is set to false
      And the user clicks the "button" "D"
      Then the property "running" of "drive" is false
      When 3 seconds pass
      Then the property "speed" of "car" is 0

    Scenario Outline: A car that coasts to rest in neutral draws no power
      When the user clicks the "button" "R"
      And the property "speed" of "car" is set to <speed>
      And the user clicks the "button" "N"
      And 5 seconds pass
      Then the property "speed" of "car" is 0
      And the property "running" of "drive" is false
      And the property "power" of "car" is 0

      # From 5 the eased speed lands just under the moving threshold.
      Examples:
        | speed |
        | 5     |
        | 6     |

    # Behind the start of the route there is no road to back onto.
    Scenario: In reverse at the start of the route the car stays still and draws no power
      When the method "goTo" of "car" is called with 0
      And the user clicks the "button" "R"
      And 2 seconds pass
      Then the property "speed" of "car" is 0
      And the property "power" of "car" is 0

    # One car stands in this car's lane, its nose 7 or 50 metres behind.
    Scenario: In reverse the car does not back into the car standing behind it
      When the method "goTo" of "car" is called with 300
      And the property "world" of "car" is set to {"time": 0, "seed": 1, "cars": [{"id": 1, "s": 293, "lateral": 5.25, "lane": 1, "speed": 0, "keen": 1, "lastS": 293, "lastLateral": 5.25}], "lane": 1, "lateral": 5.25, "lastLateral": 5.25, "lastS": 300, "closest": 999, "overlaps": 0, "dwell": 0}
      And the user clicks the "button" "R"
      And 2 seconds pass
      Then the property "speed" of "car" is 0
      And the property "metres" of "car" is within 0.01 of 300

    Scenario: In reverse with room behind, the car backs up
      When the method "goTo" of "car" is called with 300
      And the property "world" of "car" is set to {"time": 0, "seed": 1, "cars": [{"id": 1, "s": 250, "lateral": 5.25, "lane": 1, "speed": 0, "keen": 1, "lastS": 250, "lastLateral": 5.25}], "lane": 1, "lateral": 5.25, "lastLateral": 5.25, "lastS": 300, "closest": 999, "overlaps": 0, "dwell": 0}
      And the user clicks the "button" "R"
      And 2 seconds pass
      Then the property "speed" of "car" is at least 1

  Rule: The player plays, pauses and skips

    Background:
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the user clicks the "button" "Media"

    Scenario: Play counts the seconds of the track, and pause stops them
      When the user clicks the "button" "Play"
      Then the property "playing" of "car" is true
      When 2 seconds pass
      Then the property "position" of "car" is at least 2
      When the user clicks the "button" "Pause"
      Then the property "playing" of "car" is false
      And the property "running" of "player" is false

    Scenario: The next track starts at its beginning
      When the user clicks the "button" "Next track"
      Then the property "track" of "car" is 1
      And the property "position" of "car" is 0

    Scenario: Before the first track comes the last
      When the user clicks the "button" "Previous track"
      Then the property "track" of "car" is 5

  Rule: Distances follow the units the driver chose

    Scenario: In miles the next turn is counted in feet or miles, not metres
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      Then the property "ahead.unit" of "navPanel" is "m"
      When the user clicks the "button" "Settings"
      And the user clicks the "button" "Miles"
      Then the property "ahead.unit" of "navPanel" is not "m"

    # The car starts parked 8 % along the route, 510 m short of its first
    # corner, and its drive clock only runs in gear: nothing moves it here.
    Scenario: The next turn is spoken as a whole sentence in the chosen unit
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      Then the property "travelled" of "car" is 0.08
      And the property "running" of "drive" is false
      And the object "nextTurn" is exposed as a "label" named "In 510 metres, left onto Ember Avenue"
      When the user clicks the "button" "Settings"
      And the user clicks the "button" "Miles"
      And the user clicks the "button" "Navigation"
      Then the object "nextTurn" is exposed as a "label" named "In 0.3 miles, left onto Ember Avenue"

  Rule: The route is as long as the car drives it

    # The route is 5.45 km, its corners rounded as the road's are. One
    # length moves the car along it and counts what is left; the car
    # stops at the end.
    Scenario: Each kilometre driven takes a kilometre off the distance to go
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the property "travelled" of "car" is set to 0
      Then the property "remaining" of "navPanel" is within 0.01 of 5.45
      When the method "advance" of "car" is called with 1
      Then the property "remaining" of "navPanel" is within 0.01 of 4.45
      When the method "advance" of "car" is called with 5
      Then the property "travelled" of "car" is 1
      And the property "remaining" of "navPanel" is 0

    # It stops 2 m short of the end, stands five seconds and sets off on
    # the route again.
    Scenario: At the end of the route the car waits and starts again
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the property "visible" of "assist" is set to false
      And the method "goTo" of "car" is called with 5420
      And the user clicks the "button" "D"
      And 9 seconds pass
      Then the property "speed" of "car" is 0
      And the property "world.dwell" of "car" is at least 1
      And the property "travelled" of "car" is at least 0.99
      When 6 seconds pass
      Then the property "travelled" of "car" is at least 0.001
      And the property "travelled" of "car" is at most 0.05

  Rule: The assist, the map and the drive share one road

    # One world in logic/road.ts: the route with rounded corners, the
    # streets it crosses with their lights and crossings, a limit per
    # street, and the other cars. The first corner, a left onto Ember
    # Avenue, runs from 929 m to 957 m along the route; its light stands
    # 3 m before it.
    Background:
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225

    Scenario: Short of a left turn the road ahead bends left
      When the method "goTo" of "car" is called with 900
      Then the property "bend" of "assist" is at most -5

    Scenario: The car signals before it turns
      When the method "goTo" of "car" is called with 860
      And the user clicks the "button" "D"
      And 1 second passes
      Then the property "signal" of "car" is "left"

    Scenario: The car slows for a corner
      When the method "goTo" of "car" is called with 935
      And the user clicks the "button" "D"
      And 1 second passes
      Then the property "target" of "car" is at most 25

    # At the start of a trip the corner's light is red for ten seconds.
    Scenario: The car stops at a red light and goes on green
      When the method "goTo" of "car" is called with 880
      And the user clicks the "button" "D"
      And 9 seconds pass
      Then the property "light" of "assist" is "red"
      And the property "speed" of "car" is 0
      And the property "metres" of "car" is at most 926
      When 3 seconds pass
      Then the property "speed" of "car" is at least 5

    # A minute from Kiln Street: the car catches up a slower one in its
    # lane and stops behind it in the queue at a red light, so the gap
    # closes to the standing distance and no less. The assist is hidden,
    # so no frame is drawn meanwhile.
    Scenario: The car keeps its distance and no two cars overlap
      When the property "visible" of "assist" is set to false
      And the method "goTo" of "car" is called with 436
      And the user clicks the "button" "D"
      And 60 seconds pass
      Then the property "world.closest" of "car" is at least 4.5
      And the property "world.closest" of "car" is at most 10
      And the property "world.overlaps" of "car" is 0

    Scenario Outline: The map, the assist and the status bar name the same street
      When the method "goTo" of "car" is called with <metres>
      Then the property "street" of "navPanel" is "<street>"
      And the property "street" of "assist" is "<street>"
      And the property "text" of "statusStreet" is "<street>"

      Examples:
        | metres | street       |
        | 500    | Kiln Street  |
        | 2000   | Ember Avenue |
        | 2200   | Copper Line  |

    Scenario: Parked, the assist draws no frames
      Then the property "running" of "assistFrames" is false

    Scenario: Moving, the assist draws the road between the drive's steps
      When the user clicks the "button" "D"
      And 1500 milliseconds pass
      Then the property "frac" of "assist" is at least 0.2

    # The assist is a 3D scene: one camera chases this car from the road
    # behind it, and the road, its lanes and the traffic stand in the
    # scene where logic/road.ts puts them, so the camera alone decides
    # where each is drawn and how large. "measure" asks the view itself
    # where it draws points of the scene (View3D.mapFrom3DScene): this
    # car's rear wheels and the lines of its lane, and for each car the
    # middle of the end it shows, where it meets the road, and that end's
    # corners.
    Scenario: This car sits in its lane, low in the view
      When the method "goTo" of "car" is called with 436
      And the user clicks the "button" "D"
      And 3 seconds pass
      And the method "measure" of "assist" is called
      Then the property "seen.ownInLane" of "assist" is true
      And the property "seen.ownLow" of "assist" is at least 0.75
      And the property "seen.ownLow" of "assist" is at most 1

    # A car on the road is drawn on it: its foot between the road's edges
    # as the camera draws them at that depth. One the assist has seen
    # ahead, 15 m to 140 m from the camera, is drawn inside the view.
    Scenario: Every car touches the road and stays inside the view
      When the method "goTo" of "car" is called with 436
      And the user clicks the "button" "D"
      And 3 seconds pass
      And the method "measure" of "assist" is called
      Then the property "seen.cars" of "assist" is at least 2
      And the property "seen.offRoad" of "assist" is 0
      And the property "seen.outOfView" of "assist" is 0

    # A car is 2 m wide and its lane 3.5 m, so the end a car shows is 0.57
    # of its lane at that depth, near or far; the further a car is, the
    # smaller it is drawn.
    Scenario: Cars shrink with distance, at the scale of their lanes
      When the method "goTo" of "car" is called with 436
      And the user clicks the "button" "D"
      And 3 seconds pass
      And the method "measure" of "assist" is called
      Then the property "seen.sized" of "assist" is at least 2
      And the property "seen.shrinks" of "assist" is true
      And the property "seen.ratioLow" of "assist" is at least 0.52
      And the property "seen.ratioHigh" of "assist" is at most 0.62

    Scenario: In a corner this car sits in its lane
      When the method "goTo" of "car" is called with 935
      And the user clicks the "button" "D"
      And 3 seconds pass
      And the method "measure" of "assist" is called
      Then the property "seen.ownInLane" of "assist" is true

    # Halfway into the other lane, this car shares both lanes ahead, and
    # two cars stand side by side 20 m off, one in each. It follows one of
    # them, so only that one is in brackets.
    Scenario: Between two lanes the assist follows one car, not two
      When the method "goTo" of "car" is called with 300
      And the property "world" of "car" is set to {"time": 0, "seed": 1, "cars": [{"id": 1, "s": 324.5, "lateral": 1.75, "lane": 0, "speed": 0, "keen": 1, "lastS": 324.5, "lastLateral": 1.75}, {"id": 2, "s": 324.5, "lateral": 5.25, "lane": 1, "speed": 0, "keen": 1, "lastS": 324.5, "lastLateral": 5.25}], "lane": 0, "lateral": 3.5, "lastLateral": 3.5, "lastS": 300, "closest": 999, "overlaps": 0, "dwell": 0}
      Then the property "frame.gap" of "assist" is within 0.01 of 20
      And the property "frame.leads" of "assist" is 1

    # 7.49 m is 24.6 ft: the gap is turned into feet before it is rounded,
    # not rounded to 7 m and then turned.
    Scenario: In miles the gap to the car ahead is counted in feet from the metres
      When the method "goTo" of "car" is called with 300
      And the property "world" of "car" is set to {"time": 0, "seed": 1, "cars": [{"id": 1, "s": 311.99, "lateral": 5.25, "lane": 1, "speed": 0, "keen": 1, "lastS": 311.99, "lastLateral": 5.25}], "lane": 1, "lateral": 5.25, "lastLateral": 5.25, "lastS": 300, "closest": 999, "overlaps": 0, "dwell": 0}
      And the property "miles" of "car" is set to true
      Then the property "frame.gap" of "assist" is within 0.01 of 7.49
      And the property "text" of "assistGap" is "25 ft"
      When the property "miles" of "car" is set to false
      Then the property "text" of "assistGap" is "7 m"

    # Three cars in the corner ahead, in both lanes this way. On a bend
    # the lanes side by side are drawn at different depths, so a car
    # measured against any lane but its own falls outside its lines and is
    # drawn at another lane's scale.
    Scenario: In a corner every car is drawn in its own lane, at its lane's scale
      When the method "goTo" of "car" is called with 935
      And the property "world" of "car" is set to {"time": 0, "seed": 1, "cars": [{"id": 1, "s": 955, "lateral": 1.75, "lane": 0, "speed": 3, "keen": 1, "lastS": 955, "lastLateral": 1.75}, {"id": 2, "s": 968, "lateral": 5.25, "lane": 1, "speed": 3, "keen": 1, "lastS": 968, "lastLateral": 5.25}, {"id": 3, "s": 982, "lateral": 1.75, "lane": 0, "speed": 3, "keen": 1, "lastS": 982, "lastLateral": 1.75}], "lane": 1, "lateral": 5.25, "lastLateral": 5.25, "lastS": 935, "closest": 999, "overlaps": 0, "dwell": 0}
      And the user clicks the "button" "D"
      And 3 seconds pass
      And the method "measure" of "assist" is called
      Then the property "seen.cars" of "assist" is at least 2
      And the property "seen.outOfLane" of "assist" is 0
      And the property "seen.sized" of "assist" is at least 2
      And the property "seen.ratioLow" of "assist" is at least 0.52
      And the property "seen.ratioHigh" of "assist" is at most 0.62

    # The road is drawn as a surface, not as its outlines: asphalt in
    # bands that fade with distance, the lane markings painted on it, and
    # the houses by it as filled blocks, each kind a mesh of triangles.
    Scenario: The road is a surface with its markings on it, and the houses are blocks
      When the method "goTo" of "car" is called with 436
      And the user clicks the "button" "D"
      And 3 seconds pass
      Then the property "meshes.asphalt.near.length" of "assist" is at least 90
      And the property "meshes.asphalt.far.length" of "assist" is at least 90
      And the property "meshes.paint.near.length" of "assist" is at least 90
      And the property "meshes.walls.mid.length" of "assist" is at least 18
      And the property "meshes.roofs.mid.length" of "assist" is at least 18

    # The limit, the gap and the next turn are read beside the scene, in
    # the band below it, so nothing drawn in the scene is behind them.
    Scenario: The limit, the gap and the next turn stay clear of the scene
      When the method "goTo" of "car" is called with 436
      And the user clicks the "button" "D"
      And 3 seconds pass
      Then the property "visible" of "assistGap" is true
      And the property "overlayClear" of "assist" is true

  Rule: With reduced motion the road still moves, and leans less

    # Reduced motion reduces the movement: the view leans a quarter as
    # far into a corner, and the road still runs on between steps.
    Scenario: With reduced motion the road still moves and leans less
      Given the system setting "reduced motion" is true
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the method "goTo" of "car" is called with 935
      And the user clicks the "button" "D"
      And 3500 milliseconds pass
      Then the property "frac" of "assist" is at least 0.2
      And the property "bank" of "assist" is at most 1.25

  Rule: Settings change the look and the glow

    Background:
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      And the user clicks the "button" "Settings"

    Scenario: The cockpit starts dark and turns light
      Then the property "look" of "theme" is "dark"
      When the user clicks the "button" "Light"
      Then the property "dark" of "theme" is false

    Scenario: The glow can be turned off
      Then the property "bloom" of "theme" is true
      When the user clicks the "button" "Off"
      Then the property "bloom" of "theme" is false

    Scenario: The cluster shows this car in 3D, and its glow follows the setting
      Then the object "chaseCar" is exposed as an "image" named "The road ahead, and your car on it"
      And the property "bloom" of "chaseCar" is true
      When the user clicks the "button" "Off"
      Then the property "bloom" of "chaseCar" is false

  Rule: The clock wakes once a minute, on the minute

    # The dials' springs settle in the first moments after the load and the
    # resize; after that only the clock's step at 17:58:00 is scheduled, so
    # the rest of the minute wakes nothing and the next minute is one wake.
    Scenario: The clock shows the minute it is, and turns at the start of the next
      Given the system clock reads "2026-10-11T17:57:09Z"
      When "Main.ljos" is loaded
      And the property "width" of "cockpit" is set to 400
      And the property "height" of "cockpit" is set to 225
      Then the property "text" of "clock" is "17:57"
      When 5 seconds pass
      And the application's wakes are counted
      And 45 seconds pass
      Then the property "text" of "clock" is "17:57"
      And the application woke at most 0 times since its wakes were counted
      When 1 second passes
      Then the property "text" of "clock" is "17:58"
      When the application's wakes are counted
      And 60 seconds pass
      Then the property "text" of "clock" is "17:59"
      And the application woke at most 1 time since its wakes were counted
