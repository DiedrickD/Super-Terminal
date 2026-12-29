package app.superterminal.mobile;

import java.util.ArrayList;
import java.util.List;
import org.json.JSONArray;
import org.json.JSONObject;

/** One conversation with an agent, as the PC describes it. */
final class Work {
    static final class Choice {
        final String key;
        final String text;

        Choice(String key, String text) {
            this.key = key;
            this.text = text;
        }
    }

    final JSONObject raw;
    final String key;
    final String kind;
    final String label;
    final String title;
    final String project;
    final String provider;
    final String account;
    final String folder;
    final String now;
    final String next;
    final String ask;
    final String blocker;
    final String impact;
    final String level;
    final String prompt;
    final String via;
    final String tab;
    final long at;
    final long run;
    final List<Choice> choices = new ArrayList<>();

    /** `held` is a status the user just chose and the PC has not confirmed yet. */
    Work(JSONObject o, String held) {
        raw = o;
        key = o.optString("key");
        kind = held != null ? held : o.optString("kind", "open");
        label = o.optString("label");
        title = o.optString("title");
        project = o.optString("project");
        provider = o.optString("provider");
        account = o.optString("account");
        folder = o.optString("folder");
        now = o.optString("now");
        next = o.optString("next");
        ask = o.optString("ask");
        blocker = o.optString("blocker");
        impact = o.optString("impact");
        level = o.optString("level");
        prompt = o.optString("prompt");
        via = o.optString("via");
        tab = o.optString("tab");
        at = o.optLong("at");
        run = o.optLong("run");
        JSONArray list = o.optJSONArray("choices");
        for (int i = 0; list != null && i < list.length(); i++) {
            JSONObject c = list.optJSONObject(i);
            if (c != null) choices.add(new Choice(c.optString("n"), c.optString("text")));
        }
    }

    boolean is(String... kinds) {
        for (String k : kinds) if (k.equals(kind)) return true;
        return false;
    }

    boolean needsYou() {
        return is("need", "block");
    }

    boolean important() {
        return "tinggi".equals(level);
    }

    /** Another window on the PC runs it, so only its owner can type there. */
    boolean elsewhere() {
        return is("run") && tab.isEmpty();
    }

    /** Done and later need a conversation that the agent has saved. */
    boolean sortable() {
        return saved() && !is("run");
    }

    boolean saved() {
        return !key.startsWith("tab:");
    }

    String agent() {
        switch (provider) {
            case "claude": return "Claude Code";
            case "codex": return "Codex";
            case "antigravity": return "Antigravity";
            default: return "Agen";
        }
    }

    /** What the user has to know first: what stops the work, the answer, or the next step. */
    String line() {
        switch (kind) {
            case "block": return first(blocker, label);
            case "need": return first(ask, label);
            case "new": return first(now, label);
            case "run": return first(prompt, label);
            case "done":
            case "recent": return first(now, prompt, label);
            default: return next.isEmpty() ? first(now, prompt, label) : "Berikutnya: " + first(next);
        }
    }

    /** Whose words `line` shows, or nothing when it is a note about the work. */
    String speaker() {
        boolean mine = !prompt.isEmpty();
        boolean theirs = !now.isEmpty();
        switch (kind) {
            case "run": return mine ? "Kamu" : "";
            case "new": return theirs ? agent() : "";
            case "block":
            case "need": return "";
            default: return !next.isEmpty() && !is("done", "recent") ? "" : theirs ? agent() : mine ? "Kamu" : "";
        }
    }

    static String first(String... texts) {
        for (String t : texts) if (t != null && !t.isEmpty()) return t.replace('\n', ' ');
        return "";
    }

    static String status(String kind) {
        switch (kind) {
            case "block": return "Terblokir";
            case "need": return "Butuh kamu";
            case "new": return "Hasil baru";
            case "run": return "Berjalan";
            case "later": return "Lanjut nanti";
            case "stop": return "Dihentikan";
            case "recent":
            case "done": return "Selesai";
            case "chat": return "Obrolan";
            default: return "Belum selesai";
        }
    }
}
