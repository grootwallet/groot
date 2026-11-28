#[cfg(feature = "app-runtime")]
fn main() {
    println!("cargo:rerun-if-env-changed=GROOT_BUILD_COMMIT");
    println!("cargo:rerun-if-env-changed=GROOT_BUNDLED_HWI_RESOURCE");
    println!("cargo:rerun-if-env-changed=GROOT_HWI_SHA256");
    println!("cargo:rerun-if-env-changed=GROOT_HWI_RUNTIME_SHA256");
    println!("cargo:rerun-if-env-changed=GROOT_HWI_SESSION_PROTOCOL");
    println!("cargo:rerun-if-env-changed=GROOT_MACOS_SIGNING_TEAM_ID");
    println!("cargo:rerun-if-env-changed=GROOT_DESKTOP_CANDIDATE_PLATFORM");
    watch_git_identity();
    let build_network = configure_build_network();
    let compiled_team_id = std::env::var("GROOT_MACOS_SIGNING_TEAM_ID")
        .unwrap_or_else(|_| "REHEARSAL_ONLY".to_owned());
    let macos_fast_runtime_scope = build_network == "multi"
        && std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos")
        && (compiled_team_id == "REHEARSAL_ONLY"
            || (compiled_team_id == "6Z85HGDUU7" && env!("CARGO_PKG_VERSION") == "5.3.0"));
    let candidate_platform = std::env::var("GROOT_DESKTOP_CANDIDATE_PLATFORM").ok();
    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let cross_platform_fast_runtime_scope = build_network == "testnet4"
        && env!("CARGO_PKG_VERSION") == "0.5.4-rc01"
        && matches!(
            (target_os.as_str(), candidate_platform.as_deref()),
            ("linux", Some("linux-x86_64")) | ("windows", Some("windows-x86_64"))
        );
    let fast_runtime_scope = macos_fast_runtime_scope || cross_platform_fast_runtime_scope;
    if std::env::var_os("GROOT_HWI_RUNTIME_SHA256").is_some() && !fast_runtime_scope {
        panic!(
            "The extracted HWI runtime requires an approved release or internal candidate scope"
        );
    }
    if std::env::var_os("GROOT_HWI_RUNTIME_SHA256").is_some()
        && std::env::var_os("GROOT_HWI_SHA256").is_none()
    {
        panic!("The extracted runtime requires the frozen source HWI digest");
    }
    if compiled_team_id == "6Z85HGDUU7"
        && std::env::var_os("GROOT_HWI_RUNTIME_SHA256").is_some()
        && std::env::var("GROOT_HWI_SESSION_PROTOCOL").as_deref() != Ok("1")
    {
        panic!("The 5.3.0 Developer ID runtime requires the one-operation session protocol");
    }
    if std::env::var_os("GROOT_HWI_SESSION_PROTOCOL").is_some()
        && (std::env::var("GROOT_HWI_SESSION_PROTOCOL").as_deref() != Ok("1")
            || std::env::var_os("GROOT_HWI_RUNTIME_SHA256").is_none()
            || std::env::var_os("GROOT_HWI_SHA256").is_none()
            || !fast_runtime_scope)
    {
        panic!("The operation worker requires the sealed approved HWI runtime");
    }
    println!("cargo:rustc-env=GROOT_COMPILED_MACOS_SIGNING_TEAM_ID={compiled_team_id}");
    let commit = build_commit();
    println!("cargo:rustc-env=GROOT_BUILD_COMMIT={commit}");

    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("ios") {
        println!("cargo:rerun-if-changed=src/native_backup/ios.mm");
        println!("cargo:rerun-if-changed=src/native_backup/ios_device_key.mm");
        cc::Build::new()
            .cpp(true)
            .file("src/native_backup/ios.mm")
            .file("src/native_backup/ios_device_key.mm")
            .flag("-fobjc-arc")
            .flag("-fblocks")
            .compile("groot_ios_native_backup");
        println!("cargo:rustc-link-lib=framework=Foundation");
        println!("cargo:rustc-link-lib=framework=UIKit");
        println!("cargo:rustc-link-lib=framework=Security");
        println!("cargo:rustc-link-lib=framework=LocalAuthentication");
    }

    tauri_build::build()
}

#[cfg(feature = "app-runtime")]
fn git_output(arguments: &[&str]) -> Option<String> {
    let output = std::process::Command::new("git")
        .args(arguments)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let value = String::from_utf8(output.stdout).ok()?.trim().to_owned();
    (!value.is_empty()).then_some(value)
}

#[cfg(feature = "app-runtime")]
fn git_commit() -> Option<String> {
    git_output(&["rev-parse", "HEAD"])
        .map(|value| value.to_ascii_lowercase())
        .filter(|value| is_commit(value))
}

