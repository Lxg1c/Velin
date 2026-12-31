package dev.velin.app;

import android.text.InputType;
import java.util.Locale;
import java.util.regex.Pattern;

/** Only structural hints determine whether to offer the single, generic Velin button. */
final class FillPolicy {
    private static final Pattern CREDENTIAL = Pattern.compile(
            "(?:^|[^a-z0-9])(?:(?:new)?user(?:name|id)?|login|e[-_ ]?mail(?:address)?|(?:new)?password|"
                    + "passwd|passcode|pwd|otp|smsotpcode|2faappotp|one-time-code|"
                    + "verificationcode|recoverycode|телефон|логин|почта|пароль|код)(?:$|[^a-z0-9])");
    private static final Pattern HOST = Pattern.compile(
            "(?:[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?\\.)+"
                    + "[A-Za-z](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?");

    static boolean accepts(int type, String[] hints, String resource, String hint, boolean manual) {
        if (manual) return true;
        switch (type & (InputType.TYPE_MASK_CLASS | InputType.TYPE_MASK_VARIATION)) {
            case InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_PASSWORD:
            case InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD:
            case InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD:
            case InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS:
            case InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS:
            case InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD:
                return true;
        }
        if (hints != null) {
            for (String token : hints) {
                if (matches(token)) return true;
            }
        }
        return matches(resource) || matches(hint);
    }

    private static boolean matches(String token) {
        return token != null && token.length() <= 256
                && CREDENTIAL.matcher(token.toLowerCase(Locale.ROOT)).find();
    }

    static boolean htmlHint(String attribute, String token) {
        if ("autocomplete".equalsIgnoreCase(attribute)) return matches(token);
        return "type".equalsIgnoreCase(attribute)
                && ("password".equalsIgnoreCase(token) || "email".equalsIgnoreCase(token));
    }

    // Display claimed ASCII names verbatim, including IDN punycode. Never use
    // them as proof of app identity or to find a corresponding login.
    static boolean webAllowed(String domain, String scheme) {
        return domain != null && domain.length() <= 253 && HOST.matcher(domain).matches()
                && (scheme == null || scheme.equalsIgnoreCase("https"));
    }

    static boolean permits(String caller, String recipient, long now, long deadline) {
        return caller != null && caller.equals(recipient) && now < deadline;
    }

    // ListView positions include headers. Only a valid field index may reach confirmation.
    static int fieldIndex(int position, int headers, int fieldCount) {
        if (headers < 0 || position < headers) return -1;
        int index = position - headers;
        return index < fieldCount ? index : -1;
    }
}
