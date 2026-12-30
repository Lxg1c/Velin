package dev.velin.app;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.app.Dialog;
import android.graphics.Bitmap;
import android.graphics.ImageFormat;
import android.graphics.Matrix;
import android.hardware.camera2.CameraAccessException;
import android.hardware.camera2.CameraCaptureSession;
import android.hardware.camera2.CameraCharacteristics;
import android.hardware.camera2.CameraDevice;
import android.hardware.camera2.CameraManager;
import android.hardware.camera2.CaptureRequest;
import android.media.Image;
import android.media.ImageReader;
import android.os.Handler;
import android.os.HandlerThread;
import android.os.Looper;
import android.os.SystemClock;
import android.util.Size;
import android.view.Gravity;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.TextView;

import java.nio.ByteBuffer;
import java.util.Arrays;
import java.util.Collections;
import java.util.Comparator;
import java.util.function.BiConsumer;

/** One camera surface. Preview and QR decoding use the same local luminance plane. */
final class QrScanner {
    private static final String CAMERA_ERROR = "Камера недоступна. Введите код вручную.";
    private final Handler main = new Handler(Looper.getMainLooper());
    private final HandlerThread frames = new HandlerThread("Velin QR");
    private final Dialog dialog;
    private final ImageView preview;
    private final boolean approval;
    private final BiConsumer<String, String> callback;
    private CameraDevice camera;
    private ImageReader images;
    private volatile boolean closed;
    private long nextFrame;
    private final Runnable timeout = () -> finish(null, "Время сканирования истекло.");

    QrScanner(Activity activity, boolean approval, BiConsumer<String, String> callback) {
        this.approval = approval;
        this.callback = callback;
        dialog = new Dialog(activity, android.R.style.Theme_Material_NoActionBar);
        dialog.getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        LinearLayout layout = new LinearLayout(activity);
        layout.setOrientation(LinearLayout.VERTICAL);
        layout.setGravity(Gravity.CENTER_HORIZONTAL);
        int pad = (int) (activity.getResources().getDisplayMetrics().density * 24);
        layout.setPadding(pad, pad * 2, pad, pad * 2);
        TextView title = new TextView(activity);
        title.setText(approval ? R.string.qr_unlock_hint : R.string.qr_hint);
        title.setGravity(Gravity.CENTER);
        title.setTextSize(20);
        layout.addView(title);
        preview = new ImageView(activity);
        layout.addView(preview, new LinearLayout.LayoutParams(-1, 0, 1));
        Button cancel = new Button(activity);
        cancel.setText(R.string.qr_cancel);
        cancel.setOnClickListener(v -> dialog.cancel());
        layout.addView(cancel);
        dialog.setContentView(layout);
        dialog.setOnCancelListener(v -> finish(null, "Сканирование отменено."));
    }

    @SuppressLint("MissingPermission") // MainActivity checks CAMERA immediately before opening.
    void start(Activity activity) {
        dialog.show();
        frames.start();
        main.postDelayed(timeout, 90_000);
        try {
            CameraManager manager = activity.getSystemService(CameraManager.class);
            String[] ids = manager.getCameraIdList();
            if (ids.length == 0) { finish(null, CAMERA_ERROR); return; }
            String id = ids[0];
            for (String candidate : ids) {
                if (manager.getCameraCharacteristics(candidate).get(CameraCharacteristics.LENS_FACING)
                        == CameraCharacteristics.LENS_FACING_BACK) {
                    id = candidate;
                    break;
                }
            }
            CameraCharacteristics properties = manager.getCameraCharacteristics(id);
            Size[] sizes = properties.get(CameraCharacteristics.SCALER_STREAM_CONFIGURATION_MAP)
                    .getOutputSizes(ImageFormat.YUV_420_888);
            Size size = Arrays.stream(sizes).min(Comparator.comparingLong(s ->
                    Math.abs((long) s.getWidth() * s.getHeight() - 960 * 720))).get();
            int angle = properties.get(CameraCharacteristics.SENSOR_ORIENTATION)
                    - 90 * activity.getWindowManager().getDefaultDisplay().getRotation();
            images = ImageReader.newInstance(size.getWidth(), size.getHeight(), ImageFormat.YUV_420_888, 3);
            images.setOnImageAvailableListener(reader -> readFrame(reader, angle), new Handler(frames.getLooper()));
            manager.openCamera(id, new CameraDevice.StateCallback() {
                @Override public void onOpened(CameraDevice device) {
                    if (closed) { device.close(); return; }
                    camera = device;
                    stream();
                }

                @Override public void onDisconnected(CameraDevice device) {
                    device.close();
                    finish(null, CAMERA_ERROR);
                }

                @Override public void onError(CameraDevice device, int error) {
                    onDisconnected(device);
                }
            }, main);
        } catch (CameraAccessException | RuntimeException unavailable) {
            finish(null, CAMERA_ERROR);
        }
    }

