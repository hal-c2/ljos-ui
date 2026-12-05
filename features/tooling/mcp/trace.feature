# Sources:
#   docs/ARCHITECTURE.md sections 6.2, 19.4 and 19.7
#   https://www.erlang.org/doc/apps/observer/observer_ug.html (Trace Overview)
#   https://www.erlang.org/doc/apps/erts/erlang.html#trace/3
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: Tracing what happens to an object over time
  Erlang's observer traces a process: from the moment it is asked, each
  message the process gets is written down with when it came, and the
  list can be read while the process goes on. An object of a QML
  application is told things the same way, by its signals and by its
  properties changing, so an agent can trace an object and read, in the
  order they happened and with the application's time, the signals it
  emitted, the properties that changed with their new values, and its end.
  Asked to, it also writes down each time a binding of the object ran
  again: what it read that changed, how long it took, and whether it gave
  the value it had, which is work done for nothing. A binding written on
  an alias is the object's, by the alias's name.
  Nothing is written down for an object that is not traced, and the list
  is bounded: the oldest give way and are counted.

  Background:
    Given the QML:
      """qml
      import QtQuick
      Item {
        id: top; objectName: "root"
        component Card: Item {
          property alias caption: label.text; property alias size: label.font.pixelSize
          Text { id: label; objectName: "label" } }
        width: 200; height: 100
        property int count: 0; property real level: 0
        property bool open: true; property string big: ""
        signal poked(int times)
        function poke() { count += 1; poked(count) }
        function many() { for (var i = 0; i < 1100; ++i) count += 1 }
        function grow() { big = "x".repeat(100000) }
        Item { objectName: "other"; property int n: 0 }
        Item { objectName: "gauge"; property int doubled: top.count * 2 }
        Item { objectName: "sign"; property bool positive: top.count > 0 }
        Rectangle { objectName: "box"; width: 10; height: 10; border.color: top.open ? "red" : "blue" }
        Card { objectName: "card"; caption: "n " + top.count; size: top.count + 10 }
        TextInput { id: field; objectName: "secret"; width: 100; height: 20; echoMode: TextInput.Password }
        Item { objectName: "mirror"; property string copy: field.text; signal said(string what)
          onCopyChanged: said("was " + copy) }
        Loader { active: top.open; sourceComponent: Item { objectName: "inner"; property int n: 0 } }
      }
      """
    And the inspector is connected

  Rule: A traced object's signals and changes are written down in order

    Scenario: Tracing an object says it is traced
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      Then the answer's "/tracing" has 1 entries
      And the answer's "/tracing/0/handle" matches "^@[0-9]+\.[0-9]+$"
      And the answer's "/tracing/0/name" is "Scenario \"root\""
      And the answer's "/tracing/0/bindings" is false
      And the answer's "/events" has 0 entries

    Scenario: A change and then a signal are written down as they happened
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 2 entries
      And the answer's "/events/0/kind" is "change"
      And the answer's "/events/0/name" is "count"
      And the answer's "/events/0/value" is 1
      And the answer's "/events/1/kind" is "signal"
      And the answer's "/events/1/name" is "poked"
      And the answer's "/events/1/args/0" is 1
      And the answer's "/events/1/object" is "Scenario \"root\""

    Scenario: An event says when it happened by the application's clock
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace"
      Then the answer's "/events/0/at_us" is at least 0
      And the answer's "/events/0/seq" is 1

    Scenario: Nothing is written down for an object that is not traced
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the property "n" of "other" is set to 3
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 0 entries

    Scenario: Nothing is written down before the trace started
      When the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      Then the answer's "/events" has 0 entries

    # An item let go of leaves its parent before it ends, as in Qt.
    Scenario: The end of a traced object is written down and it is traced no longer
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#inner"}
        """
      And the property "open" of "root" is set to false
      And the agent calls the tool "app_trace"
      Then the answer's "/events/0/name" is "parent"
      And the answer's "/events/0/value" is null
      And the answer's "/events/1/kind" is "destroyed"
      And the answer's "/tracing" has 0 entries

    # A number is written down with the digits a script prints it with,
    # which is how app_inspect shows a property's value.
    Scenario: A changed number keeps every digit it has
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the property "level" of "root" is set to 736.0003
      And the agent calls the tool "app_trace"
      Then the answer's "/events/0/name" is "level"
      And the answer's "/events/0/value" is 736.0003
      And the answer's text contains "= 736.0003"

    Scenario: A change through an alias to a member gives the member's value
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#card"}
        """
      And the property "count" of "root" is set to 2
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 2 entries
      And the answer's text contains "size = 12"
      And the answer's text contains "caption = \"n 2\""

    # A group's member has no change signal of its own; it changes all
    # the same, and its group is a part of the object already.
    Scenario: A member of a group is written down by its full name
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#box"}
        """
      And the property "open" of "root" is set to false
      And the agent calls the tool "app_trace"
      Then the answer's "/events/0/name" is "border.color"
      And the answer's "/events/0/value" is "#0000ff"
      And the answer's "/events" has 1 entries

  Rule: A traced object's bindings are written down as they run again, when asked

    Scenario: A binding that runs again says what it read that changed
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#gauge", "bindings": true}
        """
      And the property "count" of "root" is set to 2
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 2 entries
      And the answer's "/events/0/kind" is "binding"
      And the answer's "/events/0/name" is "doubled"
      And the answer's "/events/0/cause/0/object" is "Scenario \"root\""
      And the answer's "/events/0/cause/0/property" is "count"
      And the answer's "/events/0/same" is false
      And the answer's "/events/0/us" is at least 0
      And the answer's "/events/1/kind" is "change"
      And the answer's "/events/1/value" is 4
      And the answer's text contains "binding doubled ← Scenario \"root\".count"

    Scenario: A binding that gives the value it had is work for nothing
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#sign", "bindings": true}
        """
      And the property "count" of "root" is set to 2
      And the property "count" of "root" is set to 3
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 3 entries
      And the answer's "/events/1/kind" is "change"
      And the answer's "/events/2/kind" is "binding"
      And the answer's "/events/2/name" is "positive"
      And the answer's "/events/2/same" is true
      And the answer's text contains "gave the value it had"

    Scenario: A binding on an alias is written down by the alias's name
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#card", "bindings": true}
        """
      And the property "count" of "root" is set to 2
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 4 entries
      And the answer's "/events/0/kind" is "binding"
      And the answer's "/events/0/name" is "caption"
      And the answer's "/events/0/cause/0/property" is "count"
      And the answer's "/events/1/kind" is "binding"
      And the answer's "/events/1/name" is "size"
      And the answer's "/events/1/cause/0/property" is "count"
      And the answer's "/events/1/same" is false
      And the answer's "/events/3/kind" is "change"
      And the answer's "/events/3/name" is "size"
      And the answer's text contains "binding size ← Scenario \"root\".count"

    Scenario: A trace not asked for bindings writes down only what changed
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#gauge"}
        """
      And the property "count" of "root" is set to 2
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 1 entries
      And the answer's "/events/0/kind" is "change"

    Scenario: Tracing again without bindings stops writing them down
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#gauge", "bindings": true}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#gauge"}
        """
      And the property "count" of "root" is set to 2
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 1 entries
      And the answer's "/tracing/0/bindings" is false

    Scenario: Bindings without an object to trace are refused
      When the agent calls the tool "app_trace" with:
        """json
        {"bindings": true}
        """
      Then the agent is refused with "invalid_argument"

  Rule: The list is read from where the last answer ended

    Scenario: What was read already is not given again
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace"
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"since": 2}
        """
      Then the answer's "/events" has 2 entries
      And the answer's "/events/0/seq" is 3
      And the answer's "/events/0/value" is 2
      And the answer's "/next_since" is 4

    Scenario: The oldest events give way and are counted
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "many" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"max": 5}
        """
      Then the answer's "/dropped" is 100
      And the answer's "/events" has 5 entries
      And the answer's "/events/0/seq" is 101
      And the answer's "/more" is true

    Scenario: A watch is told that something was written down
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_watch" with:
        """json
        {"since": {"traces": 0}, "topics": ["traces"], "wait_ms": 50}
        """
      Then the answer's "/waited" is false
      And the answer's "/changed/0" is "traces"
      And the answer's "/counts/traces" is 2

  Rule: A trace too long for one answer goes on where the answer stopped

    # 20480 bytes is half the default budget: the answer is sent twice,
    # as data and as text, and each copy keeps to it.
    Scenario: The events that do not fit wait for the next call
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "many" of "root" is called
      And the agent calls the tool "app_trace"
      Then the answer is at most 20480 bytes
      And the answer's "/events/0/seq" is 101
      And the answer's "/more" is true
      When the agent calls the tool "app_trace" with the answer's "/next_since" as "since"
      Then the answer is at most 20480 bytes
      And the answer's "/events/0/seq" is at least 102

    Scenario: A value too large for one answer is cut inside its event
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "grow" of "root" is called
      And the agent calls the tool "app_trace"
      Then the answer is at most 20480 bytes
      And the answer's "/events/0/name" is "big"
      And the answer's "/events/0/truncated" is true
      And the answer's "/more" is false

  Rule: A trace is stopped by the agent

    Scenario: A stopped trace writes nothing more and keeps what it had
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"stop": true}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace"
      Then the answer's "/tracing" has 0 entries
      And the answer's "/events" has 2 entries

    Scenario: Stopping one object keeps the others traced
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#other"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "stop": true}
        """
      Then the answer's "/tracing" has 1 entries
      And the answer's "/tracing/0/name" is "Item \"other\""

    Scenario: A target that names nothing is refused
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#nobody"}
        """
      Then the agent is refused with "not_found"

    Scenario: More than the most events an answer holds is refused
      When the agent calls the tool "app_trace" with:
        """json
        {"max": 501}
        """
      Then the agent is refused with "invalid_argument"

  Rule: A trace a client holds ends when that client is gone

    # Each call is answered on its own, so a client is known to be there
    # only while it waits for the application with `app_watch`. A client
    # that follows the application asks again as soon as it is answered;
    # one that has not asked again within the time its last watch said it
    # would wait, and at least a second, is gone, and so are its traces.
    Scenario: A held trace lasts while its holder watches the application
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "observer"}
        """
      And the agent calls the tool "app_watch" with:
        """json
        {"since": {"traces": 0}, "topics": ["traces"], "wait_ms": 50, "holder": "observer"}
        """
      And the agent calls the tool "app_trace"
      Then the answer's "/tracing" has 1 entries

    Scenario: A held trace ends once its holder stops watching
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "observer"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#other"}
        """
      And the agent calls the tool "app_watch" with:
        """json
        {"since": {"traces": 0}, "topics": ["traces"], "wait_ms": 50, "holder": "observer"}
        """
      And the agent calls the tool "app_watch" with:
        """json
        {"since": {"traces": 0}, "topics": ["traces"], "wait_ms": 1500}
        """
      And the agent calls the tool "app_trace"
      Then the answer's "/tracing" has 1 entries
      And the answer's "/tracing/0/name" is "Item \"other\""

    Scenario: The traces of one holder are stopped together
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "observer"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#secret", "holder": "observer"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#other"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"stop": true, "holder": "observer"}
        """
      And the agent calls the tool "app_trace"
      Then the answer's "/tracing" has 1 entries
      And the answer's "/tracing/0/name" is "Item \"other\""

  Rule: A trace keeps to the names it was given, and each client reads its own

    # A client that names itself with `holder` has a ring of its own: what
    # the objects it traces are told goes there, and to no other client,
    # and goes with the client when it is gone. Traces without a holder
    # share one ring.
    Scenario: A trace keeps to the properties and signals it was given
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "names": ["poked"]}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace"
      Then the answer's "/tracing/0/names" is ["poked"]
      And the answer's "/events" has 1 entries
      And the answer's "/events/0/kind" is "signal"

    Scenario: A name the object does not have is refused
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "names": ["nothing"]}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "nothing"

    Scenario: A holder reads only what it traces
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#other", "holder": "two"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"holder": "two"}
        """
      Then the answer's "/events" has 0 entries
      And the answer's "/tracing" has 1 entries

    Scenario: Two holders of one object are each told what they asked for
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "two", "names": ["count"]}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"holder": "two"}
        """
      Then the answer's "/events" has 1 entries
      And the answer's "/events/0/name" is "count"

    Scenario: A holder that stops tracing leaves another's trace of the object
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "two"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one", "stop": true}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"holder": "two"}
        """
      Then the answer's "/events" has 2 entries

    Scenario: A holder that stopped tracing is told nothing more
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "two"}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one", "stop": true}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"holder": "one"}
        """
      Then the answer's "/tracing" has 0 entries
      And the answer's "/events" has 0 entries

    Scenario: A holder's ring keeps the newest and counts what gave way
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "one"}
        """
      And the method "many" of "root" is called
      And the agent calls the tool "app_trace" with:
        """json
        {"holder": "one", "max": 5}
        """
      Then the answer's "/dropped" is 100
      And the answer's "/events/0/seq" is 101

    Scenario: What a gone holder was told goes with it
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#root", "holder": "observer"}
        """
      And the method "poke" of "root" is called
      And the agent calls the tool "app_watch" with:
        """json
        {"since": {"traces": 0}, "topics": ["traces"], "wait_ms": 50, "holder": "observer"}
        """
      And the agent calls the tool "app_watch" with:
        """json
        {"since": {"traces": 2}, "topics": ["traces"], "wait_ms": 1500}
        """
      And the agent calls the tool "app_trace" with:
        """json
        {"holder": "observer"}
        """
      Then the answer's "/tracing" has 0 entries
      And the answer's "/events" has 0 entries

  Rule: What a field hides is not told by its trace

    # Its length is told, as the field shows as many dots. Before the text
    # come contentSizeChanged() and the field's new implicitWidth.
    Scenario: The text of a field that hides it is masked in its changes
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#secret"}
        """
      And the property "text" of "secret" is set to "hunter2"
      And the agent calls the tool "app_trace"
      Then the answer's "/events/2/name" is "text"
      And the answer's "/events/2/value" is "<redacted>"
      And the answer does not contain "hunter2"

    # Another object may copy what the field hides; the field may change or
    # let it go before the trace is read.
    Scenario: What another object copies from a hidden field is masked
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#mirror", "names": ["copy"]}
        """
      And the property "text" of "secret" is set to "hunter2"
      And the property "text" of "secret" is set to "swordfish"
      And the property "text" of "secret" is set to ""
      And the agent calls the tool "app_trace"
      Then the answer's "/events" has 3 entries
      And the answer's "/events/0/value" is "<redacted>"
      And the answer's "/events/1/value" is "<redacted>"
      And the answer's "/events/2/value" is ""
      And the answer's text contains "copy = \"<redacted>\""
      And the answer does not contain "hunter2"
      And the answer does not contain "swordfish"

    Scenario: A signal and a binding that repeat a hidden field are masked
      When the agent calls the tool "app_trace" with:
        """json
        {"target": "#mirror", "bindings": true}
        """
      And the property "text" of "secret" is set to "hunter2"
      And the property "text" of "secret" is set to ""
      And the agent calls the tool "app_trace"
      Then the answer's text contains "said(\"was <redacted>\")"
      And the answer does not contain "hunter2"
