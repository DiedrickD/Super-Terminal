package app.superterminal.mobile;

import android.text.SpannableStringBuilder;
import android.text.style.ForegroundColorSpan;
import android.view.HapticFeedbackConstants;
import android.view.LayoutInflater;
import android.view.View;
import android.view.ViewGroup;
import android.widget.Button;
import android.widget.LinearLayout;
import android.widget.TextView;
import java.util.List;

/** The pieces the pages are made of. */
final class Rows {
    /** Where a card is shown decides what is already clear without saying it. */
    static final int HOME = 0;
    static final int PROJECT = 1;
    static final int CHAT = 2;
    private static final String[][] COUNTS = {{"block", "terblokir"}, {"need", "butuh kamu"}, {"run", "berjalan"}, {"new", "hasil baru"}, {"later", "lanjut nanti"}, {"open", "belum selesai"}};

    static Flow.Item section(String title, int count) {
        return new Flow.Item(title, R.layout.item_section, v -> Ui.text((TextView) v, count > 0 ? title + "  " + count : title));
    }

    static Flow.Item link(String key, String label, Runnable action) {
        return new Flow.Item(key, R.layout.item_link, v -> {
            Ui.text((TextView) v, label);
            v.setOnClickListener(x -> action.run());
        });
    }

    /** `place` adds the project, which is clear already on a project's own page. */
    static Flow.Item row(MainActivity app, Work w, boolean place) {
        return new Flow.Item(w.key, R.layout.item_row, v -> {
            Mark mark = v.findViewById(R.id.mark);
            mark.set(w.kind);
            mark.still(app.session.frozen() > 0);
            Ui.text(v.findViewById(R.id.title), w.title);
            Clock time = v.findViewById(R.id.time);
            if (w.is("run")) time.since(w.run, app.session.frozen());
            else time.ago(w.at);
            String line = w.line();
            ((TextView) v.findViewById(R.id.line)).setMaxLines(w.is("run", "done", "recent") ? 1 : 2);
            SpannableStringBuilder text = new SpannableStringBuilder(place ? w.project : "");
            if (text.length() > 0 && !line.isEmpty()) text.append(" · ");
            if (!w.speaker().isEmpty()) {
                int from = text.length();
                text.append(w.speaker()).append(": ");
                text.setSpan(new ForegroundColorSpan(app.getColor(R.color.sub)), from, text.length(), 0);
            }
            Ui.textOrGone(v.findViewById(R.id.line), text.append(line));
            View front = v.findViewById(R.id.front);
            front.setContentDescription(Work.status(w.kind) + ". " + w.title + ". " + w.project + ". " + (w.speaker().isEmpty() ? "" : w.speaker() + ": ") + line);
            front.setOnClickListener(x -> app.open(w.key, false));
            front.setOnLongClickListener(x -> {
                app.menu(w);
                return true;
            });
            boolean finished = w.is("done", "recent");
            ((SwipeRow) v).set(w.sortable() && !finished ? () -> app.finish(w, true) : null, w.sortable() && !w.is("later") ? () -> app.later(w, true) : null);
        });
    }

    /** Work that waits for the user, with everything needed to decide right here. */
    static Flow.Item card(MainActivity app, Work w, int place) {
        return new Flow.Item(w.key, R.layout.item_card, v -> {
            ((Mark) v.findViewById(R.id.mark)).set(w.kind);
            String about = w.is("block") && w.important() ? "Terblokir, penting" : Work.status(w.kind);
            SpannableStringBuilder text = new SpannableStringBuilder(about);
            text.setSpan(new ForegroundColorSpan(app.getColor(w.is("block") ? R.color.bad : R.color.need)), 0, about.length(), 0);
            if (place != CHAT) text.append(" · ").append(place == PROJECT || w.project.isEmpty() ? w.agent() : w.project);
            Ui.text(v.findViewById(R.id.about), text);
            ((Clock) v.findViewById(R.id.time)).ago(w.at);
            Ui.textOrGone(v.findViewById(R.id.title), place == CHAT ? "" : w.title);
            Ui.textOrGone(v.findViewById(R.id.line), w.is("block") ? w.blocker.isEmpty() ? w.label : w.blocker : w.ask.isEmpty() ? w.label : w.ask);
            Ui.textOrGone(v.findViewById(R.id.impact), w.is("block") && !w.impact.isEmpty() ? "Yang tertunda: " + w.impact : "");
            View front = v.findViewById(R.id.front);
            if (place != CHAT) {
                front.setOnClickListener(x -> app.open(w.key, false));
                front.setOnLongClickListener(x -> {
                    app.menu(w);
                    return true;
                });
            }
            choices(app, w, v.findViewById(R.id.choices));
            Button go = v.findViewById(R.id.go);
            Button reply = v.findViewById(R.id.reply);
            boolean block = w.is("block") && w.saved();
            Ui.show(go, block);
            // In the conversation the message field below is the way to answer.
            Ui.show(reply, place != CHAT);
            Ui.show(v.findViewById(R.id.actions), w.choices.isEmpty() && (block || place != CHAT));
            ((LinearLayout.LayoutParams) go.getLayoutParams()).setMarginEnd(place == CHAT ? 0 : Ui.dp(app, 8));
            Ui.text(go, "Sudah beres, lanjutkan");
            go.setOnClickListener(x -> app.unblock(w, go));
            LinearLayout.LayoutParams p = (LinearLayout.LayoutParams) reply.getLayoutParams();
            p.width = block ? ViewGroup.LayoutParams.WRAP_CONTENT : 0;
            p.weight = block ? 0 : 1;
            reply.setBackgroundResource(block ? R.drawable.choice : R.drawable.primary);
            reply.setTextColor(app.getColorStateList(block ? R.color.plain_text : R.color.primary_text));
            reply.setOnClickListener(x -> app.open(w.key, true));
        });
    }

