package dev.velin.app;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

final class PasswordGuide {
    private static final String OWASP =
            "https://github.com/OWASP/ASVS/blob/v5.0.0/5.0/en/0x15-V6-Authentication.md#v62-password-security";
    private static final String ITU =
            "https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.1283-202409-I%21%21PDF-E&lang=e&type=items#page=11";

    // request() serializes { id, cmd, ...args } in this order. Accept only the
    // exact two wire forms, rejecting extra or duplicate keys before dispatch.
    private static final Pattern COMMAND = Pattern.compile(
            "\\{\"id\":([1-9][0-9]{0,15}),\"cmd\":\"passwordGuide\"");
    final long id;
    final String url;

    private PasswordGuide(long id, String url) {
        this.id = id;
        this.url = url;
    }

    static PasswordGuide parse(String message) {
        Matcher command = COMMAND.matcher(message);
        if (!command.lookingAt()) return null; // Other IPC goes to Rust.
        long id = Long.parseLong(command.group(1));
        if (id > 9_007_199_254_740_991L || message.length() > 80) return new PasswordGuide(id, null);
        return new PasswordGuide(id, switch (message.substring(command.end())) {
            case ",\"guide\":\"owasp\"}" -> OWASP;
            case ",\"guide\":\"itu\"}" -> ITU;
            default -> null;
        });
    }
}
