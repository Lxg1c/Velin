package dev.velin.app;

import android.app.PendingIntent;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.pm.PackageInfo;
import android.content.pm.PackageInstaller;
import android.content.pm.PackageInstaller.Session;
import android.content.pm.PackageInstaller.SessionParams;
import android.content.pm.PackageManager;
import android.os.Build;

import java.io.File;
import java.io.FileInputStream;
import java.io.IOException;
import java.io.OutputStream;
import java.util.function.Consumer;

/** Private callback for one user-requested installation. Android verifies the APK signer. */
public final class UpdateInstaller extends BroadcastReceiver {
    // Main thread only. If the initiating activity disappears, discard the callback.
    private static Pending active;

    @SuppressWarnings("deprecation") // Android 8 still uses versionCode.
    private static long code(PackageInfo info) {
        return Build.VERSION.SDK_INT >= 28 ? info.getLongVersionCode() : info.versionCode;
    }

    static boolean matches(String installed, long previous, String requested,
                           String app, long next, String version) {
        return installed.equals(app) && previous < next && requested.equals(version);
    }

    // Called on the serial update worker, immediately after Rust verifies the
    // release signature and digest. Never grant another app a URI to our files.
    static Pending stage(Context context, String path, String version)
            throws IOException, PackageManager.NameNotFoundException {
        File apk = new File(context.getNoBackupFilesDir(), "updates/Velin-Android.apk");
        File expected = new File(context.getNoBackupFilesDir().getCanonicalFile(), "updates/Velin-Android.apk");
        if (!apk.getAbsolutePath().equals(path) || !apk.getCanonicalFile().equals(expected)) {
            throw new IOException();
        }
        PackageManager manager = context.getPackageManager();
        PackageInfo installed = manager.getPackageInfo(context.getPackageName(), 0);
        PackageInfo candidate = manager.getPackageArchiveInfo(path, 0);
        if (candidate == null || !matches(installed.packageName, code(installed), version,
                candidate.packageName, code(candidate), candidate.versionName)) {
            throw new IOException();
        }
        if (!manager.canRequestPackageInstalls()) return null;

        SessionParams params = new SessionParams(SessionParams.MODE_FULL_INSTALL);
        params.setAppPackageName(installed.packageName);
        params.setSize(apk.length());
        if (Build.VERSION.SDK_INT >= 31) params.setRequireUserAction(SessionParams.USER_ACTION_REQUIRED);
        PackageInstaller installer = manager.getPackageInstaller();
        Pending pending = new Pending(installer, installer.createSession(params));
        try (Session session = installer.openSession(pending.id);
             FileInputStream input = new FileInputStream(apk);
             OutputStream output = session.openWrite("base.apk", 0, apk.length())) {
            byte[] buffer = new byte[64 * 1024];
            for (int n; (n = input.read(buffer)) != -1;) output.write(buffer, 0, n);
            session.fsync(output);
        } catch (IOException | RuntimeException error) {
            pending.abandon();
            throw error;
        }
        return pending;
    }

    static final class Pending {
        private final PackageInstaller installer;
        private final int id;
        private Consumer<Intent> callback;

        private Pending(PackageInstaller installer, int id) {
            this.installer = installer;
            this.id = id;
        }

        void commit(Context context, Consumer<Intent> callback) throws IOException {
            if (active != null) throw new IOException();
            // Android 15+ requires a mutable recipient to deliver install status.
            // Limit it to this private receiver, one session and one delivery.
            Intent result = new Intent(context, UpdateInstaller.class);
            int flags = PendingIntent.FLAG_ONE_SHOT | PendingIntent.FLAG_CANCEL_CURRENT;
            if (Build.VERSION.SDK_INT >= 31) flags |= PendingIntent.FLAG_MUTABLE;
            PendingIntent delivery = PendingIntent.getBroadcast(context, id, result, flags);
            try (Session session = installer.openSession(id)) {
                this.callback = callback;
                active = this;
                session.commit(delivery.getIntentSender());
            }
        }

        void cancel() {
            if (active == this) active = null;
            abandon();
        }

        private void abandon() {
            try { installer.abandonSession(id); }
            catch (RuntimeException ignored) { /* Already closed by Android. */ }
        }
    }

    @Override public void onReceive(Context context, Intent result) {
        Pending pending = active;
        if (pending == null || result.getIntExtra(PackageInstaller.EXTRA_SESSION_ID, -1) != pending.id) return;
        active = null;
        Intent confirm = null;
        if (result.getIntExtra(PackageInstaller.EXTRA_STATUS, PackageInstaller.STATUS_FAILURE)
                == PackageInstaller.STATUS_PENDING_USER_ACTION) {
            confirm = result.getParcelableExtra(Intent.EXTRA_INTENT);
        }
        pending.callback.accept(confirm);
    }
}
