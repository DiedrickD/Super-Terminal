package app.superterminal.mobile;

import android.animation.ValueAnimator;
import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Path;
import android.os.SystemClock;
import android.util.AttributeSet;
import android.view.View;
import android.view.animation.DecelerateInterpolator;

/** One mark for each status, readable without colour. Same shapes as the desktop app. */
public final class Mark extends View {
    private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint line = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Path path = new Path();
    private String kind = "";
    private boolean still;

    public Mark(Context context, AttributeSet attrs) {
        super(context, attrs);
        line.setStyle(Paint.Style.STROKE);
        line.setStrokeCap(Paint.Cap.ROUND);
        line.setStrokeJoin(Paint.Join.ROUND);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    void set(String next) {
        if (kind.equals(next)) return;
        boolean first = kind.isEmpty();
        kind = next;
        invalidate();
        if (first) return;
        setScaleX(.6f);
        setScaleY(.6f);
        animate().scaleX(1).scaleY(1).setDuration(220).setInterpolator(new DecelerateInterpolator(2)).start();
    }

    /** Without a connection nobody knows whether it still runs, so it does not turn. */
    void still(boolean on) {
        if (still == on) return;
        still = on;
        invalidate();
    }

    private int color(int id) {
        return getContext().getColor(id);
    }

    private void line(int color, float width) {
        line.setColor(color);
        line.setStrokeWidth(width);
    }

    private void check(Canvas canvas) {
        path.rewind();
        path.moveTo(4.8f, 8.3f);
        path.lineTo(7.1f, 10.6f);
        path.lineTo(11.3f, 5.9f);
        canvas.drawPath(path, line);
    }

    @Override
    protected void onDraw(Canvas canvas) {
        // Drawn on the desktop's 16 unit grid.
        float unit = Math.min(getWidth(), getHeight()) / 16f;
        canvas.scale(unit, unit);
        switch (kind) {
            case "run":
                line(0xff3c3c40, 2);
                canvas.drawCircle(8, 8, 7, line);
                line.setColor(color(still ? R.color.muted : R.color.fg));
                boolean moves = !still && ValueAnimator.areAnimatorsEnabled();
                canvas.drawArc(1, 1, 15, 15, (moves ? SystemClock.uptimeMillis() % 1000 * .36f : 0) - 135, 90, false, line);
                if (moves && isShown()) postInvalidateOnAnimation();
                break;
            case "need":
                fill.setColor(color(R.color.need));
                canvas.drawCircle(8, 8, 8, fill);
                line(0xff1c1508, 2);
                canvas.drawLine(8, 4.2f, 8, 8.6f, line);
                canvas.drawPoint(8, 11.8f, line);
                break;
            case "block":
                fill.setColor(color(R.color.bad));
                canvas.drawRoundRect(0, 0, 16, 16, 4, 4, fill);
                line(0xff1f0d0b, 2.4f);
                canvas.drawLine(5, 8, 11, 8, line);
                break;
            case "new":
                fill.setColor(color(R.color.fg));
                canvas.drawCircle(8, 8, 8, fill);
                fill.setColor(color(R.color.ground));
                canvas.drawCircle(8, 8, 3, fill);
                break;
            case "recent":
                fill.setColor(color(R.color.good));
                canvas.drawCircle(8, 8, 8, fill);
                line(color(R.color.ground), 2);
                check(canvas);
                break;
            case "done":
                line(color(R.color.muted), 1.8f);
                check(canvas);
                break;
            case "later":
                line(color(R.color.need), 1.6f);
                canvas.drawCircle(8, 8, 6.8f, line);
                path.rewind();
                path.moveTo(8, 4.4f);
                path.lineTo(8, 8.2f);
                path.lineTo(10.4f, 9.6f);
                canvas.drawPath(path, line);
                break;
            case "stop":
                line(color(R.color.need), 2);
                canvas.drawRoundRect(1, 1, 15, 15, 3.4f, 3.4f, line);
                fill.setColor(color(R.color.need));
                canvas.drawRect(5, 5, 11, 11, fill);
                break;
            case "chat":
                line(color(R.color.muted), 1.8f);
                canvas.drawLine(4.5f, 8, 11.5f, 8, line);
                break;
            default:
                line(color(R.color.muted), 2);
                canvas.drawCircle(8, 8, 7, line);
        }
    }

    @Override
    public void onVisibilityAggregated(boolean visible) {
        super.onVisibilityAggregated(visible);
        if (visible) invalidate();
    }
}
