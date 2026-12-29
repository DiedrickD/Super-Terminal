package app.superterminal.mobile;

import com.google.zxing.BinaryBitmap;
import com.google.zxing.PlanarYUVLuminanceSource;
import com.google.zxing.ReaderException;
import com.google.zxing.common.HybridBinarizer;
import com.google.zxing.qrcode.QRCodeReader;

/** Finds a QR code in one camera frame. */
final class Qr {
    private Qr() {}

    /** The text of the code, or null when there is none in the frame. */
    static String read(byte[] light, int stride, int width, int height) {
        try {
            return new QRCodeReader().decode(new BinaryBitmap(new HybridBinarizer(
                    new PlanarYUVLuminanceSource(light, stride, height, 0, 0, width, height, false)))).getText();
        } catch (ReaderException | IndexOutOfBoundsException | IllegalArgumentException e) {
            return null; // Damaged codes can also run past the end. The next frame follows at once.
        }
    }
}
