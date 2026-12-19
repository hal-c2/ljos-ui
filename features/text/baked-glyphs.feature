# Sources:
#   docs/research/16-small-devices.md ("Baked glyphs")
#   docs/ARCHITECTURE.md (goal 1, principle 9)
#   https://learn.microsoft.com/en-us/typography/opentype/spec/glyf
#   https://learn.microsoft.com/en-us/typography/opentype/spec/hmtx
#   https://learn.microsoft.com/en-us/typography/opentype/spec/gpos
# `ljos glyphs` is Ljós's own: Qt has nothing to compare it with. What the
# runner cannot observe is in Rust tests of crates/ljos_glyphs_bake: that
# the baked layout places every glyph and breaks every line as the full
# engine does, that its pixels agree with the full path's within the
# stated tolerance, and that a character the bake lacks is drawn as the
# font's replacement and counted (tests/it/conformance.rs, picture.rs).

@ljos-only @headless
Feature: Glyphs baked for a device that lays text out with no shaper
  A device with no operating system has no room for a shaper, a font
  file's tables or an outline rasterizer. `ljos glyphs` bakes what a
  program shows ahead of time: the characters its strings, catalogues and
  formatting write, in the default style and in every style its `font`
  groups write, each drawn from its outline and measured as the full
  engine measures it, into one read-only file the device reads in place.
  A style the program computes while it runs cannot be known, and is an
  error naming where it is written, unless the author names the styles
  to bake.

  Rule: The bake holds the styles the program writes

    Scenario: The default style and each written style are baked
      Given the file "Main.ljos":
        """ljos
        Column {
            Text { text: "Hello" }
            Text {
                text: "Big"
                font.pixelSize: 20
                font.bold: true
            }
        }
        """
      When the author runs "ljos glyphs . --out glyphs.bin"
      Then the command exits with status 0
      And the command's output mentions "face the default family 12 px, weight 400: "
      And the command's output mentions "face the default family 20 px, weight 700: "
      And the command's output mentions "bake "
      And the command's output mentions "wrote glyphs.bin"

    Scenario: A size written in points is baked in the pixels the runtime draws it at
      Given the file "Main.ljos":
        """ljos
        Text {
            text: "Ten points"
            font.pointSize: 10
            font.italic: true
        }
        """
      When the author runs "ljos glyphs . --out glyphs.bin"
      Then the command exits with status 0
      And the command's output mentions "face the default family 13 px, weight 400, italic: "

  Rule: A style the bake cannot know is a build-time diagnostic

    Scenario: A computed size is an error naming its file and line
      Given the file "Main.ljos":
        """ljos
        Column {
            property int big: 30
            Text {
                text: "a"
                font.pixelSize: big
            }
        }
        """
      When the author runs "ljos glyphs . --out glyphs.bin"
      Then the command exits with status 1
      And the command's output mentions "Main.ljos:5:"
      And the command's output mentions "error: a font computed while the program runs"
      And the project has no "glyphs.bin"

    Scenario: Naming the styles to bake turns the error into a warning
      Given the file "Main.ljos":
        """ljos
        Column {
            property int big: 30
            Text {
                text: "a"
                font.pixelSize: big
            }
        }
        """
      When the author runs "ljos glyphs . --out glyphs.bin --style 30:700"
      Then the command exits with status 0
      And the command's output mentions "warning: a font computed while the program runs"
      And the command's output mentions "face the default family 30 px, weight 700: "

    Scenario: A family no font has is baked in the engine's fallback, with a warning
      Given the file "Main.ljos":
        """ljos
        Text {
            text: "a"
            font.family: "No Such Family"
        }
        """
      When the author runs "ljos glyphs . --out glyphs.bin"
      Then the command exits with status 0
      And the command's output mentions "warning: no font of the family \"No Such Family\""

  Rule: What the bake cannot draw as the full engine does, it says

    Scenario: A character no font draws is named
      Given the file "Main.ljos":
        """ljos
        Text { text: "a中" }
        """
      When the author runs "ljos glyphs . --out glyphs.bin --report"
      Then the command exits with status 0
      And the command's output mentions "not one glyph: U+4E2D"
      And the command's output mentions "show as the replacement"

    Scenario: A size too large to bake is left out, and said where it is written
      Given the file "Main.ljos":
        """ljos
        Column {
            Text { text: "a" }
            Text {
                text: "b"
                font.pixelSize: 100000
                font.bold: true
            }
        }
        """
      When the author runs "ljos glyphs . --out glyphs.bin"
      Then the command exits with status 0
      And the command's output mentions "Main.ljos:5:"
      And the command's output mentions "warning: a font size of 100000 px is larger than a glyph bake draws"
      And the command's output mentions "face the default family 12 px, weight 400: "
      And the command's output does not mention "weight 700"
