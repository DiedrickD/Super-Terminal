package app.superterminal.mobile;

import android.content.Context;
import android.util.AttributeSet;
import android.view.HapticFeedbackConstants;
import android.view.MotionEvent;
import android.view.VelocityTracker;
import android.view.View;
import android.view.ViewConfiguration;
import android.widget.FrameLayout;

/** A row that can be pushed aside: to the right for done, to the left for later. */
public final class SwipeRow extends FrameLayout {
    private final int slop;
    private VelocityTracker speed;
    private Runnable right;
    private Runnable left;
    private float startX;
    private float startY;
    private boolean drags;
    private boolean armed;

    public SwipeRow(Context context, AttributeSet attrs) {
        super(context, attrs);
        slop = ViewConfiguration.get(context).getScaledTouchSlop();
    }

    void set(Runnable right, Runnable left) {
        this.right = right;
        this.left = left;
        if (!drags) front().setTranslationX(0);
    }

    private View front() {
        return getChildAt(1);
    }

    private void place(float x) {
        if (x > 0 && right == null || x < 0 && left == null) x *= .12f;
        front().setTranslationX(x);
        getChildAt(0).setVisibility(x == 0 ? INVISIBLE : VISIBLE);
        findViewById(R.id.toDone).setVisibility(x > 0 && right != null ? VISIBLE : INVISIBLE);
        findViewById(R.id.toLater).setVisibility(x < 0 && left != null ? VISIBLE : INVISIBLE);
    }

    private boolean far(float x) {
        return Math.abs(x) > getWidth() * .27f && (x > 0 ? right : left) != null;
    }

    @Override
    public boolean onInterceptTouchEvent(MotionEvent e) {
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_DOWN:
                startX = e.getX();
                startY = e.getY();
                drags = armed = false;
                break;
            case MotionEvent.ACTION_MOVE:
                float dx = e.getX() - startX;
                if (right == null && left == null || Math.abs(dx) < slop || Math.abs(dx) < 1.6f * Math.abs(e.getY() - startY)) break;
                drags = true;
                startX = e.getX();
                speed = VelocityTracker.obtain();
                front().animate().cancel();
                front().setPressed(false);
                getParent().requestDisallowInterceptTouchEvent(true);
                return true;
            default:
        }
        return false;
    }

    @Override
    public boolean onTouchEvent(MotionEvent e) {
        if (!drags) return super.onTouchEvent(e);
        speed.addMovement(e);
        float x = e.getX() - startX;
        switch (e.getActionMasked()) {
            case MotionEvent.ACTION_MOVE:
                place(x);
                if (far(x) != armed) {
                    armed = !armed;
                    performHapticFeedback(HapticFeedbackConstants.CLOCK_TICK);
                }
                break;
            case MotionEvent.ACTION_UP:
            case MotionEvent.ACTION_CANCEL:
                speed.computeCurrentVelocity(1000);
                float v = speed.getXVelocity();
                speed.recycle();
                speed = null;
                drags = false;
                boolean flung = Math.abs(v) > 900 * getResources().getDisplayMetrics().density && v * x > 0 && (x > 0 ? right : left) != null;
                boolean go = e.getActionMasked() == MotionEvent.ACTION_UP && (far(x) || flung);
                Runnable then = x > 0 ? right : left;
                float to = go ? Math.signum(x) * getWidth() : 0;
                front().animate().translationX(to).setDuration(go ? 160 : 220).setInterpolator(Flow.EASE).withEndAction(() -> {
                    if (go) then.run();
                    else place(0);
                }).start();
                break;
            default:
        }
        return true;
    }

    @Override
    protected void onFinishInflate() {
        super.onFinishInflate();
        place(0);
    }
}