    /** The agent's own answers as buttons. */
    static void choices(MainActivity app, Work w, LinearLayout box) {
        Ui.show(box, !w.choices.isEmpty());
        StringBuilder now = new StringBuilder(w.key);
        for (Work.Choice c : w.choices) now.append('\n').append(c.key).append(c.text);
        if (now.toString().equals(box.getTag())) return;
        box.setTag(now.toString());
        box.removeAllViews();
        for (Work.Choice c : w.choices) {
            Button b = (Button) LayoutInflater.from(app).inflate(R.layout.item_choice, box, false);
            b.setText(c.text);
            b.setOnClickListener(x -> {
                b.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
                enable(box, false);
                app.session.ask("key", Session.data("key", w.key, "name", c.key, "text", c.text), a -> {
                    if (a.error != null) app.snack(a.error, null, null);
                    // The question normally disappears; if it does not, it can be answered again.
                    box.postDelayed(() -> enable(box, true), a.error != null ? 0 : 3000);
                });
            });
            box.addView(b);
        }
    }

    private static void enable(ViewGroup box, boolean on) {
        for (int i = 0; i < box.getChildCount(); i++) box.getChildAt(i).setEnabled(on);
        box.setAlpha(on ? 1 : .5f);
    }

    static Flow.Item project(MainActivity app, Board.Project p) {
        return new Flow.Item(p.name, R.layout.item_project, v -> {
            Ui.text(v.findViewById(R.id.title), p.name.isEmpty() ? "Tanpa proyek" : p.name);
            ((Clock) v.findViewById(R.id.time)).ago(p.works.get(0).at);
            Ui.textOrGone(v.findViewById(R.id.line), headline(p));
            counts(app, p.works, v.findViewById(R.id.counts));
            v.setOnClickListener(x -> app.push(new ProjectPage(app, p.name)));
        });
    }

    /** The one sentence that says where a project stands. */
    static String headline(Board.Project p) {
        for (String kind : new String[] {"block", "need", "later", "open"}) {
            for (Work w : p.works) if (w.is(kind) && (!w.is("open") || !w.next.isEmpty())) return w.line();
        }
        for (Work w : p.works) if (!w.line().isEmpty()) return w.line();
        return "";
    }

    static void counts(MainActivity app, List<Work> works, LinearLayout box) {
        StringBuilder now = new StringBuilder();
        int[] n = new int[COUNTS.length];
        for (int i = 0; i < n.length; i++) {
            for (Work w : works) if (w.is(COUNTS[i][0]) || i == n.length - 1 && w.is("stop")) n[i]++;
            now.append(n[i]).append(',');
        }
        if (now.toString().equals(box.getTag())) return;
        box.setTag(now.toString());
        box.removeAllViews();
        StringBuilder spoken = new StringBuilder();
        for (int i = 0; i < n.length; i++) {
            if (n[i] == 0) continue;
            spoken.append(n[i]).append(' ').append(COUNTS[i][1]).append(", ");
            Mark mark = new Mark(app, null);
            mark.set(COUNTS[i][0]);
            mark.still(true);
            LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(Ui.dp(app, 13), Ui.dp(app, 13));
            p.setMarginEnd(Ui.dp(app, 6));
            box.addView(mark, p);
            TextView text = new TextView(app, null, 0, R.style.Time);
            text.setText(String.valueOf(n[i]));
            text.setTextColor(app.getColor(R.color.sub));
            LinearLayout.LayoutParams q = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT);
            q.setMarginEnd(Ui.dp(app, 16));
            box.addView(text, q);
        }
        box.setContentDescription(spoken);
        if (box.getChildCount() == 0) {
            TextView text = new TextView(app, null, 0, R.style.Time);
            text.setText("Semua selesai");
            box.addView(text);
        }
    }
}
