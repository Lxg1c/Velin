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

    static boolean accepts(String text) {
        return text != null && text.length() <= 100 && CODE.matcher(text).matches();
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
