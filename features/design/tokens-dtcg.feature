# Sources:
#   https://www.designtokens.org/tr/2025.10/format/ (Design Tokens Format Module 2025.10)
#   https://www.designtokens.org/tr/2025.10/color/ (Design Tokens Color Module 2025.10)
#   docs/theme.md (the theme file's contract)
# Design Tokens are a Ljós extension: Qt has nothing to compare them with.

@ljos-only @headless
Feature: A theme as Design Tokens for design tools
  `ljos design tokens export` writes a theme file as Design Tokens, the
  JSON format of the W3C Design Tokens Community Group (2025.10), so a
  design tool reads the roles a theme sets; `ljos design tokens import`
  reads such a file back as a theme file. The groups are the singletons
  of Ljos.Design and the tokens their roles: a colour is a `color` token
  (a group of `light`, `dark`, `lightHigh` and `darkHigh` tokens when it
  differs between them), a size or a radius a `dimension` in px, a
  duration a `duration` in ms, a weight a `fontWeight` and a curve a
  `cubicBezier`. A curve of more than one segment, which DTCG has no
  type for, is kept whole in the token's `$extensions` under
  `dev.ljos`.

  What a design tool writes is read as well: a group's `$type`,
  references (`{palette.purple}`) to tokens anywhere in the file, a
  size in seconds or a dimension written as `"20px"`. A token Ljós
  cannot read, or a role the module does not have, is refused with its
  name and where it is, as a theme file is, and nothing is written. A
  theme taken through Design Tokens and back is the theme it was.

  Scenario: A theme exports as DTCG JSON
    Given the file "theme.json" without its indentation:
      """json
      {
        "Colors": {
          "seedHue": 30,
          "accent": { "light": "#6a1b9a", "dark": "#ce93d8" },
          "scrim": "#80000000"
        },
        "Corners": { "medium": 10 },
        "Typography": { "bodyWeight": 500 },
        "Motion": { "enterPanel": 220, "easeOut": [0.2, 0, 0, 1, 1, 1] }
      }
      """
    When the author runs "ljos design tokens export theme.json --out theme.tokens.json"
    Then the command exits with status 0
    And the JSON file "theme.tokens.json" has "/Colors/seedHue/$type" equal to "number"
    And the JSON file "theme.tokens.json" has "/Colors/seedHue/$value" equal to 30
    And the JSON file "theme.tokens.json" has "/Colors/accent/$type" equal to "color"
    And the JSON file "theme.tokens.json" has "/Colors/accent/light/$value/colorSpace" equal to "srgb"
    And the JSON file "theme.tokens.json" has "/Colors/accent/light/$value/components" equal to [0.4157, 0.1059, 0.6039]
    And the JSON file "theme.tokens.json" has "/Colors/accent/light/$value/hex" equal to "#6a1b9a"
    And the JSON file "theme.tokens.json" has "/Colors/accent/dark/$value/hex" equal to "#ce93d8"
    And the JSON file "theme.tokens.json" has "/Colors/scrim/$value/alpha" equal to 0.502
    And the JSON file "theme.tokens.json" has "/Colors/scrim/$value/hex" equal to "#000000"
    And the JSON file "theme.tokens.json" has "/Corners/medium/$type" equal to "dimension"
    And the JSON file "theme.tokens.json" has "/Corners/medium/$value/value" equal to 10
    And the JSON file "theme.tokens.json" has "/Corners/medium/$value/unit" equal to "px"
    And the JSON file "theme.tokens.json" has "/Typography/bodyWeight/$type" equal to "fontWeight"
    And the JSON file "theme.tokens.json" has "/Typography/bodyWeight/$value" equal to 500
    And the JSON file "theme.tokens.json" has "/Motion/enterPanel/$type" equal to "duration"
    And the JSON file "theme.tokens.json" has "/Motion/enterPanel/$value/value" equal to 220
    And the JSON file "theme.tokens.json" has "/Motion/enterPanel/$value/unit" equal to "ms"
    And the JSON file "theme.tokens.json" has "/Motion/easeOut/$type" equal to "cubicBezier"
    And the JSON file "theme.tokens.json" has "/Motion/easeOut/$value" equal to [0.2, 0, 0, 1]

  Scenario: A DTCG file with an unknown role is refused with its name
    Given the file "brand.tokens.json" without its indentation:
      """json
      {
        "Colors": {
          "acent": { "$type": "color", "$value": "#6a1b9a" }
        }
      }
      """
    When the author runs "ljos design tokens import brand.tokens.json --out theme.json"
    Then the command exits with status 1
    And the command's output mentions "brand.tokens.json:3:5: Colors has no role \"acent\""
    And the project has no "theme.json"

  Scenario Outline: A token Ljós cannot read is refused where it is
    Given the file "brand.tokens.json" without its indentation:
      """json
      {
        "Spacing": {
          <token>
        }
      }
      """
    When the author runs "ljos design tokens import brand.tokens.json --out theme.json"
    Then the command exits with status 1
    And the command's output mentions "brand.tokens.json:3:"
    And the command's output mentions "<error>"
    And the project has no "theme.json"

    Examples:
      | token                                                                    | error                                                       |
      | "md": { "$type": "dimension", "$value": { "value": 1, "unit": "rem" } }  | Spacing.md: "rem" is not a unit a theme takes; give px      |
      | "md": { "$type": "color", "$value": "#6a1b9a" }                          | Spacing.md is a dimension token, not color                  |
      | "md": { "$value": "{Spacing.huge}" }                                     | Spacing.md: {Spacing.huge} names no token                   |
      | "md": { "$value": "{Spacing.md}" }                                       | Spacing.md: the reference {Spacing.md} comes back to itself |
      | "md": { "$type": "dimension", "$value": { "value": 2.5, "unit": "px" } } | Spacing.md is a whole number at least 0, not 2.5            |
      | "md": { "$type": "dimension", "$value": "2.0000001px" }                  | Spacing.md is a whole number at least 0, not 2.0000001      |

  Scenario: A design tool's references, group types and units are read
    Given the file "brand.tokens.json" without its indentation:
      """json
      {
        "$description": "Brand tokens from a design tool",
        "palette": {
          "$type": "color",
          "purple": {
            "$value": { "colorSpace": "srgb", "components": [0.4157, 0.1059, 0.6039], "hex": "#6a1b9a" }
          }
        },
        "Colors": {
          "accent": { "$value": "{palette.purple}" }
        },
        "Spacing": {
          "$type": "dimension",
          "md": { "$value": "20px" }
        },
        "Motion": {
          "enterPanel": { "$type": "duration", "$value": { "value": 0.2, "unit": "s" } }
        }
      }
      """
    When the author runs "ljos design tokens import brand.tokens.json --out theme.json"
    Then the command exits with status 0
    And the JSON file "theme.json" has "/Colors/accent" equal to "#6a1b9a"
    And the JSON file "theme.json" has "/Spacing/md" equal to 20
    And the JSON file "theme.json" has "/Motion/enterPanel" equal to 200

  # A token with no type of its own takes the type of what it refers to,
  # through every alias, whatever the groups the aliases sit in say; and
  # a group's own token is `$root`, as DTCG 2025.10 names it.
  Scenario: A reference reads through aliases and a group's root token
    Given the file "brand.tokens.json" without its indentation:
      """json
      {
        "Colors": {
          "$type": "color",
          "accent": { "$value": "{numbers.alias}" },
          "link": { "$value": "{brand.$root}" }
        },
        "numbers": {
          "$type": "number",
          "alias": { "$value": "{blue.500}" }
        },
        "blue": {
          "500": { "$type": "color", "$value": "#1d4ed8" }
        },
        "brand": {
          "$type": "color",
          "$root": { "$value": "#6a1b9a" }
        }
      }
      """
    When the author runs "ljos design tokens import brand.tokens.json --out theme.json"
    Then the command exits with status 0
    And the JSON file "theme.json" has "/Colors/accent" equal to "#1d4ed8"
    And the JSON file "theme.json" has "/Colors/link" equal to "#6a1b9a"

  # A design tool's palette is the author's to change: a pair too faint
  # to read is told, and the theme is written all the same. An
  # application refuses that theme until the author changes it
  # (features/design/theme.feature).
  Scenario: A colour too faint to read is told and the theme written all the same
    Given the file "brand.tokens.json" without its indentation:
      """json
      {
        "Colors": {
          "text": { "$type": "color", "$value": "#c0c0c0" }
        }
      }
      """
    When the author runs "ljos design tokens import brand.tokens.json --out theme.json"
    Then the command exits with status 0
    And the command's output mentions "warning: brand.tokens.json:3:5: Colors.text on canvas is 1.72:1 in light; text needs 4.5:1"
    And the JSON file "theme.json" has "/Colors/text" equal to "#c0c0c0"

  Scenario: A group no role refers to is refused, so a misspelt singleton is told
    Given the file "brand.tokens.json" without its indentation:
      """json
      {
        "Colours": {
          "accent": { "$type": "color", "$value": "#6a1b9a" }
        }
      }
      """
    When the author runs "ljos design tokens import brand.tokens.json --out theme.json"
    Then the command exits with status 1
    And the command's output mentions "brand.tokens.json:2:3: Ljos.Design has no singleton \"Colours\""

  # The corners were the group `Shape` until the singleton hid the
  # `Shape` of QtQuick.Shapes (#991): a file that has it is read for one
  # more release, with a warning that names the new name, and written
  # with the new one.
  Scenario: The old name of the corners is read with a warning and written as Corners
    Given the file "theme.json" without its indentation:
      """json
      {
        "Shape": { "medium": 10 }
      }
      """
    And the file "brand.tokens.json" without its indentation:
      """json
      {
        "Shape": { "small": { "$type": "dimension", "$value": { "value": 3, "unit": "px" } } }
      }
      """
    When the author runs "ljos design tokens export theme.json --out theme.tokens.json"
    Then the command exits with status 0
    And the command's output mentions "warning: theme.json:2:3: \"Shape\" is now \"Corners\": rename the group to \"Corners\" (\"Shape\" is read until the next release)"
    And the JSON file "theme.tokens.json" has "/Corners/medium/$value/value" equal to 10
    When the author runs "ljos design tokens import brand.tokens.json --out brand.json"
    Then the command exits with status 0
    And the command's output mentions "warning: brand.tokens.json:2:3: \"Shape\" is now \"Corners\""
    And the JSON file "brand.json" has "/Corners/small" equal to 3

  Scenario: A theme comes back from Design Tokens as it was
    Given the file "theme.json" without its indentation:
      """json
      {
        "Colors": {
          "accent": { "light": "#6a1b9a", "dark": "#ce93d8", "darkHigh": "#f3e5f5" },
          "scrim": "#80000000",
          "seedHue": 30.5
        },
        "Spacing": { "unit": 5 },
        "Corners": { "small": 2, "full": 9999 },
        "Typography": { "bodySize": 15, "bodyWeight": 500 },
        "Motion": {
          "press": 90,
          "pressScale": 0.97,
          "drawer": [0.3, 0, 0.2, 0.5, 0.5, 0.6, 0.4, 0.7, 0.2, 1, 1, 1]
        }
      }
      """
    When the author runs "ljos design tokens export theme.json --out theme.tokens.json"
    And the author runs "ljos design tokens import theme.tokens.json --out again.json"
    Then the command exits with status 0
    And the JSON file "again.json" has "/Colors/accent/light" equal to "#6a1b9a"
    And the JSON file "again.json" has "/Colors/accent/dark" equal to "#ce93d8"
    And the JSON file "again.json" has "/Colors/accent/darkHigh" equal to "#f3e5f5"
    And the JSON file "again.json" has "/Colors/scrim" equal to "#80000000"
    And the JSON file "again.json" has "/Colors/seedHue" equal to 30.5
    And the JSON file "again.json" has "/Spacing/unit" equal to 5
    And the JSON file "again.json" has "/Corners/small" equal to 2
    And the JSON file "again.json" has "/Corners/full" equal to 9999
    And the JSON file "again.json" has "/Typography/bodySize" equal to 15
    And the JSON file "again.json" has "/Typography/bodyWeight" equal to 500
    And the JSON file "again.json" has "/Motion/press" equal to 90
    And the JSON file "again.json" has "/Motion/pressScale" equal to 0.97
    And the JSON file "again.json" has "/Motion/drawer" equal to [0.3, 0, 0.2, 0.5, 0.5, 0.6, 0.4, 0.7, 0.2, 1, 1, 1]
