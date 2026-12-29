package app.superterminal.mobile;

import android.content.Context;
import android.content.Intent;
import android.content.SharedPreferences;
import android.net.ConnectivityManager;
import android.net.Network;
import android.os.Build;
import android.os.Handler;
import android.os.Looper;
import android.os.SystemClock;
import java.io.ByteArrayOutputStream;
import java.io.DataInputStream;
import java.io.File;
import java.io.IOException;
import java.io.InputStream;
import java.net.HttpURLConnection;
import java.net.URL;
import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.util.HashMap;
import java.util.HashSet;
import java.util.Map;
import java.util.Set;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import java.util.concurrent.atomic.AtomicLong;
import java.util.function.Consumer;
import java.util.zip.DataFormatException;
import java.util.zip.Inflater;
import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

/**
 * The connection to one PC. A single stream brings every change; requests go out separately.
 * Fields without a lock belong to the main thread.
 */
final class Session {
    enum Link { CONNECTING, ON, LOST }

    /** The answer to a request: a value or a sentence for the user. */
    static final class Answer {
        final Object value;
        final String error;

        Answer(Object value, String error) {
            this.value = value;
            this.error = error;
        }
    }

    private static final class Refused extends IOException {
        final int code;

        Refused(int code) {
            super(String.valueOf(code));
            this.code = code;
        }
    }

    private static Session instance;

    static synchronized Session get(Context context) {
        if (instance == null) instance = new Session(context.getApplicationContext());
        return instance;
    }

    private final Context app;
    private final SharedPreferences prefs;
    private final Handler main = new Handler(Looper.getMainLooper());
    private final ExecutorService requests = Executors.newFixedThreadPool(3);
    private final ExecutorService disk = Executors.newSingleThreadExecutor();
    private final Object gate = new Object();
    private final AtomicLong number = new AtomicLong();
    private final Set<Runnable> listeners = new HashSet<>();

    private volatile String origin;
    private volatile String device;
    private volatile byte[] key;
    private volatile String sid;
    private volatile int turn;
    private volatile boolean visible;
    private volatile boolean watching;
    private volatile HttpURLConnection stream;
    private volatile long heard;

    final Board board;
    Link link = Link.CONNECTING;
    String pc;
    String ended;
    /** The conversation on screen, and the last picture of its terminal. */
    String viewing = "";
    String live;
    /** Conversations read since the app started, so opening one again shows it at once. */
    final Map<String, JSONArray> histories = new HashMap<>();
    /** Replies that were typed but not sent yet. */
    final Map<String, String> drafts = new HashMap<>();

    private Session(Context app) {
        this.app = app;
        prefs = app.getSharedPreferences("pc", Context.MODE_PRIVATE);
        origin = prefs.getString("origin", null);
        device = prefs.getString("device", null);
        pc = prefs.getString("pc", "PC");
        String saved = prefs.getString("key", null);
        key = saved == null ? null : Seal.bytes(saved);
        board = new Board(new File(app.getFilesDir(), "board.json"));
        app.getSystemService(ConnectivityManager.class).registerDefaultNetworkCallback(new ConnectivityManager.NetworkCallback() {
            private Network last;

            @Override
            public void onAvailable(Network network) {
                // From Wi-Fi to mobile data the old connection is dead, although nothing says so.
                if (last != null && !last.equals(network)) drop();
                last = network;
                hurry();
            }
        });
    }

    boolean paired() {
        return key != null;
    }

    // ---- Preferences ----

    boolean notifies() {
        return prefs.getBoolean("notify", true);
    }

    void setNotify(boolean on) {
        prefs.edit().putBoolean("notify", on).apply();
        service();
        changed();
    }

    boolean locks() {
        return prefs.getBoolean("lock", false);
    }

    void setLock(boolean on) {
        prefs.edit().putBoolean("lock", on).apply();
        Widget.update(app);
        changed();
    }

    int textSize() {
        return prefs.getInt("size", 12);
    }

    void setTextSize(int size) {
        prefs.edit().putInt("size", size).apply();
        changed();
    }

    // ---- Who is looking ----

    void listen(Runnable listener) {
        listeners.add(listener);
    }

