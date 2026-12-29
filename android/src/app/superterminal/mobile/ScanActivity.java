package app.superterminal.mobile;

import android.Manifest;
import android.app.Activity;
import android.content.Intent;
import android.content.pm.PackageManager;
import android.graphics.ImageFormat;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.media.Image;
import android.media.ImageReader;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.Handler;
import android.os.HandlerThread;
import android.provider.Settings;
import android.util.Size;
import android.view.HapticFeedbackConstants;
import android.view.SurfaceHolder;
import android.view.SurfaceView;
import android.view.View;
import android.view.ViewGroup;
import android.widget.TextView;
import java.nio.ByteBuffer;
import java.util.Arrays;

/** Reads the QR code on the PC. Frames are decoded on the phone and never stored. */
public final class ScanActivity extends Activity implements SurfaceHolder.Callback {
    static final String LINK = "link";
    private SurfaceView preview;
    private TextView message;
    private View allow;
    private ScanFrame frame;
    private HandlerThread thread;
    private Handler worker;
    private CameraDevice camera;
    private ImageReader images;
    private boolean surface;
    private boolean opening;
    private volatile boolean done;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        setContentView(R.layout.scan);
        Insets.edgeToEdge(getWindow());
        View chrome = findViewById(R.id.chrome);
        chrome.setOnApplyWindowInsetsListener((v, insets) -> {
            Insets.pad(v, insets);
            return insets;
        });
        preview = findViewById(R.id.camera);
        message = findViewById(R.id.message);
        allow = findViewById(R.id.allow);
        frame = findViewById(R.id.frame);
        findViewById(R.id.close).setOnClickListener(v -> finish());
        allow.setOnClickListener(v -> startActivity(
                new Intent(Settings.ACTION_APPLICATION_DETAILS_SETTINGS, Uri.fromParts("package", getPackageName(), null))));
        preview.getHolder().addCallback(this);
        if (!allowed()) requestPermissions(new String[] {Manifest.permission.CAMERA}, 1);
    }

    private boolean allowed() {
        return checkSelfPermission(Manifest.permission.CAMERA) == PackageManager.PERMISSION_GRANTED;
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] names, int[] results) {
        if (allowed()) {
            open();
        } else {
            message.setText("Izinkan kamera untuk memindai, atau kembali dan tempel tautannya.");
            allow.setVisibility(View.VISIBLE);
        }
    }

    @Override
    protected void onResume() {
        super.onResume();
        thread = new HandlerThread("camera");
        thread.start();
        worker = new Handler(thread.getLooper());
        if (allowed()) {
            allow.setVisibility(View.GONE);
            message.setText("Arahkan ke QR di layar PC");
            open();
        }
    }

    @Override
    protected void onPause() {
        close();
        thread.quitSafely();
        super.onPause();
    }

    @Override
    public void surfaceCreated(SurfaceHolder holder) {}

    @Override
    public void surfaceChanged(SurfaceHolder holder, int format, int width, int height) {
        surface = true;
        open();
    }

    @Override
    public void surfaceDestroyed(SurfaceHolder holder) {
        surface = false;
        close();
    }

    @SuppressWarnings("MissingPermission")
    private void open() {
        if (!surface || camera != null || opening || done || !allowed() || !thread.isAlive()) return;
        CameraManager manager = getSystemService(CameraManager.class);
        try {
            String id = null;
            for (String each : manager.getCameraIdList()) {
                Integer facing = manager.getCameraCharacteristics(each).get(CameraCharacteristics.LENS_FACING);
                if (id == null || facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) {
                    id = each;
                    if (facing != null && facing == CameraCharacteristics.LENS_FACING_BACK) break;
                }
            }
            if (id == null) {
                failed();
                return;
            }
            Size size = size(manager.getCameraCharacteristics(id));
            // Changing the buffer size calls surfaceChanged again, which comes back here.
            if (fill(size)) return;
            images = ImageReader.newInstance(size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, 2);
            images.setOnImageAvailableListener(this::read, worker);
            opening = true;
            manager.openCamera(id, new CameraDevice.StateCallback() {
                @Override
                public void onOpened(CameraDevice device) {
                    opening = false;
                    if (!surface || isFinishing() || images == null) {
                        device.close();
                        return;
                    }
                    camera = device;
                    start();
                }

                @Override
                public void onDisconnected(CameraDevice device) {
                    opening = false;
                    device.close();
                    camera = null;
                }

                @Override
                public void onError(CameraDevice device, int error) {
                    onDisconnected(device);
                    failed();
                }
            }, new Handler(getMainLooper()));
        } catch (CameraAccessException | IllegalArgumentException | SecurityException e) {
            opening = false;
            failed();
        }
    }

    private static Size size(CameraCharacteristics c) {
        Size best = null;
        for (Size s : c.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP).getOutputSizes(ImageFormat.YUV_420_888)) {
            if (s.getWidth() * 3 != s.getHeight() * 4 || s.getWidth() > 1600) continue;
            if (best == null || s.getWidth() > best.getWidth()) best = s;
        }
        return best == null ? new Size(640, 480) : best;
    }

    private Size applied;

    /** Covers the whole screen without stretching. Returns true when the surface is about to change. */
    private boolean fill(Size size) {
        if (size.equals(applied)) return false;
        applied = size;
        View parent = (View) preview.getParent();
        float ratio = (float) size.getWidth() / size.getHeight();
        int width = Math.max(parent.getWidth(), Math.round(parent.getHeight() / ratio));
        ViewGroup.LayoutParams p = preview.getLayoutParams();
        p.width = width;
        p.height = Math.round(width * ratio);
        preview.setLayoutParams(p);
        preview.getHolder().setFixedSize(size.getWidth(), size.getHeight());
        return true;
    }

    private void start() {
        try {
            camera.createCaptureSession(Arrays.asList(preview.getHolder().getSurface(), images.getSurface()), new CameraCaptureSession.StateCallback() {
                @Override
                public void onConfigured(CameraCaptureSession session) {
                    if (camera == null) return;
                    try {
                        CaptureRequest.Builder request = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
                        request.addTarget(preview.getHolder().getSurface());
                        request.addTarget(images.getSurface());
                        request.set(CaptureRequest.CONTROL_AF_MODE, CaptureRequest.CONTROL_AF_MODE_CONTINUOUS_PICTURE);
                        session.setRepeatingRequest(request.build(), null, null);
                    } catch (CameraAccessException | IllegalStateException | IllegalArgumentException e) {
                        failed();
                    }
                }

                @Override
                public void onConfigureFailed(CameraCaptureSession session) {
                    failed();
                }
            }, new Handler(getMainLooper()));
        } catch (CameraAccessException | IllegalStateException | IllegalArgumentException e) {
            failed();
        }
    }

    private void failed() {
        if (!isFinishing()) message.setText("Kamera tidak bisa dibuka. Kembali, lalu tempel tautannya.");
    }

    private void close() {
        if (camera != null) camera.close();
        camera = null;
        ImageReader old = images;
        images = null;
        // A frame may still be read on the worker, and its memory goes away with the reader.
        if (old != null && !worker.post(old::close)) old.close();
    }

    private void read(ImageReader source) {
        byte[] data;
        int stride;
        int width;
        int height;
        try (Image image = source.acquireLatestImage()) {
            if (image == null || done) return;
            Image.Plane plane = image.getPlanes()[0];
            ByteBuffer buffer = plane.getBuffer();
            stride = plane.getRowStride();
            width = image.getWidth();
            height = image.getHeight();
            data = new byte[stride * height];
            buffer.get(data, 0, Math.min(buffer.remaining(), data.length));
        } catch (IllegalStateException e) {
            return; // Closed while leaving the screen.
        }
        String text = Qr.read(data, stride, width, height);
        if (text == null) return;
        boolean ours = Address.parse(text) != null;
        if (ours) done = true;
        runOnUiThread(() -> {
            if (isFinishing() || isDestroyed()) return;
            if (!ours) {
                message.setText("QR ini bukan dari Super Terminal");
                return;
            }
            frame.performHapticFeedback(Build.VERSION.SDK_INT >= 30 ? HapticFeedbackConstants.CONFIRM : HapticFeedbackConstants.VIRTUAL_KEY);
            setResult(RESULT_OK, new Intent().putExtra(LINK, text));
            frame.found(this::finish);
        });
    }
}
