// A router: a tree of routes declared here, its logic in routes.ts.
//
//   ljos run examples/router/Main.qml
//   ljos run examples/router/Main.qml --open ljos-router://people/2 \
//       --single-instance dev.ljos.RouterDemo
//
// The layout route's page has the navigation and an Outlet, where the
// route below it shows. The Back button, and the system's Back on a
// phone (its button or swipe), go back through the history.
import QtQuick
import Ljos
import "routes.ts" as R

Router {
    id: router
    objectName: "router"
    width: 560
    height: 400
    initial: "/"
    scheme: "ljos-router"
    hosts: ["router.ljos.dev"]

    component NavLink: Link {
        id: link
        required property string label
        implicitWidth: caption.implicitWidth + 24
        implicitHeight: 32
        Accessible.name: label
        Rectangle {
            anchors.fill: parent
            radius: 6
            color: link.active ? "#2f6fde" : (link.containsMouse ? "#e3e9f5" : "transparent")
        }
        Text {
            id: caption
            anchors.centerIn: parent
            text: link.label
            color: link.active ? "white" : "#1d2733"
            font.pixelSize: 15
        }
    }

    Route {
        path: "/"
        component: Rectangle {
            objectName: "shell"
            color: "#f6f8fb"
            Column {
                anchors.fill: parent
                anchors.margins: 16
                spacing: 12
                Row {
                    spacing: 8
                    Rectangle {
                        width: 40
                        height: 32
                        radius: 6
                        color: backArea.containsPress ? "#e3e9f5" : "transparent"
                        opacity: router.canGoBack ? 1 : 0.35
                        Accessible.role: Accessible.Button
                        Accessible.name: "Back"
                        Text { anchors.centerIn: parent; text: "‹"; color: "#1d2733"; font.pixelSize: 22 }
                        MouseArea {
                            id: backArea
                            anchors.fill: parent
                            enabled: router.canGoBack
                            onClicked: router.back()
                        }
                    }
                    NavLink { to: "/"; label: "Home" }
                    NavLink { to: "/people"; label: "People" }
                    NavLink { to: "/settings"; label: "Settings" }
                    Text {
                        objectName: "where"
                        anchors.verticalCenter: parent.verticalCenter
                        leftPadding: 12
                        color: "#5b6573"
                        text: router.loading ? "loading…" : router.location
                    }
                }
                Text {
                    objectName: "error"
                    visible: router.error !== ""
                    color: "#b3261e"
                    text: router.error
                }
                Outlet {
                    objectName: "outlet"
                    width: parent.width
                    height: parent.height - 56
                }
            }
        }

        Route {
            path: ""
            component: Text {
                objectName: "home"
                text: "Pick someone under People, or open a link such as ljos-router://people/2."
                wrapMode: Text.Wrap
                font.pixelSize: 16
            }
        }
        Route {
            path: "people"
            validateSearch: R.listSearch
            component: Column {
                objectName: "people"
                required property var search
                spacing: 6
                Row {
                    spacing: 8
                    NavLink { to: "/people"; search: ({ sort: "name" }); label: "By name" }
                    NavLink { to: "/people"; search: ({ sort: "role" }); label: "By role" }
                }
                Repeater {
                    model: R.sorted(search)
                    NavLink {
                        required property var modelData
                        to: "/people/:id"
                        params: ({ id: modelData.id })
                        label: modelData.name + " — " + modelData.role
                    }
                }
            }
        }
        Route {
            path: "people/:id"
            parseParams: R.personParams
            load: R.loadPerson
            component: Column {
                objectName: "person"
                required property var loaderData
                spacing: 8
                Text { objectName: "name"; text: loaderData.name; font.pixelSize: 22 }
                Text { text: loaderData.role; color: "#5b6573"; font.pixelSize: 16 }
                NavLink { to: "/people"; label: "All people" }
            }
        }
        Route {
            path: "settings"
            beforeLoad: R.mustSignIn
            component: Text { objectName: "settings"; text: "Settings, for the signed in."; font.pixelSize: 16 }
        }
        Route {
            path: "sign-in"
            component: Column {
                objectName: "signIn"
                required property var search
                spacing: 8
                Text { text: "Sign in to see " + (search.next ?? "/"); font.pixelSize: 16 }
                Rectangle {
                    width: 96
                    height: 32
                    radius: 6
                    color: "#2f6fde"
                    Accessible.role: Accessible.Button
                    Accessible.name: "Sign in"
                    Text { anchors.centerIn: parent; text: "Sign in"; color: "white"; font.pixelSize: 15 }
                    MouseArea {
                        objectName: "signInButton"
                        anchors.fill: parent
                        onClicked: {
                            R.signIn()
                            router.navigate(search.next ?? "/", { replace: true })
                        }
                    }
                }
            }
        }
        Route {
            path: "*"
            component: Text { objectName: "notFound"; text: "Nothing is at " + router.location; font.pixelSize: 16 }
        }
    }
}
