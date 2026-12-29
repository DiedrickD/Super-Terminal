package app.superterminal.mobile;

import android.app.RemoteInput;
import android.content.BroadcastReceiver;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;

/** Buttons on notifications, and starting again after the phone was restarted. */
public final class Events extends BroadcastReceiver {
    static final String REPLY = "app.superterminal.mobile.REPLY";
    static final String CONTINUE = "app.superterminal.mobile.CONTINUE";
    static final String CHOOSE = "app.superterminal.mobile.CHOOSE";
    static final String TEXT = "text";

    @Override
    public void onReceive(Context c, Intent intent) {
        Session session = Session.get(c);
        String action = String.valueOf(intent.getAction());
        if (!action.equals(REPLY) && !action.equals(CONTINUE) && !action.equals(CHOOSE)) {
            if (session.paired() && session.notifies()) c.startForegroundService(new Intent(c, WatchService.class));
            return;
        }
        Work w = intent.getData() == null ? null : session.board.get(intent.getData().getSchemeSpecificPart());
        if (w == null) return;
        PendingResult wait = goAsync();
        if (action.equals(CHOOSE)) {
            String text = intent.getStringExtra(TEXT);
            session.ask("key", Session.data("key", w.key, "name", intent.getData().getFragment(), "text", text), a -> done(c, w, text, a.error, wait));
            return;
        }
        Bundle typed = RemoteInput.getResultsFromIntent(intent);
        CharSequence input = typed == null ? null : typed.getCharSequence(TEXT);
        String text = input == null ? "" : input.toString().trim();
        if (action.equals(CONTINUE)) {
            session.ask("reply", Session.data("key", w.key, "unblocked", true), a -> done(c, w, "sudah beres, lanjutkan", a.error, wait));
        } else if (text.isEmpty()) {
            wait.finish();
        } else {
            session.ask("reply", Session.data("key", w.key, "text", text), a -> done(c, w, text, a.error, wait));
        }
    }

    private static void done(Context c, Work w, String text, String error, PendingResult wait) {
        if (error == null) Alerts.sent(c, w, text);
        else {
            Work now = Session.get(c).board.get(w.key);
            Alerts.show(c, now == null ? w : now, error);
        }
        wait.finish();
    }
}