    void forget(Runnable listener) {
        listeners.remove(listener);
    }

    void changed() {
        for (Runnable each : listeners.toArray(new Runnable[0])) each.run();
    }

    void show(boolean on) {
        visible = on;
        if (on) {
            // A beat comes every minute. Silence for longer means the connection died unnoticed.
            if (link == Link.ON && SystemClock.elapsedRealtime() - heard > 70_000) drop();
            hurry();
            service();
        }
        run();
    }

    /** True while the user can see the app. It ends a moment before the app is stopped. */
    boolean looked;

    void watch(boolean on) {
        watching = on;
        run();
    }

    private void service() {
        Intent intent = new Intent(app, WatchService.class);
        if (paired() && notifies()) {
            if (visible && !watching) app.startForegroundService(intent);
        } else {
            app.stopService(intent);
        }
    }

    private boolean needed() {
        return paired() && (visible || watching);
    }

    private boolean running;

    private void run() {
        if (needed() == running) return;
        running = needed();
        int mine = ++turn;
        if (running) {
            link = Link.CONNECTING;
            new Thread(() -> loop(mine), "stream").start();
        } else {
            drop();
        }
    }

    /** Ends the stream; the loop opens a new one if it is still needed. */
    private void drop() {
        HttpURLConnection c = stream;
        stream = null;
        sid = null;
        if (c != null) requests.execute(c::disconnect);
    }

    private void hurry() {
        synchronized (gate) {
            gate.notifyAll();
        }
    }

    // ---- Pairing ----

    void pair(Address code, String pin, Consumer<String> done) {
        requests.execute(() -> {
            String error;
            try {
                byte[] shared = Seal.pairKey(Seal.bytes(code.secret));
                JSONObject ask = new JSONObject().put("pin", pin).put("name", name());
                HttpURLConnection c = post(code.origin() + "/pair", null, Seal.close(shared, "pair", utf(ask)), 20_000);
                JSONObject d;
                try {
                    d = new JSONObject(new String(Seal.open(shared, "paired", read(c)), StandardCharsets.UTF_8));
                } finally {
                    c.disconnect();
                }
                String id = d.getString("id");
                String secret = d.getString("key");
                String name = d.getString("pc");
                main.post(() -> {
                    turn++;
                    running = false;
                    drop();
                    board.clear();
                    prefs.edit().putString("origin", code.origin()).putString("device", id).putString("key", secret).putString("pc", name).apply();
                    origin = code.origin();
                    device = id;
                    key = Seal.bytes(secret);
                    pc = name;
                    ended = null;
                    service();
                    run();
                    done.accept(null);
                });
                return;
            } catch (Refused e) {
                error = e.code == 403 ? "PIN salah. Cek enam angka di PC, lalu coba lagi."
                        : e.code == 410 ? "QR ini sudah tidak berlaku. Buat QR baru di PC."
                        : "PC tidak ditemukan. Pastikan Super Terminal terbuka, lalu buat QR baru.";
            } catch (IOException | JSONException | GeneralSecurityException | IllegalArgumentException e) {
                error = "Tidak bisa terhubung. Periksa internet di HP dan PC.";
            }
            String message = error;
            main.post(() -> done.accept(message));
        });
    }

    private String name() {
        String own = android.provider.Settings.Global.getString(app.getContentResolver(), "device_name");
        return own == null || own.isEmpty() ? Build.MODEL : own;
    }

    void unpair(String reason) {
        turn++;
        running = false;
        origin = device = null;
        key = null;
        prefs.edit().remove("origin").remove("device").remove("key").remove("pc").apply();
        drop();
        board.clear();
        live = null;
        viewing = "";
        histories.clear();
        drafts.clear();
        ended = reason;
        service();
        Alerts.clearAll(app);
        Widget.update(app);
        changed();
    }

    // ---- HTTP ----

    private static byte[] utf(JSONObject o) {
        return o.toString().getBytes(StandardCharsets.UTF_8);
    }

