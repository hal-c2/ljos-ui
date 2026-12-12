# Sources:
#   docs/ARCHITECTURE.md (principle 9: what a host builds on is general)
#   features/items/canvas-context.feature (strokeText fills and strokes these outlines)
#   https://github.com/hal-c2/ljos-charts/issues/3 (axis labels a chart turns)

@ljos-only
Feature: A glyph run's outlines, for text a module crate turns or strokes
  A display list draws a glyph run upright. A module crate that draws text
  another way (a chart's slanted axis labels, text stroked or warped) asks
  for the run's outlines as one path and draws that path instead. The path
  lies where the run is drawn when it is placed at the same point, so text
  drawn either way sits in the same place. A glyph with no ink, such as a
  space, has no outline.

  Scenario: A run's outlines lie where its ink is drawn
    Then the outlines of "Ljós charts" at 40 pixels placed at 10, 50 cover the ink it is drawn with there

  Scenario: A space has no outline
    Then the outlines of " " at 40 pixels are empty
