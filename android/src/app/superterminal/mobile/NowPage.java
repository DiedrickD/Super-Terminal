package app.superterminal.mobile;

import android.view.ViewGroup;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/** What needs the user now, then what is running, then what came back. */
final class NowPage extends Page {
    private static final int FEW = 5;
    private final Flow list = find(R.id.list);
    private boolean allLater;
    private boolean allDone;

    NowPage(MainActivity app, ViewGroup parent) {
        super(app, R.layout.page_now, parent);
    }

    @Override
    void update() {
        Board board = session.board;
        List<Work> need = board.of("block", "need");
        need.sort((a, b) -> rank(a) - rank(b));
        List<Work> run = board.of("run");
        List<Work> fresh = board.of("new");
        List<Work> later = board.of("later");
        List<Work> done = board.finishedToday();

        TextView headline = find(R.id.headline);
        TextView more = find(R.id.more);
        if (board.isEmpty() && board.at == 0) {
            boolean lost = session.link == Session.Link.LOST;
            Ui.text(headline, lost ? "PC belum terjangkau" : "Menyambung…");
            Ui.textOrGone(more, lost ? "Pastikan PC menyala, tersambung internet, dan Super Terminal terbuka. HP ini mencoba lagi sendiri." : "");
        } else {
            Ui.text(headline, need.isEmpty() ? board.isEmpty() ? "Belum ada pekerjaan" : "Tidak ada yang menunggumu" : need.size() + " butuh kamu");
            List<String> parts = new ArrayList<>();
            if (!run.isEmpty()) parts.add(run.size() + " berjalan");
            if (!fresh.isEmpty()) parts.add(fresh.size() + " hasil baru");
            if (!done.isEmpty()) parts.add(done.size() + " selesai hari ini");
            Ui.textOrGone(more, board.isEmpty() ? "Ketuk + untuk memberi tugas pertama ke agen." : String.join(" · ", parts));
        }

        List<Flow.Item> items = new ArrayList<>();
        for (Work w : need) items.add(Rows.card(app, w, Rows.HOME));
        if (app.wantsFreedom()) {
            items.add(new Flow.Item("freedom", R.layout.item_tip, v -> {
                Ui.text(v.findViewById(R.id.line), "Izinkan aplikasi ini tetap berjalan supaya notifikasi agen tidak tertunda oleh penghemat baterai.");
                v.findViewById(R.id.go).setOnClickListener(x -> app.askFreedom());
                v.findViewById(R.id.no).setOnClickListener(x -> app.declineFreedom());
            }));
        }
        add(items, "Berjalan", run, true, null);
        add(items, "Hasil baru", fresh, true, null);
        add(items, "Lanjut nanti", later, allLater, () -> allLater = true);
        add(items, "Selesai hari ini", done, allDone, () -> allDone = true);
        list.show(items);
    }

    private static int rank(Work w) {
        return w.is("block") ? w.important() ? 0 : 2 : 1;
    }

    private void add(List<Flow.Item> items, String title, List<Work> works, boolean all, Runnable open) {
        if (works.isEmpty()) return;
        items.add(Rows.section(title, works.size()));
        int room = all || works.size() <= FEW + 1 ? works.size() : FEW;
        for (Work w : works.subList(0, room)) items.add(Rows.row(app, w, true));
        if (room < works.size()) {
            items.add(Rows.link(title, "Tampilkan " + (works.size() - room) + " lagi", () -> {
                open.run();
                update();
            }));
        }
    }
}
