package dev.velin.app;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.content.IntentFilter;
import android.graphics.Insets;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.service.autofill.Dataset;
import android.text.Editable;
import android.text.InputType;
import android.text.TextWatcher;
import android.view.MotionEvent;
import android.view.View;
import android.view.WindowInsets;
import android.view.WindowManager;
import android.view.accessibility.AccessibilityNodeInfo;
import android.view.autofill.AutofillManager;
import android.view.autofill.AutofillValue;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputMethodManager;
import android.widget.ArrayAdapter;
import android.widget.Button;
import android.widget.EditText;
import android.widget.FrameLayout;
import android.widget.LinearLayout;
import android.widget.ListView;
import android.widget.ScrollView;
import android.widget.TextView;
import android.widget.Toast;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.File;
import java.io.IOException;
import java.nio.ByteBuffer;
import java.nio.CharBuffer;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.util.ArrayList;
import java.util.Arrays;
import java.util.Locale;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicLong;

/** Native, non-exported authentication activity. No DOM, clipboard or saved state. */
public final class AutofillActivity extends Activity {
    static { System.loadLibrary("velin_mobile"); }
    private static native String nativeOpen(String directory, long owner, byte[] credential, boolean device);
    private static native String nativeTake(long owner, String entry, String revision, int index);
    private static native void nativeClose(long owner);

    private static final AtomicLong NEXT = new AtomicLong();
    private static final ExecutorService WORK = Executors.newSingleThreadExecutor();
    private final long owner = NEXT.incrementAndGet();
    private final long deadline = SystemClock.elapsedRealtime() + 90_000;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final CancellationSignal cancel = new CancellationSignal();
    private final BroadcastReceiver screen = new BroadcastReceiver() {
        @Override public void onReceive(Context context, Intent intent) { finish(); }
    };
    private VelinAutofillService.Target target;
    private FrameLayout body;
    private EditText master;
    private DeviceKey key;
    private boolean resumed, prompting, authorized, busy;
    private JSONArray accounts;

    @Override public void onCreate(Bundle state) {
        super.onCreate(state);
        setResult(RESULT_CANCELED);
        getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        if (Build.VERSION.SDK_INT >= 31) getWindow().setHideOverlayWindows(true);
        target = VelinAutofillService.claim(getIntent().getAction(), getCallingPackage());
        setIntent(new Intent()); // Discard system fill-in extras without inspecting form data.
        if (state != null || target == null || !unlocked()) {
            finish();
            return;
        }
        setContentView(R.layout.autofill_picker);
        View root = findViewById(R.id.fill_root);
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
        body = findViewById(R.id.fill_body);
        navigation(null);
        registerReceiver(screen, new IntentFilter(Intent.ACTION_SCREEN_OFF));
        main.postDelayed(this::finish, 90_000);
        if (!new File(getNoBackupFilesDir(), "velin.bin").isFile()) {
            label(page(true), getString(R.string.fill_no_vault), 17);
        } else if (Build.VERSION.SDK_INT >= 30) {
            prepareDevice();
        } else login(false);
    }

    private boolean unlocked() {
        KeyguardManager manager = getSystemService(KeyguardManager.class);
        return manager != null && !manager.isDeviceLocked();
    }

    private boolean live() {
        return !cancel.isCanceled() && SystemClock.elapsedRealtime() < deadline;
    }

    private boolean ready() {
        return live() && resumed && hasWindowFocus() && unlocked()
                && target.recipient.equals(getCallingPackage());
    }

    @Override public boolean dispatchTouchEvent(MotionEvent event) {
        int unsafe = MotionEvent.FLAG_WINDOW_IS_OBSCURED;
        if (Build.VERSION.SDK_INT >= 29) unsafe |= MotionEvent.FLAG_WINDOW_IS_PARTIALLY_OBSCURED;
        return (event.getFlags() & unsafe) == 0 && super.dispatchTouchEvent(event);
    }

