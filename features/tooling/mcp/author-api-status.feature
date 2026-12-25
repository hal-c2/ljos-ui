# Sources:
#   docs/ARCHITECTURE.md sections 17 and 19.3
#   https://doc.qt.io/qt-6/qml-qtqml-qt.html
#   https://doc.qt.io/qt-6/qtqml-javascript-dynamicobjectcreation.html
# The authoring tools are a Ljós extension: Qt has nothing to compare them with.

@ljos-only @headless
Feature: What the authoring tools say Ljós has
  `api_status` says whether Ljós has a type or a member. `Qt` is a type no
  module registers: it is one object every script has, so what it has is
  asked of a running engine, as the rest of the table is asked of the
  engine's registry. Every function and property a script finds on `Qt` is
  told as supported; what the engine does not put there is not. A method
  every object has, such as `destroy()`, is listed by no type: it is told as
  supported with that for its reason, so it does not read as a misspelt name.
  What Ljós does not build at all is unsupported, and the answer says so
  with the words of `ljos check --port`, which asks the same function.

  Background:
    Given the authoring tools are connected

  Rule: What a script finds on Qt is supported

    Scenario Outline: The function Qt.<name> is supported
      When the agent calls the tool "api_status" with:
        """json
        {"query": "QtQml.Qt.<name>"}
        """
      Then the answer's "/rows/0/status" is "supported"
      And the answer's "/rows/0/kind" is "method"

      Examples:
        | name              |
        | alpha             |
        | binding           |
        | callLater         |
        | color             |
        | colorEqual        |
        | createComponent   |
        | createQmlObject   |
        | darker            |
        | font              |
        | fontFamilies      |
        | formatDate        |
        | formatDateTime    |
        | formatTime        |
        | hsla              |
        | hsva              |
        | isQtObject        |
        | lighter           |
        | locale            |
        | matrix4x4         |
        | openUrlExternally |
        | point             |
        | quaternion        |
        | quit              |
        | rect              |
        | resolvedUrl       |
        | rgba              |
        | size              |
        | tint              |
        | vector2d          |
        | vector3d          |
        | vector4d          |

    Scenario Outline: The property Qt.<name> is supported
      When the agent calls the tool "api_status" with:
        """json
        {"query": "QtQml.Qt.<name>"}
        """
      Then the answer's "/rows/0/status" is "supported"
      And the answer's "/rows/0/kind" is "property"

      Examples:
        | name        |
        | application |
        | platform    |
        | styleHints  |
        | uiLanguage  |

    Scenario: A file that imports QtQuick has the same Qt
      When the agent calls the tool "api_status" with:
        """json
        {"query": "QtQuick.Qt.colorEqual"}
        """
      Then the answer's "/rows/0/status" is "supported"

    Scenario: The enums of Qt stay what they are
      When the agent calls the tool "api_status" with:
        """json
        {"query": "QtQml.Qt.AlignLeft"}
        """
      Then the answer's "/rows/0/status" is "supported"
      And the answer's "/rows/0/kind" is "enum"

  Rule: What the engine does not put on Qt is not told as supported

    Scenario: A name no script finds on Qt has no such answer
      When the agent calls the tool "api_status" with:
        """json
        {"query": "QtQml.Qt.noSuchFunction"}
        """
      Then the agent is refused with "not_found"

  Rule: What every object has is supported, and is told apart from a misspelt name

    Scenario Outline: <query> is a method every object has
      When the agent calls the tool "api_status" with:
        """json
        {"query": "<query>"}
        """
      Then the answer's "/rows/0/status" is "supported"
      And the answer's "/rows/0/kind" is "method"
      And the answer's "/rows/0/reason" matches "every object has it"

      Examples:
        | query                       |
        | QtQuick.Item.destroy        |
        | QtQuick.Item.toString       |
        | QtQuick.Item.hasOwnProperty |
        | QtQuick.font.toString       |

    Scenario Outline: <query> is not there
      When the agent calls the tool "api_status" with:
        """json
        {"query": "<query>"}
        """
      Then the agent is refused with "not_found"

      Examples: A misspelt name, and a value, which nothing destroys
        | query                |
        | QtQuick.Item.destory |
        | QtQuick.font.destroy |

      Examples: A name after a method, which holds nothing to have it
        | query                                 |
        | QtQuick.Item.destroy.nowhere          |
        | QtQuick.Item.toString.nowhere         |
        | QtQuick.Item.forceActiveFocus.nowhere |
        | QtQuick.Text.font.toString.nowhere    |

    Scenario Outline: Looking up <type> lists them apart from its own methods
      When the agent calls the tool "type_lookup" with:
        """json
        {"module": "QtQuick", "type": "<type>"}
        """
      Then the answer's "/object_methods" is <methods>

      Examples:
        | type | methods                                                                                                         |
        | Item | ["destroy", "hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"] |
        | font | ["hasOwnProperty", "isPrototypeOf", "propertyIsEnumerable", "toLocaleString", "toString", "valueOf"]            |

  # https://github.com/hal-c2/ljos-ui/issues/1875
  Rule: A name of a module Ljós does not build is unsupported, not unknown

    # Qt's table lists these modules only where that Qt has them installed. The answer is the
    # same with such a table, with another and with none.
    Scenario Outline: <query> is unsupported
      When the agent calls the tool "api_status" with:
        """json
        {"query": "<query>"}
        """
      Then the answer's "/rows/0/status" is "unsupported"
      And the answer's "/rows/0/module" is "<module>"
      And the answer's "/rows/0/kind" is "<kind>"

      Examples:
        | query                                | module                 | kind     |
        | Qt3D.Core.Entity                     | Qt3D.Core              | type     |
        | Qt3D.Core.Entity.components          | Qt3D.Core              | property |
        | Qt3D.Core.Entity.onComponentsChanged | Qt3D.Core              | signal   |
        | Qt3D.Core.Entity.destroy             | Qt3D.Core              | method   |
        | QtGraphs.GraphsView                  | QtGraphs               | type     |
        | QtQuick3D.SpatialAudio.SpatialSound  | QtQuick3D.SpatialAudio | type     |

    Scenario Outline: <query> names no type
      When the agent calls the tool "api_status" with:
        """json
        {"query": "<query>"}
        """
      Then the agent is refused with "not_found"

      Examples:
        | query     |
        | Qt3D.Core |
        | QtGraphs  |
        | QtGraphs. |

    Scenario: A slip in a module Ljós builds is still not found
      When the agent calls the tool "api_status" with:
        """json
        {"query": "QtQuick.Rectangel"}
        """
      Then the agent is refused with "not_found"
