# Sources:
#   docs/ARCHITECTURE.md section 19.8
#   docs/research/10-mcp.md M8
#   https://modelcontextprotocol.io/specification/2025-11-25/server/tools
# An application's own MCP tools are a Ljós extension: Qt has nothing to
# compare them with.

@ljos-only @headless
Feature: An application's tool is offered while its object lives
  An `McpTool` is offered from when its object is complete until the
  object goes: a tool made by a `Loader` is offered while the Loader holds
  it, and not once it has let it go. A client that stays connected is told
  when the tools change, so it lists them again without asking on a timer.

  Scenario: A tool whose object is gone is no longer offered
    Given the QML:
      """ljos
      import Ljos.Mcp
      import Ljos.Ui
      Item {
        id: root; objectName: "root"
        property bool open: true
        Loader {
          active: root.open
          component: McpTool {
            name: "save"
            description: "Saves the document."
            call: (args: {}): boolean => true
          }
        }
      }
      """
    And the inspector is connected with the capabilities "app"
    Then the agent is offered the tools "save"
    When the property "open" of "root" is set to false
    Then the agent is told the tools changed
    When the agent lists the tools again
    Then the agent is offered no tools
    When the property "open" of "root" is set to true
    Then the agent is told the tools changed
    When the agent lists the tools again
    Then the agent is offered the tools "save"
