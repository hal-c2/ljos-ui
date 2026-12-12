# Sources:
#   https://specifications.freedesktop.org/icon-theme-spec/latest/
#   https://specifications.freedesktop.org/basedir-spec/latest/
#   https://flatpak.github.io/xdg-desktop-portal/docs/doc-org.freedesktop.portal.Settings.html
#   https://doc.qt.io/qt-6/qicon.html#fromTheme
#   https://doc.qt.io/qt-6/qtquickcontrols-icons.html
# On Linux an icon's name is looked up in the desktop's icon theme, as the
# freedesktop Icon Theme Specification says: the theme the desktop names,
# then the themes it inherits from, then hicolor, then the icons beside
# the themes; in the user's data directory before the system's
# ($XDG_DATA_DIRS); in the directory whose size is the icon's, else the
# closest. The themes here are fixtures (features/fixtures/xdg-icon-themes):
# Fjord inherits from Heidi, and each icon is one colour so that the
# picture says which file was found. The oracle cannot be given a desktop
# or its icon themes, so the scenarios run on Ljós only.

@ljos-only
Feature: An icon's name is looked up in the desktop's icon theme
  `icon.name` and an `IconImage`'s `name` show the picture of that name
  in the icon theme the desktop says it uses, looked up as the freedesktop
  Icon Theme Specification describes.

  Background:
    Given the system has the folder "/opt/fixture/share" with the files of "fixtures/xdg-icon-themes"
    And the application's environment has "XDG_DATA_DIRS" set to "/opt/fixture/share"

  Rule: A name is found in the theme, what it inherits, hicolor, then beside the themes

    Background:
      Given the desktop setting "org.gnome.desktop.interface" "icon-theme" is "Fjord"

    @api-QtQuick.Controls.impl.IconImage.name
    Scenario Outline: <name> is <what>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Rectangle {
          width: 100; height: 100; color: "white"
          IconImage { name: "<name>"; width: 32; height: 32 }
        }
        """
      Then the pixel at 16, 16 of the window is "<colour>"

      Examples:
        | name           | what                                     | colour  |
        | ljos-vector    | the theme's own                          | #0000ff |
        | ljos-shared    | the theme's over the one it inherits     | #ff8000 |
        | ljos-inherited | the inherited theme's                    | #008080 |
        | ljos-hicolor   | hicolor's, which every theme falls to    | #808000 |
        | ljos-loose     | the one beside the themes                | #ff00ff |
        | no-such-icon   | nothing                                  | #ffffff |

    Scenario: The user's own icons come before the system's
      Given the user has the text file ".local/share/icons/Fjord/scalable/actions/ljos-shared.svg":
        """
        <svg xmlns="http://www.w3.org/2000/svg" width="16" height="16" viewBox="0 0 16 16"><rect width="16" height="16" fill="#00ffff"/></svg>
        """
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Rectangle {
          width: 100; height: 100; color: "white"
          IconImage { name: "ljos-shared"; width: 32; height: 32 }
        }
        """
      Then the pixel at 16, 16 of the window is "#00ffff"

    # Fjord has ljos-size at 16 and at 48 pixels, each its own picture: an
    # icon takes the one of its size, else the closest.
    Scenario Outline: An icon <size> pixels wide takes the picture <which>
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Rectangle {
          width: 100; height: 100; color: "white"
          IconImage { name: "ljos-size"; width: <size>; height: <size> }
        }
        """
      Then the pixel at 6, 6 of the window is "<colour>"

      Examples:
        | size | which                | colour  |
        | 16   | made for 16 pixels   | #ff0000 |
        | 24   | made for 16 pixels   | #ff0000 |
        | 40   | made for 48 pixels   | #00ff00 |
        | 48   | made for 48 pixels   | #00ff00 |

    @api-QtQuick.Controls.AbstractButton.icon.name
    Scenario: A button shows the theme's icon of its name
      Given the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.Basic
        Rectangle {
          width: 200; height: 100; color: "white"
          Button { objectName: "named"; icon.name: "ljos-vector" }
          Button { objectName: "unknown"; y: 50; icon.name: "no-such-icon" }
        }
        """
      Then the property "implicitContentWidth" of "named" is 24
      And the property "implicitContentHeight" of "named" is 24
      And the property "implicitContentWidth" of "unknown" is 0

  Rule: A desktop that names no theme it has falls back to hicolor

    Scenario: A theme that is not installed is hicolor
      Given the desktop setting "org.gnome.desktop.interface" "icon-theme" is "NoSuchTheme"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Rectangle {
          width: 100; height: 100; color: "white"
          IconImage { x: 0; name: "ljos-shared"; width: 32; height: 32 }
          IconImage { x: 50; name: "ljos-vector"; width: 32; height: 32 }
        }
        """
      Then the pixel at 16, 16 of the window is "#000080"
      And the pixel at 66, 16 of the window is "#ffffff"

    Scenario: KDE's name for its icon theme is followed too
      Given the desktop setting "org.kde.kdeglobals.Icons" "Theme" is "Heidi"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Rectangle {
          width: 100; height: 100; color: "white"
          IconImage { name: "ljos-shared"; width: 32; height: 32 }
        }
        """
      Then the pixel at 16, 16 of the window is "#800080"

  Rule: A theme the desktop changes to is the one asked from then on

    Scenario: An icon asked for after the change is the new theme's
      Given the desktop setting "org.gnome.desktop.interface" "icon-theme" is "Fjord"
      And the QML:
        """qml
        import QtQuick
        import QtQuick.Controls.impl
        Rectangle {
          width: 100; height: 100; color: "white"
          IconImage { objectName: "icon"; name: "ljos-vector"; width: 32; height: 32 }
        }
        """
      When the desktop setting "org.gnome.desktop.interface" "icon-theme" changes to "Heidi"
      And the property "name" of "icon" is set to "ljos-shared"
      Then the pixel at 16, 16 of the window is "#800080"
