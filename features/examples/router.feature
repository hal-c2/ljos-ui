# Sources:
#   examples/router/README.md (what the example does)
#   docs/ARCHITECTURE.md (§10.4: routes and links)
# Qt has no router: these are Ljós's own.

@ljos-only @headless
Feature: The router example
  `examples/router` declares its routes in `Main.qml` and keeps their
  logic in `routes.ts`: a layout with the navigation and an outlet, a list
  whose search sorts it, a page per person that waits for its loader, a
  guarded settings page and a catch-all. These scenarios load the example
  as it ships and use it as its README says.

  Background:
    Given the files of the example "router"
    When "Main.qml" is loaded

  Scenario: The example starts at home, inside its layout
    Then the property "location" of "router" is "/"
    And the object "shell" exists
    And the object "home" exists

  Scenario: A link in the navigation shows its route in the outlet
    When the user clicks the "link" "People"
    Then the property "location" of "router" is "/people"
    And the object "people" exists
    And the object "shell" exists

  Scenario: A person's page is given what its loader found
    When the user clicks the "link" "People"
    And the user clicks the "link" "Grace Hopper — Compiler writer"
    Then the property "location" of "router" is "/people/2"
    And the property "text" of "name" is "Grace Hopper"

  Scenario: An id that is not a number keeps the router where it was
    When the method "navigate" of "router" is called with "/people/ada"
    Then the property "location" of "router" is "/"
    And the property "error" of "router" is "not a person: ada"

  Scenario: The guard sends the router to sign in first
    When the user clicks the "link" "Settings"
    Then the property "location" of "router" is "/sign-in?next=%2Fsettings"
    When the user clicks the "button" "Sign in"
    Then the property "location" of "router" is "/settings"
    And the object "settings" exists

  Scenario: A link from outside opens the person it names
    When the application is opened at the link "ljos-router://people/3"
    Then the application took the link
    And the property "text" of "name" is "Katherine Johnson"

  Scenario: Back goes back through the history
    When the user clicks the "link" "People"
    And the user presses the system's Back
    Then the property "location" of "router" is "/"

  Scenario: The Back button goes back too
    When the user clicks the "link" "People"
    And the user clicks the "link" "Grace Hopper — Compiler writer"
    And the user clicks the "button" "Back"
    Then the property "location" of "router" is "/people"
