// Ljos.Controls.Universal's window (#1260): Qt's Universal window, whose
// theme and accent are the window's Appearance. What no item sets is then
// what Ljos.Design's Colors say, which follow the platform, where Qt's
// Universal style starts light and Cobalt whatever the platform is.
import QtQuick
import QtQuick.Controls.Universal as U
import Ljos.Design

U.ApplicationWindow {
    U.Universal.theme: Appearance.dark ? U.Universal.Dark : U.Universal.Light
    U.Universal.accent: Appearance.accent
}
