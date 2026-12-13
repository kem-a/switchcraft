use std::{env, fs, path::Path, process::Command};

// KWin title bars (src/kwin_frames.rs). The C helper needs GTK's Wayland
// backend and the KDE protocol code from wayland-scanner. Without them it
// builds as a stub that reports no KWin.
fn build_kwin_decoration(out_dir: &str) {
    let source = "src/kwin_decoration.c";
    let protocol = "data/protocols/server-decoration.xml";
    println!("cargo::rerun-if-changed={source}");
    println!("cargo::rerun-if-changed={protocol}");

    let probe = |name| pkg_config::Config::new().cargo_metadata(false).probe(name);
    let mut build = cc::Build::new();
    build.file(source).includes(probe("gtk4").unwrap().include_paths);

    let scanner = pkg_config::get_variable("wayland-scanner", "wayland_scanner")
        .unwrap_or_else(|_| "wayland-scanner".into());
    let header = Path::new(out_dir).join("server-decoration-client-protocol.h");
    let code = Path::new(out_dir).join("server-decoration-protocol.c");
    let scan = |mode, output: &Path| {
        Command::new(&scanner)
            .args([mode, protocol])
            .arg(output)
            .status()
            .is_ok_and(|status| status.success())
    };
    let wayland = probe("gtk4-wayland").is_ok()
        && probe("wayland-client").is_ok()
        && scan("client-header", &header)
        && scan("private-code", &code);

    if wayland {
        build
            .define("HAVE_KWIN_DECORATION", None)
            .file(&code)
            .include(out_dir);
    } else {
        println!("cargo::warning=no gtk4-wayland, wayland-client or wayland-scanner: no KWin frames");
    }
    build.compile("kwin_decoration");

    // After the static library, so the linker keeps it
    if wayland {
        pkg_config::probe_library("wayland-client").unwrap();
    }
}

fn main() {
    let out_dir = env::var("OUT_DIR").unwrap();
    let version = env::var("CARGO_PKG_VERSION").unwrap();

    // The About dialog reads the metainfo from the GResource
    let template = "data/com.github.Switchcraft.metainfo.xml.in";
    println!("cargo::rerun-if-changed={template}");
    let metainfo = fs::read_to_string(template)
        .unwrap()
        .replace("@VERSION@", &version);
    fs::write(
        Path::new(&out_dir).join("com.github.Switchcraft.metainfo.xml"),
        metainfo,
    )
    .unwrap();

    glib_build_tools::compile_resources(
        &[out_dir.as_str(), "data/resources", "."],
        "data/resources/switchcraft.gresource.xml",
        "switchcraft.gresource",
    );

    build_kwin_decoration(&out_dir);
}
