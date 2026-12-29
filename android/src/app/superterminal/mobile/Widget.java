package app.superterminal.mobile;

import android.appwidget.AppWidgetManager;
import android.appwidget.AppWidgetProvider;
import android.content.ComponentName;
import android.content.Context;
import android.os.Bundle;
import android.view.View;
import android.widget.RemoteViews;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.List;
import java.util.Map;

/** The home screen shows what needs the user without opening the app. */
public final class Widget extends AppWidgetProvider {
    private static final int[] ROWS = {R.id.row1, R.id.row2, R.id.row3};
    private static final int[] MARKS = {R.id.mark1, R.id.mark2, R.id.mark3};
    private static final int[] TITLES = {R.id.title1, R.id.title2, R.id.title3};
    private static final int[] LINES = {R.id.line1, R.id.line2, R.id.line3};
    private static final Map<Integer, String> shown = new HashMap<>();
    private static String last = "";

    @Override
    public void onUpdate(Context c, AppWidgetManager m, int[] ids) {
        for (int id : ids) m.updateAppWidget(id, draw(c, Session.get(c), rows(c, m, id)));
    }

    @Override
    public void onAppWidgetOptionsChanged(Context c, AppWidgetManager m, int id, Bundle options) {
        m.updateAppWidget(id, draw(c, Session.get(c), rows(c, m, id)));
    }

    /** How many whole rows fit below the headline. */
    private static int rows(Context c, AppWidgetManager m, int id) {
        int height = m.getAppWidgetOptions(id).getInt(AppWidgetManager.OPTION_APPWIDGET_MAX_HEIGHT);
        if (height == 0) return 2;
        float text = c.getResources().getConfiguration().fontScale;
        return Math.max(0, Math.min(ROWS.length, (int) ((height - 38 - 40 * text) / (14 + 35 * text))));
    }

    /** Only offered while there is none yet. */
    static boolean canPin(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        return m != null && m.isRequestPinAppWidgetSupported() && m.getAppWidgetIds(new ComponentName(c, Widget.class)).length == 0;
    }

    static void pin(Context c) {
        AppWidgetManager.getInstance(c).requestPinAppWidget(new ComponentName(c, Widget.class), null, null);
    }

    static void update(Context c) {
        AppWidgetManager m = AppWidgetManager.getInstance(c);
        int[] ids = m == null ? new int[0] : m.getAppWidgetIds(new ComponentName(c, Widget.class));
        for (int id : ids) {
            String before = shown.get(id);
            RemoteViews next = draw(c, Session.get(c), rows(c, m, id));
            if (last.equals(before)) continue;
            shown.put(id, last);
            m.updateAppWidget(id, next);
        }
    }

    private static RemoteViews draw(Context c, Session s, int fit) {
        RemoteViews v = new RemoteViews(c.getPackageName(), R.layout.widget);
        List<Work> need = s.board.of("block", "need");
        List<Work> fresh = s.board.of("new");
        List<Work> run = s.board.of("run");
        List<Work> list = new ArrayList<>(need);
        list.addAll(fresh);
        list.addAll(run);
        String title = !s.paired() ? "Belum terhubung" : need.isEmpty() ? "Tidak ada yang menunggumu" : need.size() + " butuh kamu";
        List<String> parts = new ArrayList<>();
        if (!fresh.isEmpty()) parts.add(fresh.size() + " hasil baru");
        if (!run.isEmpty()) parts.add(run.size() + " berjalan");
        String more = !s.paired() ? "Buka aplikasi untuk menghubungkan PC" : String.join(" · ", parts);
        v.setTextViewText(R.id.headline, title);
        v.setTextViewText(R.id.more, more);
        v.setViewVisibility(R.id.more, more.isEmpty() ? View.GONE : View.VISIBLE);
        v.setOnClickPendingIntent(R.id.widget, Alerts.open(c, null));
        v.setOnClickPendingIntent(R.id.add, Alerts.add(c));
        v.setViewVisibility(R.id.add, s.paired() ? View.VISIBLE : View.GONE);
        StringBuilder all = new StringBuilder(title + more);
        // With the app lock on, the home screen keeps to numbers.
        int room = s.locks() ? 0 : Math.min(fit, list.size());
        boolean hidden = s.locks() && s.paired() && fit > 0 && !list.isEmpty();
        v.setViewVisibility(R.id.hidden, hidden ? View.VISIBLE : View.GONE);
        all.append(hidden);
        for (int i = 0; i < ROWS.length; i++) {
            v.setViewVisibility(ROWS[i], i < room ? View.VISIBLE : View.GONE);
            if (i >= room) continue;
            Work w = list.get(i);
            v.setImageViewResource(MARKS[i], w.is("block") ? R.drawable.w_block : w.is("need") ? R.drawable.w_need : w.is("new") ? R.drawable.w_new : R.drawable.w_run);
            v.setTextViewText(TITLES[i], w.title);
            v.setTextViewText(LINES[i], (w.project.isEmpty() ? "" : w.project + " · ") + (w.is("run") ? "Berjalan" : w.line()));
            v.setOnClickPendingIntent(ROWS[i], Alerts.open(c, w.key));
            all.append(w.key).append(w.kind).append(w.title).append(w.line());
        }
        last = all.toString();
        return v;
    }
}
