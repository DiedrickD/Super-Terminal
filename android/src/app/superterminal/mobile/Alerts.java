package app.superterminal.mobile;

import android.app.Notification;
import android.app.NotificationChannel;
import android.app.NotificationManager;
import android.app.PendingIntent;
import android.app.RemoteInput;
import android.content.Context;
import android.content.Intent;
import android.net.Uri;
import android.service.notification.StatusBarNotification;
import java.util.ArrayList;
import java.util.LinkedHashSet;
import java.util.List;
import java.util.Set;

/** One notification per conversation. On the lock screen it only says that an agent needs the user. */
final class Alerts {
    static final int WATCHING = 1;
    private static final int WORK = 2;
    private static String shown = "";

    private static NotificationManager manager(Context c) {
        NotificationManager m = c.getSystemService(NotificationManager.class);
        if (m.getNotificationChannel("watch") == null) {
            channel(m, "need", "Butuh kamu", "Saat agen menunggu jawaban atau terblokir", NotificationManager.IMPORTANCE_HIGH);
            channel(m, "done", "Hasil baru", "Saat agen selesai menjawab", NotificationManager.IMPORTANCE_DEFAULT);
            channel(m, "watch", "Ringkasan pekerjaan", "Tampil selama HP terhubung ke PC", NotificationManager.IMPORTANCE_LOW);
            // Channels of the first test version.
            m.deleteNotificationChannel("status");
        }
        return m;
    }

    private static void channel(NotificationManager m, String id, String name, String about, int importance) {
        NotificationChannel c = new NotificationChannel(id, name, importance);
        c.setDescription(about);
        c.setShowBadge(!id.equals("watch"));
        c.setLockscreenVisibility(Notification.VISIBILITY_PRIVATE);
        m.createNotificationChannel(c);
    }

    static PendingIntent open(Context c, String key) {
        Intent intent = new Intent(c, MainActivity.class).setAction(MainActivity.OPEN).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        if (key != null) intent.setData(Uri.fromParts("work", key, null));
        return PendingIntent.getActivity(c, 0, intent, PendingIntent.FLAG_IMMUTABLE | PendingIntent.FLAG_UPDATE_CURRENT);
    }

