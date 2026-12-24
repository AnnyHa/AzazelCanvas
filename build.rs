fn main() {
    #[cfg(windows)]
    if std::env::var_os("CARGO_FEATURE_DESKTOP").is_some() {
        println!("cargo:rerun-if-changed=assets/AzazelCanvas.ico");
        println!("cargo:rerun-if-changed=assets/AzazelCanvas.rc");
        let pre = env!("CARGO_PKG_VERSION_PRE");
        let revision = match pre {
            "" => 0,
            _ => pre
                .strip_prefix("rc.")
                .and_then(|n| n.parse::<u16>().ok())
                .expect("expected an rc.N prerelease"),
        };
        embed_resource::compile_for(
            "assets/AzazelCanvas.rc",
            ["AzazelCanvas"],
            [
                format!("APP_VERSION=\"{}\"", env!("CARGO_PKG_VERSION")),
                format!(
                    "APP_NUMBERS={},{},{},{}",
                    env!("CARGO_PKG_VERSION_MAJOR"),
                    env!("CARGO_PKG_VERSION_MINOR"),
                    env!("CARGO_PKG_VERSION_PATCH"),
                    revision
                ),
                format!("APP_PRERELEASE={}", u8::from(!pre.is_empty())),
            ],
        )
        .manifest_required()
        .expect("could not embed Azazel Canvas Windows resources");
    }
}
