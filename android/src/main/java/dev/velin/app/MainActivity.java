package dev.velin.app;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.AlertDialog;
import android.app.KeyguardManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.content.pm.PackageManager;
import android.content.res.AssetManager;
import android.database.Cursor;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.OpenableColumns;
import android.provider.Settings;
import android.view.KeyEvent;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.autofill.AutofillManager;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.webkit.CookieManager;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebMessage;
import android.webkit.WebMessagePort;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.FrameLayout;
import android.widget.Toast;

import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.io.InputStream;
import java.io.SequenceInputStream;
import java.security.GeneralSecurityException;
import java.util.Arrays;
import java.util.Collections;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends Activity {
    static { System.loadLibrary("velin_mobile"); }

    private static native String nativeRequest(String directory, String request);
    private static native String nativeUpdate(String directory, String request);
    private static native void nativeLock();
    private static native boolean nativeExpire();
    private static native byte[] nativeDeviceMaterial();
    private static native String nativeFinishDevice(long id, byte[] material, String desktopCode);

    // Nothing is hosted at this URL. Only the three packaged resources below can load.
    private static final String ORIGIN = "https://appassets.androidplatform.net";
    private static final String HOME = ORIGIN + "/index.html";
    private static final ExecutorService WORK = Executors.newSingleThreadExecutor();
    private static final ExecutorService UPDATES = Executors.newSingleThreadExecutor();
    private final Handler main = new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private WebView web;
    private volatile WebMessagePort port;
    private String directory;
    private static final int CAMERA = 7;
    private QrScanner scanner;
    private long scanId;
    private boolean waitingForPermission;
    private volatile boolean resumed;
    private volatile DeviceJob current;
    private boolean allowAutoUnlock;
    private boolean interruptedPrompt;
    private UpdateInstaller.Pending install;
    private long installRequest;
    private long gestureUntil;
    private boolean scanningApproval;
    private ValueCallback<Uri[]> chooser;
    private DocumentKind selectedKind;
    private long pickerDeadline;
    private final Runnable pickerTimeout = () -> {
        if (chooser != null) restart();
    };
    private final BroadcastReceiver screen = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            closeVault();
        }
    };

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        interruptedPrompt = state != null;
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        if (Build.VERSION.SDK_INT >= 31) getWindow().setHideOverlayWindows(true);
        root = new FrameLayout(this);
        root.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
        if (Build.VERSION.SDK_INT >= 30) {
            root.setImportantForContentCapture(View.IMPORTANT_FOR_CONTENT_CAPTURE_NO_EXCLUDE_DESCENDANTS);
            getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((view, insets) -> {
                Insets edges = insets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                view.setPadding(edges.left, edges.top, edges.right, edges.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        setContentView(root);
        directory = getNoBackupFilesDir().getAbsolutePath();
        WebView.setWebContentsDebuggingEnabled(false);
        CookieManager.getInstance().setAcceptCookie(false);
        registerReceiver(screen, new IntentFilter(Intent.ACTION_SCREEN_OFF));
    }

    @Override protected void onResume() {
        super.onResume();
        resumed = true;
        if (chooser != null && SystemClock.elapsedRealtime() >= pickerDeadline) closeVault();
        if (web == null) {
            allowAutoUnlock = !interruptedPrompt;
            showVault();
        }
        interruptedPrompt = false;
        if (scanId != 0 && !waitingForPermission && scanner == null) openCamera();
        if (web != null && chooser == null) web.setVisibility(View.VISIBLE);
        advancePrompt();
    }

    @SuppressLint("SetJavaScriptEnabled")
    private void showVault() {
        web = new WebView(this) {
            @Override public InputConnection onCreateInputConnection(EditorInfo info) {
                InputConnection connection = super.onCreateInputConnection(info);
                info.imeOptions |= EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING;
                return connection;
            }
        };
        web.setBackgroundColor(getColor(R.color.surface));
        web.setSaveEnabled(false);
        web.setFilterTouchesWhenObscured(true);
        WebSettings settings = web.getSettings();
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        settings.setDomStorageEnabled(false);
        settings.setCacheMode(WebSettings.LOAD_NO_CACHE);
        settings.setGeolocationEnabled(false);
        settings.setJavaScriptEnabled(true);
        web.setWebViewClient(new LocalOnly());
        web.setWebChromeClient(new DocumentPicker());
        root.addView(web);
        web.loadUrl(HOME);
    }

    @Override protected void onPause() {
        gestureUntil = 0;
        resumed = false;
        // A system authentication dialog may briefly pause the activity.
        // No key operation is allowed until it is foreground and focused again.
        DeviceJob job = current;
        interruptedPrompt = job != null && job.prompting;
        if (waitingForPermission || (job != null && job.prompting)) {
            if (web != null) web.setVisibility(View.INVISIBLE);
        } else if (chooser == null) closeVault();
        super.onPause();
    }

    @Override protected void onStop() {
        if (chooser == null && (!waitingForPermission || current != null)) closeVault();
        super.onStop();
    }

    @Override protected void onDestroy() {
        unregisterReceiver(screen);
        closeVault();
        super.onDestroy();
    }

    private void closeVault() {
        if (web == null) return;
        main.removeCallbacks(poll);
        main.removeCallbacks(pickerTimeout);
        WebMessagePort previous = port;
        port = null; // Reject pending work and replies from a previous interaction.
        cancelDevice();
        cancelInstall();
        WORK.execute(MainActivity::nativeLock);
        if (scanner != null) scanner.close();
        scanner = null;
        waitingForPermission = false;
        scanningApproval = false;
        scanId = 0;
        if (chooser != null) chooser.onReceiveValue(null);
        chooser = null;
        selectedKind = null;
        if (previous != null) previous.close();
        if (web != null) {
            root.removeView(web);
            web.destroy(); // Also discard unsaved inputs and revealed fields in the DOM.
            web = null;
        }
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) {
            PrivateClipboard.clearIfDue(this);
            advancePrompt();
        }
    }

    private final class LocalOnly extends WebViewClient {
        @Override public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            return true;
        }

        @Override public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            String url = request.getUrl().toString();
            AssetManager assets = getAssets();
            try {
                if ("GET".equals(request.getMethod())) {
                    if (HOME.equals(url) && request.isForMainFrame()) {
                        return resource("text/html", assets.open("index.html"));
                    }
                    if ((ORIGIN + "/app.js").equals(url)) {
                        return resource("text/javascript", new SequenceInputStream(
                                assets.open("bridge.js"), assets.open("app.js")));
                    }
                    if ((ORIGIN + "/style.css").equals(url)) {
                        return resource("text/css", assets.open("style.css"));
                    }
                }
            } catch (IOException ignored) {
                // Never fall back to a real connection.
            }
            return new WebResourceResponse("text/plain", "UTF-8", 403, "Blocked", null, null);
        }

        private WebResourceResponse resource(String mime, InputStream data) {
            return new WebResourceResponse(mime, "UTF-8", 200, "OK",
                    Collections.singletonMap("Cache-Control", "no-store"), data);
        }

        @Override public void onPageFinished(WebView view, String url) {
            if (view != web || port != null || !HOME.equals(url) || !HOME.equals(view.getUrl())) return;
            WebMessagePort[] pair = view.createWebMessageChannel();
            WebMessagePort sender = pair[0];
            port = sender;
            sender.setWebMessageCallback(new WebMessagePort.WebMessageCallback() {
                @Override public void onMessage(WebMessagePort source, WebMessage message) {
                    if (sender != port || message.getData() == null) return;
                    String text = message.getData();
                    WORK.execute(() -> process(sender, text));
                }
            });
            view.postWebMessage(new WebMessage("velin", new WebMessagePort[]{pair[1]}), Uri.parse(ORIGIN));
            main.postDelayed(poll, 2_000);
        }

        @Override public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
            if (view == web) {
                closeVault();
                finish();
            }
            return true;
        }
    }

    private final Runnable poll = new Runnable() {
        @Override public void run() {
            WebMessagePort sender = port;
            if (sender == null) return;
            WORK.execute(() -> {
                if (sender != port) return;
                boolean expired = nativeExpire();
                main.post(() -> {
                    if (sender != port) return;
                    if (expired) restart();
                    else main.postDelayed(this, 2_000);
                });
            });
        }
    };

    private void restart() {
        closeVault();
        // An idle lock, timeout or internal restart is not a new user launch.
        allowAutoUnlock = false;
        if (resumed) showVault();
    }

    private void process(WebMessagePort sender, String text) {
        if (sender != port) return;
        if (nativeExpire()) {
            main.post(() -> { if (sender == port) restart(); });
            return;
        }
        PasswordGuide guide = PasswordGuide.parse(text);
        if (guide != null) {
            main.post(() -> openGuide(sender, guide));
            return;
        }
        AutofillCommand autofill = AutofillCommand.parse(text);
        if (autofill != null) {
            main.post(() -> autofillAction(sender, autofill));
            return;
        }
        String packet = nativeRequest(directory, text);
        if (sender != port) return;
        main.post(() -> {
            if (sender != port) return;
            try {
                if (packet == null) throw new JSONException("No response");
                JSONObject envelope = new JSONObject(packet);
                if (envelope.has("update")) {
                    updateAction(sender, envelope.getJSONObject("update"));
                    return;
                }
                if (envelope.has("device")) {
                    deviceAction(sender, envelope.getLong("id"), envelope.getString("device"),
                            envelope.optString("linked", ""));
                    return;
                }
                if (envelope.has("scanQr")) {
                    if (resumed && scanId == 0 && current == null) requestCamera(envelope.getLong("scanQr"), false);
                    else reply(sender, envelope.getLong("scanQr"), null, "Сканирование недоступно.");
                    return;
                }
                JSONObject response = envelope.getJSONObject("response");
                JSONObject state = response.optJSONObject("data");
                if (installRequest != 0 && state != null && state.has("unlocked") && !state.optBoolean("unlocked")) {
                    cancelInstall();
                }
                if (current != null && state != null && state.has("unlocked") && !state.optBoolean("unlocked")) {
                    restart();
                    return;
                }
                if (envelope.has("clipboard") && (!hasWindowFocus()
                        || !PrivateClipboard.copy(this, envelope.getString("clipboard")))) {
                    response.put("ok", false).put("error", "Не удалось скопировать значение.");
                }
                sender.postMessage(new WebMessage(response.toString()));
            } catch (JSONException failure) {
                Toast.makeText(this, "Не удалось обработать запрос.", Toast.LENGTH_SHORT).show();
                restart();
            }
        });
    }

    @Override public boolean dispatchTouchEvent(MotionEvent event) {
        if (event.getActionMasked() == MotionEvent.ACTION_UP
                && (event.getFlags() & (MotionEvent.FLAG_WINDOW_IS_OBSCURED
                | MotionEvent.FLAG_WINDOW_IS_PARTIALLY_OBSCURED)) == 0) {
            gestureUntil = SystemClock.elapsedRealtime() + 1500;
        }
        return super.dispatchTouchEvent(event);
    }

    @Override public boolean dispatchKeyEvent(KeyEvent event) {
        if (event.getAction() == KeyEvent.ACTION_UP && (event.getKeyCode() == KeyEvent.KEYCODE_ENTER
                || event.getKeyCode() == KeyEvent.KEYCODE_DPAD_CENTER
                || event.getKeyCode() == KeyEvent.KEYCODE_SPACE)) {
            gestureUntil = SystemClock.elapsedRealtime() + 1500;
        }
        return super.dispatchKeyEvent(event);
    }

    private static final String UPDATE_ERROR = "Не удалось подготовить обновление Android.";

    private boolean readyToInstall() {
        return resumed && hasWindowFocus() && screenUnlocked() && current == null
                && scanId == 0 && chooser == null;
    }

    private void updateAction(WebMessagePort sender, JSONObject command) throws JSONException {
        long id = command.getLong("id");
        boolean installing = "installUpdate".equals(command.getString("cmd"));
        if (installing) {
            if (installRequest != 0 || !readyToInstall() || gestureUntil <= SystemClock.elapsedRealtime()) {
                reply(sender, id, null, UPDATE_ERROR);
                return;
            }
            installRequest = id;
            gestureUntil = 0;
            main.postDelayed(() -> {
                if (port == sender && installRequest == id) updateFailure(sender, id, UPDATE_ERROR);
            }, 45_000);
        }
        // Never block the vault executor, including its lock and expiration work.
        // A background check can finish caching an update after the UI closes.
        UPDATES.execute(() -> {
            try {
                if (installing && sender != port) return;
                JSONObject result = new JSONObject(nativeUpdate(directory, command.toString()));
                if (result.has("error")) {
                    String message = result.getString("error");
                    main.post(() -> updateFailure(sender, id, message));
                } else if (installing) {
                    UpdateInstaller.Pending pending = UpdateInstaller.stage(this,
                            result.getString("apk"), command.getString("version"));
                    main.post(() -> beginInstall(sender, id, pending));
                } else {
                    JSONObject data = result.getJSONObject("data");
                    main.post(() -> reply(sender, id, data, null));
                }
            } catch (IOException | PackageManager.NameNotFoundException | JSONException | RuntimeException error) {
                main.post(() -> updateFailure(sender, id, UPDATE_ERROR));
            }
        });
    }

    private void cancelInstall() {
        installRequest = 0;
        if (install != null) install.cancel();
        install = null;
    }

    private void updateFailure(WebMessagePort sender, long id, String error) {
        if (sender != port) return;
        if (installRequest == id) cancelInstall();
        reply(sender, id, null, error);
    }

    private void beginInstall(WebMessagePort sender, long id, UpdateInstaller.Pending pending) {
        if (sender != port || installRequest != id) {
            if (pending != null) pending.cancel();
            return;
        }
        install = pending;
        if (!readyToInstall()) {
            updateFailure(sender, id, CANCELLED);
            return;
        }
        try {
            if (pending == null) {
                // Leaving for Settings locks the vault. On return a fresh tap is
                // required, so denial never triggers another permission request.
                installRequest = 0;
                startActivity(new Intent(Settings.ACTION_MANAGE_UNKNOWN_APP_SOURCES,
                        Uri.fromParts("package", getPackageName(), null)));
                Toast.makeText(this, "Разрешите установку из Velin, вернитесь и снова нажмите «Установить».",
                        Toast.LENGTH_LONG).show();
                reply(sender, id, null, null);
                return;
            }
            pending.commit(this, confirm -> {
                if (sender != port || installRequest != id) return;
                if (confirm != null && readyToInstall()) {
                    try {
                        startActivity(confirm);
                        install = null;
                        installRequest = 0;
                        reply(sender, id, null, null);
                        return;
                    } catch (RuntimeException unavailable) { /* Report and clean up below. */ }
                }
                updateFailure(sender, id, UPDATE_ERROR);
            });
        } catch (IOException | RuntimeException unavailable) {
            updateFailure(sender, id, UPDATE_ERROR);
        }
    }

    private void autofillAction(WebMessagePort sender, AutofillCommand command) {
        if (sender != port) return;
        try {
            AutofillManager manager = getSystemService(AutofillManager.class);
            boolean available = manager != null && manager.isAutofillSupported();
            boolean enabled = available && manager.hasEnabledAutofillServices();
            if (!command.enable) {
                reply(sender, command.id, new JSONObject().put("available", available)
                        .put("enabled", enabled), null);
                return;
            }
            if (!available || !resumed || !hasWindowFocus() || !screenUnlocked()
                    || chooser != null || scanId != 0 || current != null
                    || gestureUntil <= SystemClock.elapsedRealtime()) {
                reply(sender, command.id, null, getString(R.string.fill_unavailable));
                return;
            }
            gestureUntil = 0;
            if (!enabled) {
                startActivity(new Intent(Settings.ACTION_REQUEST_SET_AUTOFILL_SERVICE,
                        Uri.fromParts("package", getPackageName(), null)));
            }
            reply(sender, command.id, true, null);
        } catch (RuntimeException | JSONException unavailable) {
            reply(sender, command.id, null, getString(R.string.fill_unavailable));
        }
    }

    private void openGuide(WebMessagePort sender, PasswordGuide guide) {
        if (sender != port) return;
        if (guide.url == null || !resumed || !hasWindowFocus() || !screenUnlocked()
                || chooser != null || scanId != 0 || current != null) {
            reply(sender, guide.id, null, "Не удалось открыть рекомендацию.");
            return;
        }
        // Resolve a general HTTPS browser, avoiding domain-specific app links.
        Intent browser = new Intent(Intent.ACTION_VIEW, Uri.parse(guide.url))
                .addCategory(Intent.CATEGORY_BROWSABLE);
        browser.setSelector(new Intent(Intent.ACTION_VIEW, Uri.parse("https:"))
                .addCategory(Intent.CATEGORY_BROWSABLE));
        try {
            startActivity(browser);
        } catch (android.content.ActivityNotFoundException | SecurityException unavailable) {
            reply(sender, guide.id, null, "Не удалось открыть браузер.");
            return;
        }
        reply(sender, guide.id, Boolean.TRUE, null);
    }

    private void requestCamera(long id, boolean approval) {
        scanId = id;
        scanningApproval = approval;
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            openCamera();
        } else {
            waitingForPermission = true;
            try {
                requestPermissions(new String[]{Manifest.permission.CAMERA}, CAMERA);
            } catch (RuntimeException unavailable) {
                waitingForPermission = false;
                scanResult(null, "Камера недоступна.");
            }
        }
    }

    @Override public void onRequestPermissionsResult(int code, String[] permissions, int[] grants) {
        super.onRequestPermissionsResult(code, permissions, grants);
        if (code != CAMERA || !waitingForPermission) return;
        waitingForPermission = false;
        if (grants.length == 0 || grants[0] != PackageManager.PERMISSION_GRANTED) {
            scanResult(null, scanningApproval ? "Для подтверждения на компьютере нужен доступ к камере."
                    : "Нет доступа к камере. Введите код вручную.");
        } else if (resumed) {
            openCamera();
        }
    }

    private void openCamera() {
        scanner = new QrScanner(this, scanningApproval, this::scanResult);
        scanner.start(this);
    }

    private void scanResult(String code, String error) {
        scanner = null;
        if (port == null || scanId == 0) return;
        long id = scanId;
        scanId = 0;
        if (scanningApproval) {
            scanningApproval = false;
            DeviceJob job = current;
            if (job == null || id != job.id || !"approveDesktop".equals(job.action)) return;
            String address = PairCode.desktopAddress(code);
            if (address == null || !resumed) {
                finishDevice(job, null, error != null ? error : "Сканирование отменено.");
                return;
            }
            if (!address.equals(job.linked)) {
                finishDevice(job, null, "QR-код не соответствует привязанному компьютеру.");
                return;
            }
            // This QR stays native. The user sees the target before Android authenticates.
            job.desktopCode = code;
            job.confirmation = new AlertDialog.Builder(this)
                    .setTitle("Открыть Velin на компьютере?")
                    .setMessage("Адрес компьютера · " + address
                            + "\n\nПодтвердите, только если сами запросили вход на своём компьютере. "
                            + "После подтверждения на нём будут доступны все записи.")
                    .setPositiveButton("Продолжить", (dialog, which) -> {
                        job.confirmation = null;
                        if (current == job) preparePrompt(job);
                    })
                    .setNegativeButton("Отмена", (dialog, which) -> finishDevice(job, null, CANCELLED))
                    .setOnCancelListener(dialog -> finishDevice(job, null, CANCELLED))
                    .create();
            job.confirmation.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
            job.confirmation.show();
            job.confirmation.getButton(AlertDialog.BUTTON_POSITIVE).setFilterTouchesWhenObscured(true);
            return;
        }
        reply(port, id, code, error);
    }

    private void reply(WebMessagePort sender, long id, Object data, String error) {
        if (sender != port || sender == null) return;
        try {
            JSONObject reply = new JSONObject().put("id", id).put("ok", error == null);
            if (error == null) reply.put("data", data == null ? JSONObject.NULL : data);
            else reply.put("error", error);
            sender.postMessage(new WebMessage(reply.toString()));
        } catch (JSONException failure) {
            restart();
        }
    }

    private static final String CANCELLED = "Подтверждение отменено.";
    private static final String OFFER_ERROR = "Не удалось сохранить выбор на этом устройстве.";
    private static final String DEVICE_ERROR = "Подтверждение Android недоступно. "
            + "Откройте хранилище мастер-паролем и проверьте настройки входа.";

    private static final class DeviceJob {
        final WebMessagePort sender;
        final long id;
        final String action;
        final String linked;
        final CancellationSignal cancel = new CancellationSignal();
        final long deadline = SystemClock.elapsedRealtime() + 120_000;
        AlertDialog confirmation;
        String desktopCode;
        DeviceKey key;
        boolean prompting;
        boolean authorized;
        boolean finishing;
        boolean waitingForFocus;

        DeviceJob(WebMessagePort sender, long id, String action, String linked) {
            this.sender = sender;
            this.id = id;
            this.action = action;
            this.linked = linked;
        }
    }

    private final Runnable deviceTimeout = () -> {
        if (current != null) restart();
    };

    private void deviceAction(WebMessagePort sender, long id, String action, String linked) {
        // Status is read-only. The WebView can request it before focus returns.
        if ("deviceStatus".equals(action)) {
            boolean automatic = allowAutoUnlock;
            WORK.execute(() -> {
                JSONObject data = new JSONObject();
                boolean available = false, enabled = false;
                try {
                    if (Build.VERSION.SDK_INT >= 30) {
                        enabled = DeviceKey.enabled(this);
                        available = DeviceKey.available(this);
                    }
                } catch (GeneralSecurityException | IOException | RuntimeException ignored) {
                    // Master-password access remains independent of the platform key.
                }
                try {
                    data.put("available", available).put("enabled", enabled)
                            .put("autoUnlock", automatic)
                            .put("offerDismissed", DeviceOffer.dismissed(this));
                    main.post(() -> reply(sender, id, data, null));
                } catch (JSONException ignored) {
                    main.post(() -> reply(sender, id, null, DEVICE_ERROR));
                }
            });
            return;
        }
        boolean waitForFocus = "unlockDevice".equals(action) && !hasWindowFocus();
        if (Build.VERSION.SDK_INT < 30 || current != null || !resumed || (!hasWindowFocus() && !waitForFocus)
                || chooser != null || scanId != 0 || !screenUnlocked()) {
            reply(sender, id, null, DEVICE_ERROR);
            return;
        }
        DeviceJob job = new DeviceJob(sender, id, action, linked);
        current = job;
        main.postDelayed(deviceTimeout, 120_000);
        if (waitForFocus) {
            // Startup IPC can win the race with the first focus notification.
            // Do not touch the key until this window actually has focus.
            job.waitingForFocus = true;
            main.postDelayed(() -> {
                if (current == job && job.waitingForFocus) finishDevice(job, null, CANCELLED);
            }, 3000);
            return;
        }
        if ("approveDesktop".equals(action) || "disableDevice".equals(action)
                || "dismissDeviceOffer".equals(action)) {
            WORK.execute(() -> {
                if (!live(job)) return;
                try {
                    if ("dismissDeviceOffer".equals(action)) {
                        boolean saved = DeviceOffer.dismiss(this);
                        main.post(() -> finishDevice(job, null, saved ? null : OFFER_ERROR));
                    } else if ("disableDevice".equals(action)) {
                        DeviceKey.disable(this);
                        // Failure to store a UI preference cannot undo key removal.
                        DeviceOffer.dismiss(this);
                        main.post(() -> finishDevice(job, null, null));
                    } else if (DeviceKey.enabled(this) && DeviceKey.available(this)) {
                        main.post(() -> {
                            if (live(job) && hasWindowFocus()) requestCamera(id, true);
                            else finishDevice(job, null, CANCELLED);
                        });
                    } else main.post(() -> finishDevice(job, null, DEVICE_ERROR));
                } catch (GeneralSecurityException | IOException | RuntimeException failed) {
                    main.post(() -> finishDevice(job, null, DEVICE_ERROR));
                }
            });
        } else preparePrompt(job);
    }

    private boolean screenUnlocked() {
        KeyguardManager manager = getSystemService(KeyguardManager.class);
        return manager != null && !manager.isDeviceLocked();
    }

    private boolean live(DeviceJob job) {
        return resumed && current == job && port == job.sender && !job.cancel.isCanceled()
                && SystemClock.elapsedRealtime() < job.deadline && screenUnlocked();
    }

    private void preparePrompt(DeviceJob job) {
        WORK.execute(() -> {
            if (!live(job)) return;
            try {
                DeviceKey key = DeviceKey.prepare(this, "enableDevice".equals(job.action));
                main.post(() -> {
                    if (current != job) return;
                    job.key = key;
                    advancePrompt();
                });
            } catch (GeneralSecurityException | IOException | RuntimeException failed) {
                main.post(() -> finishDevice(job, null, DEVICE_ERROR));
            }
        });
    }

    // The system can deliver its result before Window focus returns. Only
    // consume the exact authorized Cipher on this same foreground activity.
    private void advancePrompt() {
        DeviceJob job = current;
        if (job == null || job.finishing || !live(job) || !hasWindowFocus()) return;
        if (job.waitingForFocus) {
            job.waitingForFocus = false;
            preparePrompt(job);
            return;
        }
        if (job.key == null) return;
        if (!job.prompting) {
            job.prompting = true;
            try {
                job.key.authenticate(this, PairCode.desktopAddress(job.desktopCode), job.cancel, ok -> {
                    if (current != job || job.finishing) return;
                    if (!ok) {
                        finishDevice(job, null, CANCELLED);
                        return;
                    }
                    job.authorized = true;
                    advancePrompt();
                });
            } catch (RuntimeException failed) {
                finishDevice(job, null, DEVICE_ERROR);
            }
        } else if (job.authorized) {
            job.finishing = true;
            job.prompting = false;
            WORK.execute(() -> consumeCipher(job));
        }
    }

    private void consumeCipher(DeviceJob job) {
        if (!live(job)) return;
        byte[] material = null;
        try {
            if ("enableDevice".equals(job.action)) {
                material = nativeDeviceMaterial();
                if (!live(job)) return;
                job.key.wrap(this, material);
                main.post(() -> finishDevice(job, null, null));
            } else {
                if ("approveDesktop".equals(job.action) && PairCode.desktopAddress(job.desktopCode) == null) {
                    throw new GeneralSecurityException();
                }
                material = job.key.unwrap();
                if (!live(job)) return;
                String packet = nativeFinishDevice(job.id, material, job.desktopCode);
                main.post(() -> finishDevice(job, packet, packet == null ? DEVICE_ERROR : null));
            }
        } catch (GeneralSecurityException | IOException | RuntimeException failed) {
            main.post(() -> finishDevice(job, null, DEVICE_ERROR));
        } finally {
            if (material != null) Arrays.fill(material, (byte) 0);
        }
    }

    private void finishDevice(DeviceJob job, String packet, String error) {
        if (current != job) return;
        cancelDevice();
        if (port != job.sender) return;
        if (packet != null) job.sender.postMessage(new WebMessage(packet));
        else reply(job.sender, job.id, null, error);
    }

    private void cancelDevice() {
        DeviceJob job = current;
        current = null;
        main.removeCallbacks(deviceTimeout);
        if (job != null) {
            job.cancel.cancel();
            if (job.confirmation != null) job.confirmation.dismiss();
        }
    }

    private final class DocumentPicker extends WebChromeClient {
        @Override public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> result,
                                                    FileChooserParams params) {
            DocumentKind kind = DocumentKind.fromInput(params.getAcceptTypes());
            if (view != web || !resumed || current != null || chooser != null || kind == null
                    || params.getMode() != FileChooserParams.MODE_OPEN || params.isCaptureEnabled()) {
                result.onReceiveValue(null);
                return true;
            }
            Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType(kind == DocumentKind.ICON ? "image/*" : "*/*")
                    .putExtra(Intent.EXTRA_MIME_TYPES, kind.mimeTypes())
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            if (kind == DocumentKind.ICON) picker.putExtra(Intent.EXTRA_LOCAL_ONLY, true);
            selectedKind = kind;
            chooser = result;
            web.setVisibility(View.INVISIBLE);
            pickerDeadline = SystemClock.elapsedRealtime() + 45_000;
            main.postDelayed(pickerTimeout, 45_000);
            try {
                startActivityForResult(picker, kind.requestCode);
            } catch (RuntimeException unavailable) {
                finishPicker(result, null);
            }
            return true;
        }
    }

    @Override protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        DocumentKind kind = selectedKind;
        if (kind == null || requestCode != kind.requestCode || chooser == null) return;
        ValueCallback<Uri[]> current = chooser;
        Uri uri = resultCode == RESULT_OK && data != null && data.getClipData() == null
                ? data.getData() : null;
        if (uri == null || !"content".equals(uri.getScheme())) {
            finishPicker(current, null);
            return;
        }
        // A document provider can block. Don't stall the vault worker or the UI.
        new Thread(() -> {
            boolean valid = isAllowedDocument(uri, kind);
            main.post(() -> {
                if (chooser != current) return;
                if (!valid) Toast.makeText(this, kind == DocumentKind.ICON
                        ? "Выберите PNG, JPEG или WebP до 4 МБ." : "Выберите CSV до 4 МБ.",
                        Toast.LENGTH_SHORT).show();
                finishPicker(current, valid ? uri : null);
            });
        }, "Velin document").start();
    }

    private boolean isAllowedDocument(Uri uri, DocumentKind kind) {
        String[] columns = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        try {
            String mime = kind == DocumentKind.ICON ? getContentResolver().getType(uri) : null;
            try (Cursor metadata = getContentResolver().query(uri, columns, null, null, null)) {
                if (metadata == null || !metadata.moveToFirst()) return false;
                Long bytes = metadata.isNull(1) ? null : metadata.getLong(1);
                if (!kind.allows(metadata.getString(0), mime, bytes)) return false;
                if (kind == DocumentKind.CSV && bytes != null) return true;
            }
            try (InputStream stream = getContentResolver().openInputStream(uri)) {
                return kind.checkStream(stream, mime);
            }
        } catch (IOException | RuntimeException denied) {
            return false;
        }
    }

    private void finishPicker(ValueCallback<Uri[]> current, Uri selected) {
        if (SystemClock.elapsedRealtime() >= pickerDeadline) {
            restart();
            return;
        }
        main.removeCallbacks(pickerTimeout);
        chooser = null;
        selectedKind = null;
        web.setVisibility(View.VISIBLE);
        current.onReceiveValue(selected == null ? null : new Uri[]{selected});
    }
}
