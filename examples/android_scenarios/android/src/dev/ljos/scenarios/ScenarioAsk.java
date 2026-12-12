package dev.ljos.scenarios;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;

/**
 * Hands {@link ScenarioAccess} one request from the runner's broadcast:
 * the node's class and name, the action's number, and the action's
 * arguments as the extras named as AccessibilityNodeInfo names them. The
 * broadcast's result says what came of it, for {@code am broadcast} to
 * print: {@link #DONE}, {@link #REFUSED}, {@link #NO_NODE} (its data what
 * there is) or {@link #NO_SERVICE}.
 */
public class ScenarioAsk extends BroadcastReceiver {
    static final int NO_SERVICE = 0;
    static final int DONE = 1;
    static final int REFUSED = 2;
    static final int NO_NODE = 3;

    @Override
    public void onReceive(Context context, Intent intent) {
        ScenarioAccess access = ScenarioAccess.connected;
        if (access == null) {
            setResultCode(NO_SERVICE);
            return;
        }
        String className = intent.getStringExtra("class");
        String name = intent.getStringExtra("name");
        int action = intent.getIntExtra("action", 0);
        Bundle arguments = new Bundle();
        Bundle extras = intent.getExtras();
        if (extras != null) {
            arguments.putAll(extras);
            arguments.remove("class");
            arguments.remove("name");
            arguments.remove("action");
        }
        Boolean done = access.perform(className, name, action, arguments);
        if (done == null) {
            setResult(NO_NODE, access.seen(), null);
        } else {
            setResultCode(done ? DONE : REFUSED);
        }
    }
}
