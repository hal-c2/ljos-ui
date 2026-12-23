import QtQuick
import QtTest

// What a tree makes in its own Component.onDestruction is told that it goes,
// like all else that was completed.
TestCase {
    id: testCase
    name: "LateObjects"
    when: windowShown
    width: 100
    height: 100
    visible: true

    property int made: 0
    property int told: 0

    component Leaf: Item {
        width: 10
        height: 10
        Component.onCompleted: testCase.made++
        Component.onDestruction: testCase.told++
    }

    function addTwo() {
        feed.append({ n: 0 });
        feed.append({ n: 1 });
    }

    ListModel { id: feed }

    Component {
        id: repeater
        Repeater {
            model: feed
            delegate: Leaf {}
            Component.onDestruction: testCase.addTwo()
        }
    }
    Component {
        id: list
        ListView {
            width: 100
            height: 100
            model: feed
            delegate: Leaf {}
            Component.onDestruction: {
                testCase.addTwo();
                forceLayout();
            }
        }
    }
    Component {
        id: child
        Item {
            Repeater {
                model: feed
                delegate: Leaf {}
                Component.onDestruction: testCase.addTwo()
            }
        }
    }
    Component {
        id: page
        Item {
            Repeater {
                model: feed
                delegate: Leaf {}
            }
        }
    }
    Component {
        id: holder
        Loader {}
    }
    Component {
        id: owning
        Item {
            property alias own: own
            Component {
                id: own
                Leaf {}
            }
        }
    }

    Component {
        id: outer
        Leaf {}
    }
    Component {
        id: loading
        Item {
            property alias inner: inner
            Loader {
                id: inner
                asynchronous: true
                sourceComponent: outer
            }
        }
    }

    function init() {
        feed.clear();
        made = 0;
        told = 0;
    }

    function test_made_in_a_handler_data() {
        return [
            { tag: "repeater, off", component: repeater, off: true },
            { tag: "list, off", component: list, off: true },
            { tag: "child, off", component: child, off: true },
            { tag: "repeater, destroyed", component: repeater, off: false },
            { tag: "list, destroyed", component: list, off: false },
            { tag: "child, destroyed", component: child, off: false },
        ];
    }

    function test_made_in_a_handler(data) {
        const loader = createTemporaryObject(holder, testCase, { sourceComponent: data.component });
        if (data.off)
            loader.active = false;
        else
            loader.destroy();
        wait(50);
        compare(made, 2);
        compare(told, 2);
    }

    function test_added_after_the_loader_is_off() {
        const loader = createTemporaryObject(holder, testCase, { sourceComponent: page });
        loader.active = false;
        addTwo();
        wait(50);
        compare(made, 0);
        compare(feed.count, 2);
    }

    // What is still being made of a component goes with the tree that is
    // written in.
    function test_incubated_as_the_tree_goes() {
        failOnWarning(/.?/);
        const loader = createTemporaryObject(holder, testCase, { sourceComponent: owning });
        const incubator = loader.item.own.incubateObject(testCase);
        compare(incubator.status, Component.Loading);
        loader.active = false;
        tryVerify(() => incubator.status === Component.Error);
        compare(incubator.object, null);
        compare(made, 0);
        compare(told, 0);
    }

    function test_loaded_as_the_tree_goes() {
        failOnWarning(/.?/);
        const loader = createTemporaryObject(holder, testCase, { sourceComponent: owning });
        const other = createTemporaryObject(holder, testCase, { asynchronous: true });
        other.sourceComponent = loader.item.own;
        compare(other.status, Loader.Loading);
        loader.active = false;
        tryCompare(other, "status", Loader.Error);
        compare(other.item, null);
        compare(other.progress, 0);
        compare(made, 0);
        compare(told, 0);
    }

    // The Loader goes itself, and says nothing of what it was making.
    function test_loading_as_its_own_tree_goes() {
        failOnWarning(/.?/);
        const loader = createTemporaryObject(holder, testCase, { sourceComponent: loading });
        const inner = loader.item.inner;
        compare(inner.status, Loader.Loading);
        const seen = [];
        inner.statusChanged.connect(() => seen.push("status"));
        inner.itemChanged.connect(() => seen.push("item"));
        loader.active = false;
        wait(50);
        compare(seen, []);
        compare(made, told);
    }
}
