# Sources:
#   docs/DIALECT.md (§4.3 Ljos.Core, §4.15 time, dates and durations)
#   docs/ARCHITECTURE.md (rule 6: nothing polls)

# `Clock` and `Instant` are Ljos.Core's: Qt has none to compare them with,
# and what an application has scheduled is Ljós's own to say.
@ljos-only
Feature: The time as a value a binding reads
  `Clock.now(resolution)` is the time, at the start of the step it is in,
  as an `Instant`. A binding that reads it is read again when the clock
  reaches its next step, and at no other time: nothing wakes for a clock
  nobody reads. An `Instant` is a point in time, as UTC milliseconds,
  compared by its `ms` and subtracted with `since`; `Instant.parseIso`,
  `Instant.parseRfc2822` and `Instant.of` make one; the two that read
  text give `undefined` for what names no instant, which the checker makes
  a file test for, and `Instant.of` throws a RangeError for milliseconds
  that are no finite number.

  Rule: A binding on the clock follows it, step by step

    Background:
      Given the system clock reads "2026-10-11T17:57:09.250Z"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          objectName: "root"
          property bool reading: true
          property string second: reading ? Clock.now(Clock.Resolution.Second).toString() : ""
          property string minute: reading ? Clock.now(Clock.Resolution.Minute).toString() : ""
          property real hour: Clock.Resolution.Hour
          property real day: Clock.Resolution.Day
        }
        """

    Scenario: The clock is the time at the start of its step
      Then the property "second" of "root" is "2026-10-11T17:57:09.000Z"
      And the property "minute" of "root" is "2026-10-11T17:57:00.000Z"

    Scenario: A binding on the clock moves as the clock does
      When 2 seconds pass
      Then the property "second" of "root" is "2026-10-11T17:57:11.000Z"
      And the property "minute" of "root" is "2026-10-11T17:57:00.000Z"
      When 50 seconds pass
      Then the property "minute" of "root" is "2026-10-11T17:58:00.000Z"

    # From 17:57:09.250 the second's steps are 10.000 to 19.000; the
    # minute's next is 17:58:00, after these 10 s.
    Scenario: A binding on the clock wakes the application once a step and no more
      When the application's wakes are counted
      And 10 seconds pass
      Then the property "second" of "root" is "2026-10-11T17:57:19.000Z"
      And the application woke at most 10 times since its wakes were counted

    # A timer armed while the clock was read still fires once, at that
    # step: it finds no reader and arms nothing after it.
    Scenario: A clock nobody reads any more wakes nothing after its step
      When the property "reading" of "root" is set to false
      And 60 seconds pass
      Then the application has nothing scheduled

    Scenario: The resolutions are an enum of Clock's
      Then the property "hour" of "root" is 2
      And the property "day" of "root" is 3

  Rule: An application that reads no clock schedules nothing for it

    Scenario: A file that imports Ljos.Core and reads no clock is at rest
      Given the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item { property real day: Clock.Resolution.Day }
        """
      Then the application has nothing scheduled

  Rule: An Instant is a point in time, read from text or milliseconds

    Background:
      Given the system clock reads "2026-10-11T17:57:09Z"
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          objectName: "root"
          property real iso: Instant.parseIso("2026-03-01T12:00:00Z")?.ms ?? -1
          property bool notIso: Instant.parseIso("next tuesday") === undefined
          property real rfc: Instant.parseRfc2822("Sun, 01 Mar 2026 12:00:00 +0000")?.ms ?? -1
          property bool notRfc: Instant.parseRfc2822("2026-03-01") === undefined
          property string of: Instant.of(0).toString()
          property real days: Instant.of(Date.UTC(2026, 2, 4, 12)).since(Instant.of(Date.UTC(2026, 2, 1, 12))).days
          property bool before: Instant.of(1).ms < Instant.of(2).ms
          property string refused: {
            try { return Instant.of(Number.NaN).toString() }
            catch (e) { return typeof e === "object" && e !== null && "name" in e && typeof e.name === "string" ? e.name : "?" }
          }
        }
        """

    Scenario: Text in ISO 8601 or RFC 2822 is the instant it names
      Then the property "iso" of "root" is 1772366400000
      And the property "rfc" of "root" is 1772366400000

    Scenario: Text that names no instant is undefined
      Then the property "notIso" of "root" is true
      And the property "notRfc" of "root" is true

    Scenario: An instant of milliseconds is that many after the epoch
      Then the property "of" of "root" is "1970-01-01T00:00:00.000Z"

    Scenario: Milliseconds that are no finite number are no instant
      Then the property "refused" of "root" is "RangeError"

    Scenario: Instants subtract to a duration and compare by their milliseconds
      Then the property "days" of "root" is 3
      And the property "before" of "root" is true

  Rule: The checker knows the clock

    Scenario: A file that reads the clock and an instant's members checks
      Given the file "Today.ljos":
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Text {
          text: Clock.now(Clock.Resolution.Day).local.day + " " + Instant.of(0).since(Instant.of(1)).ms
        }
        """
      When the files are checked
      Then the check reports:
        """
        1 files, 0 errors, 0 warnings
        """
