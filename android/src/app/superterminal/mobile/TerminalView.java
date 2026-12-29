package app.superterminal.mobile;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.text.style.LeadingMarginSpan;
import android.text.style.LineBackgroundSpan;
import android.util.AttributeSet;
import android.util.TypedValue;
import android.view.MotionEvent;
import android.view.ScaleGestureDetector;
import android.widget.TextView;
import java.util.function.IntConsumer;
import java.util.regex.Pattern;

/** The PC's terminal as readable text: follows new output, pinches to zoom and wraps under its own indent. */
public final class TerminalView extends FollowScroll {
    static final int MIN = 9;
    static final int MAX = 20;
    private static final String BULLETS = " ●○•·*›❯>⎿└├│┃✓✔✗✘☐☒✻✽-";

    /** A tool shows its result on a branch below it, or its input in brackets. */
    private static final Pattern TOOL = Pattern.compile(". (?:[A-Z][\\w-]*|[\\w-]+ - [\\w-]+ \\(MCP\\))\\(|.[^\\n]*\\n  [└⎿]|.[^\\n]*(?:\\(\\+\\d+ -\\d+\\)|esc to interrupt)");

    private final TextView text;
    /** Room beside the words, so the panel behind a message is wider than its text. */
    private final int inset;
    private final ScaleGestureDetector pinch;
    private IntConsumer resized = size -> {};
    private boolean pinching;
    private String shown;
    private float size = 12;

    public TerminalView(Context context, AttributeSet attrs) {
        super(context, attrs);
        text = new TextView(context);
        text.setTypeface(getResources().getFont(R.font.mono));
        text.setFontFeatureSettings("calt 0, liga 0");
        text.setTextColor(context.getColor(R.color.sub));
        text.setLineSpacing(0, 1.12f);
        text.setIncludeFontPadding(false);
        text.setTextIsSelectable(true);
        text.setHyphenationFrequency(android.text.Layout.HYPHENATION_FREQUENCY_NONE);
        text.setBreakStrategy(android.graphics.text.LineBreaker.BREAK_STRATEGY_SIMPLE);
        inset = Math.round(10 * getResources().getDisplayMetrics().density);
        int side = Math.round(18 * getResources().getDisplayMetrics().density);
        text.setPadding(side - inset, side, side - inset, side);
        addView(text, new LayoutParams(LayoutParams.MATCH_PARENT, LayoutParams.WRAP_CONTENT));
        pinch = new ScaleGestureDetector(context, new ScaleGestureDetector.SimpleOnScaleGestureListener() {
            @Override
            public boolean onScale(ScaleGestureDetector d) {
                setSize(size * d.getScaleFactor());
                return true;
            }

            @Override
            public void onScaleEnd(ScaleGestureDetector d) {
                resized.accept(Math.round(size));
            }
        });
        pinch.setQuickScaleEnabled(false);
    }

    void onSize(IntConsumer action) {
        resized = action;
    }

