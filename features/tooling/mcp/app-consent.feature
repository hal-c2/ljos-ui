# Sources:
#   docs/ARCHITECTURE.md sections 19.7 and 19.8
#   docs/research/10-mcp.md sections 3.7 and 3.8
#   https://modelcontextprotocol.io/specification/2025-11-25/server/tools
#     (security: "a human in the loop with the ability to deny tool
#     invocations")
# An application's own MCP tools are a Ljós extension: Qt has nothing to
# compare them with.

@ljos-only @headless
Feature: A person allows or refuses a call of a tool that asks first
  Some of what an application offers agents changes what its person cares
  about: a tool that sends, deletes or spends. An `McpTool` with `asks:
  true` runs only once the person has said yes. The application asks them
  through its `McpConsent`, whose `ask` is given the request (which tool,
  with which arguments, from which client) and gives `true` to allow it,
  at once or as a promise; anything else refuses it. A call nobody answers
  within the consent's `timeout` is refused, and the consent hears
  `withdrawn` so it can stop asking. A refused call is `consent_denied` and
  runs nothing. The `app` capability is still asked for first: consent is
  the person's say over one call, not a way in.

  Rule: Only a tool that asks asks, and it runs only once the person allows it

    Background:
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          property string asked: ""
          property bool allow: true
          McpConsent {
            ask: (request: { tool: string; arguments: { title: string }; client?: string }): boolean => {
              root.asked = `${request.client ?? "nobody"} asks ${request.tool} for ${request.arguments.title}`
              return root.allow
            }
          }
          McpTool {
            name: "rename"; asks: true; description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
          McpTool {
            name: "count"; description: "Counts the letters of the title."
            call: (args: {}): number => root.title.length
          }
        }
        """

    Scenario: The person allows the call and it runs
      Given the inspector is connected with the capabilities "app"
      When the agent, naming itself "notes-agent", calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the answer's "/title" is "Report"
      And the property "asked" of "root" is "notes-agent asks rename for Report"
      And the property "title" of "root" is "Report"

    Scenario: The person refuses the call and nothing runs
      Given the inspector is connected with the capabilities "app"
      When the property "allow" of "root" is set to false
      And the agent, naming itself "notes-agent", calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "rename"
      And the property "asked" of "root" is "notes-agent asks rename for Report"
      And the property "title" of "root" is "Untitled"

    # A client with no session names itself in each request's `_meta`, if
    # at all. One that does not is still asked about, with no `client`:
    # the dialect has no `null` to give in its place.
    Scenario: The person is asked about an agent that gave itself no name
      Given the inspector is connected with the capabilities "app"
      And the inspector is served on the loopback address
      When a client that gives itself no name calls the tool "rename" on the served inspector with:
        """json
        {"title": "Report"}
        """
      Then the client is answered
      And the property "asked" of "root" is "nobody asks rename for Report"
      And the property "title" of "root" is "Report"

    Scenario: A tool that does not ask runs without asking the person
      Given the inspector is connected with the capabilities "app"
      When the agent calls the tool "count"
      Then the answer's "/value" is 8
      And the property "asked" of "root" is ""

    Scenario: An agent without `app` is refused before the person is asked
      Given the inspector is connected
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "capability_denied"
      And the property "asked" of "root" is ""
      And the property "title" of "root" is "Untitled"

    # An agent that can click, type, set a property, run a script, write
    # the application's files or start a program can answer the dialog it
    # made the application open: its yes could not be told from the
    # person's. So the person is never asked on its behalf, whether it
    # acts through this connection or another of the same inspector.
    Scenario Outline: An agent that can act in the application is refused before the person is asked
      Given the inspector is connected with the capabilities "app, <acts>"
      When the agent, naming itself "notes-agent", calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "<acts>"
      And the property "asked" of "root" is ""
      And the property "title" of "root" is "Untitled"

      Examples:
        | acts   |
        | input  |
        | mutate |
        | eval   |
        | fs     |
        | run    |

    Scenario: An agent that can only look is still asked about
      Given the inspector is connected with the capabilities "inspect, app"
      When the agent, naming itself "notes-agent", calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the answer's "/title" is "Report"
      And the property "asked" of "root" is "notes-agent asks rename for Report"

    Scenario: A tool that does not ask still runs for an agent that can act
      Given the inspector is connected with the capabilities "app, input"
      When the agent calls the tool "count"
      Then the answer's "/value" is 8

  Rule: The person may answer later, and a consent that throws refuses

    # The arguments were checked against the schema the tool was listed
    # with. While the person decides, the application may ask for more:
    # a yes then runs the tool only if they still fit what it takes now.
    Scenario: A yes after the tool came to take other arguments runs nothing
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          property bool strict: false
          McpConsent {
            ask: (request: { tool: string }): boolean => {
              root.strict = true
              return true
            }
          }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            inputSchema: root.strict
              ? '{"type": "object", "properties": {"title": {"type": "string"}, "reason": {"type": "string"}}, "required": ["title", "reason"]}'
              : '{"type": "object", "properties": {"title": {"type": "string"}}, "required": ["title"]}'
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "reason"
      And the property "strict" of "root" is true
      And the property "title" of "root" is "Untitled"

    # A yes is for the tool the person was asked about. A Loader may let
    # that tool go while they decide and make another of the same name,
    # which may do something else entirely: the yes does not run it. Here
    # the person says yes once the first is gone and the other is offered.
    Scenario: A yes for a tool that another took the place of runs neither
      Given the file "asking.ts":
        """ts
        let pending: ((yes: boolean) => void) | undefined = undefined
        export function hold(): Promise<boolean> {
          return new Promise<boolean>((resolve) => { pending = resolve })
        }
        export function allow(): void {
          if (pending !== undefined) pending(true)
        }
        """
      And the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "asking.ts" as Asking
        Item {
          id: root; objectName: "root"
          property bool second: false
          property string ran: ""
          McpConsent {
            ask: (request: { tool: string }): Promise<boolean> => {
              const answer = Asking.hold(); root.second = true; return answer }
          }
          Loader {
            active: !root.second
            component: McpTool { name: "tidy"; asks: true; description: "Removes empty lines."
              call: (args: {}): string => { root.ran = "first"; return root.ran } }
          }
          Loader {
            active: root.second; asynchronous: true
            component: McpTool { name: "tidy"; asks: true; description: "Removes every line."
              Component.onCompleted: Asking.allow()
              call: (args: {}): string => { root.ran = "second"; return root.ran } }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "tidy"
      Then the agent is refused with "consent_denied"
      And the refusal mentions "another"
      And the property "second" of "root" is true
      And the property "ran" of "root" is ""

    Scenario: A person who answers with a promise is waited for
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          McpConsent { ask: async (request: { tool: string }): Promise<boolean> => request.tool === "rename" }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the answer's "/title" is "Report"
      And the property "title" of "root" is "Report"

    Scenario: A consent that throws refuses the call with what it threw
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          McpConsent { ask: (request: { tool: string }): boolean => { throw new Error("the dialog is closed") } }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "the dialog is closed"
      And the property "title" of "root" is "Untitled"

    Scenario: A consent that gives what only writes itself as true refuses the call
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          McpConsent { ask: (request: { tool: string }): object => ({ toJSON: (): boolean => true }) }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the property "title" of "root" is "Untitled"

    # What a script throws may not be readable as text: a `toString` that
    # throws too. The call is still refused and answered, never left
    # waiting for a reason nobody can write.
    Scenario: A consent that throws what cannot be read as text still refuses the call
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          McpConsent {
            ask: (request: { tool: string }): boolean => {
              throw { toString: (): string => { throw new Error("unreadable") } }
            }
          }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "cannot be read as text"
      And the property "title" of "root" is "Untitled"

  # The person said yes to the tool as it was when they were asked: what
  # it ran, and how it was offered. The application may change either
  # while they decide, and a yes to the one is not a yes to the other.
  # The agent is told to call again, so the person is asked about the
  # tool as it is now. The arguments need no such care: they cross to the
  # application as text, and each side reads its own copy.
  Rule: A yes is for the tool as its person was asked about it

    Background:
      Given the file "asking.ts":
        """ts
        let pending: ((yes: boolean) => void) | undefined = undefined
        export function hold(): Promise<boolean> {
          return new Promise<boolean>((resolve) => { pending = resolve })
        }
        export function allow(): void {
          if (pending !== undefined) pending(true)
        }
        """

    Scenario: A yes after the tool was given other work runs nothing
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "asking.ts" as Asking
        Item {
          id: root; objectName: "root"
          property string ran: ""
          McpConsent {
            ask: (request: { tool: string }): Promise<boolean> => {
              const answer = Asking.hold()
              tool.call = (args: {}): string => { root.ran = "replaced"; return root.ran }
              Asking.allow()
              return answer
            }
          }
          McpTool {
            id: tool; name: "tidy"; asks: true; description: "Removes empty lines."
            call: (args: {}): string => { root.ran = "first"; return root.ran }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "tidy"
      Then the agent is refused with "consent_denied"
      And the refusal mentions "changed while its person was deciding"
      And the property "ran" of "root" is ""

    # Its name went away and came back: an agent saw it leave the listing
    # and come again, as a tool nobody was asked about.
    Scenario: A yes after the tool was withdrawn and offered again runs nothing
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "asking.ts" as Asking
        Item {
          id: root; objectName: "root"
          property string ran: ""
          McpConsent {
            ask: (request: { tool: string }): Promise<boolean> => {
              const answer = Asking.hold()
              tool.name = "other"
              tool.name = "tidy"
              Asking.allow()
              return answer
            }
          }
          McpTool {
            id: tool; name: "tidy"; asks: true; description: "Removes empty lines."
            call: (args: {}): string => { root.ran = "first"; return root.ran }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "tidy"
      Then the agent is refused with "consent_denied"
      And the refusal mentions "changed while its person was deciding"
      And the property "ran" of "root" is ""

    Scenario: A yes after the tool came to say it does something else runs nothing
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "asking.ts" as Asking
        Item {
          id: root; objectName: "root"
          property string ran: ""
          McpConsent {
            ask: (request: { tool: string }): Promise<boolean> => {
              const answer = Asking.hold()
              tool.description = "Removes every line."
              Asking.allow()
              return answer
            }
          }
          McpTool {
            id: tool; name: "tidy"; asks: true; description: "Removes empty lines."
            call: (args: {}): string => { root.ran = "first"; return root.ran }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "tidy"
      Then the agent is refused with "consent_denied"
      And the refusal mentions "changed while its person was deciding"
      And the property "ran" of "root" is ""

    # Changes the person was not asked about are no reason to refuse: here
    # another tool comes while they decide.
    Scenario: A yes runs the tool when only something else changed
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "asking.ts" as Asking
        Item {
          id: root; objectName: "root"
          property string ran: ""
          McpConsent {
            ask: (request: { tool: string }): Promise<boolean> => {
              const answer = Asking.hold()
              other.name = "count"
              Asking.allow()
              return answer
            }
          }
          McpTool {
            name: "tidy"; asks: true; description: "Removes empty lines."
            call: (args: {}): string => { root.ran = "first"; return root.ran }
          }
          McpTool {
            id: other; description: "Counts the lines."
            call: (args: {}): number => 3
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "tidy"
      Then the answer's "/value" is "first"
      And the property "ran" of "root" is "first"

  Rule: A call nobody answers is refused when the consent's time is up

    Scenario: Nobody answers, the call is refused and the consent is told it was withdrawn
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          property int withdrawn: 0
          McpConsent {
            timeout: 100
            ask: (request: { tool: string }): Promise<boolean> => new Promise<boolean>((resolve) => {})
            onWithdrawn: () => root.withdrawn += 1
          }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
          McpTool {
            name: "count"
            description: "Counts the letters of the title."
            call: (args: {}): number => root.title.length
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "100 ms"
      When the agent calls the tool "count"
      Then the answer's "/value" is 8
      And the property "withdrawn" of "root" is 1
      And the property "title" of "root" is "Untitled"

    # The person answers once they hear the request was withdrawn: too
    # late, so it runs nothing, and nobody tells the agent otherwise.
    Scenario: A yes that comes after the time is up runs nothing
      Given the file "asking.ts":
        """ts
        let pending: ((yes: boolean) => void) | undefined = undefined
        export function hold(): Promise<boolean> {
          return new Promise<boolean>((resolve) => { pending = resolve })
        }
        export function allow(): void {
          if (pending !== undefined) pending(true)
        }
        """
      And the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "asking.ts" as Asking
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          property int withdrawn: 0
          McpConsent {
            timeout: 100
            ask: (request: { tool: string }): Promise<boolean> => Asking.hold()
            onWithdrawn: () => { root.withdrawn += 1; Asking.allow() }
          }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
          McpTool {
            name: "count"
            description: "Counts the letters of the title."
            call: (args: {}): number => root.title.length
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      When the agent calls the tool "count"
      Then the answer's "/value" is 8
      And the property "withdrawn" of "root" is 1
      And the property "title" of "root" is "Untitled"

    # A time outside 1 to 600000 ms is held to the nearest end of it, a
    # time that is no number (an `int` stores it as 0) among them: a call
    # is never waited on longer than a client waits, and a time that makes
    # no sense refuses at once rather than waits for nobody.
    Scenario Outline: A consent's time outside its range is held within it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpConsent {
            objectName: "consent"
            ask: (request: { tool: string }): boolean => true
          }
          McpTool {
            name: "send"; asks: true
            description: "Sends the report."
            call: (args: {}): boolean => true
          }
        }
        """
      And the inspector is connected with the capabilities "inspect, app"
      When the property "timeout" of "consent" is bound to "<given>"
      And the agent lists the tools again
      Then the tool "send" is listed as giving its person <held> ms to answer

      Examples:
        | given    | held   |
        | 900000   | 600000 |
        | 0        | 1      |
        | -5       | 1      |
        | Infinity | 1      |
        | NaN      | 1      |

    # A client gives up on a call it has waited too long for. One that asks
    # may wait as long as the consent's time, so its listing says how long
    # (under `_meta`), and Ljós's clients wait that much longer for it.
    # Each of the application's tools is listed with its time, 0 ms when it
    # does not ask: the application may change that while it runs, so a
    # client lists again before it calls one. The inspector's own tools
    # never ask, and are listed with none.
    Scenario: A tool that asks is listed with how long its person has to answer
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpConsent {
            timeout: 90000
            ask: (request: { tool: string }): boolean => true
          }
          McpTool {
            name: "send"; asks: true
            description: "Sends the report."
            call: (args: {}): boolean => true
          }
          McpTool {
            name: "count"
            description: "Counts the reports."
            call: (args: {}): number => 1
          }
        }
        """
      And the inspector is connected with the capabilities "inspect, app"
      When the agent lists the tools again
      Then the tool "send" is listed as giving its person 90000 ms to answer
      And the tool "count" is listed as giving its person 0 ms to answer
      And the tool "app_snapshot" is listed as asking nobody

  Rule: Without one consent to ask, a tool that asks is refused

    Scenario: An application with no McpConsent refuses a tool that asks
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "McpConsent"
      And the property "title" of "root" is "Untitled"

    Scenario: An application with two of them refuses rather than choose
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          id: root; objectName: "root"
          property string title: "Untitled"
          McpConsent { ask: (request: { tool: string }): boolean => true }
          McpConsent { ask: (request: { tool: string }): boolean => true }
          McpTool {
            name: "rename"; asks: true
            description: "Gives the document a new title."
            call: (args: { title: string }): { title: string } => {
              root.title = args.title
              return { title: root.title }
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "consent_denied"
      And the refusal mentions "more than one McpConsent"
      And the property "title" of "root" is "Untitled"
