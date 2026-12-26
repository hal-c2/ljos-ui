# Sources:
#   docs/ARCHITECTURE.md sections 19.7 and 19.8
#   docs/research/10-mcp.md M7, M8 and section 3.8
#   docs/DIALECT.md section 4.4 (typed properties)
#   https://modelcontextprotocol.io/specification/2025-11-25/server/tools
#   https://modelcontextprotocol.io/specification/2025-11-25/server/resources
#   https://json-schema.org/draft/2020-12/json-schema-validation
# An application's own MCP tools are a Ljós extension: Qt has nothing to
# compare them with.

@ljos-only @headless
Feature: An application offers its own tools and resources to agents
  An application declares what an agent may do with it in `Ljos.Mcp`. An
  `McpTool` is a tool: its `call` is given the arguments and gives the
  result. In Ljós's dialect the types written on `call` are the tool's
  schemas: what it takes is its `inputSchema` and what it gives is its
  `outputSchema`. An `McpResource` is a resource whose `read` gives what an
  agent reads. Both are served by the inspector's server, beside its own
  tools, and only when the application is started with the capability
  `app` (`--mcp=app`, or `--mcp=inspect,app` for both). The arguments are
  checked against the schema before the application is asked, and the
  call runs on the application's UI thread. An application's tools are
  offered by name after the inspector's.

  Background:
    Given the QML:
      """ljos
      import Ljos.Mcp
      import Ljos.Ui
      Item {
        id: root; objectName: "root"
        property string title: "Untitled"
        property bool editing: true
        McpTool {
          name: "rename"
          description: "Gives the document a new title."
          call: (args: { title: string; note?: string }): { title: string; length: number } => {
            root.title = args.title
            return { title: root.title, length: root.title.length }
          }
        }
        McpTool {
          name: "close"
          description: "Says whether the document can close, once it has finished saving."
          call: async (args: {}): Promise<boolean> => !root.editing
        }
        McpResource {
          uri: "document://title"; name: "title"
          description: "The document's title."; mimeType: "text/plain"
          read: (): string => root.title
        }
      }
      """

  Rule: An application started with `app` offers its tools

    Scenario: The agent is offered the application's tools, and only them
      Given the inspector is connected with the capabilities "app"
      Then the agent is offered the tools "close, rename"

    Scenario: The inspector's tools come first, then the application's by name
      Given the inspector is connected with the capabilities "inspect, app"
      Then the agent is offered the tools "app_status, app_snapshot, app_find, app_inspect, app_screenshot, app_logs, app_metrics, app_processes, app_watch, app_objects, app_trace, app_frames, app_audit, app_routes, app_modules, close, rename"

    Scenario: What a tool takes is the type of its call's argument
      Given the inspector is connected with the capabilities "app"
      Then the tool "rename" takes:
        """json
        {
          "type": "object",
          "properties": {
            "title": {"type": "string"},
            "note": {"type": "string"}
          },
          "required": ["title"],
          "additionalProperties": false
        }
        """
      And the tool "rename" is described as "Gives the document a new title."

    Scenario: What a tool gives is the type its call returns
      Given the inspector is connected with the capabilities "app"
      Then the tool "rename" answers with:
        """json
        {
          "type": "object",
          "properties": {
            "title": {"type": "string"},
            "length": {"type": "number"}
          },
          "required": ["title", "length"]
        }
        """

    Scenario: A tool that gives something other than an object gives it as its value
      Given the inspector is connected with the capabilities "app"
      Then the tool "close" answers with:
        """json
        {
          "type": "object",
          "properties": {"value": {"type": "boolean"}},
          "required": ["value"]
        }
        """

    Scenario: Each kind of type is the JSON Schema of the values it allows
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "label"
            description: "Labels the selection."
            call: (args: { size: "s" | "m"; tags: string[]; level: 1; at: string | number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "label" takes:
        """json
        {
          "type": "object",
          "properties": {
            "size": {"type": "string", "enum": ["s", "m"]},
            "tags": {"type": "array", "items": {"type": "string"}},
            "level": {"type": "number", "const": 1},
            "at": {"anyOf": [{"type": "number"}, {"type": "string"}]}
          },
          "required": ["size", "tags", "level", "at"],
          "additionalProperties": false
        }
        """

    Scenario: A type the file imports by name is the schema it is
      Given the file "notes.ts":
        """ts
        export type Note = { title: string; pinned?: boolean }
        export type Kept = { id: number }
        """
      And the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import { type Note, type Kept } from "./notes.ts"
        Item {
          id: root; objectName: "notes"
          property string title: ""
          McpTool {
            name: "keep"
            description: "Keeps a note."
            call: (note: Note): Kept => { root.title = note.title; return { id: 1 } }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "keep" takes:
        """json
        {
          "type": "object",
          "properties": {
            "title": {"type": "string"},
            "pinned": {"type": "boolean"}
          },
          "required": ["title"],
          "additionalProperties": false
        }
        """
      And the tool "keep" answers with:
        """json
        {
          "type": "object",
          "properties": {"id": {"type": "number"}},
          "required": ["id"]
        }
        """
      When the agent calls the tool "keep" with:
        """json
        {"title": 5}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/title"
      And the property "title" of "notes" is ""

    Scenario: A key a number index or a template index reads is held to what that index takes
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "mark"
            description: "Marks the selection."
            call: (args: { id: string; [at: number]: number; [key: `data-${string}`]: string }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "mark" takes:
        """json
        {
          "type": "object",
          "properties": {"id": {"type": "string"}},
          "required": ["id"],
          "patternProperties": {
            "^(?:0|NaN|-?Infinity|-?(?:[1-9][0-9]{0,14}(?:0{1,6})?|[1-9](?:\\.[0-9]{0,13}|[0-9]\\.[0-9]{0,12}|[0-9]{2}\\.[0-9]{0,11}|[0-9]{3}\\.[0-9]{0,10}|[0-9]{4}\\.[0-9]{0,9}|[0-9]{5}\\.[0-9]{0,8}|[0-9]{6}\\.[0-9]{0,7}|[0-9]{7}\\.[0-9]{0,6}|[0-9]{8}\\.[0-9]{0,5}|[0-9]{9}\\.[0-9]{0,4}|[0-9]{10}\\.[0-9]{0,3}|[0-9]{11}\\.[0-9]{0,2}|[0-9]{12}\\.[0-9]{0,1}|[0-9]{13}\\.)[1-9]|0\\.0{0,5}[1-9](?:[0-9]{0,13}[1-9])?|[1-9](?:\\.[0-9]{0,13}[1-9])?e(?:\\+(?:2[1-9]|[3-9][0-9]|[12][0-9]{2}|30[0-7])|-(?:[7-9]|[1-9][0-9]|[12][0-9]{2}|30[0-7]))))$": {"type": "number"},
            "^data-": {"type": "string"}
          },
          "additionalProperties": false
        }
        """
      When the agent calls the tool "mark" with:
        """json
        {"id": "a", "3": 1, "data-x": "on"}
        """
      Then the answer's "/value" is null
      When the agent calls the tool "mark" with:
        """json
        {"id": "a", "1.23456789": 1, "-0.000123456789012345": 2}
        """
      Then the answer's "/value" is null

    Scenario: An argument written `Record<string, number>` takes a number at any key
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "count"
            description: "Takes the counts."
            call: (args: { counts: Record<string, number> }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "count" takes:
        """json
        {
          "type": "object",
          "properties": {
            "counts": {"type": "object", "properties": {}, "additionalProperties": {"type": "number"}}
          },
          "required": ["counts"],
          "additionalProperties": false
        }
        """
      When the agent calls the tool "count" with:
        """json
        {"counts": {"red": "two"}}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/counts/red"

    Scenario Outline: A key a number index or a template index reads is refused a value that index does not take
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "mark"
            description: "Marks the selection."
            call: (args: { id: string; [at: number]: number; [key: `data-${string}`]: string }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "mark" with:
        """json
        <args>
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "<at>"
      And the refusal mentions "<why>"

      Examples:
        | args                           | at      | why             |
        | {"id": "a", "3": true}         | /3      | number          |
        | {"id": "a", "data-x": 1}       | /data-x | string          |
        | {"id": "a", "colour": "red"}   | colour  | not an argument |

    Scenario: A template index's key is the text its holes read as the checker reads them
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { [row: `row-${number}`]: boolean; [id: `${bigint}n`]: string }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"row-1.5": true, "row-0x10": false, "-12n": "a"}
        """
      Then the answer's "/value" is null

    # TypeScript 7.0.2 takes each key here. A `${string}` hole reads up to the last place the text
    # after it is found, however much of that text the hole holds: "xyayz" reads "ya", and "xyzyz"
    # reads "yz".
    Scenario: A string hole's key holds what it reads exactly, the start of the text after it too
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { [key: `x${string}yz`]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"xyz": 1, "xyayz": 2, "xyzyz": 3, "xyyz": 4}
        """
      Then the answer's "/value" is null

    # TypeScript 7.0.2 takes each key here: a number in upper case is one that no upper case changes.
    Scenario: A number's key in one case is any number written in it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { [key: `N${Uppercase<`${number}`>}`]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"N1.5": 1, "N12": 2, "N-3": 3, "N1E3": 4}
        """
      Then the answer's "/value" is null

    # tsc: TS2353 at each.
    Scenario Outline: A key that is no number, or one in the other case, is no key of a cased number
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { [key: `N${<cased>}`]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"<key>": 1}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "<key>"

      Examples:
        | cased                  | key  |
        | Uppercase<`${number}`> | N1e3 |
        | Lowercase<`${number}`> | N1E3 |
        | Uppercase<`${number}`> | Nx   |
        | Uppercase<`${number}`> | n12  |

    Scenario Outline: A key whose holes the checker does not read as a template's is no key of it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { [row: `row-${number}`]: boolean; [id: `${bigint}n`]: string }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"<key>": <value>}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "<key>"

      Examples:
        | key   | value |
        | row-x | true  |
        | 1.5n  | "a"   |

    Scenario: An argument of an intersection is taken where it is of each type
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { row: { id: string } & { at: number } }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"row": {"id": "a", "at": 1}}
        """
      Then the answer's "/value" is null

    Scenario Outline: An argument of an intersection that one of its types does not take is refused
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the rows."
            call: (args: { row: { id: string } & { at: number } }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"row": <row>}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "<mentions>"

      Examples:
        | row                    | mentions |
        | {"id": "a"}            | at       |
        | {"at": 1}              | id       |
        | {"id": "a", "at": "b"} | /row/at  |

    # An intersection that is no object type is written as `allOf`, each of its types a schema of
    # its own. TypeScript 7.0.2 takes "a-b" and "ab" here, and refuses "a-c" and "c-b".
    Scenario Outline: An argument of an intersection of template types is taken where both take it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the row."
            call: (args: { id: `a${string}` & `${string}b` }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"id": "<id>"}
        """
      Then the answer's "/value" is null

      Examples:
        | id  |
        | a-b |
        | ab  |

    Scenario Outline: An argument that only one of an intersection's template types takes is refused
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pick"
            description: "Picks the row."
            call: (args: { id: `a${string}` & `${string}b` }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pick" with:
        """json
        {"id": "<id>"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/id"

      Examples:
        | id  |
        | a-c |
        | c-b |

    # A pattern is a regular expression, and some keys of a template are past what one says
    # exactly: "1e400" is no number, and ".1.2" is no `${number}.${number}`, as its first hole reads
    # "". The pattern a schema gives is the one that finds only keys of the template, so a key near
    # it is held to what else it is: here the string index.
    Scenario: A key only near a template index's pattern is held to the string index
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "rows"
            description: "Fills the rows."
            call: (args: { ".1.2": string; [key: string]: string | number; [row: `row-${number}`]: number; [at: `${number}.${number}`]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rows" with:
        """json
        {".1.2": "ok", "1.2": 3, "row-1": 2, "row-1e400": "far", "other": "x"}
        """
      Then the answer's "/value" is null

    Scenario Outline: A key a template index reads for sure is held to that index's value alone
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "rows"
            description: "Fills the rows."
            call: (args: { ".1.2": string; [key: string]: string | number; [row: `row-${number}`]: number; [at: `${number}.${number}`]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rows" with:
        """json
        {".1.2": "ok", "<key>": "x"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/<key>"

      Examples:
        | key   |
        | row-1 |
        | 1.2   |

    Scenario: A key each template index reads is taken with no string index
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "near"
            description: "Fills the cells."
            call: (args: { ".1.2": string; [at: `${number}.${number}`]: number; [row: `row-${number}`]: number; [other: `other-${string}`]: string }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "near" with:
        """json
        {".1.2": "ok", "1.2": 3, "row-1": 2, "other-x": "y"}
        """
      Then the answer's "/value" is null

    # tsc: "1e400.5" and "row-1e400" are no key of any index signature here, and no member: TS2353,
    # as the first hole of each reads a number that is not finite. A member's name near a template,
    # ".1.2", lets by no other key near it, and another index's value holds no key of none.
    Scenario Outline: A key near a template index's pattern, with no string index, is no argument
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "near"
            description: "Fills the cells."
            call: (args: { ".1.2": string; [at: `${number}.${number}`]: number; [row: `row-${number}`]: number; [other: `other-${string}`]: string }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "near" with:
        """json
        {".1.2": "ok", "<key>": "x"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "<key>"

      Examples:
        | key       |
        | 1e400.5   |
        | row-1e400 |

    # tsc: `row-${number}` takes "row-1" and not "row-1e400", whose number is not finite.
    Scenario: A template type takes a string of it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "open"
            description: "Opens a row."
            call: (args: { id: `row-${number}` }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "open" with:
        """json
        {"id": "row-1"}
        """
      Then the answer's "/value" is null

    Scenario: A template type refuses a string near it that is not of it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "open"
            description: "Opens a row."
            call: (args: { id: `row-${number}` }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "open" with:
        """json
        {"id": "row-1e400"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/id"

    # A string an application marks with a member (`string & { at: number }`) crosses as a string, in a
    # template's hole as by itself: no JSON says which member it has.
    Scenario: A template with a marked string in its hole takes every string JSON writes of it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "open"
            description: "Opens a row."
            call: (args: { id: `row-${string & { at: number }}` }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "open" with:
        """json
        {"id": "row-1"}
        """
      Then the answer's "/value" is null

    Scenario: A template with a marked string in its hole refuses a string of another text
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "open"
            description: "Opens a row."
            call: (args: { id: `row-${string & { at: number }}` }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "open" with:
        """json
        {"id": "col-1"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/id"

    Scenario: A key of a template with a marked string in its hole is every key JSON writes of it
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "open"
            description: "Opens a row."
            call: (args: { rows: { [key: `row-${string & { at: number }}`]: number } }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "open" with:
        """json
        {"rows": {"row-1": 1}}
        """
      Then the answer's "/value" is null

    Scenario: A key that is not of a template with a marked string in its hole is refused
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "open"
            description: "Opens a row."
            call: (args: { rows: { [key: `row-${string & { at: number }}`]: number } }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "open" with:
        """json
        {"rows": {"col-1": 1}}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/rows"

    Scenario: A tool that takes a type that refers to itself names it in its schema
      Given the file "rows.ts":
        """ts
        export interface Row { title: string; rows: Row[] }
        export const count: number = 0;
        """
      And the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "./rows.ts" as Rows
        Item {
          McpTool {
            name: "rows"
            description: "Reads the rows."
            call: (args: Rows.Row): number => args.rows.length
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "rows" takes:
        """json
        {
          "type": "object",
          "properties": {
            "title": {"type": "string"},
            "rows": {"type": "array", "items": {"$ref": "#/$defs/Row"}}
          },
          "required": ["title", "rows"],
          "additionalProperties": false,
          "$defs": {
            "Row": {
              "type": "object",
              "properties": {
                "title": {"type": "string"},
                "rows": {"type": "array", "items": {"$ref": "#/$defs/Row"}}
              },
              "required": ["title", "rows"],
              "additionalProperties": false
            }
          }
        }
        """

    Scenario: An argument inside a type that refers to itself is refused where it does not fit
      Given the file "rows.ts":
        """ts
        export interface Row { title: string; rows: Row[] }
        export const count: number = 0;
        """
      And the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "./rows.ts" as Rows
        Item {
          McpTool {
            name: "rows"
            description: "Reads the rows."
            call: (args: Rows.Row): number => args.rows.length
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rows" with:
        """json
        {"title": "a", "rows": [{"title": "b", "rows": [{"title": 3, "rows": []}]}]}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/rows/0/rows/0/title"

    Scenario: A list of a type that refers to itself is given as the tool's value
      Given the file "rows.ts":
        """ts
        export interface Row { title: string; rows: Row[] }
        export const count: number = 0;
        """
      And the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        import "./rows.ts" as Rows
        Item {
          McpTool {
            name: "rows"
            description: "Reads the rows."
            call: (args: {}): Rows.Row[] => [{ title: "a", rows: [{ title: "b", rows: [] }] }]
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "rows"
      Then the answer's "/value/0/rows/0/title" is "b"

    # tsc reads a number index only for a key JavaScript writes of a number: "-0", "1e+5", "01"
    # and "12345678901234567890" are none, so the string index alone holds them, and "1" is one.
    Scenario: A key that only looks like a number is held to the string index, not the number one
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "cells"
            description: "Fills the cells."
            call: (args: { [key: string]: string | number; [at: number]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "cells" with:
        """json
        {"-0": "x", "1e+5": "x", "01": "x", "12345678901234567890": "x", "1": 2}
        """
      Then the answer's "/value" is null

    Scenario: A key JavaScript writes of a number is held to the number index
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "cells"
            description: "Fills the cells."
            call: (args: { [key: string]: string | number; [at: number]: number }): void => {}
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "cells" with:
        """json
        {"1": "x"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/1"

    Scenario: A tool that gives one of several records gives it as it is
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "save"
            description: "Saves the document, or says why not."
            call: (args: {}): { saved: true } | { saved: false; why: string } => ({ saved: false, why: "read-only" })
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "save" answers with:
        """json
        {
          "type": "object",
          "anyOf": [
            {
              "type": "object",
              "properties": {"saved": {"type": "boolean", "const": true}},
              "required": ["saved"]
            },
            {
              "type": "object",
              "properties": {"saved": {"type": "boolean", "const": false}, "why": {"type": "string"}},
              "required": ["saved", "why"]
            }
          ]
        }
        """
      When the agent calls the tool "save"
      Then the answer's "/why" is "read-only"
      And the answer's "/value" is absent

    Scenario: A tool that gives a record or something else gives the something else as its value
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "find"
            description: "Finds the first match."
            call: (args: {}): { at: number } | "none" => "none"
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "find" answers with:
        """json
        {
          "type": "object",
          "anyOf": [
            {
              "type": "object",
              "properties": {"at": {"type": "number"}},
              "required": ["at"]
            },
            {
              "type": "object",
              "properties": {"value": {"type": "string", "const": "none"}},
              "required": ["value"]
            }
          ]
        }
        """
      When the agent calls the tool "find"
      Then the answer's "/value" is "none"

  Rule: A call runs on the application and gives the typed result

    Scenario: The agent calls a tool and gets what its call returned
      Given the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the answer's "/title" is "Report"
      And the answer's "/length" is 6
      And the property "title" of "root" is "Report"

    Scenario: A call that gives a promise is answered when it settles
      Given the inspector is connected with the capabilities "app"
      When the agent calls the tool "close"
      Then the answer's "/value" is false

    Scenario: A call that throws is refused with what it threw
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "save"
            description: "Saves the document."
            call: (args: {}): boolean => { throw new Error("the disk is full") }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "save"
      Then the agent is refused with "app_faulted"
      And the refusal mentions "the disk is full"

    Scenario: An answer that does not fit what the tool says it gives is refused
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "count"
            description: "Counts the words."
            outputSchema: '{"type": "object", "properties": {"words": {"type": "number"}}, "required": ["words"]}'
            call: (args: {}) => ({ words: "three" })
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "count"
      Then the agent is refused with "app_faulted"
      And the refusal mentions "/words"
      And the refusal does not mention "three"

    # An answer is refused after the call has run, so its schema lets by all the checker lets the
    # call give: a member its type does not name, as TypeScript lets a record have one, and a
    # template's number however JavaScript writes it.
    Scenario: A tool's answer is let by whatever the checker lets its call give
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "row"
            description: "Gives the row."
            call: (args: { n: number }): { id: `row-${number}`; saved: boolean } => {
              const done: { id: `row-${number}`; saved: boolean; at: number } = { id: `row-${args.n}`, saved: true, at: 3 }
              return done
            }
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "row" with:
        """json
        {"n": 1e300}
        """
      Then the answer's "/id" is "row-1e+300"
      And the answer's "/at" is 3

    Scenario: A tool's answer of a template index is its keys and their values
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "flags"
            description: "Gives the flags."
            call: (args: {}): { [key: `data-${string}`]: boolean } => ({ "data-on": true })
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      Then the tool "flags" answers with:
        """json
        {
          "type": "object",
          "properties": {},
          "patternProperties": {"^data-": {"type": "boolean"}}
        }
        """
      When the agent calls the tool "flags"
      Then the answer's "/data-on" is true

    Scenario: A tool's answer is refused a value a template index its key is of does not take
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "tags"
            description: "Gives the tags."
            outputSchema: '{"type": "object", "patternProperties": {"^data-": {"type": "string"}}, "additionalProperties": false}'
            call: (args: {}) => ({ "data-one": 1 })
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "tags"
      Then the agent is refused with "app_faulted"
      And the refusal mentions "/data-one"

    # JSON Schema holds a key no pattern matches to "additionalProperties". A pattern the server
    # cannot read, a lookahead here, may match a key or not, so the key is taken only if it fits
    # both ways: held to that pattern's schema, and to "additionalProperties" as well.
    Scenario Outline: A key of a pattern the server cannot read is taken only if it fits whether the pattern matches or not
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pairs"
            description: "Gives the pairs."
            outputSchema: '{"type": "object", "patternProperties": {"^(?=a)a+$": {"type": "number"}}, "additionalProperties": <rest>}'
            call: (args: {}) => ({ "aa": <value> })
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pairs"
      Then the agent is refused with "app_faulted"
      And the refusal mentions "aa"
      And the refusal mentions "cannot read"

      Examples:
        | rest               | value |
        | false              | 1     |
        | {"type": "string"} | 1     |
        | {"type": "string"} | "x"   |

    Scenario: A key of a pattern the server cannot read is taken when it fits both ways
      Given the QML:
        """ljos
        import Ljos.Mcp
        import Ljos.Ui
        Item {
          McpTool {
            name: "pairs"
            description: "Gives the pairs."
            outputSchema: '{"type": "object", "patternProperties": {"^(?=a)a+$": {"type": "number"}}, "additionalProperties": {"type": "number"}}'
            call: (args: {}) => ({ "aa": 1 })
          }
        }
        """
      And the inspector is connected with the capabilities "app"
      When the agent calls the tool "pairs"
      Then the answer's "/aa" is 1

    Scenario: An application's resource is read through its read
      Given the inspector is connected with the capabilities "app"
      When the agent reads the resource "document://title"
      Then the resource contains "Untitled"

  Rule: Arguments that do not fit the schema are refused before the application is asked

    Scenario: An argument of the wrong type is refused with where and what was wanted
      Given the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": 5}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "/title"
      And the refusal mentions "string"
      And the property "title" of "root" is "Untitled"

    Scenario: A missing argument is refused with its name
      Given the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"note": "draft"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "title"
      And the property "title" of "root" is "Untitled"

    Scenario: An argument the tool does not take is refused with its name
      Given the inspector is connected with the capabilities "app"
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report", "colour": "red"}
        """
      Then the agent is refused with "invalid_argument"
      And the refusal mentions "colour"
      And the property "title" of "root" is "Untitled"

  Rule: Nothing of the application is served unless it is started with `app`

    Scenario: Started to be inspected only, the application's tools are not offered
      Given the inspector is connected
      Then the agent is offered the tools "app_status, app_snapshot, app_find, app_inspect, app_screenshot, app_logs, app_metrics, app_processes, app_watch, app_objects, app_trace, app_frames, app_audit, app_routes, app_modules"

    Scenario: A tool of an application not started with `app` is refused and runs nothing
      Given the inspector is connected
      When the agent calls the tool "rename" with:
        """json
        {"title": "Report"}
        """
      Then the agent is refused with "capability_denied"
      And the refusal mentions "--mcp=inspect,app"
      And the property "title" of "root" is "Untitled"

    Scenario: A resource of an application not started with `app` is refused
      Given the inspector is connected
      When the agent reads the resource "document://title"
      Then the agent is refused with "capability_denied"
      And the refusal mentions "app"
