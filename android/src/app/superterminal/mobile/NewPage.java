package app.superterminal.mobile;

import android.content.SharedPreferences;
import android.text.Editable;
import android.text.TextWatcher;
import android.widget.Button;
import android.widget.EditText;
import android.widget.TextView;
import java.util.List;
import org.json.JSONObject;

/** Give an agent a new task from anywhere. */
final class NewPage extends Page {
    private final EditText text = find(R.id.text);
    private final Button start = find(R.id.start);
    private final SharedPreferences prefs;
    private String folder;
    private String account = "";
    private boolean busy;

    NewPage(MainActivity app, String folder) {
        super(app, R.layout.page_new, app.over());
        prefs = app.getSharedPreferences("draft", MainActivity.MODE_PRIVATE);
        this.folder = folder == null ? "" : folder;
        text.setText(prefs.getString("text", ""));
        text.setSelection(text.length());
        text.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                // A half written task is still there next time, even after a crash.
                prefs.edit().putString("text", s.toString()).apply();
                update();
            }
        });
        find(R.id.folder).setOnClickListener(v -> pickFolder());
        find(R.id.account).setOnClickListener(v -> pickAccount());
        start.setOnClickListener(v -> start());
    }

    @Override
    String address() {
        return "new:" + folder;
    }

    @Override
    void shown() {
        Ui.keyboard(text, true);
    }

    private JSONObject chosen(List<JSONObject> list, String field, String value) {
        for (JSONObject o : list) if (o.optString(field).equals(value)) return o;
        return null;
    }

    /** The PC's last account, unless its quota is used up. */
    private JSONObject account() {
        List<JSONObject> all = session.board.list("accounts");
        JSONObject own = chosen(all, "id", account);
        if (own != null) return own;
        JSONObject last = chosen(all, "id", session.board.info.optString("last"));
        if (last != null && !last.optBoolean("blocked")) return last;
        for (JSONObject o : all) if (!o.optBoolean("blocked")) return o;
        return last != null ? last : all.isEmpty() ? null : all.get(0);
    }

    private JSONObject folder() {
        List<JSONObject> all = session.board.list("folders");
        JSONObject own = chosen(all, "path", folder);
        return own != null ? own : chosen(all, "path", session.board.info.optString("folder"));
    }

    private static String title(JSONObject o) {
        return o.optString("project").isEmpty() ? o.optString("name") : o.optString("project");
    }

    /** Only said when the account cannot start anything. */
    private static String quota(JSONObject o) {
        return o.optBoolean("blocked") ? "Kuota habis" : "";
    }

    private static String provider(JSONObject o) {
        switch (o.optString("provider")) {
            case "claude": return "Claude Code";
            case "codex": return "Codex";
            default: return "Antigravity";
        }
    }

    private static String name(JSONObject o) {
        String name = o.optString("name");
        return name.equals(provider(o)) ? name : name + " · " + provider(o);
    }

    @Override
    void update() {
        JSONObject f = folder();
        JSONObject a = account();
        Ui.text(find(R.id.folderName), f == null ? "Pilih folder" : title(f));
        Ui.textOrGone(find(R.id.folderNote), f == null ? "" : f.optString("path"));
        Ui.text(find(R.id.accountName), a == null ? "Belum ada akun yang masuk di PC" : name(a));
        Ui.textOrGone(find(R.id.accountNote), a == null ? "" : quota(a));
        ((TextView) find(R.id.accountNote)).setTextColor(app.getColor(a != null && a.optBoolean("blocked") ? R.color.need : R.color.muted));
        boolean on = session.link == Session.Link.ON;
        start.setEnabled(!busy && on && f != null && a != null && text.getText().toString().trim().length() > 0);
        Ui.text(start, busy ? "Membuka agen di PC…" : on ? "Mulai" : "PC belum terhubung");
    }

    private void pickFolder() {
        Sheet sheet = new Sheet(app, "Dikerjakan di", "");
        JSONObject now = folder();
        for (JSONObject o : session.board.list("folders")) {
            sheet.pick(title(o), o.optString("path"), now != null && o.optString("path").equals(now.optString("path")), () -> {
                folder = o.optString("path");
                update();
            });
        }
        sheet.show();
    }

    private void pickAccount() {
        Sheet sheet = new Sheet(app, "Dikerjakan oleh", "");
        JSONObject now = account();
        for (JSONObject o : session.board.list("accounts")) {
            sheet.pick(name(o), quota(o), now != null && o.optString("id").equals(now.optString("id")), () -> {
                account = o.optString("id");
                update();
            });
        }
        sheet.show();
    }

    private void start() {
        busy = true;
        Ui.show(find(R.id.note), false);
        Ui.keyboard(text, false);
        update();
        session.ask("start", Session.data("account", account().optString("id"), "folder", folder().optString("path"), "text", text.getText().toString()), a -> {
            busy = false;
            if (a.error != null) {
                TextView note = find(R.id.note);
                note.setTextColor(app.getColor(R.color.bad));
                Ui.textOrGone(note, a.error);
                update();
                return;
            }
            text.setText("");
            app.replace(this, ((JSONObject) a.value).optString("key"));
        });
    }
}
