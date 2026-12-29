package app.superterminal.mobile;

import android.Manifest;
import android.app.Activity;
import android.app.KeyguardManager;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.content.SharedPreferences;
import android.content.pm.PackageManager;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.os.CancellationSignal;
import android.os.PowerManager;
import android.os.SystemClock;
import android.provider.Settings;
import android.text.Html;
import android.view.HapticFeedbackConstants;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.widget.Button;
import android.widget.TextView;
import java.util.ArrayDeque;
import java.util.ArrayList;
import java.util.Deque;

/** Holds the two tabs and the pages above them, and everything pages share. */
public final class MainActivity extends Activity {
    static final String OPEN = "app.superterminal.mobile.OPEN";
    static final String NEW = "app.superterminal.mobile.NEW";
    private static final int SCAN = 1;
    private static final int UNLOCK = 2;
    private static final int FREEDOM = 3;
    private static final int NOTIFY = 3;
    private static final long LOCK_AFTER = 30_000;

    Session session;
    private final Runnable draw = this::draw;
    private final Deque<Page> pages = new ArrayDeque<>();
    private NowPage now;
    private ProjectsPage projects;
    private Page tab;
    private SharedPreferences prefs;
    private SettingsSheet settings;
    private Address address;
    private boolean front;
    private boolean open;
    private long left;

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        session = Session.get(this);
        prefs = getSharedPreferences("app", MODE_PRIVATE);
        setContentView(R.layout.main);
        Insets.edgeToEdge(getWindow());
        View root = findViewById(R.id.root);
        // Drafts and open pages are kept by the app itself. Android would mix up fields of different pages.
        root.setSaveFromParentEnabled(false);
        Insets.follow(root, () -> Ui.show(findViewById(R.id.nav), !Insets.keyboard(root.getRootWindowInsets())));
        steps();
        pairing();

