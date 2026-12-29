package app.superterminal.mobile;

import android.content.Context;
import android.util.AttributeSet;
import android.widget.TextView;

/** Shows how long ago something was, or how long it has been running, and keeps itself right. */
public final class Clock extends TextView {
    private final Runnable tick = this::tick;
    private long at;
    private long until;
    private boolean runs;

    public Clock(Context context, AttributeSet attrs) {
        super(context, attrs);
    }

    void ago(long at) {
        this.at = at;
        runs = false;
        tick();
    }

    /** `until` stops the clock at a moment in the past. */
    void since(long at, long until) {
        this.at = at;
        this.until = until;
        runs = true;
        tick();
    }

    private void tick() {
        removeCallbacks(tick);
        Ui.text(this, at <= 0 ? "" : runs ? Ui.since(at, until) : Ui.ago(at));
        if (at <= 0 || runs && until > 0 || !isShown()) return;
        long age = Math.max(0, System.currentTimeMillis() - at);
        if (runs) postDelayed(tick, 1000 - age % 1000);
        else if (age < 86_400_000) postDelayed(tick, 60_000 - age % 60_000);
    }

    @Override
    public void onVisibilityAggregated(boolean visible) {
        super.onVisibilityAggregated(visible);
        if (visible) post(tick);
        else removeCallbacks(tick);
    }
}
