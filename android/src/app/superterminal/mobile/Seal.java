package app.superterminal.mobile;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.security.SecureRandom;
import java.util.Arrays;
import java.util.Base64;
import javax.crypto.Cipher;
import javax.crypto.Mac;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;

/** AES-256-GCM between this phone and the PC. ngrok only passes the result along. */
final class Seal {
    private static final SecureRandom RANDOM = new SecureRandom();

    /** `use` binds a message to its purpose and place, so it cannot be replayed elsewhere. */
    static byte[] close(byte[] key, String use, byte[] data) throws GeneralSecurityException {
        byte[] iv = random(12);
        byte[] body = cipher(Cipher.ENCRYPT_MODE, key, use, iv).doFinal(data);
        byte[] out = Arrays.copyOf(iv, 12 + body.length);
        System.arraycopy(body, 0, out, 12, body.length);
        return out;
    }

    static byte[] open(byte[] key, String use, byte[] data) throws GeneralSecurityException {
        if (data.length < 28) throw new GeneralSecurityException("short");
        return cipher(Cipher.DECRYPT_MODE, key, use, Arrays.copyOf(data, 12)).doFinal(data, 12, data.length - 12);
    }

    private static Cipher cipher(int mode, byte[] key, String use, byte[] iv) throws GeneralSecurityException {
        Cipher c = Cipher.getInstance("AES/GCM/NoPadding");
        c.init(mode, new SecretKeySpec(key, "AES"), new GCMParameterSpec(128, iv));
        c.updateAAD(use.getBytes(StandardCharsets.UTF_8));
        return c;
    }

    static byte[] pairKey(byte[] secret) throws GeneralSecurityException {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(secret, "HmacSHA256"));
        return mac.doFinal("super-terminal pair".getBytes(StandardCharsets.UTF_8));
    }

    static byte[] random(int size) {
        byte[] out = new byte[size];
        RANDOM.nextBytes(out);
        return out;
    }

    static String text(byte[] data) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(data);
    }

    static byte[] bytes(String text) {
        return Base64.getUrlDecoder().decode(text);
    }
}
