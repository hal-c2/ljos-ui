# Sources:
#   https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html
#   https://dbus.freedesktop.org/doc/dbus-specification.html#message-bus-starting-services
#   docs/ARCHITECTURE.md (principle 6: 0 % CPU when idle)

@ljos-only @desktop
Feature: The desktop sandbox's portal runs before an application starts
  A desktop session starts its settings portal (xdg-desktop-portal) when
  its user logs in, so an application's first question to the portal is
  answered as it starts. The desktop sandbox (`mise run desktop:cua`) left
  the portal for its bus to start on the first application's question,
  and the portal takes seconds to come up while it looks for backends the
  sandbox does not have. Its answer then came after the application looked
  at rest: the threads that hear the bus woke for it, and a scenario that
  counted the wakes of a still window saw wakes that were not the
  window's. The sandbox now starts the portal as it comes up.

  # The application asks the portal for the desktop's settings as it
  # starts, and the bus for the changes of the keys it reads. A portal that
  # runs answers in about a millisecond; one the bus starts on the question
  # took 318 ms on an idle machine and seconds on a busy one, so the time
  # given tells them apart wherever this runs first.
  Scenario: The session bus answers an application as it starts
    Given the QML:
      """ljos
      import Ljos.Ui
      Rectangle { width: 200; height: 100; fill: "#3366cc" }
      """
    When 1000 milliseconds pass
    Then the session bus answered each call the application made within 100 milliseconds
