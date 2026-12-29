package app.superterminal.mobile;

import android.view.View;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/** One project: what stops it, what runs, and what comes next. */
final class ProjectPage extends Page {
    private static final String[][] GROUPS = {{"Butuh kamu", "block", "need"}, {"Berjalan", "run"}, {"Hasil baru", "new"}, {"Lanjut nanti", "later"}, {"Belum selesai", "open", "stop"}, {"Selesai", "recent", "done"}};
    private static final int FEW = 8;
    private final String name;
    private final List<String> open = new ArrayList<>();

    ProjectPage(MainActivity app, String name) {
        super(app, R.layout.page_project, app.over());
        this.name = name;
        String title = name.isEmpty() ? "Tanpa proyek" : name;
        ((TextView) find(R.id.name)).setText(title);
        ((TextView) find(R.id.bar)).setText(title);
        find(R.id.add).setOnClickListener(v -> app.push(new NewPage(app, session.board.project(name).folder())));
        View heading = find(R.id.name);
        View bar = find(R.id.bar);
        // The name moves into the bar once the heading has scrolled away.
        find(R.id.scroll).setOnScrollChangeListener((v, x, y, oldX, oldY) -> {
            boolean gone = y > heading.getBottom();
            if (gone != (bar.getTag() != null)) {
                bar.setTag(gone ? "on" : null);
                bar.animate().alpha(gone ? 1 : 0).setDuration(140).start();
            }
        });
    }

    @Override
    String address() {
        return "project:" + name;
    }

    @Override
    void update() {
        Board.Project p = session.board.project(name);
        Ui.textOrGone(find(R.id.folder), p.folder());
        ((Progress) find(R.id.progress)).show(p.works);
        int done = p.count("recent", "done");
        Ui.text(find(R.id.counts), p.works.isEmpty() ? "Belum ada pekerjaan di sini" : done == p.works.size() ? "Semua " + done + " pekerjaan selesai" : done + " dari " + p.works.size() + " pekerjaan selesai");
        List<Flow.Item> items = new ArrayList<>();
        for (String[] group : GROUPS) {
            List<Work> works = new ArrayList<>();
            for (Work w : p.works) for (int i = 1; i < group.length; i++) if (w.is(group[i])) works.add(w);
            if (works.isEmpty()) continue;
            Board.sort(works);
            items.add(Rows.section(group[0], works.size()));
            int room = open.contains(group[0]) || works.size() <= FEW + 1 ? works.size() : FEW;
            for (Work w : works.subList(0, room)) items.add(w.needsYou() ? Rows.card(app, w, Rows.PROJECT) : Rows.row(app, w, false));
            if (room < works.size()) {
                items.add(Rows.link(group[0], "Tampilkan " + (works.size() - room) + " lagi", () -> {
                    open.add(group[0]);
                    update();
                }));
            }
        }
        ((Flow) find(R.id.list)).show(items);
    }
}
