package dev.velin.app;

import org.junit.Test;

import static org.junit.Assert.assertEquals;
import static org.junit.Assert.assertNull;

public final class PasswordGuideTest {
    private static final String REQUEST = "{\"id\":12,\"cmd\":\"passwordGuide\"";

    @Test public void acceptsOnlyPinnedAddresses() {
        PasswordGuide owasp = PasswordGuide.parse(REQUEST + ",\"guide\":\"owasp\"}");
        assertEquals(12L, owasp.id);
        assertEquals("https://github.com/OWASP/ASVS/blob/v5.0.0/5.0/en/0x15-V6-Authentication.md#v62-password-security",
                owasp.url);
        PasswordGuide itu = PasswordGuide.parse(REQUEST + ",\"guide\":\"itu\"}");
        assertEquals("https://www.itu.int/rec/dologin_pub.asp?id=T-REC-X.1283-202409-I%21%21PDF-E&lang=e&type=items#page=11",
                itu.url);
    }

    @Test public void rejectsInjectedValuesAndAdditionalArguments() {
        for (String invalid : new String[] {
                "}", ",\"guide\":null}", ",\"guide\":1}", ",\"guide\":[\"owasp\"]}",
                ",\"guide\":\"OWASP\"}", ",\"guide\":\"https://example.org/\"}",
                ",\"guide\":\"itu?x\"}", ",\"guide\":\"owasp\",\"url\":\"file:///x\"}",
                ",\"guide\":\"itu\",\"guide\":\"owasp\"}", ",\"guide\":\"itu\",\"cmd\":\"copy\"}",
                ",\"guide\":\"itu\"}junk"
        }) {
            PasswordGuide request = PasswordGuide.parse(REQUEST + invalid);
            assertEquals(12L, request.id);
            assertNull(request.url);
        }
    }

    @Test public void forwardsOtherCommandsAndNeverOpensForInvalidIds() {
        assertNull(PasswordGuide.parse("{\"id\":1,\"cmd\":\"save\",\"name\":\"passwordGuide\"}"));
        assertNull(PasswordGuide.parse("{\"id\":-1,\"cmd\":\"passwordGuide\",\"guide\":\"itu\"}"));
        assertNull(PasswordGuide.parse("{\"id\":9007199254740992,\"cmd\":\"passwordGuide\",\"guide\":\"itu\"}").url);
    }
}