    @Override protected void onResume() {
        super.onResume();
        if (!live() || !unlocked()) { finish(); return; }
        resumed = true;
        advancePrompt();
    }

    @Override public void onWindowFocusChanged(boolean focused) {
        super.onWindowFocusChanged(focused);
        if (focused) advancePrompt();
    }

    @Override protected void onPause() {
        resumed = false;
        // A system authentication dialog can pause us before any vault is open.
        if (!prompting) finish();
        super.onPause();
    }

    @Override protected void onStop() {
        finish();
        super.onStop();
    }

    @Override public void finish() {
        clear();
        super.finish();
    }

    @Override protected void onDestroy() {
        if (body != null) unregisterReceiver(screen);
        clear();
        super.onDestroy();
    }

    private void clear() {
        if (cancel.isCanceled()) return;
        cancel.cancel();
        main.removeCallbacksAndMessages(null);
        if (master != null) master.getText().clear();
        if (body != null) body.removeAllViews();
        accounts = null;
        key = null;
        WORK.execute(() -> nativeClose(owner));
    }

    private void prepareDevice() {
        if (busy || !live() || Build.VERSION.SDK_INT < 30) return;
        working();
        WORK.execute(() -> {
            try {
                DeviceKey prepared = DeviceKey.prepare(this, false);
                main.post(() -> {
                    if (!live()) return;
                    key = prepared;
                    advancePrompt();
                });
            } catch (GeneralSecurityException | IOException | RuntimeException unavailable) {
                main.post(() -> { if (live()) login(false); });
            }
        });
    }

    private void advancePrompt() {
        if (key == null || !ready() || Build.VERSION.SDK_INT < 30) return;
        if (!prompting) {
            prompting = true;
            try {
                String destination = target.domain == null ? target.recipient
                        : target.recipient + " · " + target.domain;
                key.authenticateFill(this, destination, cancel, ok -> {
                    if (!live() || !prompting) return;
                    if (!ok) {
                        prompting = false;
                        key = null;
                        login(false);
                        return;
                    }
                    authorized = true;
                    advancePrompt();
                });
            } catch (RuntimeException failed) {
                prompting = false;
                key = null;
                login(false);
            }
        } else if (authorized) {
            DeviceKey approved = key;
            key = null;
            prompting = false;
            authorized = false;
            WORK.execute(() -> open(approved, null));
        }
    }

    private void login(boolean error) {
        busy = false;
        LinearLayout page = page(true);
        recipient(page);
        master = input(page, R.string.fill_password, InputType.TYPE_TEXT_VARIATION_PASSWORD);
        master.setOnEditorActionListener((v, action, event) -> {
            if (action != EditorInfo.IME_ACTION_DONE) return false;
            password();
            return true;
        });
        if (error) label(page, getString(R.string.fill_error), 15).setTextColor(0xFFFFB694);
        button(page, R.string.fill_unlock, this::password);
        if (Build.VERSION.SDK_INT >= 30 && new File(getNoBackupFilesDir(), "device.v1").isFile()) {
            button(page, R.string.fill_device, this::prepareDevice);
        }
    }

    private void password() {
        if (busy || !ready() || master == null || master.length() == 0) return;
        ByteBuffer encoded = StandardCharsets.UTF_8.encode(CharBuffer.wrap(master.getText()));
        byte[] bytes = new byte[encoded.remaining()];
        encoded.get(bytes);
        if (encoded.hasArray()) Arrays.fill(encoded.array(), (byte) 0);
        working();
        WORK.execute(() -> open(null, bytes));
    }

    private void working() {
        busy = true;
        if (master != null) master.getText().clear();
        master = null;
        label(page(true), getString(R.string.fill_working), 17);
    }

