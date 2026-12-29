package app.superterminal.mobile;

import android.content.Context;
import android.graphics.Rect;
import android.util.AttributeSet;
import android.view.View;
import android.view.ViewTreeObserver;
import android.widget.ScrollView;
import java.util.function.Consumer;

/** Stays at the newest content, until the user scrolls up to read. */
public class FollowScroll extends ScrollView {
    private Consumer<Boolean> following = on -> {};
    private boolean follow = true;

    public FollowScroll(Context context, AttributeSet attrs) {
        super(context, attrs);
        setFillViewport(true);
        setVerticalScrollBarEnabled(true);
        setScrollBarStyle(SCROLLBARS_INSIDE_OVERLAY);
    }

    void onFollow(Consumer<Boolean> action) {
        following = action;
    }

    boolean follows() {
        return follow;
    }

    void latest() {
        setFollow(true);
        smoothScrollTo(0, bottom());
    }

    /** Older content above must not push away what the user is reading. */
    void keep(Runnable change) {
        int from = getChildAt(0).getHeight() - getScrollY();
        boolean was = follow;
        follow = false;
        change.run();
        getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                getViewTreeObserver().removeOnPreDrawListener(this);
                scrollTo(0, getChildAt(0).getHeight() - from);
                follow = was;
                return true;
            }
        });
    }

    /** A long answer is read from its start, so the view stops there instead of at its end. */
    void begin(View row) {
        getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                getViewTreeObserver().removeOnPreDrawListener(this);
                if (bottom() - row.getTop() > near()) {
                    setFollow(false);
                    scrollTo(0, row.getTop());
                }
                return true;
            }
        });
    }

    private float near() {
        return 48 * getResources().getDisplayMetrics().density;
    }

    private int bottom() {
        return Math.max(0, getChildAt(0).getHeight() - getHeight());
    }

    void setFollow(boolean on) {
        if (follow == on) return;
        follow = on;
        following.accept(on);
    }

    @Override
    protected void onLayout(boolean changed, int l, int t, int r, int b) {
        super.onLayout(changed, l, t, r, b);
        // Before drawing, so new content never flashes at the old position.
        if (follow) scrollTo(0, bottom());
    }

    @Override
    protected void onScrollChanged(int x, int y, int oldX, int oldY) {
        super.onScrollChanged(x, y, oldX, oldY);
        if (following == null || isLayoutRequested()) return;
        if (bottom() - y <= 2) setFollow(true);
        else if (y < oldY && bottom() - y > near()) setFollow(false);
    }

    @Override
    protected int computeScrollDeltaToGetChildRectOnScreen(Rect rect) {
        return 0; // Focus on selectable text must not move the view.
    }
}
