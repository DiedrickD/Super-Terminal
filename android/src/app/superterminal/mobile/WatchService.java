package app.superterminal.mobile;

import android.app.Service;
import android.content.Intent;
import android.content.pm.ServiceInfo;
import android.os.Build;
import android.os.IBinder;

/** Keeps the stream open in the background. It sleeps until the PC sends something. */
public final class WatchService extends Service {
    static boolean running;

    @Override
    public int onStartCommand(Intent intent, int flags, int id) {
        Session session = Session.get(this);
        running = true;
        if (Build.VERSION.SDK_INT >= 34) {
            startForeground(Alerts.WATCHING, Alerts.summary(this, session), ServiceInfo.FOREGROUND_SERVICE_TYPE_SPECIAL_USE);
        } else {
            startForeground(Alerts.WATCHING, Alerts.summary(this, session));
        }
        if (!session.paired() || !session.notifies()) {
            stopSelf();
            return START_NOT_STICKY;
        }
        session.watch(true);
        return START_STICKY;
    }

    @Override
    public void onDestroy() {
        running = false;
        Session.get(this).watch(false);
        super.onDestroy();
    }

    @Override
    public IBinder onBind(Intent intent) {
        return null;
    }
}
