package app.superterminal.mobile;

import android.content.Context;
import android.graphics.Canvas;
import android.graphics.Paint;
import android.text.Editable;
import android.text.InputFilter;
import android.text.InputType;
import android.text.TextWatcher;
import android.util.AttributeSet;
import android.view.HapticFeedbackConstants;
import android.view.animation.CycleInterpolator;
import android.view.inputmethod.EditorInfo;
import android.widget.EditText;
import java.util.function.Consumer;

/** Six cells drawn over a normal number field, so the keyboard, paste and screen readers all work. */
public final class PinField extends EditText {
    static final int LENGTH = 6;
    private final Paint cell = new Paint(Paint.ANTI_ALIAS_FLAG);
    private final Paint digit = new Paint(Paint.ANTI_ALIAS_FLAG);
    private boolean wrong;
    private Consumer<String> full = pin -> {};

    public PinField(Context context, AttributeSet attrs) {
        super(context, attrs);
        setBackground(null);
        setPadding(0, 0, 0, 0);
        setCursorVisible(false);
        setLongClickable(false);
        setTextColor(0);
        setInputType(InputType.TYPE_CLASS_NUMBER);
        setImeOptions(EditorInfo.IME_ACTION_DONE | EditorInfo.IME_FLAG_NO_EXTRACT_UI);
        setFilters(new InputFilter[] {new InputFilter.LengthFilter(LENGTH)});
        setImportantForAutofill(IMPORTANT_FOR_AUTOFILL_NO);
        setContentDescription("PIN enam angka");
        cell.setStrokeWidth(dp(1.5f));
        digit.setTypeface(getResources().getFont(R.font.inter_semibold));
        digit.setTextSize(dp(24));
        digit.setTextAlign(Paint.Align.CENTER);
        digit.setColor(context.getColor(R.color.fg));
        addTextChangedListener(new TextWatcher() {
            @Override
            public void beforeTextChanged(CharSequence s, int start, int count, int after) {}

            @Override
            public void onTextChanged(CharSequence s, int start, int before, int count) {}

            @Override
            public void afterTextChanged(Editable s) {
                if (s.length() > 0) wrong = false;
                invalidate();
                if (s.length() == LENGTH) full.accept(s.toString());
            }
        });
    }

    void onFull(Consumer<String> action) {
        full = action;
    }

    void reject() {
        setText("");
        wrong = true;
        invalidate();
        performHapticFeedback(android.os.Build.VERSION.SDK_INT >= 30 ? HapticFeedbackConstants.REJECT : HapticFeedbackConstants.LONG_PRESS);
        animate().translationX(dp(7)).setInterpolator(new CycleInterpolator(3)).setDuration(320).withEndAction(() -> setTranslationX(0)).start();
    }

    void reset() {
        wrong = false;
        setText("");
    }

    private float dp(float value) {
        return value * getResources().getDisplayMetrics().density;
    }

    @Override
    protected void onSelectionChanged(int start, int end) {
        super.onSelectionChanged(start, end);
        // Digits are only added or removed at the end.
        if (getText() != null && (start != getText().length() || end != start)) setSelection(getText().length());
    }

    @Override
    protected void onDraw(Canvas canvas) {
        float gap = dp(8);
        float width = (getWidth() - gap * (LENGTH - 1)) / LENGTH;
        float edge = cell.getStrokeWidth() / 2;
        String text = getText().toString();
        float baseline = getHeight() / 2f - (digit.ascent() + digit.descent()) / 2;
        for (int i = 0; i < LENGTH; i++) {
            float x = getScrollX() + i * (width + gap);
            boolean here = isFocused() && isEnabled() && i == Math.min(text.length(), LENGTH - 1);
            cell.setStyle(Paint.Style.FILL);
            cell.setColor(getContext().getColor(R.color.panel));
            canvas.drawRoundRect(x + edge, edge, x + width - edge, getHeight() - edge, dp(12), dp(12), cell);
            cell.setStyle(Paint.Style.STROKE);
            cell.setColor(getContext().getColor(wrong ? R.color.bad : here ? R.color.fg : R.color.stroke));
            canvas.drawRoundRect(x + edge, edge, x + width - edge, getHeight() - edge, dp(12), dp(12), cell);
            if (i < text.length()) canvas.drawText(text, i, i + 1, x + width / 2, baseline, digit);
        }
    }
}
