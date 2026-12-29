package app.superterminal.mobile;

import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The QR code: the address of the PC, and after the hash a secret that never reaches a server. */
final class Address {
    private static final Pattern FORM =
            Pattern.compile("(?:https|superterminal)://([A-Za-z0-9-]+(?:\\.[A-Za-z0-9-]+)+)/?#([A-Za-z0-9_-]{43})");

    final String host;
    final String secret;

    private Address(String host, String secret) {
        this.host = host;
        this.secret = secret;
    }

    static Address parse(String raw) {
        if (raw == null) return null;
        Matcher m = FORM.matcher(raw.trim());
        return m.matches() ? new Address(m.group(1).toLowerCase(java.util.Locale.ROOT), m.group(2)) : null;
    }

    String origin() {
        return "https://" + host;
    }
}
