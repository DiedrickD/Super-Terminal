package app.superterminal.mobile;

import android.app.KeyguardManager;
import android.view.View;
import android.widget.TextView;

/** Everything that can be set on the phone. */
final class SettingsSheet extends Sheet {
    private final MainActivity app;
    private final Session session;

    SettingsSheet(MainActivity app) {
        super(app, "Pengaturan", "");
        this.app = app;
        session = Session.get(app);
        draw();
    }

    void draw() {
        rows.removeAllViews();
        boolean told = session.notifies() && app.mayNotify();
        toggle(R.drawable.ic_bell, "Notifikasi", told ? "Saat agen butuh kamu atau selesai menjawab" : session.notifies() ? "Belum diizinkan di setelan HP" : "Mati", told, on -> {
            app.notify(on);
            draw();
        });
        if (told && !app.runsFreely()) {
            row(R.drawable.ic_battery, "Izinkan tetap berjalan", "Tanpa ini, HP bisa menunda notifikasi untuk menghemat baterai", app::askFreedom);
        }
        if (Widget.canPin(app)) {
            act(R.drawable.ic_widget, "Pasang widget", "Lihat yang butuh kamu dari layar utama HP", () -> Widget.pin(app));
        }
        toggle(R.drawable.ic_lock, "Kunci aplikasi", "Buka dengan sidik jari, wajah, atau PIN HP", session.locks(), on -> {
            if (on && !app.getSystemService(KeyguardManager.class).isDeviceSecure()) {
                app.snack("Pasang kunci layar di setelan HP dulu.", null, null);
                dismiss();
                return;
            }
            session.setLock(on);
            app.shield();
            draw();
        });
        View size = row(R.drawable.ic_size, "Teks terminal", "", null);
        size.findViewById(R.id.stepper).setVisibility(View.VISIBLE);
        TextView value = size.findViewById(R.id.value);
        value.setText(String.valueOf(session.textSize()));
        step(size.findViewById(R.id.less), value, -1);
        step(size.findViewById(R.id.more), value, 1);
        row(R.drawable.ic_unplug, "Putuskan dari " + session.pc, "Perlu QR baru untuk menghubungkan lagi", () -> {
            dismiss();
            Sheet ask = new Sheet(app, "Putuskan dari " + session.pc + "?", "Agen tetap berjalan di PC. Untuk menyambung lagi, buat QR baru di PC.");
            ask.button(R.style.Button_Danger, "Putuskan", () -> session.unpair(null));
            ask.button(R.style.Button, "Batal", () -> {});
            ask.show();
        });
    }

    private void step(View button, TextView value, int by) {
        button.setOnClickListener(v -> {
            session.setTextSize(Math.max(TerminalView.MIN, Math.min(TerminalView.MAX, session.textSize() + by)));
            value.setText(String.valueOf(session.textSize()));
        });
    }
}
