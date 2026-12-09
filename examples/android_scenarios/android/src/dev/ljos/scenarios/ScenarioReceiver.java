package dev.ljos.scenarios;

import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;

/**
 * A receiver of the scenarios' own (features/mobile/app-sources.feature).
 * A process the system starts for a broadcast has no activity, which is
 * what otherwise loads the application's library, so this loads it
 * itself, then hands it one of the application's own strings and where
 * to write it.
 */
public class ScenarioReceiver extends BroadcastReceiver {
    static {
        System.loadLibrary("ljos_example_android_scenarios");
    }

    private static native void nativeHeard(String filesDir, String what);

    @Override
    public void onReceive(Context context, Intent intent) {
        nativeHeard(
                context.getFilesDir().getAbsolutePath(),
                context.getString(R.string.scenario_heard));
    }
}
