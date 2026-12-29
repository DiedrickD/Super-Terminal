package app.superterminal.mobile;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.util.AttributeSet;
import android.view.View;
import android.view.animation.DecelerateInterpolator;

/** Dims the camera around a square window. The window closes in slightly once a code is read. */
public final class ScanFrame extends View {
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path shade = new Path();
    private float found;

    public ScanFrame(Context context, AttributeSet attrs) {
        super(context, attrs);
    }

    void found(Runnable then) {
        android.animation.ValueAnimator a = android.animation.ValueAnimator.ofFloat(0, 1);
        a.setDuration(200);
        a.setInterpolator(new DecelerateInterpolator(2));
        a.addUpdateListener(v -> {
            found = (float) v.getAnimatedValue();
            invalidate();
        });
        a.start();
        postDelayed(then, 260);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float dp = getResources().getDisplayMetrics().density;
        float half = Math.min(Math.min(getWidth(), getHeight()) * .36f, 160 * dp) * (1 - .06f * found);
        float x = getWidth() / 2f;
        float y = getHeight() * .44f;
        float round = 28 * dp;
        shade.rewind();
        shade.setFillType(Path.FillType.EVEN_ODD);
        shade.addRect(0, 0, getWidth(), getHeight(), Path.Direction.CW);
        shade.addRoundRect(x - half, y - half, x + half, y + half, round, round, Path.Direction.CW);
        paint.setStyle(Paint.Style.FILL);
        paint.setColor(0xb30a0a0b);
        canvas.drawPath(shade, paint);
        paint.setStyle(Paint.Style.STROKE);
        paint.setStrokeWidth((1.5f + 1.5f * found) * dp);
        paint.setColor(getContext().getColor(R.color.fg));
        canvas.drawRoundRect(x - half, y - half, x + half, y + half, round, round, paint);
    }
}
