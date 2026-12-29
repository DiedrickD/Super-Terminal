package app.superterminal.mobile;

import android.app.Activity;
import android.app.Dialog;
import android.os.Bundle;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowManager;
import android.widget.ImageView;
import android.widget.LinearLayout;
import android.widget.Switch;
import android.widget.TextView;

/** A panel from the bottom with rows: actions, choices or settings. */
class Sheet extends Dialog {
    private static Sheet current;
    final LinearLayout rows;

    /** Nothing may stay above the lock or the screen for connecting. */
    static void close() {
        if (current != null) current.dismiss();
    }

    @Override
    protected void onStart() {
        super.onStart();
        current = this;
    }

    @Override
    protected void onStop() {
        super.onStop();
        if (current == this) current = null;
    }

    Sheet(Activity activity, String heading, String body) {
        super(activity, R.style.Sheet);
        setContentView(R.layout.sheet);
        rows = findViewById(R.id.rows);
        Ui.textOrGone(findViewById(R.id.heading), heading);
        Ui.textOrGone(findViewById(R.id.body), body);
        findViewById(R.id.scrim).setOnClickListener(v -> dismiss());
    }

    @Override
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        getWindow().setLayout(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT);
        Insets.edgeToEdge(getWindow());
        if (Session.get(getContext()).locks()) getWindow().addFlags(WindowManager.LayoutParams.FLAG_SECURE);
        View sheet = findViewById(R.id.sheet);
        int top = sheet.getPaddingTop();
        findViewById(R.id.scrim).setOnApplyWindowInsetsListener((v, insets) -> {
            sheet.setPadding(insets.getSystemWindowInsetLeft(), top, insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return insets;
        });
    }

    View row(int icon, String label, String note, Runnable action) {
        View row = getLayoutInflater().inflate(R.layout.sheet_row, rows, false);
        ImageView image = row.findViewById(R.id.icon);
        if (icon == 0) image.setVisibility(View.GONE);
        else image.setImageResource(icon);
        ((TextView) row.findViewById(R.id.label)).setText(label);
        Ui.textOrGone(row.findViewById(R.id.note), note);
        if (action == null) row.setBackground(null);
        else row.setOnClickListener(v -> action.run());
        rows.addView(row);
        return row;
    }

    /** Closes first, then acts. */
    void act(int icon, String label, String note, Runnable action) {
        row(icon, label, note, () -> {
            dismiss();
            action.run();
        });
    }

    void pick(String label, String note, boolean on, Runnable action) {
        View row = row(0, label, note, () -> {
            dismiss();
            action.run();
        });
        Ui.show(row.findViewById(R.id.tick), on);
    }

    void toggle(int icon, String label, String note, boolean on, java.util.function.Consumer<Boolean> action) {
        View row = row(icon, label, note, () -> {});
        Switch toggle = row.findViewById(R.id.toggle);
        toggle.setVisibility(View.VISIBLE);
        toggle.setChecked(on);
        toggle.setContentDescription(label);
        row.setOnClickListener(v -> action.accept(!toggle.isChecked()));
        row.setTag(toggle);
    }

    void button(int style, String label, Runnable action) {
        android.widget.Button b = new android.widget.Button(new android.view.ContextThemeWrapper(getContext(), style), null, 0, style);
        LinearLayout.LayoutParams p = new LinearLayout.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, Ui.dp(getContext(), 52));
        int side = Ui.dp(getContext(), 24);
        p.setMargins(side, Ui.dp(getContext(), 8), side, 0);
        b.setText(label);
        b.setOnClickListener(v -> {
            dismiss();
            action.run();
        });
        rows.addView(b, p);
    }
}
