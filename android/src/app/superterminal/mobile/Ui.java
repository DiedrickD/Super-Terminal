package app.superterminal.mobile;

import android.content.Context;
import android.text.SpannableStringBuilder;
import android.text.format.DateFormat;
import android.text.style.ForegroundColorSpan;
import android.text.util.Linkify;
import android.view.View;
import android.view.inputmethod.InputMethodManager;
import android.widget.TextView;
import java.util.Calendar;
import java.util.Date;
import java.util.Locale;

/** Small helpers shared by the pages. */
final class Ui {
    private static final Locale ID = new Locale("id");

    static int dp(Context c, float value) {
        return Math.round(value * c.getResources().getDisplayMetrics().density);
    }

    /** Leaves unchanged text alone, so nothing is measured again for no reason. */
    static void text(TextView view, CharSequence text) {
        if (!view.getText().toString().contentEquals(text)) view.setText(text);
    }

    static void textOrGone(TextView view, CharSequence text) {
        view.setVisibility(text.length() == 0 ? View.GONE : View.VISIBLE);
        text(view, text);
    }

    static void show(View view, boolean on) {
        view.setVisibility(on ? View.VISIBLE : View.GONE);
    }

    /** Selectable text with links that open. Android only follows them with an auto link mask set. */
    static void rich(TextView view, String source) {
        if (source.equals(view.getTag())) return;
        view.setTag(source);
        view.setAutoLinkMask(0);
        view.setTextIsSelectable(true);
        view.setLinkTextColor(view.getContext().getColor(R.color.fg));
        view.setText(Markdown.render(view.getContext(), source), TextView.BufferType.SPANNABLE);
        view.setLinksClickable(true);
        view.setAutoLinkMask(Linkify.WEB_URLS);
    }

    static void keyboard(View view, boolean on) {
        InputMethodManager m = view.getContext().getSystemService(InputMethodManager.class);
        if (on) {
            view.requestFocus();
            view.post(() -> m.showSoftInput(view, 0));
        } else {
            m.hideSoftInputFromWindow(view.getWindowToken(), 0);
            view.clearFocus();
        }
    }

    // ---- Time ----

    static String clock(Context c, long at) {
        return DateFormat.getTimeFormat(c).format(new Date(at));
    }

    static String ago(long at) {
        long minutes = Math.max(0, System.currentTimeMillis() - at) / 60_000;
        if (at <= 0) return "";
        if (minutes < 1) return "baru saja";
        if (minutes < 60) return minutes + " mnt";
        if (at >= Board.today()) return minutes / 60 + " jam";
        if (at >= Board.today() - 86_400_000L) return "kemarin";
        return date(at);
    }

    private static String date(long at) {
        Calendar then = Calendar.getInstance();
        then.setTimeInMillis(at);
        boolean year = then.get(Calendar.YEAR) == Calendar.getInstance().get(Calendar.YEAR);
        return new java.text.SimpleDateFormat(year ? "d MMM" : "d MMM yyyy", ID).format(new Date(at));
    }

    static String day(long at) {
        return at >= Board.today() ? "Hari ini" : at >= Board.today() - 86_400_000L ? "Kemarin" : date(at);
    }

    /** A name that stands out, followed by quieter details. */
    static CharSequence named(Context c, String name, String rest) {
        SpannableStringBuilder out = new SpannableStringBuilder(name).append(rest);
        out.setSpan(new ForegroundColorSpan(c.getColor(R.color.fg)), 0, name.length(), 0);
        return out;
    }

    static String since(long at, long until) {
        long s = Math.max(0, (until > 0 ? until : System.currentTimeMillis()) - at) / 1000;
        return s >= 3600 ? String.format(Locale.ROOT, "%d:%02d:%02d", s / 3600, s / 60 % 60, s % 60) : String.format(Locale.ROOT, "%d:%02d", s / 60, s % 60);
    }
}
