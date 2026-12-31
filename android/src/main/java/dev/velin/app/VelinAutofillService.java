package dev.velin.app;

import android.annotation.TargetApi;
import android.app.PendingIntent;
import android.app.assist.AssistStructure;
import android.app.assist.AssistStructure.ViewNode;
import android.content.ComponentName;
import android.content.Context;
import android.content.Intent;
import android.os.Build;
import android.os.CancellationSignal;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import android.service.autofill.AutofillService;
import android.service.autofill.Dataset;
import android.service.autofill.FillCallback;
import android.service.autofill.FillContext;
import android.service.autofill.FillRequest;
import android.service.autofill.FillResponse;
import android.service.autofill.InlinePresentation;
import android.service.autofill.SaveCallback;
import android.service.autofill.SaveRequest;
import android.util.Pair;
import android.view.View;
import android.view.ViewStructure;
import android.view.autofill.AutofillId;
import android.view.inputmethod.InlineSuggestionsRequest;
import android.widget.RemoteViews;
import android.widget.inline.InlinePresentationSpec;

import androidx.autofill.inline.UiVersions;
import androidx.autofill.inline.v1.InlineSuggestionUi;

import java.util.HashMap;
import java.util.List;
import java.util.UUID;

/** No vault access, text inspection, history or save requests in the service. */
public final class VelinAutofillService extends AutofillService {
    // All accesses are on the app's main thread. The activity trusts only these
    // in-process records, never recipient, field IDs or other fill-in extras.
    private static final HashMap<String, Target> pending = new HashMap<>();

    static final class Target {
        final String recipient;
        final String domain;
        final AutofillId field;
        final long expires = SystemClock.elapsedRealtime() + 90_000;

        Target(String recipient, String domain, AutofillId field) {
            this.recipient = recipient;
            this.domain = domain;
            this.field = field;
        }
    }

    static Target claim(String action, String caller) {
        Target target = pending.remove(action);
        return target != null && FillPolicy.permits(caller, target.recipient,
                SystemClock.elapsedRealtime(), target.expires) ? target : null;
    }

    static PendingIntent authorize(Context context, Target target) {
        String token = UUID.randomUUID().toString();
        Intent intent = new Intent(context, AutofillActivity.class).setAction(token);
        // Android requires a mutable auth intent for its own fill-in arguments.
        // Component and action are fixed. Only this one-shot token is consumed.
        int flags = PendingIntent.FLAG_ONE_SHOT;
        if (Build.VERSION.SDK_INT >= 31) flags |= PendingIntent.FLAG_MUTABLE;
        PendingIntent auth = PendingIntent.getActivity(context, 0, intent, flags);
        pending.put(token, target);
        new Handler(Looper.getMainLooper()).postDelayed(() -> {
            pending.remove(token);
            auth.cancel();
        }, 90_000);
        return auth;
    }

    static RemoteViews menu(Context context) {
        return new RemoteViews(context.getPackageName(), R.layout.autofill_item);
    }

    @Override public void onFillRequest(FillRequest request, CancellationSignal cancellation,
                                        FillCallback callback) {
        if (cancellation.isCanceled()) return;
        FillResponse response = null;
        try {
            Target target = find(request);
            if (target != null && !cancellation.isCanceled() && pending.size() < 64) {
                Dataset.Builder item = new Dataset.Builder(menu(this));
                if (Build.VERSION.SDK_INT >= 30) inline(request, item);
                item.setValue(target.field, null);
                item.setAuthentication(authorize(this, target).getIntentSender());
                response = new FillResponse.Builder().addDataset(item.build()).build();
            }
        } catch (RuntimeException malformed) {
            // Untrusted view hierarchies must not produce a partial response.
        }
        if (!cancellation.isCanceled()) callback.onSuccess(response);
    }

