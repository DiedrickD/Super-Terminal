use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use std::{env, fs, path::PathBuf};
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
    let runtime = [
        read("../node_modules/@xterm/xterm/lib/xterm.js"),
        read("../node_modules/@xterm/addon-fit/lib/addon-fit.js"),
        read("../node_modules/@xterm/addon-webgl/lib/addon-webgl.js"),
        read("../node_modules/@xterm/addon-unicode-graphemes/lib/addon-unicode-graphemes.js"),
        "Boolean(window.Terminal && window.FitAddon?.FitAddon)".to_owned(),
    ]
    .join("\n;\n");
    fs::write(out.join("terminal-runtime.js"), runtime).unwrap();
    let mut styles =
        read("../node_modules/@xterm/xterm/css/xterm.css") + "\n" + &read("ui/native.css");
    for font in [
        "@fontsource-variable/inter/files/inter-latin-wght-normal.woff2",
        "@fontsource/jetbrains-mono/files/jetbrains-mono-latin-400-normal.woff2",
    ] {
        let path = format!("../node_modules/{font}");
        styles = styles.replace(&path, &format!("data:font/woff2;base64,{}", encode(&path)));
    }
    let mut hashes = Vec::new();
    let mut scripts = String::new();
    for path in [
        "../app/icons.js",
        "../app/activity.js",
        "ui/bridge.js",
        "ui/ui.js",
        "ui/space.js",
        "ui/accounts.js",
        "ui/work.js",
        "ui/terminal.js",
        "ui/proof.js",
        "ui/smoke.js",
    ] {
        let script = read(path).replace("</script", "<\\/script");
        hashes.push(format!(
            "'sha256-{}'",
            STANDARD.encode(Sha256::digest(script.as_bytes()))
        ));
        scripts.push_str(&format!("<script>{script}</script>\n"));
    }
    let html = read("ui/index.html")
        .replace("{{styles}}", &styles)
        .replace("{{scripts}}", &hashes.join(" "))
        .replace("{{logo}}", &encode("../app/logo.svg"))
        .replace("{{code}}", &scripts);
    assert!(
        html.len() < 1_040_000,
        "WebView2 page exceeds the navigation limit"
    );
    fs::write(out.join("index.html"), html).unwrap();
}
