package dev.velin.app;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

import java.util.regex.Pattern;

final class PairCode {
    private static final Pattern CODE =
            Pattern.compile("velin:1:(?:[0-9]{1,3}\\.){3}[0-9]{1,3}:[A-Z2-7]{26}");
    private static final Pattern UNLOCK =
            Pattern.compile("velin:unlock:1:((?:[0-9]{1,3}\\.){3}[0-9]{1,3}):[A-Z2-7]{26}");

    static boolean accepts(String text) {
        return text != null && text.length() <= 100 && CODE.matcher(text).matches();
    }

    static String desktopAddress(String text) {
        if (text == null || text.length() > 100) return null;
        java.util.regex.Matcher match = UNLOCK.matcher(text);
        if (!match.matches()) return null;
        String ip = match.group(1);
        String[] parts = ip.split("\\.");
        for (String part : parts) {
            if (Integer.parseInt(part) > 255 || (part.length() > 1 && part.startsWith("0"))) return null;
        }
        int a = Integer.parseInt(parts[0]), b = Integer.parseInt(parts[1]);
        boolean local = a == 10 || (a == 172 && b >= 16 && b <= 31) || (a == 192 && b == 168);
        return local ? ip : null;
    }

    static String decode(byte[] y, int width, int height) {
        PlanarYUVLuminanceSource pixels =
                new PlanarYUVLuminanceSource(y, width, height, 0, 0, width, height, false);
        try {
            return new QRCodeReader().decode(new BinaryBitmap(new HybridBinarizer(pixels))).getText();
        } catch (ReaderException notFound) {
            return null;
        }
    }
}
