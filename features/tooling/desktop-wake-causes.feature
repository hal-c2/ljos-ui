# Sources:
#   docs/ARCHITECTURE.md (principle 6: 0 % CPU when idle)
#   https://dbus.freedesktop.org/doc/dbus-specification.html#bus-messages-become-monitor
#   https://gitlab.gnome.org/GNOME/at-spi2-core (org.a11y.Bus.GetAddress)
#   https://github.com/hal-c2/ljos-ui/issues/982
#   https://github.com/hal-c2/ljos-ui/issues/1505
#   https://github.com/hal-c2/ljos-ui/issues/1982
#   https://dbus.freedesktop.org/doc/dbus-specification.html#standard-interfaces-peer

# The oracle's threads cannot be read from outside it.
@ljos-only @desktop
Feature: A wake of a still application is told with what woke it
  A check that a still application did not wake names, when it fails,
  each thread that woke and what it sleeps in, and what the buses it is
  on sent it: the session bus, and the accessibility bus (AT-SPI) that a
  desktop runs beside it, whose address the session bus gives
  (`org.a11y.Bus.GetAddress`). Both are watched from outside the
  application, from before it connects, so watching costs it nothing.
  The application is not asleep while one of its threads still waits on
  what it asked as it started, as the desktop's settings from the portal:
  its UI thread sleeps, but the answer will wake it. `app_watch` names
  each such wait (`rest.waiting_on`), and `until_asleep` waits them out,
  so that wakes counted from there are the application's own. What the
  accessibility bus sends wakes the accessibility adapter's own thread,
  `accesskit`, and no other: a check that nothing woke lets that thread
  off only when the accessibility bus is seen to have sent the
  application something, and otherwise names it.

  Background:
    Given the QML:
      """ljos
      import Ljos.Ui
      Rectangle { width: 200; height: 100; fill: "#3366cc" }
      """

  # The application joins the accessibility bus some time after its window
  # is up, later on a busy machine. Joining is what the bus sends it, and
  # its thread works on it, so the wakes are counted once it is over.

  # With no screen reader running nothing on the accessibility bus has a
  # reason to wake a window nobody touches.
  Scenario: The accessibility bus sends a still window nothing
    When the application has joined the accessibility bus
    And 1000 milliseconds pass
    And the wakes of the application's threads are counted
    And 2000 milliseconds pass
    Then the accessibility bus sent the application nothing since the wakes were counted

  # A screen reader's registry pings each application it knows of, at
  # times of its own, to see it is still there. The answer is the
  # adapter's alone: neither async-io's shared reactor thread nor any
  # thread of the application's wakes for it.
  Scenario: A ping on the accessibility bus wakes only the accessibility adapter's thread
    When the application has joined the accessibility bus
    And 1000 milliseconds pass
    And the wakes of the application's threads are counted
    And the accessibility bus pings the application
    And 500 milliseconds pass
    Then no thread but the window's woke since they were counted
    And the window's thread woke at most 0 times since the wakes were counted

  # The sandbox starts the settings portal before the application, so its
  # answer comes as the application starts.
  Scenario: An application asleep waits on nothing it asked as it started
    When the agent calls the tool "app_watch" with:
      """json
      {"until_asleep": true}
      """
    Then the answer's "/rest/asleep" is true
    And the answer's "/rest/waiting_on" has 0 entries
