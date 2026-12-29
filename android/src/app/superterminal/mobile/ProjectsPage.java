package app.superterminal.mobile;

import android.text.Editable;
import android.text.TextWatcher;
import android.view.ViewGroup;
import android.widget.EditText;
import android.widget.ScrollView;
import android.widget.TextView;
import java.util.ArrayList;
import java.util.List;

/** Every project with where it stands, and one search over all work. */
final class ProjectsPage extends Page {
    private static final int ROOM = 40;
    private final Flow list = find(R.id.list);
    private final EditText search = find(R.id.search);

    ProjectsPage(MainActivity app, ViewGroup parent) {
        super(app, R.layout.page_projects, parent);
        search.addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                update();
                ((ScrollView) find(R.id.scroll)).scrollTo(0, 0);
            }
        });
        search.setOnEditorActionListener((v, action, event) -> {
            Ui.keyboard(search, false);
            return true;
        });
        find(R.id.clear).setOnClickListener(v -> search.setText(""));
    }

    /** Back first leaves the search. */
    boolean leaveSearch() {
        if (search.length() == 0) return false;
        search.setText("");
        Ui.keyboard(search, false);
        return true;
    }

    @Override
    void update() {
        String query = search.getText().toString().trim();
        List<Flow.Item> items = new ArrayList<>();
        List<Board.Project> projects = session.board.projects();
        Ui.show(find(R.id.clear), search.length() > 0);
        Ui.show(find(R.id.finder), !projects.isEmpty() || !query.isEmpty());
        if (query.isEmpty()) {
            for (Board.Project p : projects) items.add(Rows.project(app, p));
        } else {
            for (Board.Project p : projects) if (!p.name.isEmpty() && p.name.toLowerCase().contains(query.toLowerCase())) items.add(Rows.project(app, p));
            List<Work> found = session.board.search(query);
            if (!found.isEmpty()) items.add(Rows.section("Pekerjaan", found.size()));
            for (Work w : found.subList(0, Math.min(ROOM, found.size()))) items.add(Rows.row(app, w, true));
        }
        list.show(items);
        Ui.textOrGone((TextView) find(R.id.empty), !items.isEmpty() ? "" : query.isEmpty() ? "Proyek muncul di sini setelah ada pekerjaan di PC." : "Tidak ada yang cocok dengan “" + query + "”.");
    }
}