    private static HttpURLConnection post(String url, String device, byte[] body, int timeout) throws IOException {
        HttpURLConnection c = (HttpURLConnection) new URL(url).openConnection();
        c.setRequestMethod("POST");
        c.setInstanceFollowRedirects(false);
        c.setUseCaches(false);
        c.setConnectTimeout(12_000);
        c.setReadTimeout(timeout);
        c.setRequestProperty("Content-Type", "application/octet-stream");
        c.setRequestProperty("Accept-Encoding", "identity");
        c.setRequestProperty("User-Agent", "SuperTerminal-Android");
        // Skips the page ngrok shows to browsers on a free account.
        c.setRequestProperty("ngrok-skip-browser-warning", "1");
        if (device != null) c.setRequestProperty("X-Device", device);
        c.setDoOutput(true);
        // A fixed length also stops the system from silently sending a message twice.
        c.setFixedLengthStreamingMode(body.length);
        c.getOutputStream().write(body);
        return c;
    }

    private static void check(HttpURLConnection c) throws IOException {
        int code = c.getResponseCode();
        // ngrok answers for a PC that is away, sometimes with a code the PC uses too.
        if (c.getHeaderField("ngrok-error-code") != null) code = 502;
        if (code != 200) throw new Refused(code);
    }

    private static byte[] read(HttpURLConnection c) throws IOException {
        check(c);
        ByteArrayOutputStream out = new ByteArrayOutputStream();
        try (InputStream in = c.getInputStream()) {
            byte[] part = new byte[8192];
            for (int n; (n = in.read(part)) > 0; ) {
                out.write(part, 0, n);
                if (out.size() > 8_000_000) throw new IOException("too long");
            }
        }
        return out.toByteArray();
    }

    // ---- The stream ----

    private void loop(int mine) {
        int fails = 0;
        while (mine == turn) {
            long began = SystemClock.elapsedRealtime();
            try {
                follow(mine);
            } catch (Refused e) {
                if (e.code == 401) {
                    main.post(() -> {
                        if (mine == turn) unpair("Akses HP ini sudah dicabut di PC. Buat QR baru untuk menghubungkan lagi.");
                    });
                    return;
                }
            } catch (IOException | JSONException | GeneralSecurityException | DataFormatException | RuntimeException e) {
                // Every failure here means the same: open a new stream.
            }
            if (mine != turn) return;
            fails = SystemClock.elapsedRealtime() - began > 30_000 ? 1 : fails + 1;
            int now = fails;
            main.post(() -> {
                if (mine != turn) return;
                if (link == Link.ON) {
                    // What is on screen was true until the last sign of life.
                    board.at = System.currentTimeMillis() - (SystemClock.elapsedRealtime() - heard);
                    save();
                }
                link = now > 1 ? Link.LOST : Link.CONNECTING;
                changed();
            });
            long wait = Math.min(visible ? 6_000 : 300_000, 700L << Math.min(fails, 10));
            synchronized (gate) {
                try {
                    gate.wait(wait);
                } catch (InterruptedException e) {
                    return;
                }
            }
        }
    }

    private void follow(int mine) throws IOException, JSONException, GeneralSecurityException, DataFormatException {
        String at = origin;
        byte[] with = key;
        if (at == null || with == null) return;
        String fresh = Seal.text(Seal.random(16));
        HttpURLConnection c = post(at + "/stream", device, Seal.close(with, "stream", utf(new JSONObject().put("fresh", fresh))), 150_000);
        stream = c;
        Inflater inflater = new Inflater(true);
        try {
            check(c);
            DataInputStream in = new DataInputStream(c.getInputStream());
            ByteArrayOutputStream line = new ByteArrayOutputStream();
            byte[] part = new byte[16384];
            for (long seq = 0; mine == turn; seq++) {
                int size = in.readInt();
                if (size < 28 || size > 8_000_000) throw new IOException("size");
                byte[] sealed = new byte[size];
                in.readFully(sealed);
                heard = SystemClock.elapsedRealtime();
                inflater.setInput(Seal.open(with, "s:" + fresh + ":" + seq, sealed));
                for (int n; (n = inflater.inflate(part)) > 0; ) {
                    int from = 0;
                    for (int i = 0; i < n; i++) {
                        if (part[i] != '\n') continue;
                        line.write(part, from, i - from);
                        from = i + 1;
                        receive(mine, new JSONObject(line.toString("UTF-8")));
                        line.reset();
                    }
                    line.write(part, from, n - from);
                }
            }
        } finally {
            inflater.end();
            if (stream == c) {
                stream = null;
                sid = null;
            }
            c.disconnect();
        }
    }

