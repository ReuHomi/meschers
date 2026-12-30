use std::{fs, process::Command};
fn cli(args: &[&str]) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_mescher-cli"))
        .args(args)
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "{args:?} {}",
        String::from_utf8_lossy(&result.stderr)
    );
    String::from_utf8(result.stdout).unwrap()
}

#[test]
fn round_trip_every_command() {
    let dir = std::env::temp_dir().join(format!("mescher-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| dir.join(name).to_str().unwrap().to_owned();
    let (base, sub, sm, csv, svg, png) = (
        path("base.json"),
        path("sub.json"),
        path("sm.json"),
        path("d.csv"),
        path("wire.svg"),
        path("d.png"),
    );
    cli(&["project", "../examples/cut.obj", "-o", &base]);
    assert!(cli(&["inspect", &base]).contains("status=impossible"));
    cli(&["subdivide", "penrose", "-o", &sub]);
    cli(&["smooth", &sub, "--both", "-o", &sm]);
    let report = cli(&["inspect", &sm]);
    assert!(report.contains("faces=480") && report.contains("status=impossible"));
    cli(&["geodesic", &sm, "--source", "3", "-o", &csv]);
    assert!(
        fs::read_to_string(&csv)
            .unwrap()
            .lines()
            .nth(4)
            .unwrap()
            .starts_with("3,0,")
    );
    cli(&["render", &sm, "--wire", "-o", &svg]);
    assert!(fs::read_to_string(&svg).unwrap().contains("<polygon"));
    cli(&[
        "render",
        &sm,
        "--size",
        "64",
        "--light=-1,2,0",
        "--field",
        "geodesic",
        "-o",
        &png,
    ]);
    assert!(fs::read(&png).unwrap().starts_with(b"\x89PNG"));
    let report: serde_json::Value =
        serde_json::from_str(&cli(&["inspect", "penrose", "--json", "--witness"])).unwrap();
    assert_eq!(report["status"], "impossible");
    assert!(report["witness"]["period"].as_f64().unwrap().abs() > 8.);
    for name in ["fourbar", "hexagon", "stairs"] {
        assert!(cli(&["inspect", name]).contains("status=impossible"));
        cli(&["render", name, "--size", "64", "-o", &png]);
    }
    let obj = path("model.obj");
    for mode in ["cut", "bent"] {
        cli(&["embed", "penrose", "--mode", mode, "-o", &obj]);
        assert!(cli(&["inspect", &obj]).contains("status=possible"));
    }
    cli(&[
        "project",
        "../examples/cut.obj",
        "--geometry-only",
        "--no-auto-weld",
        "-o",
        &base,
    ]);
    assert!(cli(&["inspect", &base]).contains("status=possible"));
    cli(&[
        "layer", "weave", "--back", "40-59", "--front", "0-19", "-o", &base,
    ]);
    cli(&["render", &base, "--smooth", "--size", "64", "-o", &png]);
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn closed_stdout_does_not_discard_the_output_file() {
    let path = std::env::temp_dir().join(format!("mescher-pipe-{}.json", std::process::id()));
    let mut child = Command::new(env!("CARGO_BIN_EXE_mescher-cli"))
        .args(["smooth", "penrose", "-o", path.to_str().unwrap()])
        .stdout(std::process::Stdio::piped())
        .spawn()
        .unwrap();
    drop(child.stdout.take());
    assert!(child.wait().unwrap().success());
    assert!(fs::read_to_string(&path).unwrap().contains("\"zeta\""));
    fs::remove_file(path).unwrap();
}

#[test]
fn errors_name_the_file_or_value() {
    let fail = |args: &[&str]| {
        let result = Command::new(env!("CARGO_BIN_EXE_mescher-cli"))
            .args(args)
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(1), "{args:?}");
        String::from_utf8(result.stderr).unwrap()
    };
    assert!(fail(&["inspect", "missing.obj"]).contains("cannot read missing.obj"));
    assert!(fail(&["render", "torus", "-o", "x.gif"]).contains(".png or .svg"));
    let seam = ["embed", "penrose", "--mode", "cut", "--seam", "8-x"];
    assert!(fail(&[&seam[..], &["-o", "x.obj"]].concat()).contains("invalid index \"x\""));
}

#[test]
fn render_accepts_an_uppercase_extension() {
    let path = std::env::temp_dir().join(format!("mescher-{}.PNG", std::process::id()));
    cli(&[
        "render",
        "penrose",
        "--size",
        "16",
        "-o",
        path.to_str().unwrap(),
    ]);
    assert!(fs::read(&path).unwrap().starts_with(b"\x89PNG"));
    fs::remove_file(path).unwrap();
}
