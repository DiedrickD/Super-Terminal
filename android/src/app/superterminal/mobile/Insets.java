package app.superterminal.mobile;

import android.os.Build;
import android.view.View;
import android.view.Window;
import android.view.WindowInsets;
import android.view.WindowInsetsAnimation;
import java.util.List;

/** Keeps content clear of the system bars, the camera cutout and the keyboard. */
final class Insets {
    static void edgeToEdge(Window window) {
        if (Build.VERSION.SDK_INT >= 29) window.setNavigationBarContrastEnforced(false);
        if (Build.VERSION.SDK_INT >= 30) window.setDecorFitsSystemWindows(false);
    }

    static void pad(View view, WindowInsets insets) {
        if (Build.VERSION.SDK_INT < 30) {
            view.setPadding(insets.getSystemWindowInsetLeft(), insets.getSystemWindowInsetTop(),
                    insets.getSystemWindowInsetRight(), insets.getSystemWindowInsetBottom());
            return;
        }
        android.graphics.Insets i = insets.getInsets(WindowInsets.Type.systemBars() | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
        view.setPadding(i.left, i.top, i.right, i.bottom);
    }

    static boolean keyboard(WindowInsets insets) {
        return insets != null && Build.VERSION.SDK_INT >= 30 && insets.isVisible(WindowInsets.Type.ime());
    }

    /** Moves the view together with the keyboard instead of jumping when it opens. */
    static void follow(View view, Runnable changed) {
        boolean[] moving = {false};
        view.setOnApplyWindowInsetsListener((v, insets) -> {
            if (!moving[0]) pad(v, insets);
            changed.run();
            return insets;
        });
        if (Build.VERSION.SDK_INT < 30) return;
        view.setWindowInsetsAnimationCallback(new WindowInsetsAnimation.Callback(WindowInsetsAnimation.Callback.DISPATCH_MODE_STOP) {
            @Override
            public void onPrepare(WindowInsetsAnimation a) {
                if ((a.getTypeMask() & WindowInsets.Type.ime()) != 0) moving[0] = true;
            }

            @Override
            public WindowInsets onProgress(WindowInsets insets, List<WindowInsetsAnimation> all) {
                if (moving[0]) pad(view, insets);
                return insets;
            }

            @Override
            public void onEnd(WindowInsetsAnimation a) {
                if ((a.getTypeMask() & WindowInsets.Type.ime()) == 0) return;
                moving[0] = false;
                if (view.getRootWindowInsets() != null) pad(view, view.getRootWindowInsets());
            }
        });
    }
}