    private void stream() {
        try {
            CaptureRequest.Builder request = camera.createCaptureRequest(CameraDevice.TEMPLATE_PREVIEW);
            request.addTarget(images.getSurface());
            camera.createCaptureSession(Collections.singletonList(images.getSurface()),
                    new CameraCaptureSession.StateCallback() {
                @Override public void onConfigured(CameraCaptureSession session) {
                    if (closed) { session.close(); return; }
                    try {
                        session.setRepeatingRequest(request.build(), null, main);
                    } catch (CameraAccessException | RuntimeException unavailable) {
                        finish(null, CAMERA_ERROR);
                    }
                }

                @Override public void onConfigureFailed(CameraCaptureSession session) {
                    finish(null, CAMERA_ERROR);
                }
            }, main);
        } catch (CameraAccessException | RuntimeException unavailable) {
            finish(null, CAMERA_ERROR);
        }
    }

    private void readFrame(ImageReader reader, int angle) {
        try (Image image = reader.acquireLatestImage()) {
            long now = SystemClock.elapsedRealtime();
            if (closed || image == null || now < nextFrame) return;
            nextFrame = now + 140;
            int width = image.getWidth();
            int height = image.getHeight();
            Image.Plane y = image.getPlanes()[0];
            ByteBuffer source = y.getBuffer();
            byte[] data = new byte[width * height];
            for (int row = 0; row < height; row++) {
                source.position(row * y.getRowStride());
                source.get(data, row * width, width);
            }
            String result = PairCode.decode(data, width, height);
            if (result != null) {
                boolean valid = approval ? PairCode.desktopAddress(result) != null : PairCode.accepts(result);
                if (valid) main.post(() -> finish(result, null));
                else main.post(() -> finish(null, approval
                        ? "Нужен QR-код с экрана разблокировки компьютера."
                        : "Нужен QR-код из настроек Velin."));
                return;
            }
            // A half-resolution monochrome preview avoids another camera stream.
            int w = width / 2, h = height / 2;
            int[] rgb = new int[w * h];
            for (int row = 0; row < h; row++) {
                for (int x = 0; x < w; x++) {
                    int grey = data[(row * width + x) * 2] & 255;
                    rgb[row * w + x] = 0xff000000 | grey * 0x010101;
                }
            }
            Bitmap bitmap = Bitmap.createBitmap(rgb, w, h, Bitmap.Config.RGB_565);
            Matrix rotate = new Matrix();
            rotate.postRotate(angle);
            Bitmap frame = Bitmap.createBitmap(bitmap, 0, 0, w, h, rotate, false);
            main.post(() -> { if (!closed) preview.setImageBitmap(frame); });
        } catch (RuntimeException unavailable) {
            if (!closed) main.post(() -> finish(null, CAMERA_ERROR));
        }
    }

    private void finish(String code, String error) {
        if (closed) return;
        close();
        callback.accept(code, error);
    }

    void close() {
        closed = true;
        main.removeCallbacks(timeout);
        if (camera != null) camera.close();
        if (images != null) images.close();
        frames.quitSafely();
        dialog.dismiss();
    }
}