    private void open(DeviceKey approved, byte[] bytes) {
        try {
            if (!live()) return;
            if (approved != null && Build.VERSION.SDK_INT >= 30) bytes = approved.unwrap();
            if (!live() || bytes == null) return;
            String metadata = nativeOpen(getNoBackupFilesDir().getAbsolutePath(), owner, bytes, approved != null);
            if (metadata == null) throw new GeneralSecurityException();
            JSONArray rows = new JSONArray(metadata);
            main.post(() -> {
                if (!live()) return;
                if (!ready()) { finish(); return; }
                busy = false;
                accounts = rows;
                chooseAccount();
            });
        } catch (GeneralSecurityException | JSONException | RuntimeException failed) {
            nativeClose(owner);
            main.post(() -> { if (live()) login(true); });
        } finally {
            if (bytes != null) Arrays.fill(bytes, (byte) 0);
        }
    }

    private static String accountName(JSONObject row) {
        String account = row.optString("account");
        return row.optString("name") + (account.isEmpty() ? "" : "  ·  " + account);
    }

    private void chooseAccount() {
        navigation(null);
        LinearLayout page = page(false);
        label(page, target.recipient, 14);
        if (accounts.length() == 0) {
            label(page, getString(R.string.fill_empty), 18);
            return;
        }
        EditText search = input(page, R.string.fill_search_short, InputType.TYPE_TEXT_VARIATION_FILTER);
        search.setAccessibilityDelegate(new View.AccessibilityDelegate() {
            @Override public void onInitializeAccessibilityNodeInfo(View host, AccessibilityNodeInfo info) {
                super.onInitializeAccessibilityNodeInfo(host, info);
                // Keep the full hint for screen readers without masking a typed query.
                String hint = getString(R.string.fill_search);
                info.setHintText(hint);
                if (info.isShowingHintText()) info.setText(hint);
            }
        });
        ListView list = new ListView(this);
        page.addView(list);
        TextView empty = label(page, getString(R.string.fill_no_matches), 16);
        list.setEmptyView(empty);
        ArrayAdapter<String> names = new ArrayAdapter<>(this, android.R.layout.simple_list_item_1);
        ArrayList<JSONObject> visible = new ArrayList<>();
        list.setAdapter(names);
        list.setOnItemClickListener((parent, view, index, id) -> {
            if (ready() && !busy) chooseField(visible.get(index));
        });
        search.addTextChangedListener(new TextWatcher() {
            @Override public void beforeTextChanged(CharSequence s, int start, int count, int after) {}
            @Override public void onTextChanged(CharSequence s, int start, int before, int count) {}
            @Override public void afterTextChanged(Editable input) {
                if (!live() || accounts == null) return;
                String query = input.toString().trim().toLowerCase(Locale.ROOT);
                visible.clear();
                names.setNotifyOnChange(false);
                names.clear();
                for (int i = 0; i < accounts.length(); i++) {
                    JSONObject row = accounts.optJSONObject(i);
                    String name = accountName(row);
                    if (name.toLowerCase(Locale.ROOT).contains(query)) {
                        visible.add(row);
                        names.add(name);
                    }
                }
                names.notifyDataSetChanged();
            }
        });
        search.setText("");
    }

    private void chooseField(JSONObject row) {
        navigation(this::chooseAccount);
        LinearLayout page = page(false);
        LinearLayout header = new LinearLayout(this);
        header.setOrientation(LinearLayout.VERTICAL);
        label(header, accountName(row), 21);
        label(header, getString(R.string.fill_choose), 15);
        JSONArray labels = row.optJSONArray("fields");
        ArrayAdapter<String> fields = new ArrayAdapter<>(this, android.R.layout.simple_list_item_1);
        for (int i = 0; i < labels.length(); i++) fields.add(labels.optString(i));
        ListView list = new ListView(this);
        list.addHeaderView(header, null, false);
        list.setAdapter(fields);
        list.setOnItemClickListener((parent, view, position, id) -> {
            int index = FillPolicy.fieldIndex(position, list.getHeaderViewsCount(), fields.getCount());
            if (index >= 0 && ready() && !busy) confirm(row, index, fields.getItem(index));
        });
        page.addView(list);
    }

