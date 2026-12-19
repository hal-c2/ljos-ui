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

  # The local clock is the time zone's, as the device or the host says it:
  # a program with scripts and one without read it the same.
  Rule: Local time is read in the time zone

    Scenario: A script reads an instant's local fields in the time zone
      Given the system clock reads "2026-12-31T18:29:58.500Z"
      And the time zone is UTC+05:30
      And the QML:
        """ljos
        import Ljos.Ui
        import Ljos.Core
        Item {
          objectName: "root"
          property string local: {
            const l = Clock.now(Clock.Resolution.Second).local
            return `${l.year}-${l.month}-${l.day} ${l.hours}:${l.minutes}:${l.seconds} ${l.dayOfWeek}`
          }
        }
        """
      Then the property "local" of "root" is "2026-11-31 23:59:58 4"
      When 2 seconds pass
      Then the property "local" of "root" is "2027-0-1 0:0:0 5"

  # Compiled ahead of time, `Clock.now`, `Instant.of`, an instant's `ms`
  # and its local fields are native code: nothing of them needs a
  # JavaScript engine, so a program built without one keeps time.
  Rule: The clock compiled ahead of time needs no JavaScript engine

    Background:
      Given the system clock reads "2026-12-31T18:29:58.500Z"
      And the time zone is UTC+05:30
      And the files are compiled ahead of time
      And the program is built without the JavaScript engine
      And the file "Main.ljos":
        """ljos
        import Ljos.Core
        Object {
          id: root
          objectName: "root"
          property bool reading: true
          readonly property real second: root.reading ? Clock.now(Clock.Resolution.Second).ms : 0
          readonly property real minute: root.reading ? Clock.now(Clock.Resolution.Minute).ms : 0
          readonly property int year: Instant.of(root.second).local.year
          readonly property int month: Instant.of(root.second).local.month
          readonly property int day: Instant.of(root.second).local.day
          readonly property int weekday: Instant.of(root.second).local.dayOfWeek
          readonly property int hours: Instant.of(root.second).local.hours
          readonly property int minutes: Instant.of(root.second).local.minutes
          readonly property int seconds: Instant.of(root.second).local.seconds
        }
        """
      When "Main.ljos" is loaded

    # 18:29:58.500 UTC is 23:59:58.500 at UTC+05:30, on a Thursday.
    Scenario: The compiled clock is the time at the start of its step, in local fields
      Then the program carries no JavaScript engine
      And the property "second" of "root" is 1798741798000
      And the property "minute" of "root" is 1798741740000
      And the property "year" of "root" is 2026
      And the property "month" of "root" is 11
      And the property "day" of "root" is 31
      And the property "weekday" of "root" is 4
      And the property "hours" of "root" is 23
      And the property "minutes" of "root" is 59
      And the property "seconds" of "root" is 58

    Scenario: The compiled clock's local time rolls over the day, the month and the year
      When 2 seconds pass
      Then the property "minute" of "root" is 1798741800000
      And the property "year" of "root" is 2027
      And the property "month" of "root" is 0
      And the property "day" of "root" is 1
      And the property "weekday" of "root" is 5
      And the property "hours" of "root" is 0
      And the property "minutes" of "root" is 0
      And the property "seconds" of "root" is 0
      And the program carries no JavaScript engine

    # Ten second steps, and the minute's at 18:30:00 among them.
    Scenario: The compiled clock wakes the application once a step and no more
      When the application's wakes are counted
      And 10 seconds pass
      Then the property "second" of "root" is 1798741808000
      And the property "seconds" of "root" is 8
      And the application woke at most 11 times since its wakes were counted

    Scenario: A compiled clock nobody reads wakes nothing after its step
      When the property "reading" of "root" is set to false
      And 60 seconds pass
      Then the application has nothing scheduled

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
