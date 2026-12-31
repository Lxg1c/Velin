package dev.velin.app;

import android.annotation.SuppressLint;
import android.content.Context;
import android.content.SharedPreferences;

/** Local UI preference only. No account IDs, keys or other vault data. */
final class DeviceOffer {
    private static final String DISMISSED = "offerDismissed";

    private static SharedPreferences preferences(Context context) {
        return context.getSharedPreferences("device_offer", Context.MODE_PRIVATE);
    }

    static boolean dismissed(Context context) {
        try {
            return dismissed(preferences(context));
        } catch (RuntimeException unavailable) {
            return false;
        }
    }

    static boolean dismiss(Context context) {
        try {
            return dismiss(preferences(context));
        } catch (RuntimeException unavailable) {
            return false;
        }
    }

    static boolean dismissed(SharedPreferences preferences) {
        return preferences.getBoolean(DISMISSED, false);
    }

    // MainActivity serializes these operations on its native worker. The UI
    // receives success only when the preference has been written to disk.
    @SuppressLint("ApplySharedPref") // Finish a failed write's rollback on the same worker, too.
    static boolean dismiss(SharedPreferences preferences) {
        boolean previous = dismissed(preferences);
        boolean saved = false;
        try {
            saved = preferences.edit().putBoolean(DISMISSED, true).commit();
            return saved;
        } finally {
            // SharedPreferences can change its in-memory map before a failed
            // disk write. Restore the default so a later status read can retry.
            if (!saved && !previous) preferences.edit().remove(DISMISSED).commit();
        }
    }
}
