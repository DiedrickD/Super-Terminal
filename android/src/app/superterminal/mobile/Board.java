package app.superterminal.mobile;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.util.ArrayList;
import java.util.Calendar;
import java.util.Collection;
import java.util.HashMap;
import java.util.LinkedHashMap;
import java.util.List;
import java.util.Map;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/** All work on the PC. The last known state is kept on the phone, so a glance works offline too. */
final class Board {
    /** Work that changed in a way worth telling. */
    interface News {
        void changed(Work before, Work now);
    }

    static final class Project {
        final String name;
        final List<Work> works = new ArrayList<>();

        Project(String name) {
            this.name = name;
        }

        int count(String... kinds) {
            return (int) works.stream().filter(w -> w.is(kinds)).count();
        }

        String folder() {
            for (Work w : works) if (!w.folder.isEmpty()) return w.folder;
            return "";
        }
    }

    private final File file;
    private final Map<String, Work> works = new HashMap<>();
    private final Map<String, String> held = new HashMap<>();
    JSONObject info = new JSONObject();
    long at;

    Board(File file) {
        this.file = file;
        try {
            JSONObject o = new JSONObject(new String(Files.readAllBytes(file.toPath()), StandardCharsets.UTF_8));
            JSONArray rows = o.getJSONArray("rows");
            for (int i = 0; i < rows.length(); i++) put(rows.getJSONObject(i));
            info = o.getJSONObject("info");
            at = o.getLong("at");
        } catch (IOException | JSONException e) {
            works.clear();
        }
    }

    private Work put(JSONObject row) {
        Work w = new Work(row, held.get(row.optString("key")));
        works.put(w.key, w);
        return w;
    }

    void apply(JSONObject m, News news) throws JSONException {
        boolean full = m.optBoolean("full");
        Map<String, Work> old = full ? new HashMap<>(works) : null;
        if (full) works.clear();
        JSONArray gone = m.getJSONArray("gone");
        for (int i = 0; i < gone.length(); i++) works.remove(gone.getString(i));
        JSONArray rows = m.getJSONArray("rows");
        for (int i = 0; i < rows.length(); i++) {
            JSONObject row = rows.getJSONObject(i);
            Work before = (full ? old : works).get(row.getString("key"));
            Work now = put(row);
            // On a first full board everything is unknown, which is not news.
            if (before != null || !full) news.changed(before, now);
        }
        if (m.has("info")) info = m.getJSONObject("info");
        at = System.currentTimeMillis();
    }

    /** Shows a status before the PC confirms it. Null goes back to what the PC says. */
    void hold(String key, String kind) {
        if (kind == null) held.remove(key);
        else held.put(key, kind);
        Work w = works.get(key);
        if (w != null) put(w.raw);
    }

    void clear() {
        works.clear();
        held.clear();
        info = new JSONObject();
        at = 0;
        file.delete();
    }

    /** A copy for writing in the background. */
    byte[] pack() {
        try {
            JSONArray rows = new JSONArray();
            for (Work w : works.values()) rows.put(w.raw);
            return new JSONObject().put("rows", rows).put("info", info).put("at", at).toString().getBytes(StandardCharsets.UTF_8);
        } catch (JSONException e) {
            return null;
        }
    }

    void write(byte[] data) {
        File next = new File(file.getPath() + ".new");
        try (FileOutputStream out = new FileOutputStream(next)) {
            out.write(data);
        } catch (IOException e) {
            return;
        }
        next.renameTo(file);
    }

    boolean isEmpty() {
        return works.isEmpty();
    }

    Work get(String key) {
        Work w = works.get(key);
        if (w != null || key == null || !key.startsWith("tab:")) return w;
        // A new task gets its own conversation as soon as the agent has saved it.
        String tab = key.substring(4);
        for (Work each : works.values()) if (each.tab.equals(tab)) return each;
        return null;
    }

    Collection<Work> all() {
        return works.values();
    }

    /** Newest first; blocked work that matters most comes before the rest. */
    List<Work> of(String... kinds) {
        List<Work> out = new ArrayList<>();
        for (Work w : works.values()) if (w.is(kinds)) out.add(w);
        sort(out);
        return out;
    }

    static void sort(List<Work> list) {
        list.sort((a, b) -> a.important() != b.important() && a.is("block") && b.is("block") ? (a.important() ? -1 : 1) : Long.compare(b.at, a.at));
    }

    int count(String... kinds) {
        return (int) works.values().stream().filter(w -> w.is(kinds)).count();
    }

    List<Work> finishedToday() {
        List<Work> out = of("recent", "done");
        long start = today();
        out.removeIf(w -> w.at < start);
        return out;
    }

    static long today() {
        Calendar c = Calendar.getInstance();
        c.set(Calendar.HOUR_OF_DAY, 0);
        c.set(Calendar.MINUTE, 0);
        c.set(Calendar.SECOND, 0);
        c.set(Calendar.MILLISECOND, 0);
        return c.getTimeInMillis();
    }

    /** Projects that need the user first, then the most recently used. Work without a project comes last. */
    List<Project> projects() {
        List<Work> sorted = new ArrayList<>(works.values());
        sorted.removeIf(w -> w.is("chat"));
        sorted.sort((a, b) -> Long.compare(b.at, a.at));
        Map<String, Project> found = new LinkedHashMap<>();
        for (Work w : sorted) found.computeIfAbsent(w.project, Project::new).works.add(w);
        List<Project> out = new ArrayList<>(found.values());
        out.sort((a, b) -> Boolean.compare(b.count("block", "need") > 0, a.count("block", "need") > 0));
        Project none = found.get("");
        if (none != null) {
            out.remove(none);
            out.add(none);
        }
        return out;
    }

    Project project(String name) {
        for (Project p : projects()) if (p.name.equals(name)) return p;
        return new Project(name);
    }

    List<Work> search(String query) {
        String[] words = query.toLowerCase().trim().split("\\s+");
        List<Work> out = new ArrayList<>();
        for (Work w : works.values()) {
            String text = String.join(" ", w.title, w.project, w.prompt, w.now, w.next, w.blocker, w.ask, w.agent(), w.folder).toLowerCase();
            boolean all = true;
            for (String word : words) all &= text.contains(word);
            if (all) out.add(w);
        }
        out.sort((a, b) -> Long.compare(b.at, a.at));
        return out;
    }

    // ---- Accounts and folders for a new task ----

    List<JSONObject> list(String name) {
        List<JSONObject> out = new ArrayList<>();
        JSONArray all = info.optJSONArray(name);
        for (int i = 0; all != null && i < all.length(); i++) out.add(all.optJSONObject(i));
        return out;
    }
}
