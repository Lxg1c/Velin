package dev.velin.app;

import android.text.InputType;
import org.junit.Test;
import static org.junit.Assert.*;

public class FillPolicyTest {
    @Test public void offersCredentialsByStructureOnly() {
        assertTrue(FillPolicy.accepts(InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD
                | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS, null, null, null, false));
        assertTrue(FillPolicy.accepts(InputType.TYPE_CLASS_NUMBER | InputType.TYPE_NUMBER_VARIATION_PASSWORD,
                null, null, null, false));
        assertTrue(FillPolicy.accepts(0, new String[]{"username"}, null, null, false));
        assertTrue(FillPolicy.accepts(0, new String[]{"newUsername"}, null, null, false));
        assertTrue(FillPolicy.accepts(0, new String[]{"emailAddress"}, null, null, false));
        assertTrue(FillPolicy.accepts(0, new String[]{"one-time-code"}, null, null, false));
        assertTrue(FillPolicy.accepts(0, null, "login_email", null, false));
        assertTrue(FillPolicy.accepts(0, null, null, "Пароль", false));
        assertFalse(FillPolicy.accepts(0, null, "message", "Write a message", false));
        assertFalse(FillPolicy.accepts(0, new String[]{"creditCardNumber"}, "card", null, false));
        assertTrue(FillPolicy.accepts(0, null, "custom", null, true));
    }

    @Test public void recognizesOnlyStructuralHtmlHints() {
        assertTrue(FillPolicy.htmlHint("autocomplete", "section-auth current-password"));
        assertTrue(FillPolicy.htmlHint("type", "email"));
        assertTrue(FillPolicy.htmlHint("type", "password"));
        assertFalse(FillPolicy.htmlHint("autocomplete", "street-address"));
        assertFalse(FillPolicy.htmlHint("value", "password"));
        assertFalse(FillPolicy.htmlHint("onclick", "email"));
    }

    @Test public void rejectsMisleadingOrInsecureDomains() {
        assertTrue(FillPolicy.webAllowed("accounts.example.org", "https"));
        assertTrue(FillPolicy.webAllowed("XN--E1AFMKFD.XN--P1AI", null));
        assertFalse(FillPolicy.webAllowed("example.org", "http"));
        assertFalse(FillPolicy.webAllowed("example.org", "javascript"));
        assertFalse(FillPolicy.webAllowed(null, "https"));
        assertFalse(FillPolicy.webAllowed("example.org@bad.com", null));
        assertFalse(FillPolicy.webAllowed("example.org:443", null));
        assertFalse(FillPolicy.webAllowed("example.org/path", null));
        assertFalse(FillPolicy.webAllowed("example.org\u202E.moc", null));
        assertFalse(FillPolicy.webAllowed("аpple.com", null));
        assertFalse(FillPolicy.webAllowed("\u212Aelvin.com", null));
        assertFalse(FillPolicy.webAllowed("example.org\ntrusted.com", null));
        assertFalse(FillPolicy.webAllowed("127.0.0.1", "https"));
    }

    @Test public void requiresMatchingCallerAndUnexpiredTarget() {
        assertTrue(FillPolicy.permits("org.browser", "org.browser", 10, 11));
        assertFalse(FillPolicy.permits(null, "org.browser", 10, 11));
        assertFalse(FillPolicy.permits("org.trick", "org.browser", 10, 11));
        assertFalse(FillPolicy.permits("org.browser", "org.browser", 11, 11));
        assertFalse(FillPolicy.permits("org.browser", "org.browser", 12, 11));
    }

    @Test public void fieldPositionsExcludeTheScrollingHeader() {
        assertEquals(-1, FillPolicy.fieldIndex(0, 1, 3));
        assertEquals(0, FillPolicy.fieldIndex(1, 1, 3));
        assertEquals(1, FillPolicy.fieldIndex(2, 1, 3));
        assertEquals(2, FillPolicy.fieldIndex(3, 1, 3));
        assertEquals(-1, FillPolicy.fieldIndex(4, 1, 3));
        assertEquals(0, FillPolicy.fieldIndex(0, 0, 1));
        assertEquals(0, FillPolicy.fieldIndex(2, 2, 1));
    }

    @Test public void invalidPositionsNeverResolveToAField() {
        assertEquals(-1, FillPolicy.fieldIndex(1, 1, 0));
        assertEquals(-1, FillPolicy.fieldIndex(-1, 1, 3));
        assertEquals(-1, FillPolicy.fieldIndex(1, -1, 3));
        assertEquals(-1, FillPolicy.fieldIndex(1, 1, -1));
        assertEquals(-1, FillPolicy.fieldIndex(Integer.MIN_VALUE, 1, Integer.MAX_VALUE));
        assertEquals(-1, FillPolicy.fieldIndex(Integer.MAX_VALUE, 1, 1));
    }

    @Test public void settingsRequestsTakeNoPayloadOrDuplicateKeys() {
        AutofillCommand status = AutofillCommand.parse("{\"id\":9,\"cmd\":\"autofillStatus\"}");
        assertNotNull(status);
        assertFalse(status.enable);
        assertEquals(9L, status.id);
        assertTrue(AutofillCommand.parse("{\"id\":42,\"cmd\":\"enableAutofill\"}").enable);
        assertNull(AutofillCommand.parse("{\"id\":0,\"cmd\":\"enableAutofill\"}"));
        assertNull(AutofillCommand.parse("{\"id\":1,\"cmd\":\"enableAutofill\",\"uri\":\"app\"}"));
        assertNull(AutofillCommand.parse("{\"id\":1,\"cmd\":\"enableAutofill\",\"id\":2}"));
        assertNull(AutofillCommand.parse("{\"id\":9007199254740992,\"cmd\":\"enableAutofill\"}"));
    }
}
