package dev.velin.app;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

// Exact, argument-free commands from the origin-bound message port.
final class AutofillCommand {
    private static final Pattern COMMAND = Pattern.compile(
            "\\{\"id\":([1-9][0-9]{0,15}),\"cmd\":\"(autofillStatus|enableAutofill)\"\\}");
    final long id;
    final boolean enable;

    private AutofillCommand(long id, boolean enable) {
        this.id = id;
        this.enable = enable;
    }

    static AutofillCommand parse(String message) {
        if (message.length() > 64) return null;
        Matcher match = COMMAND.matcher(message);
        if (!match.matches()) return null;
        long id = Long.parseLong(match.group(1));
        if (id > 9_007_199_254_740_991L) return null;
        return new AutofillCommand(id, "enableAutofill".equals(match.group(2)));
    }
}
