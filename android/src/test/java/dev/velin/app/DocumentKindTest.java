package dev.velin.app;

import org.junit.Test;
import java.io.ByteArrayInputStream;
import java.nio.charset.StandardCharsets;
import static dev.velin.app.DocumentKind.*;
import static org.junit.Assert.*;

public class DocumentKindTest {
    @Test public void acceptsOnlyRecognizedInputs() {
        assertEquals(ICON, fromInput(new String[]{"image/png,image/jpeg,image/webp"}));
        assertEquals(ICON, fromInput(new String[]{"image/webp", "image/png", "image/jpeg"}));
        assertEquals(CSV, fromInput(new String[]{".csv,text/csv"}));
        assertEquals(CSV, fromInput(new String[]{"text/csv"}));
        assertNull(fromInput(new String[]{}));
        assertNull(fromInput(new String[]{"image/*"}));
        assertNull(fromInput(new String[]{"image/png", "text/csv"}));
        assertNull(fromInput(new String[]{"image/png,image/jpeg,image/webp,image/svg+xml"}));
    }

    @Test public void rejectsWrongMetadataAndOversizedContent() throws Exception {
        assertTrue(CSV.allows("file.CSV", null, 120L));
        assertFalse(CSV.allows("file.csv.exe", null, 120L));
        assertFalse(CSV.allows("file.csv", null, 0L));
        assertTrue(ICON.allows("file", "image/png", null));
        assertTrue(ICON.allows("image.webp", "image/webp", (long)LIMIT));
        assertFalse(ICON.allows("image.png", "image/png", LIMIT + 1L));
        assertFalse(ICON.allows("image.png", "image/svg+xml", 128L));
        assertFalse(ICON.allows("image.png", null, 128L));
        assertFalse(ICON.checkStream(new ByteArrayInputStream(new byte[0]), "image/png"));
        assertFalse(CSV.checkStream(new ByteArrayInputStream(new byte[LIMIT + 1]), null));
        byte[] tooBig = new byte[LIMIT + 1];
        tooBig[0] = (byte)0xff;
        tooBig[1] = (byte)0xd8;
        tooBig[2] = (byte)0xff;
        assertFalse(ICON.checkStream(new ByteArrayInputStream(tooBig), "image/jpeg"));
        assertTrue(ICON.checkStream(new ByteArrayInputStream(tooBig, 0, LIMIT), "image/jpeg"));
    }

    @Test public void signaturesMustMatchMimeTypes() throws Exception {
        byte[] png = {(byte)0x89, 'P', 'N', 'G', 13, 10, 26, 10, 0, 0, 0, 0};
        byte[] webp = "RIFF0000WEBP".getBytes(StandardCharsets.US_ASCII);
        assertTrue(ICON.checkStream(new ByteArrayInputStream(png), "image/png"));
        assertFalse(ICON.checkStream(new ByteArrayInputStream(png), "image/webp"));
        assertTrue(ICON.checkStream(new ByteArrayInputStream(webp), "image/webp"));
        assertFalse(ICON.checkStream(new ByteArrayInputStream(webp), "image/jpeg"));
    }
}
