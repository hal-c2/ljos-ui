# Sources:
#   https://gitlab.gnome.org/GNOME/at-spi2-core (org.a11y.Bus, org.a11y.Status)
#   https://dbus.freedesktop.org/doc/dbus-specification.html#bus-messages-name-has-owner
#   https://github.com/hal-c2/ljos-ui/issues/1982

@ljos-only @desktop
Feature: An application in the desktop sandbox joins the accessibility bus
  A desktop's session bus says whether something reads accessibility trees
  (`IsEnabled` of `org.a11y.Status`), and an application joins the
  accessibility bus (AT-SPI) only while it does. In the desktop sandbox
  (`mise run desktop:cua`) it was left to `cua-driver` to say so, which it
  does if it finds the accessibility registry as it starts. The sandbox
  started both at the same time. On a busy machine the driver came first,
  and then no application of that sandbox joined, however long a scenario
  waited for it. The sandbox now waits until the registry is there, and
  says itself that the trees are read.

  Scenario: The application joins, and only its adapter answers there
    Given the QML:
      """ljos
      import Ljos.Ui
      Rectangle { width: 200; height: 100; fill: "#3366cc" }
      """
    When the application has joined the accessibility bus
    And 1000 milliseconds pass
    And the wakes of the application's threads are counted
    And the accessibility bus pings the application
    Then the window's thread woke at most 0 times since the wakes were counted