    private void confirm(JSONObject row, int index, String field) {
        navigation(() -> chooseField(row));
        LinearLayout page = page(true);
        label(page, getString(R.string.fill_confirm), 23);
        label(page, accountName(row), 15);
        label(page, field, 19).setTextColor(0xFF83E7E1);
        recipient(page);
        button(page, R.string.fill_send, () -> {
            if (!ready() || busy) return;
            busy = true;
            WORK.execute(() -> {
                if (!live()) return;
                String value = nativeTake(owner, row.optString("id"), row.optString("revision"), index);
                main.post(() -> deliver(value));
            });
        });
    }

    private void deliver(String value) {
        if (!ready()) { finish(); return; }
        if (value == null || value.isEmpty()) {
            Toast.makeText(this, R.string.fill_failed, Toast.LENGTH_SHORT).show();
        } else {
            Dataset.Builder single;
            if (Build.VERSION.SDK_INT >= 28) {
                single = new Dataset.Builder(); // No reusable suggestion containing the value.
            } else {
                // Oreo requires a presentation and caches the result for this form.
                // A subsequent selection must authenticate again.
                single = new Dataset.Builder(VelinAutofillService.menu(this));
                single.setAuthentication(VelinAutofillService.authorize(this, target).getIntentSender());
            }
            single.setValue(target.field, AutofillValue.forText(value));
            Intent result = new Intent().putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT, single.build());
            if (Build.VERSION.SDK_INT >= 31) {
                result.putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT_EPHEMERAL_DATASET, true);
            }
            setResult(RESULT_OK, result);
        }
        finish();
    }

    private void recipient(LinearLayout page) {
        label(page, getString(R.string.fill_recipient), 14);
        label(page, target.recipient, 18).setTextDirection(View.TEXT_DIRECTION_LTR);
        if (target.domain != null) {
            label(page, getString(R.string.fill_domain), 14);
            label(page, target.domain, 18).setTextDirection(View.TEXT_DIRECTION_LTR);
        }
        label(page, getString(target.domain == null ? R.string.fill_caution : R.string.fill_web_caution), 15)
                .setTextColor(0xFFFFC58A);
    }

    private LinearLayout page(boolean scrollable) {
        getSystemService(InputMethodManager.class).hideSoftInputFromWindow(body.getWindowToken(), 0);
        body.removeAllViews();
        LinearLayout page = new LinearLayout(this);
        page.setOrientation(LinearLayout.VERTICAL);
        if (scrollable) {
            ScrollView scroll = new ScrollView(this);
            scroll.addView(page);
            body.addView(scroll);
        } else body.addView(page);
        return page;
    }

    private TextView label(LinearLayout page, String text, int sp) {
        TextView view = new TextView(this);
        int gap = Math.round(getResources().getDisplayMetrics().density * 6);
        view.setPadding(0, gap, 0, gap);
        view.setTextSize(sp);
        view.setText(text);
        view.setTextColor(sp >= 17 ? 0xFFF3F7FF : 0xFFB7C7DB);
        page.addView(view);
        return view;
    }

    private EditText input(LinearLayout page, int hint, int variation) {
        EditText input = new EditText(this);
        input.setSingleLine(true);
        input.setHint(hint);
        input.setInputType(InputType.TYPE_CLASS_TEXT | variation | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS);
        input.setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_PERSONALIZED_LEARNING
                | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        input.setSaveEnabled(false);
        input.setImportantForAutofill(View.IMPORTANT_FOR_AUTOFILL_NO);
        page.addView(input);
        return input;
    }

    private void navigation(Runnable back) {
        Button action = findViewById(R.id.fill_cancel);
        action.setText(back == null ? android.R.string.cancel : R.string.fill_back);
        action.setOnClickListener(v -> {
            if (back == null || busy) finish();
            else if (ready()) back.run();
        });
    }

    private void button(LinearLayout page, int text, Runnable click) {
        Button button = new Button(this);
        button.setText(text);
        button.setAllCaps(false);
        button.setTextColor(0xFF83E7E1);
        button.setOnClickListener(view -> { if (ready() && !busy) click.run(); });
        page.addView(button);
    }
}