    private void receive(int mine, JSONObject m) throws JSONException {
        String type = m.getString("t");
        if (type.equals("hello")) sid = m.getString("sid");
        if (type.equals("beat")) return;
        main.post(() -> {
            if (mine != turn) return;
            try {
                switch (type) {
                    case "hello":
                        link = Link.ON;
                        if (!viewing.isEmpty()) view(viewing);
                        break;
                    case "board":
                        board.apply(m, (before, now) -> Alerts.news(app, this, before, now));
                        save();
                        Alerts.refresh(app, this);
                        Widget.update(app);
                        break;
                    case "live":
                        if (viewing.equals(m.getString("key"))) live = Tidy.screen(m.getString("text"));
                        break;
                    default:
                }
            } catch (JSONException e) {
                return;
            }
            changed();
        });
    }

    /** When the PC is out of reach, running work is shown as it was at this time. Zero means live. */
    long frozen() {
        return link == Link.LOST ? board.at : 0;
    }

    private boolean saving;

    private void save() {
        if (saving) return;
        saving = true;
        main.postDelayed(() -> {
            saving = false;
            byte[] data = paired() ? board.pack() : null;
            if (data != null) disk.execute(() -> board.write(data));
        }, 1500);
    }

    // ---- Requests ----

    static JSONObject data(Object... pairs) {
        JSONObject o = new JSONObject();
        try {
            for (int i = 0; i < pairs.length; i += 2) o.put((String) pairs[i], pairs[i + 1]);
        } catch (JSONException e) {
            throw new IllegalArgumentException(e);
        }
        return o;
    }

    void ask(String op, JSONObject data, Consumer<Answer> done) {
        String at = origin;
        String as = device;
        String on = sid;
        byte[] with = key;
        if (on == null || with == null) {
            main.post(() -> done.accept(new Answer(null, "PC belum terhubung. Coba lagi setelah tersambung.")));
            return;
        }
        long n = number.incrementAndGet();
        requests.execute(() -> {
            Answer answer;
            try {
                HttpURLConnection c = post(at + "/do", as, Seal.close(with, "do", utf(data("sid", on, "n", n, "op", op, "data", data))), 40_000);
                byte[] body;
                try {
                    body = read(c);
                } catch (IOException e) {
                    c.disconnect();
                    throw e;
                }
                JSONObject o = new JSONObject(new String(Seal.open(with, "done:" + on + ":" + n, body), StandardCharsets.UTF_8));
                answer = o.has("error") ? new Answer(null, o.getString("error")) : new Answer(o.opt("value"), null);
            } catch (Refused e) {
                answer = new Answer(null, e.code == 409 ? "Koneksi baru saja berganti. Coba lagi." : "PC tidak terjangkau. Coba lagi sebentar.");
            } catch (IOException | JSONException | GeneralSecurityException e) {
                answer = new Answer(null, "Belum pasti sampai ke PC. Cek hasilnya sebelum mencoba lagi.");
            }
            Answer result = answer;
            main.post(() -> done.accept(result));
        });
    }

    /** Marks work as done or for later. It shows at once and falls back when the PC refuses. */
    void sort(Work w, String op, boolean on, Consumer<String> failed) {
        ask(op, data("key", w.key, op.equals("mark") ? "done" : "on", on), a -> {
            if (a.error != null) {
                release(w.key);
                failed.accept(a.error);
            } else {
                // The new row follows within a second.
                main.postDelayed(() -> release(w.key), 3000);
            }
        });
    }

    void hold(String key, String kind) {
        board.hold(key, kind);
        changed();
    }

    void release(String key) {
        hold(key, null);
    }

    /** Asks the PC for the terminal of one conversation. An empty key stops it. */
    void view(String next) {
        if (!viewing.equals(next)) live = null;
        viewing = next;
        if (sid != null) ask("view", data("key", next), a -> {});
    }
}
