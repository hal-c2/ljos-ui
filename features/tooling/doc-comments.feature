# Sources:
#   docs/DIALECT.md (§4.26: doc comments are metadata; §5.1: doc-detached, doc-tag, doc-style, doc-missing)
#   https://jsdoc.app/tags-param
#   https://jsdoc.app/tags-deprecated
#   https://spec.commonmark.org/
# Qt's QML keeps no description of a member: there is nothing to compare with.

@ljos-only @headless @backlog
Feature: A `///` comment is its declaration's description
  A `///` comment directly before a property, a signal, a function, an
  enum, an inline component or a file's root object describes it. The
  type description, `ljos lsp`, the MCP tools, the Observer and the
  generated `.d.ts` all show the same text.

  Rule: Every tool shows the description

    Scenario: The generated declarations carry it as JSDoc
      Given the file "Dial.ljos":
        """ljos
        /// A dial that shows a level between 0 and 1.
        Item {
          /// How full the dial is, from 0 to 1.
          property real level: 0
          /// The user let go at a new level.
          /// @param level the level the dial was left at
          signal released(level: real)
          /// @deprecated use `level`
          property real value: level
        }
        """
      When the author runs "ljos types --dts Dial.ljos"
      Then the command prints:
        """
        /** A dial that shows a level between 0 and 1. */
        export interface Dial extends Ljos_Ui_Item {
          /** How full the dial is, from 0 to 1. */
          level: number;
          /** @deprecated use `level` */
          value: number;
          /**
           * The user let go at a new level.
           * @param level the level the dial was left at
           */
          released(level: number): void;
        }
        """

    Scenario: The MCP tools give a member's summary
      Given the authoring tools are connected
      And the file "Dial.ljos":
        """ljos
        Item {
          /// How full the dial is, from 0 to 1.
          ///
          /// A value outside the range is clamped.
          property real level: 0
        }
        """
      When the agent calls the tool "type_describe" with:
        """json
        { "type": "Dial" }
        """
      Then the answer's "/members/level/summary" is "How full the dial is, from 0 to 1."
      And the answer's "/members/level/description" is "How full the dial is, from 0 to 1.\n\nA value outside the range is clamped."

    Scenario: A native type's Rust doc comment is its description
      When the author runs "ljos types --json --type Rectangle"
      Then the command prints:
        """
        {"type":"Rectangle","summary":"A filled, optionally rounded and bordered rectangle."}
        """

  Rule: The checker holds doc comments to their form

    Scenario: A doc comment a blank line keeps from its declaration is a warning
      Given the file "Dial.ljos":
        """ljos
        Item {
          /// How full the dial is.

          property real level: 0
        }
        """
      When the files are checked
      Then the check reports:
        """
        Dial.ljos:2:3: warning: a `///` comment describes the declaration right after it; a blank line keeps this one from `level` [doc-detached]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A JSDoc block in a `.ljos` file is a warning whose fix writes `///`
      Given the file "Dial.ljos":
        """ljos
        Item {
          /** How full the dial is. */
          property real level: 0
        }
        """
      When the files are checked
      Then the check reports:
        """
        Dial.ljos:2:3: warning: a `.ljos` file describes a declaration with `///` lines [doc-style]
        1 files, 0 errors, 1 warnings
        """

    Scenario: A tag other than param, deprecated and example is a warning
      Given the file "Dial.ljos":
        """ljos
        Item {
          /// How full the dial is.
          /// @since 2.1
          property real level: 0
        }
        """
      When the files are checked
      Then the check reports:
        """
        Dial.ljos:3:7: warning: `@since` is not a tag Ljós reads; it reads `@param`, `@deprecated` and `@example` [doc-tag]
        1 files, 0 errors, 1 warnings
        """

  Rule: Migrating to `.ljos` keeps a comment's text as `///` lines

    Scenario: A QDoc block before a property becomes `///` lines
      Given the file "Dial.qml":
        """qml
        import Ljos.Ui
        Item {
            /*!
             * How full the dial is, from 0 to 1.
             */
            property real level: 0
        }
        """
      When the author runs "ljos migrate --write ."
      Then the file "Dial.ljos" is:
        """ljos
        Item {
            /// How full the dial is, from 0 to 1.
            property real level: 0
        }
        """