    static PendingIntent add(Context c) {
        Intent intent = new Intent(c, MainActivity.class).setAction(MainActivity.NEW).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK);
        return PendingIntent.getActivity(c, 0, intent, PendingIntent.FLAG_IMMUTABLE);
    }

    private static Notification.Builder build(Context c, String channel) {
        return new Notification.Builder(c, channel).setSmallIcon(R.drawable.notify).setColor(0xffededee).setVisibility(Notification.VISIBILITY_PRIVATE);
    }

    static void news(Context c, Session session, Work before, Work now) {
        NotificationManager m = manager(c);
        boolean tells = now.is("need", "block", "new");
        boolean same = before != null && before.kind.equals(now.kind) && (now.is("new") || before.line().equals(now.line()));
        // The answer or the choices can follow a moment later. That completes the notification without a second sound.
        boolean more = same && (!before.line().equals(now.line()) || before.choices.size() != now.choices.size());
        if (!tells) {
            m.cancel(now.key, WORK);
            return;
        }
        if (same ? !more || !showing(m, now.key) : !session.notifies() || session.looked) return;
        show(c, now, null, same);
    }

    private static boolean showing(NotificationManager m, String key) {
        for (StatusBarNotification n : m.getActiveNotifications()) {
            if (n.getId() == WORK && key.equals(n.getTag()) && !"watch".equals(n.getNotification().getChannelId())) return true;
        }
        return false;
    }

    /** `problem` explains why a reply from the notification did not arrive. */
    static void show(Context c, Work w, String problem) {
        show(c, w, problem, true);
    }

    private static void show(Context c, Work w, String problem, boolean quiet) {
        boolean need = w.needsYou();
        String text = problem != null ? problem : w.line();
        StringBuilder full = new StringBuilder(text);
        for (Work.Choice o : w.choices) full.append('\n').append(o.key).append(". ").append(o.text);
        Notification.Builder b = build(c, need ? "need" : "done")
                .setContentTitle(w.title).setContentText(text).setSubText(w.project.isEmpty() ? null : w.project)
                // Its own group, or Android folds unrelated work into one line.
                .setGroup(w.key)
                .setStyle(new Notification.BigTextStyle().bigText(full))
                .setContentIntent(open(c, w.key)).setAutoCancel(true)
                .setWhen(System.currentTimeMillis()).setShowWhen(true)
                .setPublicVersion(build(c, need ? "need" : "done").setContentTitle("Super Terminal")
                        .setContentText(need ? w.agent() + " butuh kamu" : w.agent() + " selesai menjawab").build());
        if (quiet) b.setOnlyAlertOnce(true);
        // With the app lock on, nothing can be sent without unlocking the app.
        if (!Session.get(c).locks()) {
            if (w.is("block") && w.saved()) b.addAction(action(c, w, Events.CONTINUE, "Sudah beres, lanjutkan", null));
            // A menu needs one of its own answers. Android has room for three buttons.
            if (w.choices.isEmpty()) b.addAction(action(c, w, Events.REPLY, "Balas", null));
            else if (w.choices.size() <= 3) for (Work.Choice o : w.choices) b.addAction(action(c, w, Events.CHOOSE, o.text, o));
        }
        manager(c).notify(w.key, WORK, b.build());
    }

    /** Android keeps an answered notification open until it is replaced. This one leaves by itself. */
    static void sent(Context c, Work w, String text) {
        manager(c).notify(w.key, WORK, build(c, "watch").setContentTitle(w.title).setContentText("Terkirim: " + text).setGroup(w.key)
                .setContentIntent(open(c, w.key)).setAutoCancel(true).setOnlyAlertOnce(true).setTimeoutAfter(4000).build());
    }

    private static Notification.Action action(Context c, Work w, String name, String label, Work.Choice choice) {
        boolean typed = name.equals(Events.REPLY);
        Intent intent = new Intent(c, Events.class).setAction(name).setData(Uri.fromParts("work", w.key, choice == null ? null : choice.key));
        if (choice != null) intent.putExtra(Events.TEXT, choice.text);
        int flags = PendingIntent.FLAG_UPDATE_CURRENT | (typed && android.os.Build.VERSION.SDK_INT >= 31 ? PendingIntent.FLAG_MUTABLE : typed ? 0 : PendingIntent.FLAG_IMMUTABLE);
        Notification.Action.Builder b = new Notification.Action.Builder(null, label, PendingIntent.getBroadcast(c, 0, intent, flags));
        if (typed) b.addRemoteInput(new RemoteInput.Builder(Events.TEXT).setLabel("Tulis ke " + w.agent()).build());
        if (android.os.Build.VERSION.SDK_INT >= 31) b.setAuthenticationRequired(true);
        return b.build();
    }

    /** The quiet notification that stays: the state of all work in one line. */
    static Notification summary(Context c, Session s) {
        manager(c);
        List<Work> need = s.board.of("block", "need");
        List<Work> run = s.board.of("run");
        List<String> rest = new ArrayList<>();
        Set<String> names = new LinkedHashSet<>();
        for (Work w : need.isEmpty() ? run : need) names.add(w.project.isEmpty() ? w.title : w.project);
        if (!need.isEmpty() && !run.isEmpty()) rest.add(run.size() + " berjalan");
        if (!names.isEmpty()) rest.add(String.join(", ", names));
        String title = !need.isEmpty() ? need.size() + " butuh kamu" : !run.isEmpty() ? run.size() + " berjalan" : "Tidak ada yang berjalan";
        shown = title + rest;
        return build(c, "watch").setContentTitle(title).setContentText(String.join(" · ", rest)).setContentIntent(open(c, null))
                .setOngoing(true).setShowWhen(false).setOnlyAlertOnce(true).setGroup("watch")
                .setPublicVersion(build(c, "watch").setContentTitle("Super Terminal").setContentText(title).build()).build();
    }

    static void refresh(Context c, Session s) {
        if (!WatchService.running) return;
        String before = shown;
        Notification n = summary(c, s);
        if (!shown.equals(before)) manager(c).notify(WATCHING, n);
    }

    static void clear(Context c, String key) {
        manager(c).cancel(key, WORK);
    }

    static void clearAll(Context c) {
        manager(c).cancelAll();
    }
}
