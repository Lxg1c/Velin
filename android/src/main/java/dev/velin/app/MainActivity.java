package dev.velin.app;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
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
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.provider.OpenableColumns;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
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
import java.util.Collections;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

public final class MainActivity extends Activity {
    static { System.loadLibrary("velin_mobile"); }

    private static native String nativeRequest(String directory, String request);
    private static native void nativeLock();
    private static native boolean nativeExpire();

    // Nothing is hosted at this URL. Only the three packaged resources below can load.
    private static final String ORIGIN = "https://appassets.androidplatform.net";
    private static final String HOME = ORIGIN + "/index.html";
    private static final ExecutorService WORK = Executors.newSingleThreadExecutor();
    private final Handler main = new Handler(Looper.getMainLooper());
    private FrameLayout root;
    private WebView web;
    private volatile WebMessagePort port;
    private String directory;
    private static final int CAMERA = 7, CSV = 8;
    private QrScanner scanner;
    private long scanId;
    private boolean waitingForPermission;
    private boolean resumed;
    private ValueCallback<Uri[]> chooser;
    private long pickerDeadline;
    private final Runnable pickerTimeout = () -> {
        if (chooser != null) {
            closeVault();
            if (resumed) showVault();
        }
    };
    private final BroadcastReceiver screen = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) {
            closeVault();
        }
    };

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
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
        if (web == null) showVault();
        if (scanId != 0 && !waitingForPermission && scanner == null) openCamera();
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
        web.setWebChromeClient(new CsvPicker());
        root.addView(web);
        web.loadUrl(HOME);
    }

    @Override protected void onPause() {
        resumed = false;
        // Keep the first-run form under the Android CAMERA permission dialog.
        // Only the explicit document picker can suspend an unlocked session.
        if (!waitingForPermission && chooser == null) closeVault();
        super.onPause();
    }

    @Override protected void onStop() {
        if (chooser == null && !waitingForPermission) closeVault();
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
        WORK.execute(MainActivity::nativeLock);
        if (scanner != null) scanner.close();
        scanner = null;
        waitingForPermission = false;
        scanId = 0;
        if (chooser != null) chooser.onReceiveValue(null);
        chooser = null;
        if (previous != null) previous.close();
        if (web != null) {
            root.removeView(web);
            web.destroy(); // Also discard unsaved inputs and revealed fields in the DOM.
            web = null;
        }
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) PrivateClipboard.clearIfDue(this);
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
        if (resumed) showVault();
    }

    private void process(WebMessagePort sender, String text) {
        if (sender != port) return;
        if (nativeExpire()) {
            main.post(() -> { if (sender == port) restart(); });
            return;
        }
        String packet = nativeRequest(directory, text);
        if (sender != port) return;
        main.post(() -> {
            if (sender != port) return;
            try {
                if (packet == null) throw new JSONException("No response");
                JSONObject envelope = new JSONObject(packet);
                if (envelope.has("scanQr")) {
                    if (resumed && scanId == 0) requestCamera(envelope.getLong("scanQr"));
                    return;
                }
                JSONObject response = envelope.getJSONObject("response");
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

    private void requestCamera(long id) {
        scanId = id;
        if (checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED) {
            openCamera();
        } else {
            waitingForPermission = true;
            requestPermissions(new String[]{Manifest.permission.CAMERA}, CAMERA);
        }
    }

    @Override public void onRequestPermissionsResult(int code, String[] permissions, int[] grants) {
        super.onRequestPermissionsResult(code, permissions, grants);
        if (code != CAMERA || !waitingForPermission) return;
        waitingForPermission = false;
        if (grants.length == 0 || grants[0] != PackageManager.PERMISSION_GRANTED) {
            scanResult(null, "Нет доступа к камере. Введите код вручную.");
        } else if (resumed) {
            openCamera();
        }
    }

    private void openCamera() {
        scanner = new QrScanner(this, this::scanResult);
        scanner.start(this);
    }

    private void scanResult(String code, String error) {
        scanner = null;
        if (port == null || scanId == 0) return;
        try {
            JSONObject reply = new JSONObject().put("id", scanId).put("ok", code != null);
            if (code != null) reply.put("data", code);
            else reply.put("error", error);
            scanId = 0;
            port.postMessage(new WebMessage(reply.toString()));
        } catch (JSONException failure) {
            restart();
        }
    }

    private final class CsvPicker extends WebChromeClient {
        @Override public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> result,
                                                    FileChooserParams params) {
            boolean acceptsCsv = false;
            for (String type : params.getAcceptTypes()) {
                if (".csv".equals(type) || "text/csv".equals(type)) acceptsCsv = true;
            }
            if (view != web || !resumed || chooser != null || !acceptsCsv
                    || params.getMode() != FileChooserParams.MODE_OPEN || params.isCaptureEnabled()) {
                result.onReceiveValue(null);
                return true;
            }
            Intent picker = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                    .putExtra(Intent.EXTRA_MIME_TYPES, new String[]{
                            "text/csv", "text/plain", "application/csv", "application/vnd.ms-excel",
                            "text/comma-separated-values"})
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            chooser = result;
            web.setVisibility(View.INVISIBLE);
            pickerDeadline = SystemClock.elapsedRealtime() + 45_000;
            main.postDelayed(pickerTimeout, 45_000);
            try {
                startActivityForResult(picker, CSV);
            } catch (RuntimeException unavailable) {
                finishPicker(result, null);
            }
            return true;
        }
    }

    @Override protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        if (requestCode != CSV || chooser == null) return;
        ValueCallback<Uri[]> current = chooser;
        Uri uri = resultCode == RESULT_OK && data != null && data.getClipData() == null
                ? data.getData() : null;
        if (uri == null || !"content".equals(uri.getScheme())) {
            finishPicker(current, null);
            return;
        }
        // A document provider can block. Don't stall the vault worker or the UI.
        new Thread(() -> {
            boolean valid = isCsv(uri);
            main.post(() -> {
                if (chooser != current) return;
                if (!valid) Toast.makeText(this, "Выберите CSV до 4 МБ.", Toast.LENGTH_SHORT).show();
                finishPicker(current, valid ? uri : null);
            });
        }, "Velin document").start();
    }

    private boolean isCsv(Uri uri) {
        String[] columns = {OpenableColumns.DISPLAY_NAME, OpenableColumns.SIZE};
        try (Cursor metadata = getContentResolver().query(uri, columns, null, null, null)) {
            if (metadata == null || !metadata.moveToFirst()) return false;
            String name = metadata.getString(0);
            return name != null && name.toLowerCase(Locale.ROOT).endsWith(".csv")
                    && (metadata.isNull(1) || metadata.getLong(1) <= 4L * 1024 * 1024);
        } catch (RuntimeException denied) {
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
        web.setVisibility(View.VISIBLE);
        current.onReceiveValue(selected == null ? null : new Uri[]{selected});
    }
}
