package app.superterminal.mobile;

import android.content.Context;
import android.util.AttributeSet;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewTreeObserver;
import android.view.animation.PathInterpolator;
import android.widget.LinearLayout;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;
import java.util.function.Consumer;

/** A column whose rows are kept by key, so work moves to its new place instead of jumping. */
public final class Flow extends LinearLayout {
    static final PathInterpolator EASE = new PathInterpolator(.2f, 0, 0, 1);

    static final class Item {
        final String key;
        final int layout;
        final Consumer<View> bind;

        Item(String key, int layout, Consumer<View> bind) {
            this.key = layout + ":" + key;
            this.layout = layout;
            this.bind = bind;
        }
    }

    private final Map<String, View> views = new HashMap<>();
    private boolean moves = true;

    public Flow(Context context, AttributeSet attrs) {
        super(context, attrs);
        setOrientation(VERTICAL);
    }

    /** A conversation grows at its end; there rows only appear. */
    void still() {
        moves = false;
    }

    View row(int layout, String key) {
        return views.get(layout + ":" + key);
    }

    void show(List<Item> items) {
        show(items, true);
    }

    void show(List<Item> items, boolean smooth) {
        Map<View, Float> before = new HashMap<>();
        for (int i = 0; i < getChildCount(); i++) before.put(getChildAt(i), getChildAt(i).getY());
        boolean animate = smooth && isShown() && getChildCount() > 0;
        Map<String, View> next = new HashMap<>();
        List<View> fresh = new ArrayList<>();
        for (Item item : items) {
            View view = views.remove(item.key);
            if (view == null) {
                view = LayoutInflater.from(getContext()).inflate(item.layout, this, false);
                fresh.add(view);
            }
            next.put(item.key, view);
        }
        for (View old : views.values()) {
            old.animate().cancel();
            removeView(old);
        }
        views.clear();
        views.putAll(next);
        int at = 0;
        for (Item item : items) {
            View view = next.get(item.key);
            if (getChildAt(at) != view) {
                if (view.getParent() == this) {
                    detachViewFromParent(view);
                    attachViewToParent(view, at, view.getLayoutParams());
                    requestLayout();
                } else {
                    addView(view, at);
                }
            }
            item.bind.accept(view);
            at++;
        }
        if (animate) settle(before, fresh);
    }

    private void settle(Map<View, Float> before, List<View> fresh) {
        for (View view : fresh) view.setAlpha(0);
        getViewTreeObserver().addOnPreDrawListener(new ViewTreeObserver.OnPreDrawListener() {
            @Override
            public boolean onPreDraw() {
                getViewTreeObserver().removeOnPreDrawListener(this);
                for (int i = 0; i < getChildCount(); i++) {
                    View view = getChildAt(i);
                    Float y = before.get(view);
                    if (fresh.contains(view)) {
                        view.animate().alpha(1).setDuration(200).setStartDelay(moves ? 60 : 0).start();
                    } else if (moves && y != null && Math.abs(y - view.getTop()) > 1) {
                        view.setTranslationY(y - view.getTop());
                        view.animate().translationY(0).setStartDelay(0).setDuration(280).setInterpolator(EASE).start();
                    }
                }
                return true;
            }
        });
    }
}
