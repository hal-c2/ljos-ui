# Sources:
#   https://github.com/hal-c2/ljos-ui/issues/967
#   https://github.com/hal-c2/ljos-ui/issues/918
#   docs/ARCHITECTURE.md (§10.4: routes and links)
#   https://developer.android.com/training/app-links/deep-linking
#   https://developer.android.com/guide/components/activities/tasks-and-back-stack (singleTask, onNewIntent)
# An application names the schemes of its links in its package's
# `[package.metadata.ljos.android] schemes`; the activity takes a VIEW of
# each, and hands the link to the router that takes it, whether the link
# started the application or found it running. The scenarios' application
# (examples/android_scenarios) takes `ljos-scenarios:`.
@ljos-only @android
Feature: A link opens the application on a phone
  A link of the application's own scheme, opened anywhere on the phone,
  opens the application at it.

  Background:
    Given the QML:
      """qml
      import QtQuick
      import Ljos
      Window {
        objectName: "w"; visible: true
        Router {
          objectName: "router"; initial: "/"; scheme: "ljos-scenarios"
          anchors.fill: parent
          Route { path: "/"; component: Item { objectName: "home" } }
          Route { path: "/about"; component: Item { objectName: "about" } }
          Route { path: "/users/:id"; component: Item { objectName: "user"; required property string id } }
        }
      }
      """

  Scenario: A link reaches the running application's router
    When the application is opened at the link "ljos-scenarios://about"
    Then the property "location" of "router" becomes "/about" within 5000 milliseconds

  Scenario: A link that starts the application reaches its router
    When the system ends the application's process
    And the application is opened at the link "ljos-scenarios://users/3"
    Then the property "location" of "router" becomes "/users/3" within 5000 milliseconds