    @TargetApi(30)
    private void inline(FillRequest request, Dataset.Builder item) {
        try {
            InlineSuggestionsRequest inline = request.getInlineSuggestionsRequest();
            if (inline == null || inline.getMaxSuggestionCount() < 1
                    || inline.getInlinePresentationSpecs().isEmpty()) return;
            InlinePresentationSpec spec = inline.getInlinePresentationSpecs().get(0);
            if (!UiVersions.getVersions(spec.getStyle()).contains(UiVersions.INLINE_UI_VERSION_1)) return;
            // The attribution intent belongs to the public launcher, never to the picker.
            PendingIntent attribution = PendingIntent.getActivity(this, 0,
                    new Intent(this, MainActivity.class), PendingIntent.FLAG_IMMUTABLE);
            UiVersions.Content content = InlineSuggestionUi.newContentBuilder(attribution)
                    .setTitle(getString(R.string.fill_brand)).build();
            item.setInlinePresentation(new InlinePresentation(content.getSlice(), spec, true));
        } catch (RuntimeException unsupported) {
            // Keep the system menu if the IME has no compatible renderer.
        }
    }

    private Target find(FillRequest request) {
        List<FillContext> contexts = request.getFillContexts();
        if (contexts.isEmpty()) return null;
        FillContext context = contexts.get(contexts.size() - 1);
        AssistStructure form = context.getStructure();
        ComponentName activity = form.getActivityComponent();
        if (activity == null || getPackageName().equals(activity.getPackageName())) return null;
        Search search = new Search(activity.getPackageName(),
                Build.VERSION.SDK_INT >= 29 ? context.getFocusedId() : null,
                (request.getFlags() & FillRequest.FLAG_MANUAL_REQUEST) != 0);
        for (int i = 0; i < form.getWindowNodeCount(); i++) {
            search.visit(form.getWindowNodeAt(i).getRootViewNode(), 0, false, null);
        }
        return search.found;
    }

    private static final class Search {
        final String recipient;
        final AutofillId focused;
        final boolean manual;
        Target found;
        int count;

        Search(String recipient, AutofillId focused, boolean manual) {
            this.recipient = recipient;
            this.focused = focused;
            this.manual = manual;
        }

        void visit(ViewNode node, int depth, boolean web, String domain) {
            if (++count > 10000 || depth > 128) throw new IllegalArgumentException();
            if (node.getVisibility() != View.VISIBLE) return;
            String name = node.getClassName();
            web |= node.getHtmlInfo() != null || (name != null && name.endsWith("WebView"));
            String claimed = node.getWebDomain();
            String scheme = Build.VERSION.SDK_INT >= 28 ? node.getWebScheme() : null;
            if (claimed != null || scheme != null) {
                if (!FillPolicy.webAllowed(claimed, scheme)
                        || (domain != null && !domain.equalsIgnoreCase(claimed))) return;
                domain = claimed;
                web = true;
            }
            AutofillId id = node.getAutofillId();
            if (id != null && (focused == null ? node.isFocused() : focused.equals(id))
                    && node.isEnabled() && node.getAutofillType() == View.AUTOFILL_TYPE_TEXT
                    && (!web || domain != null)
                    && (FillPolicy.accepts(node.getInputType(), node.getAutofillHints(),
                            node.getIdEntry(), node.getHint(), manual) || htmlHint(node.getHtmlInfo()))) {
                if (found != null) throw new IllegalArgumentException();
                found = new Target(recipient, domain, id);
            }
            for (int i = 0; i < node.getChildCount(); i++) {
                visit(node.getChildAt(i), depth + 1, web, domain);
            }
        }

        private boolean htmlHint(ViewStructure.HtmlInfo html) {
            if (html == null || !"input".equalsIgnoreCase(html.getTag())) return false;
            List<Pair<String, String>> attributes = html.getAttributes();
            if (attributes == null) return false;
            for (Pair<String, String> attribute : attributes) {
                if (("type".equalsIgnoreCase(attribute.first)
                        || "autocomplete".equalsIgnoreCase(attribute.first))
                        && FillPolicy.htmlHint(attribute.first, attribute.second)) return true;
            }
            return false;
        }
    }

    @Override public void onSaveRequest(SaveRequest request, SaveCallback callback) {
        callback.onSuccess();
    }
}