#[cfg(feature = "app-runtime")]
fn build_commit() -> String {
    let repository_commit = git_commit();
    let release_build = std::env::var("PROFILE").as_deref() == Ok("release");
    let supplied_commit = match std::env::var("GROOT_BUILD_COMMIT") {
        Ok(value) => {
            let normalized = value.to_ascii_lowercase();
            if !is_commit(&normalized) {
                panic!("GROOT_BUILD_COMMIT must be exactly 40 hexadecimal characters");
            }
            Some(normalized)
        }
        Err(std::env::VarError::NotPresent) => None,
        Err(std::env::VarError::NotUnicode(_)) => {
            panic!("GROOT_BUILD_COMMIT must be valid Unicode hexadecimal text")
        }
    };
    if let (Some(supplied), Some(repository)) = (&supplied_commit, &repository_commit) {
        if supplied != repository {
            panic!(
                "GROOT_BUILD_COMMIT does not match the checked-out repository commit; refusing to embed stale release identity"
            );
        }
    }
    let working_tree_changes = repository_commit
        .as_ref()
        .and_then(|_| git_working_tree_changes());
    if release_build && working_tree_changes == Some(true) {
        panic!("A release build requires a clean source checkout");
    }
    let commit = supplied_commit.or(repository_commit).unwrap_or_else(|| {
        if release_build {
            panic!("A release build requires an exact repository commit identity");
        }
        "unknown".to_owned()
    });
    if !release_build && working_tree_changes == Some(true) {
        format!("{commit}-dirty")
    } else {
        commit
    }
}

#[cfg(feature = "app-runtime")]
fn git_working_tree_changes() -> Option<bool> {
    let output = std::process::Command::new("git")
        .args(["status", "--porcelain", "--untracked-files=all"])
        .output()
        .ok()?;
    output.status.success().then_some(!output.stdout.is_empty())
}

#[cfg(feature = "app-runtime")]
fn watch_git_identity() {
    for name in ["HEAD", "packed-refs"] {
        if let Some(path) = git_output(&["rev-parse", "--git-path", name]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    if let Some(reference) = git_output(&["symbolic-ref", "-q", "HEAD"]) {
        if let Some(path) = git_output(&["rev-parse", "--git-path", &reference]) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    watch_repository_sources();
}

#[cfg(feature = "app-runtime")]
fn watch_repository_sources() {
    let Some(root) = git_output(&["rev-parse", "--show-toplevel"]) else {
        return;
    };
    let output = std::process::Command::new("git")
        .current_dir(&root)
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
        ])
        .output()
        .unwrap_or_else(|error| panic!("Could not enumerate tracked release sources: {error}"));
    if !output.status.success() {
        panic!("Could not enumerate tracked release sources");
    }
    let mut directories = std::collections::BTreeSet::from([
        "src".to_owned(),
        "static".to_owned(),
        "src-tauri/src".to_owned(),
        "src-tauri/capabilities".to_owned(),
    ]);
    for encoded in output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
    {
        let relative = std::str::from_utf8(encoded)
            .unwrap_or_else(|_| panic!("Tracked release source paths must be valid UTF-8"));
        if relative.contains('\n') || relative.contains('\r') {
            panic!("Tracked release source paths must not contain line breaks");
        }
        println!("cargo:rerun-if-changed={root}/{relative}");
        let mut parent = std::path::Path::new(relative).parent();
        while let Some(directory) = parent {
            let encoded = directory.to_string_lossy();
            if encoded.is_empty() {
                break;
            }
            directories.insert(encoded.into_owned());
            parent = directory.parent();
        }
    }
    for relative in directories {
        println!("cargo:rerun-if-changed={root}/{relative}");
    }
}

#[cfg(feature = "app-runtime")]
fn is_commit(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_hexdigit())
}

fn configure_build_network() -> String {
    println!("cargo:rerun-if-env-changed=GROOT_BUILD_NETWORK");
    println!(
        "cargo:rustc-check-cfg=cfg(groot_network, values(\"regtest\", \"signet\", \"testnet4\", \"mainnet\", \"multi\"))"
    );
    let network = std::env::var("GROOT_BUILD_NETWORK").unwrap_or_else(|_| "regtest".to_owned());
    match network.as_str() {
        "regtest" | "signet" | "testnet4" | "mainnet" | "multi" => {}
        _ => panic!(
            "GROOT_BUILD_NETWORK must be exactly regtest, signet, testnet4, mainnet, or multi"
        ),
    }
    println!("cargo:rustc-cfg=groot_network=\"{network}\"");
    network
}

// Parser-only builds have no application, platform hooks, or release package.
// The application binary requires app-runtime and always retains the full guard.
#[cfg(not(feature = "app-runtime"))]
fn main() {
    println!("cargo:rustc-check-cfg=cfg(desktop)");
    println!("cargo:rustc-check-cfg=cfg(mobile)");
    configure_build_network();
}