    void setSize(float next) {
        next = Math.max(MIN, Math.min(MAX, next));
        if (Math.abs(next - size) < .05f && shown != null) return;
        size = next;
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, size);
        if (shown != null) text.setText(style(shown));
    }

    void show(String next) {
        if (next == null) {
            shown = null;
            text.setText("");
            setFollow(true);
            return;
        }
        // New output would drop a selection the user is still making.
        if (next.equals(shown) || text.hasSelection()) return;
        shown = next;
        text.setText(style(next));
    }

    private CharSequence style(String raw) {
        SpannableStringBuilder out = new SpannableStringBuilder(raw);
        float cell = text.getPaint().measureText("0");
        int rule = getContext().getColor(R.color.faint);
        speakers(out, raw);
        out.setSpan(new LeadingMarginSpan.Standard(inset), 0, out.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
        for (int start = 0; start < raw.length(); ) {
            int end = raw.indexOf('\n', start);
            if (end < 0) end = raw.length();
            int indent = 0;
            while (start + indent < end && indent < 12 && BULLETS.indexOf(raw.charAt(start + indent)) >= 0) indent++;
            if (indent > 0 && end - start > indent) {
                out.setSpan(new LeadingMarginSpan.Standard(0, Math.round(indent * cell)), start, Math.min(end + 1, raw.length()), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            if (end - start == 1 && raw.startsWith(Tidy.RULE, start)) {
                out.setSpan(new Rule(rule), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                out.setSpan(new ForegroundColorSpan(0), start, end, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                start = end + 1;
                continue;
            }
            // Frames and rules step back so the words stand out.
            for (int i = start; i < end; i++) {
                if (!frame(raw.charAt(i))) continue;
                int from = i;
                while (i < end && frame(raw.charAt(i))) i++;
                out.setSpan(new ForegroundColorSpan(rule), from, i, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            start = end + 1;
        }
        return out;
    }

    /** Sets the user's messages on a panel and the agent's answers in bright text. Its tools step back. */
    private void speakers(SpannableStringBuilder out, String raw) {
        for (int start = 0; start < raw.length(); ) {
            // One part runs until the next line without an indent.
            int first = next(raw, start);
            int end = first;
            while (end < raw.length() && (raw.charAt(end) == ' ' || raw.charAt(end) == '\n')) end = next(raw, end);
            int stop = end;
            while (stop > start && Character.isWhitespace(raw.charAt(stop - 1))) stop--;
            String part = raw.substring(start, stop);
            if (Tidy.prompt(part.split("\n", 2)[0])) {
                int tool = part.indexOf("\n  ⎿");
                if (tool > 0) stop = start + tool;
                out.setSpan(new Panel(getContext().getColor(R.color.active), getResources().getDisplayMetrics().density), start, stop, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
                out.setSpan(new ForegroundColorSpan(getContext().getColor(R.color.fg)), start, stop, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            } else if (part.length() > 2 && "•●⏺".indexOf(part.charAt(0)) >= 0) {
                boolean tool = TOOL.matcher(part).lookingAt();
                out.setSpan(new ForegroundColorSpan(getContext().getColor(tool ? R.color.muted : R.color.fg)), start, stop, Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
            }
            start = end;
        }
    }

    private static int next(String raw, int from) {
        int end = raw.indexOf('\n', from);
        return end < 0 ? raw.length() : end + 1;
    }

    private static final class Panel implements LineBackgroundSpan {
        private final Paint fill = new Paint(Paint.ANTI_ALIAS_FLAG);
        private final float dp;

        Panel(int color, float dp) {
            fill.setColor(color);
            this.dp = dp;
        }

        @Override
        public void drawBackground(Canvas canvas, Paint paint, int left, int right, int top, int baseline, int bottom, CharSequence text, int start, int end, int line) {
            boolean first = start <= ((Spanned) text).getSpanStart(this);
            boolean last = end >= ((Spanned) text).getSpanEnd(this);
            float edge = 7 * dp;
            float round = 10 * dp;
            float above = first ? top - edge : top - round;
            float below = last ? bottom + edge : bottom + round;
            canvas.save();
            canvas.clipRect(left, first ? above : top, right, last ? below : bottom);
            canvas.drawRoundRect(left, above, right, below, round, round, fill);
            canvas.restore();
        }
    }

    private static final class Rule implements LineBackgroundSpan {
        private final int color;

        Rule(int color) {
            this.color = color;
        }

        @Override
        public void drawBackground(Canvas canvas, Paint paint, int left, int right, int top, int baseline, int bottom, CharSequence text, int start, int end, int line) {
            int before = paint.getColor();
            paint.setColor(color);
            float y = Math.round((top + bottom) / 2f);
            canvas.drawRect(left, y, right, y + 2, paint);
            paint.setColor(before);
        }
    }

    private static boolean frame(char c) {
        return c >= '\u2500' && c <= '\u257f';
    }

    @Override
    public boolean dispatchTouchEvent(MotionEvent e) {
        pinch.onTouchEvent(e);
        int action = e.getActionMasked();
        if (action == MotionEvent.ACTION_POINTER_DOWN && !pinching) {
            pinching = true;
            MotionEvent cancel = MotionEvent.obtain(e);
            cancel.setAction(MotionEvent.ACTION_CANCEL);
            super.dispatchTouchEvent(cancel);
            cancel.recycle();
        }
        if (pinching) {
            if (action == MotionEvent.ACTION_UP || action == MotionEvent.ACTION_CANCEL) pinching = false;
            return true;
        }
        return super.dispatchTouchEvent(e);
    }
}
