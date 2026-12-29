package app.superterminal.mobile;

import android.view.View;
import android.view.ViewGroup;

/** One screen. It redraws itself whenever the work on the PC changes. */
abstract class Page {
    final MainActivity app;
    final Session session;
    final View root;

    Page(MainActivity app, int layout, ViewGroup parent) {
        this.app = app;
        session = Session.get(app);
        root = app.getLayoutInflater().inflate(layout, parent, false);
        // Keeps touches from reaching the page below, without becoming a target for a keyboard.
        root.setClickable(true);
        root.setFocusable(false);
        View back = find(R.id.back);
        if (back != null) back.setOnClickListener(v -> app.back());
    }

    <T extends View> T find(int id) {
        return root.findViewById(id);
    }

    abstract void update();

    /** Enough to open this page again after Android recreated the screen. Null for a tab. */
    String address() {
        return null;
    }

    void shown() {}

    void hidden() {}
}