        ViewGroup tabs = findViewById(R.id.tabs);
        now = new NowPage(this, tabs);
        projects = new ProjectsPage(this, tabs);
        tabs.addView(now.root);
        tabs.addView(projects.root);
        select(now);
        findViewById(R.id.tabNow).setOnClickListener(v -> select(now));
        findViewById(R.id.tabProjects).setOnClickListener(v -> select(projects));
        findViewById(R.id.add).setOnClickListener(v -> push(new NewPage(this, null)));
        findViewById(R.id.settings).setOnClickListener(v -> {
            settings = new SettingsSheet(this);
            settings.show();
        });
        findViewById(R.id.link).setOnClickListener(v -> explain());
        findViewById(R.id.unlock).setOnClickListener(v -> unlock());
        open = !session.locks();
        shield();
        if (state == null) handle(getIntent());
        else restore(state);
        draw();
    }

    @Override
    protected void onSaveInstanceState(Bundle state) {
        super.onSaveInstanceState(state);
        ArrayList<String> list = new ArrayList<>();
        for (Page page : pages) list.add(0, page.address());
        state.putStringArrayList("pages", list);
        state.putBoolean("projects", tab == projects);
        if (address != null) state.putString("pairing", address.origin() + "/#" + address.secret);
    }

    private void restore(Bundle state) {
        if (!session.paired()) {
            address = Address.parse(state.getString("pairing"));
            return;
        }
        if (state.getBoolean("projects")) select(projects);
        for (String page : state.getStringArrayList("pages")) {
            String rest = page.substring(page.indexOf(':') + 1);
            if (page.startsWith("work:")) push(new WorkPage(this, rest, false));
            else if (page.startsWith("project:")) push(new ProjectPage(this, rest));
            else push(new NewPage(this, rest));
        }
    }

    @Override
    protected void onDestroy() {
        Sheet.close();
        super.onDestroy();
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        handle(intent);
    }

    private void handle(Intent intent) {
        String action = String.valueOf(intent.getAction());
        Uri data = intent.getData();
        if (session.paired() && action.equals(OPEN)) {
            if (data != null) open(data.getSchemeSpecificPart(), false);
            else home();
        } else if (session.paired() && action.equals(NEW)) {
            push(new NewPage(this, null));
        } else if (action.equals(Intent.ACTION_VIEW) && data != null) {
            connect(data.toString());
        }
        setIntent(new Intent());
    }

    @Override
    protected void onStart() {
        super.onStart();
        front = true;
        if (session.locks() && left > 0 && SystemClock.elapsedRealtime() - left > LOCK_AFTER) open = false;
        if (!open) Sheet.close();
        session.listen(draw);
        session.show(true);
        draw();
        Page top = top();
        if (top != null) top.shown();
        if (!open) unlock();
    }

    @Override
    protected void onResume() {
        super.onResume();
        session.looked = true;
        if (settings != null && settings.isShowing()) settings.draw();
    }

    @Override
    protected void onPause() {
        session.looked = false;
        super.onPause();
    }

    @Override
    protected void onStop() {
        flush();
        Page top = top();
        if (top != null) top.hidden();
        session.forget(draw);
        session.show(false);
        front = false;
        left = SystemClock.elapsedRealtime();
        super.onStop();
    }

    // ---- What is on screen ----

    private void draw() {
        boolean paired = session.paired();
        findViewById(R.id.locked).setVisibility(paired && !open ? View.VISIBLE : View.GONE);
        Ui.show(findViewById(R.id.session), paired && open);
        Ui.show(findViewById(R.id.pair), !paired && address != null);
        Ui.show(findViewById(R.id.home), !paired && address == null);
        if (!paired) {
            Ui.textOrGone(findViewById(R.id.reason), session.ended == null ? "" : session.ended);
            Sheet.close();
            clear();
            return;
        }
        boolean on = session.link == Session.Link.ON;
        boolean lost = session.link == Session.Link.LOST;
        ((android.widget.ImageView) findViewById(R.id.dot)).setColorFilter(getColor(on ? R.color.good : lost ? R.color.need : R.color.faint));
        String seen = session.board.at == 0 ? "" : ", data " + (session.board.at >= Board.today() ? Ui.clock(this, session.board.at) : Ui.day(session.board.at).toLowerCase() + " " + Ui.clock(this, session.board.at));
        Ui.text(findViewById(R.id.state), session.pc + (on ? "" : lost ? " offline" + seen : " menyambung…"));
        Page top = top();
        if (top == null) tab.update();
        else top.update();
    }

    /** What to check when the PC cannot be reached from here. */
    private void explain() {
        boolean on = session.link == Session.Link.ON;
        Sheet sheet = new Sheet(this, on ? "Terhubung ke " + session.pc : session.pc + " tidak terjangkau", on
                ? "Lewat internet, jadi bisa dipakai dari mana saja. Isinya dienkripsi dari PC sampai HP ini."
                : "HP ini terus mencoba lagi dan tersambung sendiri begitu PC bisa dijangkau. Yang perlu dicek:");
        if (!on) {
            sheet.row(R.drawable.ic_battery, "PC menyala dan tidak tidur", "Menutup layar laptop biasanya menidurkannya", null);
            sheet.row(R.drawable.ic_terminal, "Super Terminal terbuka", "Bisa dibuat terbuka sendiri saat Windows menyala", null);
            sheet.row(R.drawable.ic_link, "PC dan HP punya internet", "Tidak perlu Wi-Fi yang sama", null);
        }
        sheet.button(R.style.Button_Outline, "Tutup", () -> {});
        sheet.show();
    }

    private Page top() {
        return pages.peek();
    }

    boolean showing(Page page) {
        return front && top() == page;
    }

    ViewGroup over() {
        return findViewById(R.id.over);
    }

    private void select(Page next) {
        if (tab == next) {
            // The tab you are on goes back to its start.
            View scroll = next.root.findViewById(R.id.scroll);
            ((android.widget.ScrollView) scroll).smoothScrollTo(0, 0);
            return;
        }
        tab = next;
        findViewById(R.id.tabNow).setSelected(next == now);
        findViewById(R.id.tabProjects).setSelected(next == projects);
        Ui.show(now.root, next == now);
        Ui.show(projects.root, next == projects);
        if (next == projects && session.paired()) projects.update();
        if (next == now && session.paired()) now.update();
        next.root.setAlpha(0);
        next.root.animate().alpha(1).setDuration(130).start();
    }

    /** A page slides in over the previous one, which moves back a little. */
    void push(Page page) {
        Page before = top();
        if (before != null) before.hidden();
        View below = before == null ? findViewById(R.id.base) : before.root;
        pages.push(page);
        page.root.setBackgroundColor(getColor(R.color.ground));
        over().addView(page.root);
        page.update();
        if (!front) {
            below.setVisibility(View.INVISIBLE);
            return;
        }
        float width = getResources().getDisplayMetrics().widthPixels;
        page.root.setTranslationX(width);
        page.root.animate().translationX(0).setDuration(300).setInterpolator(Flow.EASE).start();
        below.animate().translationX(-width * .2f).setDuration(300).setInterpolator(Flow.EASE).withEndAction(() -> {
            below.setTranslationX(0);
            if (top() == page) below.setVisibility(View.INVISIBLE);
        }).start();
        page.shown();
    }

    void back() {
        Page page = pages.poll();
        if (page == null) return;
        Ui.keyboard(page.root, false);
        page.hidden();
        Page next = top();
        View below = next == null ? findViewById(R.id.base) : next.root;
        float width = getResources().getDisplayMetrics().widthPixels;
        below.animate().cancel();
        below.setVisibility(View.VISIBLE);
        below.setTranslationX(-width * .2f);
        below.animate().translationX(0).setDuration(240).setInterpolator(Flow.EASE).withEndAction(null).start();
        page.root.animate().translationX(width).setDuration(240).setInterpolator(Flow.EASE).withEndAction(() -> over().removeView(page.root)).start();
        if (next != null) {
            next.update();
            next.shown();
        } else {
            tab.update();
        }
    }

    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        Page top = top();
        if (address != null && !session.paired()) {
            address = null;
            draw();
        } else if (top instanceof WorkPage && ((WorkPage) top).leaveTerminal()) {
            return;
        } else if (top != null) {
            back();
        } else if (tab == projects && projects.leaveSearch()) {
            return;
        } else if (tab == projects) {
            select(now);
        } else {
            super.onBackPressed();
        }
    }

    private void clear() {
        for (Page page : pages) page.hidden();
        pages.clear();
        over().removeAllViews();
        View base = findViewById(R.id.base);
        base.animate().cancel();
        base.setTranslationX(0);
        base.setVisibility(View.VISIBLE);
    }

    private void home() {
        clear();
        select(now);
        if (session.paired()) now.update();
    }

    void open(String key, boolean reply) {
        Page top = top();
        if (top instanceof WorkPage && ((WorkPage) top).is(key)) {
            if (reply) ((WorkPage) top).reply();
            return;
        }
        push(new WorkPage(this, key, reply));
    }

    /** A started task takes the place of the form it came from. */
    void replace(Page page, String key) {
        if (top() != page) return;
        push(new WorkPage(this, key, false));
        pages.remove(page);
        View old = page.root;
        old.postDelayed(() -> {
            over().removeView(old);
            Page next = top();
            if (next instanceof WorkPage && ((WorkPage) next).is(key) && pages.size() == 1) findViewById(R.id.base).setVisibility(View.INVISIBLE);
        }, 320);
    }

    // ---- What can be done with work ----

    void menu(Work w) {
        String account = w.account.isEmpty() || w.account.equals(w.agent()) ? w.agent() : w.agent() + " · akun " + w.account;
        Sheet sheet = new Sheet(this, w.title, account);
        if (w.is("run") && !w.elsewhere()) {
            sheet.act(R.drawable.ic_stop, "Hentikan", "Sama seperti menekan Esc di PC", () -> session.ask("key", Session.data("key", w.key, "name", "escape"), a -> {
                if (a.error != null) snack(a.error, null, null);
            }));
        }
        if (w.sortable()) {
            boolean done = w.is("done", "recent");
            sheet.act(done ? R.drawable.ic_reopen : R.drawable.ic_check, done ? "Buka lagi" : "Tandai selesai", "", () -> finish(w, !done));
            boolean later = w.is("later");
            sheet.act(R.drawable.ic_later, later ? "Hapus dari Lanjut nanti" : "Lanjut nanti", later ? "" : "PC mengingatkanmu tiap 4 jam", () -> later(w, !later));
        }
        if (!w.project.isEmpty() && !(top() instanceof ProjectPage)) {
            sheet.act(R.drawable.ic_projects, "Buka proyek " + w.project, "", () -> push(new ProjectPage(this, w.project)));
        }
        sheet.act(R.drawable.ic_plus, "Tugas baru di folder ini", w.folder, () -> push(new NewPage(this, w.folder)));
        sheet.show();
    }

    void finish(Work w, boolean on) {
        sort(w, "mark", on, on ? "recent" : "open", on ? "Ditandai selesai" : "Dibuka lagi");
    }

    void later(Work w, boolean on) {
        sort(w, "later", on, on ? "later" : "open", on ? "Dipindah ke Lanjut nanti" : "Dihapus dari Lanjut nanti");
    }

    /** The PC only hears about it when the time to undo has passed. */
    private void sort(Work w, String op, boolean on, String kind, String said) {
        flush();
        if (session.link != Session.Link.ON) {
            snack("PC belum terhubung. Coba lagi setelah tersambung.", null, null);
            draw();
            return;
        }
        session.hold(w.key, kind);
        if (top() instanceof WorkPage && on) back();
        snack(said, "Urungkan", () -> {
            waiting = null;
            session.release(w.key);
        });
        waiting = () -> session.sort(w, op, on, error -> snack(error, null, null));
    }

    void unblock(Work w, View button) {
        button.setEnabled(false);
        session.ask("reply", Session.data("key", w.key, "unblocked", true), a -> {
            button.setEnabled(true);
            snack(a.error != null ? a.error : w.agent() + " diberi tahu dan melanjutkan.", null, null);
        });
    }

    // ---- Short messages ----

    private Runnable waiting;
    private final Runnable hide = this::flush;

    private void flush() {
        Runnable then = waiting;
        waiting = null;
        View snack = findViewById(R.id.snack);
        snack.removeCallbacks(hide);
        if (snack.getVisibility() == View.VISIBLE) snack.animate().alpha(0).translationY(Ui.dp(this, 12)).setDuration(150).withEndAction(() -> snack.setVisibility(View.GONE)).start();
        if (then != null) then.run();
    }

    void snack(String text, String label, Runnable action) {
        flush();
        View snack = findViewById(R.id.snack);
        ((TextView) findViewById(R.id.snackText)).setText(text);
        Button button = findViewById(R.id.snackAction);
        Ui.show(button, label != null);
        button.setText(label);
        button.setOnClickListener(v -> {
            action.run();
            flush();
        });
        snack.animate().cancel();
        snack.setVisibility(View.VISIBLE);
        snack.setAlpha(0);
        snack.setTranslationY(Ui.dp(this, 12));
        snack.animate().alpha(1).translationY(0).setDuration(200).setInterpolator(Flow.EASE).withEndAction(null).start();
        snack.postDelayed(hide, label != null ? 4500 : Math.max(3000, 60L * text.length()));
    }

    // ---- Permissions ----

    boolean mayNotify() {
        return getSystemService(android.app.NotificationManager.class).areNotificationsEnabled();
    }

    void notify(boolean on) {
        session.setNotify(on);
        if (!on || mayNotify()) return;
        // Android shows its question only twice. After that the settings are the only way.
        if (Build.VERSION.SDK_INT >= 33 && (!prefs.getBoolean("asked", false) || shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS))) {
            prefs.edit().putBoolean("asked", true).apply();
            requestPermissions(new String[] {Manifest.permission.POST_NOTIFICATIONS}, NOTIFY);
        } else {
            startActivity(new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS).putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName()));
        }
    }

    @Override
    public void onRequestPermissionsResult(int code, String[] names, int[] results) {
        if (code != NOTIFY) return;
        if (settings != null) settings.draw();
        // The service started before the permission; its notification has to be shown again.
        if (results.length > 0 && results[0] == PackageManager.PERMISSION_GRANTED) session.setNotify(true);
        draw();
    }

    boolean runsFreely() {
        return getSystemService(PowerManager.class).isIgnoringBatteryOptimizations(getPackageName());
    }

    boolean wantsFreedom() {
        return session.notifies() && mayNotify() && !prefs.getBoolean("free", false) && !runsFreely();
    }

    @SuppressWarnings("BatteryLife")
    void askFreedom() {
        startActivityForResult(new Intent(Settings.ACTION_REQUEST_IGNORE_BATTERY_OPTIMIZATIONS, Uri.fromParts("package", getPackageName(), null)), FREEDOM);
    }

    void declineFreedom() {
        prefs.edit().putBoolean("free", true).apply();
        draw();
    }

    // ---- Lock ----

    /** Keeps the content out of screenshots and the list of recent apps while the lock is on. */
    void shield() {
        if (session.locks()) getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        else getWindow().clearFlags(WindowManager.LayoutParams.FLAG_SECURE);
    }

    private void unlocked() {
        open = true;
        draw();
    }

    @SuppressWarnings("deprecation")
    private void unlock() {
        KeyguardManager guard = getSystemService(KeyguardManager.class);
        if (!session.paired() || !guard.isDeviceSecure()) {
            unlocked();
            return;
        }
        if (Build.VERSION.SDK_INT < 29) {
            startActivityForResult(guard.createConfirmDeviceCredentialIntent("Super Terminal", ""), UNLOCK);
            return;
        }
        BiometricPrompt.Builder b = new BiometricPrompt.Builder(this).setTitle("Buka Super Terminal").setConfirmationRequired(false);
        if (Build.VERSION.SDK_INT >= 30) b.setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_WEAK | BiometricManager.Authenticators.DEVICE_CREDENTIAL);
        else b.setDeviceCredentialAllowed(true);
        b.build().authenticate(new CancellationSignal(), getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
            @Override
            public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                unlocked();
            }
        });
    }

    // ---- Connecting ----

    private void steps() {
        ((TextView) findViewById(R.id.step1)).setText(Html.fromHtml("Di PC, buka Super Terminal lalu <b>Pengaturan</b> dan <b>Akses dan notifikasi HP</b>. Ketuk <b>Hubungkan HP</b>.", 0));
        ((TextView) findViewById(R.id.step2)).setText("Pindai QR yang muncul, lalu masukkan PIN di bawahnya.");
    }

    private void pairing() {
        findViewById(R.id.scan).setOnClickListener(v -> startActivityForResult(new Intent(this, ScanActivity.class), SCAN));
        findViewById(R.id.paste).setOnClickListener(v -> {
            ClipData clip = getSystemService(ClipboardManager.class).getPrimaryClip();
            CharSequence text = clip == null || clip.getItemCount() == 0 ? null : clip.getItemAt(0).coerceToText(this);
            if (Address.parse(String.valueOf(text)) == null) snack("Salin dulu tautan dari halaman QR, lalu ketuk lagi.", null, null);
            else connect(text.toString());
        });
        findViewById(R.id.cancel).setOnClickListener(v -> onBackPressed());
        PinField pin = findViewById(R.id.pin);
        pin.onFull(code -> {
            if (address == null) return;
            pin.setEnabled(false);
            note("run", "Menghubungkan…");
            session.pair(address, code, error -> {
                pin.setEnabled(true);
                if (error == null) {
                    address = null;
                    pin.reset();
                    Ui.keyboard(pin, false);
                    pin.performHapticFeedback(Build.VERSION.SDK_INT >= 30 ? HapticFeedbackConstants.CONFIRM : HapticFeedbackConstants.VIRTUAL_KEY);
                    draw();
                    if (session.notifies() && !mayNotify()) notify(true);
                    return;
                }
                pin.reject();
                note("", error);
                Ui.keyboard(pin, true);
            });
        });
    }

    private void note(String kind, String text) {
        Mark mark = findViewById(R.id.pinMark);
        Ui.show(mark, !kind.isEmpty());
        mark.set(kind);
        TextView note = findViewById(R.id.pinNote);
        note.setTextColor(getColor(kind.isEmpty() ? R.color.bad : R.color.muted));
        note.setText(text);
    }

    private void connect(String raw) {
        Address next = Address.parse(raw);
        if (next == null) {
            snack("Tautan ini bukan dari Super Terminal.", null, null);
            return;
        }
        if (session.paired()) {
            Sheet sheet = new Sheet(this, "Ganti PC yang terhubung?", "HP ini sekarang terhubung ke " + session.pc + ". Satu HP mengikuti satu PC.");
            sheet.button(R.style.Button_Primary, "Hubungkan ke PC baru", () -> {
                session.unpair(null);
                enter(next);
            });
            sheet.button(R.style.Button, "Batal", () -> {});
            sheet.show();
            return;
        }
        enter(next);
    }

    private void enter(Address next) {
        address = next;
        PinField pin = findViewById(R.id.pin);
        pin.reset();
        note("", "");
        draw();
        Ui.keyboard(pin, true);
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        super.onActivityResult(request, result, data);
        if (request == SCAN && result == RESULT_OK && data != null) connect(data.getStringExtra(ScanActivity.LINK));
        if (request == UNLOCK && result == RESULT_OK) unlocked();
        if (request == FREEDOM) draw();
    }
}
