package dev.velin.app;

import com.google.zxing.BarcodeFormat;
import com.google.zxing.common.BitMatrix;
import com.google.zxing.qrcode.QRCodeWriter;
import org.junit.Test;

import static org.junit.Assert.*;

public class PairCodeTest {
    private static final String VALID = "velin:1:192.168.1.23:ABCDEFGHIJKLMNOPQRSTUVWXYZ";

    @Test public void decodesPortraitAndLandscape() throws Exception {
        BitMatrix qr = new QRCodeWriter().encode(VALID, BarcodeFormat.QR_CODE, 320, 320);
        byte[] image = new byte[320 * 320];
        for (int i = 0; i < 4; i++) {
            for (int y = 0; y < 320; y++) {
                for (int x = 0; x < 320; x++) image[y * 320 + x] = qr.get(x, y) ? 0 : (byte) 255;
            }
            assertEquals(VALID, PairCode.decode(image, 320, 320));
            qr.rotate90();
        }
    }

    @Test public void refusesNonPairingData() {
        assertTrue(PairCode.accepts(VALID));
        assertFalse(PairCode.accepts("https://example.com/"));
        assertFalse(PairCode.accepts(VALID + "\n"));
        assertFalse(PairCode.accepts(VALID.replace("velin:1:", "velin:2:")));
        assertFalse(PairCode.accepts(VALID + VALID));
        assertNull(PairCode.decode(new byte[64 * 64], 64, 64));
    }
}
