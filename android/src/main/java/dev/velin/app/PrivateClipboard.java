package dev.velin.app;

import android.content.ClipData;
import android.content.ClipDescription;
import android.content.ClipboardManager;
import android.content.Context;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.PersistableBundle;
import android.os.SystemClock;

import java.util.UUID;

/** Main thread only. Keep an opaque marker for cleanup, never a remembered password. */
final class PrivateClipboard {
    private static final String OWNER = "dev.velin.app.clip";
    private static String marker;
    private static long deadline;

    static boolean copy(Context context, String value) {
        ClipboardManager manager = context.getSystemService(ClipboardManager.class);
        if (manager == null) return false;
        try {
            String next = UUID.randomUUID().toString();
            ClipData clip = ClipData.newPlainText("Velin", value);
            PersistableBundle extras = new PersistableBundle();
            extras.putBoolean(Build.VERSION.SDK_INT >= 33 ? ClipDescription.EXTRA_IS_SENSITIVE
                    : "android.content.extra.IS_SENSITIVE", true);
            extras.putString(OWNER, next);
            clip.getDescription().setExtras(extras);
            manager.setPrimaryClip(clip);
            marker = next;
            deadline = SystemClock.elapsedRealtime() + 30_000;
            Context application = context.getApplicationContext();
            new Handler(Looper.getMainLooper()).postDelayed(() -> clearIfDue(application), 30_000);
            return true;
        } catch (RuntimeException denied) {
            return false;
        }
    }

    static void clearIfDue(Context context) {
        if (marker == null || SystemClock.elapsedRealtime() < deadline) return;
        ClipboardManager manager = context.getSystemService(ClipboardManager.class);
        if (manager == null) return;
        try {
            ClipDescription description = manager.getPrimaryClipDescription();
            if (description == null) return; // Permission may resume when Velin regains focus.
            PersistableBundle extras = description.getExtras();
            if (extras != null && marker.equals(extras.getString(OWNER))) {
                if (Build.VERSION.SDK_INT >= 28) manager.clearPrimaryClip();
                else manager.setPrimaryClip(ClipData.newPlainText("", ""));
            }
            marker = null;
        } catch (RuntimeException unavailable) {
            // Foreground-only access on newer versions of Android. Retry on focus.
        }
    }
}
