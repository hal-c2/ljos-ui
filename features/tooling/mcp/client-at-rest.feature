# Sources:
#   docs/ARCHITECTURE.md principle 6 and section 19.7
#   https://modelcontextprotocol.io/specification/2025-11-25/basic/transports (Streamable HTTP)
#   https://www.rfc-editor.org/rfc/rfc9112#section-9.3 (a connection is kept between requests)
# The inspector is a Ljós extension: Qt has nothing to compare it with.

@ljos-only @headless
Feature: A client that asks nothing costs the application nothing
  An agent's client keeps its connection to the inspector between calls,
  often for as long as the application runs. The inspector's thread
  sleeps until the client asks again, as every other thread of an
  application at rest does.

  # Longer than a request may take to come in, so that a connection that is
  # timed while it rests is seen to wake the inspector.
  Scenario: A client stays connected between two calls
    Given the file "Main.qml":
      """qml
      import QtQuick
      Rectangle { width: 200; height: 100; color: "#3366cc" }
      """
    When the author starts "ljos run Main.qml --headless --mcp=inspect"
    And the agent calls the tool "app_watch" with:
      """json
      {"until_asleep": true}
      """
    Then the answer's "/rest/asleep" is true
    When a client calls the started application's inspector on a connection it keeps open
    And the wakes of the application's threads are counted
    And 6000 milliseconds pass
    Then the window's thread woke at most 0 times since the wakes were counted
    And no thread but the window's woke since they were counted
    And the client is answered again on that connection
