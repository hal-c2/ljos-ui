package dev.ljos.scenarios;

import android.accessibilityservice.AccessibilityService;
import android.content.Intent;
import android.os.Bundle;
import android.view.accessibility.AccessibilityEvent;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.accessibility.AccessibilityWindowInfo;
import java.util.ArrayList;
import java.util.List;

/**
 * The scenarios' own assistive technology (features/mobile/screen-reader.feature):
 * it asks the application's nodes for what a screen reader asks, through
 * the system, as TalkBack does. It runs in a process of its own, as
 * TalkBack does in its: what it asks reaches the application across
 * processes. The runner turns it on in the secure settings and hands it
 * each request through {@link ScenarioAsk}.
 */
public class ScenarioAccess extends AccessibilityService {
    /** The service while the system has it connected; none before or after. */
    static volatile ScenarioAccess connected;

    @Override
    protected void onServiceConnected() {
        connected = this;
    }

    @Override
    public boolean onUnbind(Intent intent) {
        connected = null;
        return super.onUnbind(intent);
    }

    @Override
    public void onAccessibilityEvent(AccessibilityEvent event) {}

    @Override
    public void onInterrupt() {}

    /**
     * Asks the node of the application's windows whose class ends in
     * {@code className} and whose name is {@code name} to do {@code action}
     * with {@code arguments}. A node's name is what it is described as, or
     * else its text, as the runner reads the tree. Returns whether the node
     * did it, or null when there is no such node.
     */
    Boolean perform(String className, String name, int action, Bundle arguments) {
        AccessibilityNodeInfo node = find(className, name);
        if (node == null) {
            return null;
        }
        return node.performAction(action, arguments);
    }

    /** What the application's windows hold, one "Class:name" a node, for a node not found. */
    String seen() {
        List<String> seen = new ArrayList<>();
        for (AccessibilityNodeInfo root : roots()) {
            collect(root, seen);
        }
        return String.join(", ", seen);
    }

    private AccessibilityNodeInfo find(String className, String name) {
        for (AccessibilityNodeInfo root : roots()) {
            AccessibilityNodeInfo found = find(root, className, name);
            if (found != null) {
                return found;
            }
        }
        return null;
    }

    // Every window of the application's: with a field focused the input
    // method's window can be the active one.
    private List<AccessibilityNodeInfo> roots() {
        List<AccessibilityNodeInfo> roots = new ArrayList<>();
        for (AccessibilityWindowInfo window : getWindows()) {
            AccessibilityNodeInfo root = window.getRoot();
            if (root != null
                    && root.getPackageName() != null
                    && getPackageName().contentEquals(root.getPackageName())) {
                roots.add(root);
            }
        }
        return roots;
    }

    private static AccessibilityNodeInfo find(
            AccessibilityNodeInfo node, String className, String name) {
        if (classOf(node).equals(className) && nameOf(node).equals(name)) {
            return node;
        }
        for (int i = 0; i < node.getChildCount(); i++) {
            AccessibilityNodeInfo child = node.getChild(i);
            if (child != null) {
                AccessibilityNodeInfo found = find(child, className, name);
                if (found != null) {
                    return found;
                }
            }
        }
        return null;
    }

    private static void collect(AccessibilityNodeInfo node, List<String> seen) {
        if (!nameOf(node).isEmpty()) {
            seen.add(classOf(node) + ":" + nameOf(node));
        }
        for (int i = 0; i < node.getChildCount(); i++) {
            AccessibilityNodeInfo child = node.getChild(i);
            if (child != null) {
                collect(child, seen);
            }
        }
    }

    private static String classOf(AccessibilityNodeInfo node) {
        CharSequence name = node.getClassName();
        if (name == null) {
            return "";
        }
        String full = name.toString();
        return full.substring(full.lastIndexOf('.') + 1);
    }

    private static String nameOf(AccessibilityNodeInfo node) {
        CharSequence desc = node.getContentDescription();
        if (desc != null && desc.length() > 0) {
            return desc.toString();
        }
        CharSequence text = node.getText();
        return text == null ? "" : text.toString();
    }
}
