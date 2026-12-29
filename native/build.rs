use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};
/// `.invalid` never exists on a network. The app answers every request itself.
const ORIGIN: &str = "https://super-terminal.invalid/";
fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}
fn read(name: &str) -> String {
    println!("cargo:rerun-if-changed={name}");
    fs::read_to_string(name).unwrap().replace("\r\n", "\n")
}
fn encode(name: &str) -> String {
    println!("cargo:rerun-if-changed={name}");
    STANDARD.encode(fs::read(name).unwrap())
}
fn main() {
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    // Keep the command picker usable without parsing or initializing xterm.
    let terminal = [
        read("../node_modules/@xterm/xterm/lib/xterm.js"),
        read("../node_modules/@xterm/addon-fit/lib/addon-fit.js"),
        read("../node_modules/@xterm/addon-webgl/lib/addon-webgl.js"),
        read("../node_modules/@xterm/addon-unicode-graphemes/lib/addon-unicode-graphemes.js"),
    ]
    .join("\n;\n");
    let mut styles =
        read("../node_modules/@xterm/xterm/css/xterm.css") + "\n" + &read("ui/native.css");
    for font in [
        "@fontsource-variable/inter/files/inter-latin-wght-normal.woff2",
        "@fontsource/jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2",
    ] {
        let path = format!("../node_modules/{font}");
        styles = styles.replace(&path, &format!("data:font/woff2;base64,{}", encode(&path)));
    }
    let app = [
        "../app/icons.js",
        "../app/activity.js",
        "ui/bridge.js",
        "ui/ui.js",
        "ui/space.js",
        "ui/accounts.js",
        "ui/work.js",
        "ui/terminal.js",
        "ui/proof.js",
        "ui/phone.js",
        "ui/storage.js",
        "ui/smoke.js",
    ]
    .map(read)
    .join("\n;\n");
    // Names change with the content, so the browser never runs compiled code of another version.
    let mut assets = String::new();
    let mut names = Vec::new();
    for (name, code) in [("app", app), ("terminal", terminal)] {
        let hash = Sha256::digest(code.as_bytes());
        let name = format!("{name}-{}.js", hex(&hash[..8]));
        fs::write(out.join(&name), code).unwrap();
        assets +=
            &format!("(\"{name}\", include_bytes!(concat!(env!(\"OUT_DIR\"), \"/{name}\"))),\n");
        names.push(name);
    }
    let html = read("ui/index.html")
        .replace("{{styles}}", &styles)
        .replace(
            "{{scripts}}",
            &names
                .iter()
                .map(|n| format!("{ORIGIN}{n}"))
                .collect::<Vec<_>>()
                .join(" "),
        )
        .replace("{{logo}}", &encode("../app/logo.svg"))
        .replace(
            "{{code}}",
            &format!(
                "<script src=\"{}\" data-terminal=\"{}\"></script>",
                names[0], names[1]
            ),
        );
    fs::write(out.join("index.html"), html).unwrap();
    fs::write(
        out.join("assets.rs"),
        format!("pub const ORIGIN: &str = \"{ORIGIN}\";\nconst ASSETS: &[(&str, &[u8])] = &[\n(\"\", include_bytes!(concat!(env!(\"OUT_DIR\"), \"/index.html\"))),\n{assets}];\n"),
    )
    .unwrap();
}
