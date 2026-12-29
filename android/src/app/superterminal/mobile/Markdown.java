package app.superterminal.mobile;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.graphics.Typeface;
import android.text.Layout;
import android.text.SpannableStringBuilder;
import android.text.Spanned;
import android.text.style.ForegroundColorSpan;
import android.text.style.LeadingMarginSpan;
import android.text.style.LineBackgroundSpan;
import android.text.style.LineHeightSpan;
import android.text.style.MetricAffectingSpan;
import android.text.style.RelativeSizeSpan;
import android.text.style.URLSpan;
import android.text.TextPaint;
import java.util.regex.Matcher;
import java.util.regex.Pattern;

/** The part of Markdown agents use in answers: emphasis, code, lists, headings, tables and links. */
final class Markdown {
    private static final Pattern INLINE = Pattern.compile("`([^`\\n]+)`|\\*\\*([^*\\n]+)\\*\\*|\\[([^\\]\\n]+)\\]\\(([^)\\s]+)\\)|(https://[^\\s<>()]+[^\\s<>().,;:!?])");
    private static final Pattern ITEM = Pattern.compile("^(\\s*)([-*•]|\\d+[.)])\\s+(.*)$");

    private static final class Font extends MetricAffectingSpan {
        private final Typeface face;

        Font(Typeface face) {
            this.face = face;
        }

        @Override
        public void updateDrawState(TextPaint paint) {
            paint.setTypeface(face);
        }

        @Override
        public void updateMeasureState(TextPaint paint) {
            paint.setTypeface(face);
        }
    }

    /** Code stands on its own panel, over the full width. */
    private static final class Block implements LineBackgroundSpan, LeadingMarginSpan, LineHeightSpan {
        private final int color;
        private final float dp;
        private final Paint panel = new Paint(Paint.ANTI_ALIAS_FLAG);

        Block(int color, float dp) {
            this.color = color;
            this.dp = dp;
        }

        @Override
        public void drawBackground(Canvas canvas, Paint paint, int left, int right, int top, int baseline, int bottom, CharSequence text, int start, int end, int line) {
            boolean first = start <= ((Spanned) text).getSpanStart(this);
            boolean last = end >= ((Spanned) text).getSpanEnd(this);
            float round = 10 * dp;
            panel.setColor(color);
            canvas.save();
            canvas.clipRect(left, top, right, bottom);
            canvas.drawRoundRect(left, first ? top : top - round, right, last ? bottom : bottom + round, round, round, panel);
            canvas.restore();
        }

        @Override
        public int getLeadingMargin(boolean first) {
            return Math.round(12 * dp);
        }

        @Override
        public void drawLeadingMargin(Canvas c, Paint p, int x, int dir, int top, int baseline, int bottom, CharSequence text, int start, int end, boolean first, Layout layout) {}

        @Override
        public void chooseHeight(CharSequence text, int start, int end, int spanned, int height, Paint.FontMetricsInt fm) {
            int pad = Math.round(9 * dp);
            if (start <= ((Spanned) text).getSpanStart(this)) {
                fm.ascent -= pad;
                fm.top -= pad;
            }
            if (end >= ((Spanned) text).getSpanEnd(this)) {
                fm.descent += pad;
                fm.bottom += pad;
            }
        }
    }

    private static String[] cells(String line) {
        String text = line.trim();
        if (text.startsWith("|")) text = text.substring(1);
        if (text.endsWith("|")) text = text.substring(0, text.length() - 1);
        String[] out = text.split("(?<!\\\\)\\|", -1);
        for (int i = 0; i < out.length; i++) out[i] = out[i].trim();
        return out;
    }

