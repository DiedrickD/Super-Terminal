package app.superterminal.mobile;

import java.util.regex.Pattern;

/** Fits text drawn for a wide window onto a phone. The words of the agent and the user stay as they are. */
final class Tidy {
    /** A line that is only this character is drawn as a rule across the screen. */
    static final String RULE = "\u2500";
    private static final Pattern WHOLE = Pattern.compile("[╭╰├┌└╞╔╚╠┏┗]?([─━═╌┄▔▁_=-])\\1{19,}[╮╯┤┐┘╡╗╝╣┓┛]?");
    private static final Pattern RUN = Pattern.compile("([─━═╌┄▔▁_=-])\\1{11,}");

    /** What Codex says about its limits between the answers. An error that stops the work is not among these. */
    private static final Pattern LIMIT = Pattern.compile("^\\W*(Heads up, you have less than .*|You have .*usage limit resets? available.*|Tip: .*(usage limit|rate limit).*)");
    private static final Pattern PICTURE = Pattern.compile("[\\s\u2800-\u28ff]*[\u2800-\u28ff][\\s\u2800-\u28ff]*");
    private static final Pattern MENU = Pattern.compile("[❯›>]\\s*\\d[.)]\\s.*");

    static String screen(String raw) {
        StringBuilder out = new StringBuilder(raw.length());
        int blank = 0;
        boolean limit = false;
        String[] lines = raw.split("\n", -1);
        int end = end(lines);
        for (int i = 0; i < end; i++) {
            String line = lines[i];
            // A long notice continues on indented lines.
            limit = LIMIT.matcher(line).matches() || limit && line.startsWith(" ") && !line.isBlank();
            if (limit || PICTURE.matcher(line).matches()) continue;
            String text = line(line);
            blank = text.isEmpty() ? blank + 1 : 0;
            if (blank > 2) continue;
            if (out.length() > 0) out.append('\n');
            out.append(text);
        }
        return out.toString();
    }

    /** Codex ends its screen with an empty message field and a status bar with its limits. The app has its own field. */
    private static int end(String[] lines) {
        int below = -1;
        for (int i = lines.length - 1; i >= Math.max(0, lines.length - 24); i--) {
            if (!WHOLE.matcher(lines[i].strip()).matches()) continue;
            if (below < 0) {
                below = i;
                continue;
            }
            String field = lines[i + 1].strip();
            if (!field.startsWith("›") || MENU.matcher(field).matches()) return lines.length;
            // A message somebody is typing on the PC stays visible.
            return below == i + 2 && (field.length() == 1 || field.equals("› Ask Codex to do anything")) ? i : below;
        }
        return lines.length;
    }

    /** True for a message of the user, not for the cursor of a menu. */
    static boolean prompt(String line) {
        return line.length() > 2 && "❯›>".indexOf(line.charAt(0)) >= 0 && line.charAt(1) == ' ' && !line.isBlank() && !MENU.matcher(line).matches();
    }

    private static String line(String line) {
        String text = line.strip();
        if (WHOLE.matcher(text).matches()) return RULE;
        // The sides of a box around one column of text. Tables keep their dividers.
        if (text.length() > 2 && side(text.charAt(0)) && side(text.charAt(text.length() - 1))) {
            String inside = text.substring(1, text.length() - 1);
            if (inside.chars().noneMatch(c -> side((char) c))) line = inside.startsWith(" ") ? inside.substring(1) : inside;
        }
        return RUN.matcher(line.stripTrailing()).replaceAll("$1$1$1");
    }

    private static boolean side(char c) {
        return c == '│' || c == '┃' || c == '║';
    }
}
