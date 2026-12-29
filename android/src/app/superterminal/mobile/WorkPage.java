package app.superterminal.mobile;

import android.text.Editable;
import android.text.TextWatcher;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.ImageButton;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.HashMap;
import java.util.HashSet;
import java.util.List;
import java.util.Map;
import java.util.Set;
import org.json.JSONArray;
import org.json.JSONObject;

/** One conversation, read like a chat. The raw terminal is one tap away. */
final class WorkPage extends Page {
    private static final int TURNS = 12;
    private static final int MOST = 60;
    /** A long prompt is folded, so the answer to it stays in sight. */
    private static final int FOLD = 220;

    private final FollowScroll chat = find(R.id.chat);
    private final Flow turns = find(R.id.turns);
    private final TerminalView terminal = find(R.id.terminal);
    private final EditText text = find(R.id.text);
    private final View send = find(R.id.send);
    private final ImageButton swap = find(R.id.swap);
    private final Runnable reload = this::load;

    private String key;
    private Work work;
    private JSONArray history;
    private JSONArray drawn;
    private int count = TURNS;
    private String loaded = "";
    private boolean loading;
    private String failed = "";
    private boolean raw;
    private boolean busy;
    private String pending;
    private long pendingAt;
    private long seen;
    /** Messages sent from here keep their bubble when the PC reports them back. */
    private final Map<Long, String> own = new HashMap<>();
    private final Set<String> unfolded = new HashSet<>();
    /** The answer that was last shown from its start. */
    private String begun = "";