    static CharSequence render(Context c, String source) {
        SpannableStringBuilder out = new SpannableStringBuilder();
        Typeface mono = c.getResources().getFont(R.font.mono);
        Typeface strong = c.getResources().getFont(R.font.inter_semibold);
        float dp = c.getResources().getDisplayMetrics().density;
        int block = -1;
        String[] heads = null;
        int rows = 0;
        for (String line : source.trim().split("\n", -1)) {
            String trimmed = line.trim();
            int start = out.length();
            if (trimmed.startsWith("```")) {
                if (block < 0) {
                    block = start;
                } else {
                    code(c, out, block, mono, dp);
                    block = -1;
                }
                continue;
            }
            if (block >= 0) {
                out.append(line).append('\n');
                continue;
            }
            // A table row becomes a name with its values below it, because columns do not fit.
            if (trimmed.startsWith("|") && trimmed.length() > 1) {
                if (trimmed.matches("[|:\\s-]+")) continue;
                String[] cells = cells(trimmed);
                if (heads == null) {
                    heads = cells;
                    rows = 0;
                    continue;
                }
                if (rows++ > 0) {
                    out.append('\n');
                    span(out, new RelativeSizeSpan(.4f), start);
                    start = out.length();
                }
                inline(c, out, cells[0], mono, strong);
                span(out, new Font(strong), start);
                out.append('\n');
                for (int i = 1; i < cells.length; i++) {
                    if (cells[i].isEmpty()) continue;
                    int from = out.length();
                    if (i < heads.length && !heads[i].isEmpty()) {
                        out.append(heads[i].replaceAll("[*`]", "")).append(": ");
                        span(out, new ForegroundColorSpan(c.getColor(R.color.muted)), from);
                    }
                    inline(c, out, cells[i], mono, strong);
                    out.append('\n');
                }
                continue;
            }
            heads = null;
            Matcher item = ITEM.matcher(line);
            if (trimmed.matches("#{1,6} .+")) {
                inline(c, out, trimmed.replaceFirst("#+ ", ""), mono, strong);
                span(out, new Font(strong), start);
            } else if (trimmed.matches("(-{3,}|\\*{3,}|_{3,})")) {
                continue;
            } else if (item.matches()) {
                boolean numbered = Character.isDigit(item.group(2).charAt(0));
                int level = Math.min(3, item.group(1).length() / 2);
                out.append(numbered ? item.group(2) : "•").append("\t");
                span(out, new ForegroundColorSpan(c.getColor(R.color.muted)), start);
                inline(c, out, item.group(3), mono, strong);
                int left = Math.round(level * 18 * dp);
                int hang = Math.round((numbered ? 24 : 16) * dp);
                span(out, new LeadingMarginSpan.Standard(left, left + hang), start);
                span(out, new android.text.style.TabStopSpan.Standard(left + hang), start);
            } else {
                inline(c, out, trimmed.startsWith("> ") ? trimmed.substring(2) : line, mono, strong);
            }
            out.append('\n');
        }
        if (block >= 0) code(c, out, block, mono, dp);
        while (out.length() > 0 && out.charAt(out.length() - 1) == '\n') out.delete(out.length() - 1, out.length());
        return out;
    }

    private static void code(Context c, SpannableStringBuilder out, int start, Typeface mono, float dp) {
        if (out.length() == start) return;
        span(out, new Font(mono), start);
        span(out, new RelativeSizeSpan(.84f), start);
        span(out, new Block(c.getColor(R.color.rail), dp), start);
    }

    private static void inline(Context c, SpannableStringBuilder out, String text, Typeface mono, Typeface strong) {
        Matcher m = INLINE.matcher(text);
        int from = 0;
        while (m.find()) {
            out.append(text, from, m.start());
            from = m.end();
            int start = out.length();
            if (m.group(1) != null) {
                out.append(m.group(1));
                span(out, new Font(mono), start);
                span(out, new RelativeSizeSpan(.9f), start);
                span(out, new ForegroundColorSpan(c.getColor(R.color.fg)), start);
            } else if (m.group(2) != null) {
                out.append(m.group(2).replace("`", ""));
                span(out, new Font(strong), start);
                span(out, new ForegroundColorSpan(c.getColor(R.color.fg)), start);
            } else {
                String url = m.group(5) != null ? m.group(5) : m.group(4);
                out.append(m.group(5) != null ? url.replaceFirst("https://(www\\.)?", "") : m.group(3).replace("`", ""));
                // Paths on the PC look like links too, but a phone cannot open them.
                if (url.startsWith("https://")) span(out, new URLSpan(url), start);
                else span(out, new Font(mono), start);
            }
        }
        out.append(text, from, text.length());
    }

    private static void span(SpannableStringBuilder out, Object span, int start) {
        if (out.length() > start) out.setSpan(span, start, out.length(), Spanned.SPAN_EXCLUSIVE_EXCLUSIVE);
    }
}
