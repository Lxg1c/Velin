package dev.velin.app;

import java.io.IOException;
import java.io.InputStream;
import java.util.Arrays;
import java.util.HashSet;
import java.util.Locale;
import java.util.Set;

/** Separate allowlists for the two local HTML file inputs. */
enum DocumentKind {
    CSV(8, "text/csv", "text/plain", "application/csv", "application/vnd.ms-excel",
            "text/comma-separated-values"),
    ICON(9, "image/png", "image/jpeg", "image/webp");

    static final int LIMIT = 4 * 1024 * 1024;
    final int requestCode;
    private final String[] types;

    DocumentKind(int requestCode, String... types) {
        this.requestCode = requestCode;
        this.types = types;
    }

    String[] mimeTypes() {
        return types.clone();
    }

    static DocumentKind fromInput(String[] accepted) {
        Set<String> tokens = new HashSet<>();
        for (String part : accepted) {
            if (part == null) return null;
            for (String token : part.split(",", -1)) tokens.add(token.trim().toLowerCase(Locale.ROOT));
        }
        if (tokens.isEmpty()) return null;
        if (Arrays.asList(".csv", "text/csv").containsAll(tokens)) return CSV;
        if (tokens.equals(new HashSet<>(Arrays.asList(ICON.types)))) return ICON;
        return null;
    }

    boolean allows(String name, String mime, Long bytes) {
        if (bytes != null && (bytes <= 0 || bytes > LIMIT)) return false;
        if (this == CSV) return name != null && name.toLowerCase(Locale.ROOT).endsWith(".csv");
        return Arrays.asList(types).contains(mime);
    }

    // Providers can omit or misreport their length. Read at most LIMIT + 1
    // bytes, discard them immediately and never create a temporary copy.
    boolean checkStream(InputStream stream, String mime) throws IOException {
        if (stream == null) return false;
        byte[] chunk = new byte[8192];
        byte[] header = new byte[12];
        int length = 0;
        try {
            while (length <= LIMIT) {
                int n = stream.read(chunk, 0, Math.min(chunk.length, LIMIT + 1 - length));
                if (n < 0) break;
                if (n == 0) return false;
                if (this == ICON && length < header.length) {
                    System.arraycopy(chunk, 0, header, length, Math.min(n, header.length - length));
                }
                length += n;
            }
            if (length == 0 || length > LIMIT) return false;
            if (this == CSV) return true;
            if (length < header.length) return false;
            if ("image/png".equals(mime)) {
                return header[0] == (byte) 0x89 && header[1] == 'P' && header[2] == 'N'
                        && header[3] == 'G' && header[4] == 13 && header[5] == 10
                        && header[6] == 26 && header[7] == 10;
            }
            if ("image/jpeg".equals(mime)) {
                return header[0] == (byte) 0xff && header[1] == (byte) 0xd8 && header[2] == (byte) 0xff;
            }
            return "image/webp".equals(mime) && header[0] == 'R' && header[1] == 'I'
                    && header[2] == 'F' && header[3] == 'F' && header[8] == 'W'
                    && header[9] == 'E' && header[10] == 'B' && header[11] == 'P';
        } finally {
            Arrays.fill(chunk, (byte) 0);
            Arrays.fill(header, (byte) 0);
        }
    }
}
