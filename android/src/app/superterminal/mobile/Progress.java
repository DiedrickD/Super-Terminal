package app.superterminal.mobile;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.util.AttributeSet;
import android.view.View;
import java.util.List;

/** How much of a project is finished, and what the rest is waiting for. */
public final class Progress extends View {
    private static final String[][] PARTS = {{"recent", "done"}, {"new"}, {"run"}, {"need"}, {"block"}, {"later", "open", "stop"}};
    private static final int[] COLORS = {R.color.good, R.color.fg, R.color.sub, R.color.need, R.color.bad, R.color.stroke};
    private final Paint paint = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final int[] counts = new int[PARTS.length];

    public Progress(Context context, AttributeSet attrs) {
        super(context, attrs);
        setImportantForAccessibility(IMPORTANT_FOR_ACCESSIBILITY_NO);
    }

    void show(List<Work> works) {
        for (int i = 0; i < PARTS.length; i++) {
            int n = 0;
            for (Work w : works) if (w.is(PARTS[i])) n++;
            counts[i] = n;
        }
        invalidate();
    }

    @Override
    protected void onDraw(Canvas canvas) {
        int total = 0;
        int parts = 0;
        for (int n : counts) {
            total += n;
            if (n > 0) parts++;
        }
        if (total == 0) return;
        float gap = 3 * getResources().getDisplayMetrics().density;
        // Even a single piece of blocked work stays visible next to a long history.
        float least = getHeight();
        float room = getWidth() - gap * (parts - 1) - least * parts;
        float x = 0;
        for (int i = 0; i < counts.length; i++) {
            if (counts[i] == 0) continue;
            float width = least + room * counts[i] / total;
            paint.setColor(getContext().getColor(COLORS[i]));
            canvas.drawRoundRect(x, 0, x + width, getHeight(), least / 2, least / 2, paint);
            x += width + gap;
        }
    }
}