    WorkPage(MainActivity app, String key, boolean reply) {
        super(app, R.layout.page_work, app.over());
        this.key = key;
        history = session.histories.get(key);
        turns.still();
        text.setTag(reply);
        text.setText(session.drafts.getOrDefault(key, ""));
        text.setSelection(text.length());
        text.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                session.drafts.put(WorkPage.this.key, s.toString());
                composer();
            }
        });
        send.setOnClickListener(v -> send());
        swap.setOnClickListener(v -> raw(!raw));
        find(R.id.menu).setOnClickListener(v -> {
            if (work != null) app.menu(work);
        });
        View latest = find(R.id.latest);
        latest.setOnClickListener(v -> (raw ? terminal : chat).latest());
        chat.onFollow(on -> latest());
        terminal.onFollow(on -> latest());
        terminal.setSize(session.textSize());
        terminal.onSize(session::setTextSize);
        ViewGroup keys = find(R.id.keys);
        for (int i = 0; i < keys.getChildCount(); i++) keys.getChildAt(i).setOnClickListener(this::press);
    }

    boolean is(String other) {
        return key.equals(other) || work != null && work.key.equals(other);
    }

    void reply() {
        Ui.keyboard(text, true);
    }

    @Override
    void shown() {
        if (Boolean.TRUE.equals(text.getTag())) reply();
        text.setTag(null);
        if (raw && work != null) session.view(work.key);
    }

    @Override
    void hidden() {
        if (!session.viewing.isEmpty()) session.view("");
        root.removeCallbacks(reload);
    }

    boolean leaveTerminal() {
        if (!raw) return false;
        raw(false);
        return true;
    }

    // ---- Drawing ----

    @Override
    String address() {
        return "work:" + key;
    }

    @Override
    void update() {
        Work now = session.board.get(key);
        if (now != null) {
            work = now;
            if (!key.equals(now.key)) {
                // A new task got its own conversation, so its history starts now.
                key = now.key;
                loaded = "";
            }
        }
        if (work == null) {
            Ui.text(find(R.id.title), session.board.isEmpty() ? "" : "Percakapan tidak ditemukan");
            Ui.text(find(R.id.status), session.board.isEmpty() ? "Menunggu PC…" : "Mungkin sudah dihapus di PC");
            composer();
            return;
        }
        Alerts.clear(app, work.key);
        if (now != null && work.is("new") && seen != work.at && session.link == Session.Link.ON) {
            seen = work.at;
            session.ask("seen", Session.data("key", work.key), a -> {});
        }
        Ui.text(find(R.id.title), work.title);
        ((Mark) find(R.id.mark)).set(work.kind);
        ((Mark) find(R.id.mark)).still(session.frozen() > 0);
        Ui.text(find(R.id.status), Work.status(work.kind) + " · " + (work.project.isEmpty() ? work.agent() : work.project));
        if (raw && (now == null || work.tab.isEmpty())) raw(false);
        Ui.show(swap, !work.tab.isEmpty());
        if (raw) terminal.show(session.live);
        terminal.setSize(session.textSize());
        // Every change of the row can mean a new answer.
        String state = work.kind + work.at + work.run + work.now;
        if (work.saved() && session.link == Session.Link.ON && !state.equals(loaded)) {
            loaded = state;
            root.removeCallbacks(reload);
            root.postDelayed(reload, history == null ? 0 : 500);
        }
        draw();
        composer();
    }

    private void load() {
        if (loading) {
            loaded = "";
            return;
        }
        loading = true;
        String of = key;
        session.ask("history", Session.data("key", of, "count", count), a -> {
            loading = false;
            failed = a.error == null ? "" : a.error;
            if (a.value instanceof JSONArray && of.equals(key)) {
                history = (JSONArray) a.value;
                session.histories.put(key, history);
            }
            if (app.showing(this)) update();
        });
    }

    private void draw() {
        List<Flow.Item> items = new ArrayList<>();
        int size = history == null ? 0 : history.length();
        if (size >= count && count < MOST) {
            items.add(Rows.link("older", loading ? "Memuat…" : "Tampilkan yang lebih lama", () -> {
                count = Math.min(MOST, count * 2);
                session.ask("history", Session.data("key", key, "count", count), a -> {
                    if (!(a.value instanceof JSONArray)) {
                        app.snack(a.error, null, null);
                        return;
                    }
                    history = (JSONArray) a.value;
                    session.histories.put(key, history);
                    chat.keep(this::draw);
                });
            }));
        }
        String day = "";
        String last = "";
        Set<String> used = new HashSet<>();
        for (int i = 0; i < size; i++) {
            JSONObject t = history.optJSONObject(i);
            long at = t.optLong("at");
            String prompt = t.optString("prompt").trim();
            if (pending != null && !own.containsKey(at) && at >= pendingAt - 120_000 && prompt.startsWith(pending.substring(0, Math.min(200, pending.length())))) {
                own.put(at, "sent" + pendingAt);
                pending = null;
            }
            String plain = own.getOrDefault(at, "at" + at);
            String id = used.add(plain) ? plain : plain + ":" + i;
            String today = Ui.day(at);
            if (!today.equals(day)) items.add(new Flow.Item(id, R.layout.item_day, v -> Ui.text((TextView) v, today)));
            day = today;
            if (!prompt.isEmpty()) items.add(prompt(id, prompt, Ui.clock(app, at)));
            String result = t.optString("result").trim();
            boolean finished = t.optBoolean("finished");
            if (!result.isEmpty()) items.add(answer(id, result, finished, t.optLong("done")));
            last = finished && !result.isEmpty() && !prompt.isEmpty() ? id : "";
        }
        if (size == 0) {
            // Until the PC answers, the row itself already tells the essentials.
            if (!work.prompt.isEmpty() && pending == null) items.add(prompt("row", work.prompt, ""));
            if (!work.now.isEmpty() && !work.is("run")) items.add(answer("row", work.now, true, 0));
        }
        if (pending != null) items.add(prompt("sent" + pendingAt, pending, busy ? "Mengirim…" : "Terkirim"));
        if (!failed.isEmpty()) items.add(new Flow.Item("failed", R.layout.item_day, v -> Ui.text((TextView) v, failed)));
        tail(items);
        // The first history replaces the summary at once; only what comes later appears softly.
        turns.show(items, drawn != null);
        drawn = history;
        if (last.isEmpty() || pending != null || work.is("run") || work.needsYou() || last.equals(begun)) return;
        begun = last;
        if (chat.follows()) chat.begin(turns.row(R.layout.item_prompt, last));
    }

    private Flow.Item answer(String id, String body, boolean finished, long at) {
        return new Flow.Item(id, R.layout.item_result, v -> {
            Ui.show(v.findViewById(R.id.check), finished);
            Ui.text(v.findViewById(R.id.who), Ui.named(app, work.agent(), finished ? " · Jawaban akhir" : " · Belum selesai"));
            Ui.text(v.findViewById(R.id.time), at > 0 ? Ui.clock(app, at) : "");
            Ui.rich(v.findViewById(R.id.body), body);
        });
    }

    private static String fold(String body) {
        int end = Math.min(FOLD, body.length());
        for (int i = 0, lines = 0; i < end; i++) if (body.charAt(i) == '\n' && ++lines == 5) end = i;
        // Folding away only a few words would cost more room than it saves.
        if (body.length() - end < 60 && body.indexOf('\n', end) < 0) return body;
        int space = body.lastIndexOf(' ', end);
        return body.substring(0, space > end - 30 ? space : end).stripTrailing() + "…";
    }

    private Flow.Item prompt(String id, String body, String foot) {
        return new Flow.Item(id, R.layout.item_prompt, v -> {
            String brief = fold(body);
            boolean open = unfolded.contains(id);
            Ui.text(v.findViewById(R.id.who), Ui.named(app, "Kamu", foot.isEmpty() ? "" : " · " + foot));
            TextView view = v.findViewById(R.id.body);
            Ui.text(view, open ? body : brief);
            if (!view.isTextSelectable()) view.setTextIsSelectable(true);
            TextView more = v.findViewById(R.id.more);
            Ui.textOrGone(more, brief.equals(body) ? "" : open ? "Ringkas" : "Tampilkan semua");
            more.setOnClickListener(x -> {
                if (!unfolded.remove(id)) unfolded.add(id);
                chat.setFollow(false);
                draw();
            });
        });
    }

    /** What happens now, right after the last message. */
    private void tail(List<Flow.Item> items) {
        Work w = work;
        if (w.is("run")) {
            items.add(new Flow.Item("working", R.layout.item_working, v -> {
                long frozen = session.frozen();
                Mark mark = v.findViewById(R.id.mark);
                mark.set("run");
                mark.still(frozen > 0);
                Ui.text(v.findViewById(R.id.line), frozen > 0 ? "Terakhir terlihat bekerja" : w.elsewhere() ? "Berjalan di jendela lain di PC" : "Sedang bekerja");
                ((Clock) v.findViewById(R.id.time)).since(w.run, frozen);
                View stop = v.findViewById(R.id.stop);
                Ui.show(stop, frozen == 0 && !w.elsewhere());
                stop.setOnClickListener(x -> stop());
            }));
        } else if (w.is("block") || w.needsYou() && !w.choices.isEmpty()) {
            items.add(Rows.card(app, w, Rows.CHAT));
        } else if (w.is("need")) {
            JSONObject last = history == null || history.length() == 0 ? null : history.optJSONObject(history.length() - 1);
            // The question is usually the end of the answer above.
            boolean said = w.ask.isEmpty() ? w.label.isEmpty() : last != null && last.optString("result").contains(w.ask);
            items.add(new Flow.Item("waiting", R.layout.item_working, v -> {
                ((Mark) v.findViewById(R.id.mark)).set("need");
                Ui.text(v.findViewById(R.id.line), said ? "Menunggu jawabanmu" : Work.first(w.ask, w.label));
                ((Clock) v.findViewById(R.id.time)).ago(0);
                Ui.show(v.findViewById(R.id.stop), false);
            }));
        } else if (!w.next.isEmpty() && !w.is("done", "chat")) {
            items.add(new Flow.Item("next", R.layout.item_next, v -> {
                Ui.text(v.findViewById(R.id.line), w.next);
                v.findViewById(R.id.go).setOnClickListener(x -> {
                    text.setText("Lanjutkan ke langkah berikutnya: " + w.next);
                    text.setSelection(text.length());
                    reply();
                });
            }));
        }
    }

    private void latest() {
        View latest = find(R.id.latest);
        boolean on = !(raw ? terminal : chat).follows();
        if (on == (latest.getVisibility() == View.VISIBLE)) return;
        latest.animate().cancel();
        if (on) {
            latest.setAlpha(0);
            latest.setVisibility(View.VISIBLE);
            latest.animate().alpha(1).setDuration(140).withEndAction(null).start();
        } else {
            latest.animate().alpha(0).setDuration(140).withEndAction(() -> latest.setVisibility(View.GONE)).start();
        }
    }

    // ---- The terminal ----

    private void raw(boolean on) {
        raw = on;
        Ui.show(terminal, on);
        Ui.show(chat, !on);
        Ui.show(find(R.id.keys), on);
        swap.setImageResource(on ? R.drawable.ic_chat : R.drawable.ic_terminal);
        swap.setContentDescription(on ? "Lihat percakapan" : "Lihat layar terminal");
        terminal.show(null);
        session.view(on ? work.key : "");
        latest();
        composer();
    }

    private void press(View v) {
        if (work == null) return;
        v.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        session.ask("key", Session.data("key", work.key, "name", v.getTag()), a -> {
            if (a.error != null) app.snack(a.error, null, null);
        });
    }

    private void stop() {
        session.ask("key", Session.data("key", work.key, "name", "escape"), a -> app.snack(a.error != null ? a.error : "Permintaan berhenti dikirim ke " + work.agent() + ".", null, null));
    }

    // ---- Writing ----

    private void composer() {
        boolean on = session.link == Session.Link.ON;
        boolean mine = work != null && !work.elsewhere() && work.choices.isEmpty();
        text.setEnabled(on && mine || text.length() > 0);
        Ui.text(find(R.id.note), via());
        Ui.show(find(R.id.note), !via().isEmpty());
        text.setHint(!on ? "Menunggu PC terhubung" : work == null ? "" : work.elsewhere() ? "Aktif di jendela lain di PC" : !work.choices.isEmpty() ? "Pilih salah satu jawaban" : "Tulis ke " + work.agent());
        send.setEnabled(on && mine && !busy && text.getText().toString().trim().length() > 0);
    }

    /** Another account answers when the original one is signed out on the PC. */
    private String via() {
        return work == null || work.via.isEmpty() || !work.tab.isEmpty() || text.length() == 0 ? "" : "Dilanjutkan dengan akun " + work.via + ", karena akun aslinya sudah keluar.";
    }

    private void send() {
        String message = text.getText().toString().trim();
        busy = true;
        pending = message;
        pendingAt = System.currentTimeMillis();
        text.setText("");
        send.performHapticFeedback(HapticFeedbackConstants.VIRTUAL_KEY);
        chat.setFollow(true);
        terminal.setFollow(true);
        draw();
        session.ask("reply", Session.data("key", work.key, "text", message), a -> {
            busy = false;
            if (a.error != null) {
                pending = null;
                // Nothing typed in the meantime may be lost.
                text.setText(text.length() == 0 ? message : message + "\n" + text.getText());
                text.setSelection(text.length());
                app.snack(a.error, null, null);
            }
            update();
        });
    }
}
