# Sources:
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#color-prop
#   https://doc.qt.io/qt-6/qml-qtquick-window.html#flags-prop
#   https://wayland.app/protocols/kde-blur
#   https://specifications.freedesktop.org/wm-spec/latest/ (_NET_SUPPORTED, _NET_WM_CM_Sn)
#   https://learn.microsoft.com/en-us/windows/win32/api/dwmapi/ne-dwmapi-dwmwindowattribute (DWMWA_SYSTEMBACKDROP_TYPE)
# Qt has no way for a QML window to ask the window system to blur what is
# behind it; `backdrop` is Ljós's own, so the scenarios run on Ljós only.
# What the window system does with the request cannot be seen without one:
# the scenarios say what the window system is asked for. How each platform
# answers is in docs/ARCHITECTURE.md (section 7.3, the backdrop).

@ljos-only
Feature: A window asks for a backdrop
  A window's backdrop is what the window system draws behind it, seen
  through the parts of the window its colour leaves see-through. A window
  asks for a blurred one with `backdrop: Window.BlurBackdrop`, and for the
  system's glass with `Window.GlassBackdrop`, which is the blurred one
  where the system has no glass. Where the window system has neither,
  nothing changes. `backdrop` reads what the window asked for, and
  `effectiveBackdrop` what the window system draws: the glass, a blur, or
  none where it has neither, or where Reduce Transparency makes what it
  draws opaque. The backdrop is light or dark with the colour scheme in
  effect: the application's own when it set one, else the system's.

  Scenario: A window asks for no backdrop unless it says so
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        property bool none: backdrop === Window.NoBackdrop
      }
      """
    Then the property "none" of "w" is true
    And the window system is asked for no backdrop behind "w"

  Scenario: A see-through window asks for a blurred backdrop
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "#80000000"
        backdrop: Window.BlurBackdrop
      }
      """
    Then the window system is asked for a blurred backdrop behind "w"

  Scenario: A window that gives up its backdrop asks for none again
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: Window.BlurBackdrop
        function plain() { backdrop = Window.NoBackdrop }
      }
      """
    When the method "plain" of "w" is called
    Then the property "backdrop" of "w" is 0
    And the window system is asked for no backdrop behind "w"

  Scenario: A window that asks for a backdrop later is asked for it then
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
      }
      """
    When the property "backdrop" of "w" is set to 1
    Then the window system is asked for a blurred backdrop behind "w"

  Scenario: A blurred backdrop is dark while the system's scheme is
    Given the system setting "color scheme" is dark
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: Window.BlurBackdrop
      }
      """
    Then the window system is asked for a dark blurred backdrop behind "w"
    When the system setting "color scheme" changes to light
    Then the window system is asked for a light blurred backdrop behind "w"

  Scenario: The application's own colour scheme picks the backdrop's
    Given the system setting "color scheme" is dark
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: Window.BlurBackdrop
        function light() { Qt.styleHints.colorScheme = Qt.ColorScheme.Light }
        function system() { Qt.styleHints.colorScheme = Qt.ColorScheme.Unknown }
      }
      """
    When the method "light" of "w" is called
    Then the window system is asked for a light blurred backdrop behind "w"
    When the method "system" of "w" is called
    Then the window system is asked for a dark blurred backdrop behind "w"

  Scenario: A window asks for the system's glass
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: Window.GlassBackdrop
        property bool glass: backdrop === 2
      }
      """
    Then the property "glass" of "w" is true
    And the window system is asked for a glass backdrop behind "w"

  Scenario: A window goes from glass to a blur and back
    Given the system setting "color scheme" is dark
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
      }
      """
    When the property "backdrop" of "w" is set to 2
    Then the window system is asked for a dark glass backdrop behind "w"
    When the property "backdrop" of "w" is set to 1
    Then the window system is asked for a dark blurred backdrop behind "w"
    When the property "backdrop" of "w" is set to 0
    Then the window system is asked for no backdrop behind "w"

  Scenario Outline: A window reads which backdrop the window system draws
    Given the window system draws <system>
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: <asked>
      }
      """
    Then the property "effectiveBackdrop" of "w" is <drawn>

    Examples:
      | system                          | asked                 | drawn |
      | glass and blurred backdrops     | Window.GlassBackdrop  | 2     |
      | glass and blurred backdrops     | Window.BlurBackdrop   | 1     |
      | glass and blurred backdrops     | Window.NoBackdrop     | 0     |
      | blurred backdrops but no glass  | Window.GlassBackdrop  | 1     |
      | blurred backdrops but no glass  | Window.BlurBackdrop   | 1     |
      | no backdrops                    | Window.GlassBackdrop  | 0     |
      | no backdrops                    | Window.BlurBackdrop   | 0     |

  Scenario: Without a window system a window draws no backdrop
    Given the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: Window.GlassBackdrop
        property bool none: effectiveBackdrop === Window.NoBackdrop
      }
      """
    Then the property "none" of "w" is true

  Scenario: Reduce Transparency leaves the window no backdrop to show through
    Given the window system draws glass and blurred backdrops
    And the system setting "reduced transparency" is true
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        backdrop: Window.GlassBackdrop
      }
      """
    Then the property "effectiveBackdrop" of "w" is 0
    And the window system is asked for a glass backdrop behind "w"
    When the system setting "reduced transparency" changes to false
    Then the property "effectiveBackdrop" of "w" is 2

  Scenario: What the window system draws follows the window's request and the window system
    Given the window system draws glass and blurred backdrops
    And the QML:
      """qml
      import QtQuick
      Window {
        objectName: "w"
        width: 100; height: 100
        color: "transparent"
        property int changes: 0
        onEffectiveBackdropChanged: changes++
      }
      """
    Then the property "effectiveBackdrop" of "w" is 0
    When the property "backdrop" of "w" is set to 2
    Then the property "effectiveBackdrop" of "w" is 2
    When the window system starts drawing blurred backdrops but no glass
    Then the property "effectiveBackdrop" of "w" is 1
    When the window system starts drawing no backdrops
    Then the property "effectiveBackdrop" of "w" is 0
    And the property "changes" of "w" is 3

  Rule: A desktop says what its compositor draws, and when that changes

    # The desktop sandbox is sway: its Wayland has no blur global
    # (org_kde_kwin_blur_manager), and its X11 window manager, which is the
    # compositing manager there, announces no blur of KDE's until a
    # scenario does it for it. KDE's compositor announces the blur on X11
    # as a property of the root window named after the window property; an
    # X server's _NET_SUPPORTED naming it says the same. Windows draws its
    # system backdrop from build 22621 on, and its Transparency effects
    # switch is Reduce Transparency above; neither KWin nor Windows runs
    # here.
    @desktop
    Scenario: A Wayland compositor without a blur draws no backdrop
      Given the QML:
        """qml
        import QtQuick
        Window {
          objectName: "w"
          width: 200; height: 100; visible: true
          color: "transparent"
          backdrop: Window.BlurBackdrop
        }
        """
      Then the property "effectiveBackdrop" of "w" is 0

    @desktop
    Scenario: On X11 the blur is drawn while the compositing manager announces it
      Given the application is a client of an X server
      And the QML:
        """qml
        import QtQuick
        Window {
          objectName: "w"
          width: 200; height: 100; visible: true
          color: "transparent"
          backdrop: Window.GlassBackdrop
        }
        """
      Then the property "effectiveBackdrop" of "w" is 0
      When the X server's compositing manager announces KDE's blur
      Then the property "effectiveBackdrop" of "w" becomes 1 within 2000 milliseconds
      When the X server's compositing manager stops announcing KDE's blur
      Then the property "effectiveBackdrop" of "w" becomes 0 within 2000 milliseconds

    @desktop
    Scenario: A window that listens to its compositor sleeps
      Given the application is a client of an X server
      And the X server's compositing manager has announced KDE's blur
      And the QML:
        """qml
        import QtQuick
        Window {
          objectName: "w"
          width: 200; height: 100; visible: true
          color: "transparent"
          backdrop: Window.BlurBackdrop
        }
        """
      Then the property "effectiveBackdrop" of "w" is 1
      When 1000 milliseconds pass
      And the wakes of the application's threads are counted
      And 2000 milliseconds pass
      Then no thread but the window's woke since they were counted
