//! Native-only authentication for the standard macOS Testnet4 node.
use super::*;

const TESTNET4_RPC_URL: &str = "http://127.0.0.1:48332";
#[cfg(any(unix, test))]
const MAX_COOKIE_BYTES: u64 = 4_096;
#[cfg(any(unix, test))]
const COOKIE_USERNAME: &str = "__cookie__";

pub(super) fn supports_testnet4_cookie(network: Network, macos: bool, mobile: bool) -> bool {
    network == Network::Testnet4 && macos && !mobile
}

pub(super) fn validate_testnet4_cookie_endpoint(
    config: &CoreNodeConfig,
    network: Network,
    macos: bool,
    mobile: bool,
) -> ApiResult<()> {
    if !supports_testnet4_cookie(network, macos, mobile)
        || config.auth != RpcAuthMode::Cookie
        || !matches!(&config.backend, ChainBackend::LocalCore { .. })
    {
        return Err(unsupported_cookie());
    }
    config
        .validate_supported()
        .map_err(network_config_api_error)?;
    let ChainBackend::LocalCore { url } = &config.backend else {
        return Err(unsupported_cookie());
    };
    if url != TESTNET4_RPC_URL && url != "http://127.0.0.1:48332/" {
        return Err(api_error(
            "invalid_node_config",
            "Automatic Testnet4 authentication uses http://127.0.0.1:48332. Choose username and password for a custom local node.",
        ));
    }
    Ok(())
}

fn unsupported_cookie() -> ApiError {
    api_error(
        "invalid_node_config",
        "Automatic cookie authentication is available for isolated Regtest nodes and the standard local Testnet4 node on macOS. Choose protected RPC credentials for other connections.",
    )
}

fn unavailable_cookie() -> ApiError {
    api_error(
        "network_unavailable",
        "Groot cannot read the local Testnet4 authentication cookie. Start Bitcoin Core with its standard Testnet4 data directory, or choose username and password for a custom node.",
    )
}

fn invalid_cookie() -> ApiError {
    api_error(
        "invalid_node_config",
        "The local Testnet4 authentication cookie is not a valid private cookie file. Check Bitcoin Core or choose username and password.",
    )
}

#[cfg(test)]
fn standard_testnet4_cookie_path(home: &Path) -> ApiResult<PathBuf> {
    if !home.is_absolute() {
        return Err(invalid_cookie());
    }
    Ok(home
        .join("Library")
        .join("Application Support")
        .join("Bitcoin")
        .join("testnet4")
        .join(".cookie"))
}

#[cfg(unix)]
pub(super) fn read_standard_testnet4_cookie(home: &Path) -> ApiResult<Zeroizing<String>> {
    use std::os::unix::fs::OpenOptionsExt;

    if !home.is_absolute() {
        return Err(invalid_cookie());
    }
    let directory_flags = libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK;
    let mut directory = OpenOptions::new()
        .read(true)
        .custom_flags(directory_flags)
        .open(home)
        .map_err(cookie_open_error)?;
    // Keep each directory descriptor while opening its fixed child. Replacing
    // a pathname with a symlink cannot redirect this anchored no-follow walk.
    for part in [c"Library", c"Application Support", c"Bitcoin", c"testnet4"] {
        directory = open_cookie_child(&directory, part, directory_flags)?;
    }
    let file = open_cookie_child(&directory, c".cookie", libc::O_NOFOLLOW | libc::O_NONBLOCK)?;
    read_cookie_file(file)
}

#[cfg(unix)]
fn open_cookie_child(parent: &File, name: &std::ffi::CStr, flags: i32) -> ApiResult<File> {
    use std::os::fd::{AsRawFd, FromRawFd};

    // SAFETY: parent is an owned open directory, name is a fixed NUL-terminated
    // component, and O_CREAT is absent so no variadic mode argument is needed.
    let descriptor = unsafe {
        libc::openat(
            parent.as_raw_fd(),
            name.as_ptr(),
            libc::O_RDONLY | libc::O_CLOEXEC | flags,
        )
    };
    if descriptor < 0 {
        return Err(cookie_open_error(std::io::Error::last_os_error()));
    }
    // SAFETY: openat returned a fresh descriptor; File takes unique ownership.
    Ok(unsafe { File::from_raw_fd(descriptor) })
}

#[cfg(unix)]
fn cookie_open_error(error: std::io::Error) -> ApiError {
    match error.raw_os_error() {
        Some(libc::ELOOP | libc::ENOTDIR) => invalid_cookie(),
        _ => unavailable_cookie(),
    }
}

#[cfg(unix)]
fn read_cookie_file(file: File) -> ApiResult<Zeroizing<String>> {
    use std::os::unix::fs::MetadataExt;

    // O_NONBLOCK also makes a hostile FIFO fail the regular-file check without
    // blocking. fstat and the bounded read use this same no-follow descriptor.
    let metadata = file.metadata().map_err(|_| unavailable_cookie())?;
    // SAFETY: geteuid has no pointer arguments and only reads process identity.
    let owner = unsafe { libc::geteuid() };
    validate_cookie_metadata(
        metadata.is_file(),
        metadata.uid(),
        owner,
        metadata.mode(),
        metadata.len(),
    )?;
    let mut encoded = Zeroizing::new(String::new());
    file.take(MAX_COOKIE_BYTES + 1)
        .read_to_string(&mut encoded)
        .map_err(|_| invalid_cookie())?;
    if encoded.len() as u64 > MAX_COOKIE_BYTES {
        return Err(invalid_cookie());
    }
    validate_cookie_contents(&encoded)?;
    Ok(encoded)
}

#[cfg(not(unix))]
pub(super) fn read_standard_testnet4_cookie(_home: &Path) -> ApiResult<Zeroizing<String>> {
    Err(unsupported_cookie())
}

#[cfg(any(unix, test))]
fn validate_cookie_metadata(
    regular: bool,
    uid: u32,
    expected_uid: u32,
    mode: u32,
    length: u64,
) -> ApiResult<()> {
    if !regular
        || uid != expected_uid
        || mode & 0o177 != 0
        || mode & 0o400 == 0
        || length == 0
        || length > MAX_COOKIE_BYTES
    {
        return Err(invalid_cookie());
    }
    Ok(())
}

#[cfg(any(unix, test))]
fn validate_cookie_contents(encoded: &str) -> ApiResult<()> {
    let cookie = encoded.trim_end_matches(['\r', '\n']);
    let Some((username, password)) = cookie.split_once(':') else {
        return Err(invalid_cookie());
    };
    if username != COOKIE_USERNAME
        || password.is_empty()
        || password.len() > MAX_CREDENTIAL_BYTES
        || !password
            .bytes()
            .all(|byte| byte.is_ascii_graphic() && byte != b':')
    {
        return Err(invalid_cookie());
    }
    Ok(())
}

pub(super) fn testnet4_cookie_client(
    app: &AppHandle,
    config: &CoreNodeConfig,
    timeout: Duration,
) -> ApiResult<Client> {
    // Reject the network, platform and endpoint before resolving any path or
    // opening a file. Neither the path nor the cookie is supplied by IPC.
    validate_testnet4_cookie_endpoint(config, network(), cfg!(target_os = "macos"), cfg!(mobile))?;
    let home = app.path().home_dir().map_err(|_| unavailable_cookie())?;
    let encoded = read_standard_testnet4_cookie(&home)?;
    let cookie = encoded.trim_end_matches(['\r', '\n']);
    let (username, password) = cookie.split_once(':').ok_or_else(invalid_cookie)?;
    build_rpc_client_with_credentials(
        TESTNET4_RPC_URL,
        Some(username),
        Some(password),
        None,
        timeout,
    )
}

// Commit the new public route before deleting its former encrypted password.
// If an atomic writer fails before or after rename, the old encrypted secret
// remains available. A committed Cookie config never reads that stale secret.
pub(super) fn save_cookie_config(
    config_path: &Path,
    secret_path: &Path,
    config: &CoreNodeConfig,
) -> ApiResult<()> {
    save_cookie_config_with(config_path, secret_path, config, write_private_json)
}

fn save_cookie_config_with(
    config_path: &Path,
    secret_path: &Path,
    config: &CoreNodeConfig,
    write: impl FnOnce(&Path, &CoreNodeConfig) -> ApiResult<()>,
) -> ApiResult<()> {
    write(config_path, config)?;
    if secret_path.exists() {
        fs::remove_file(secret_path).map_err(internal)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(url: &str) -> CoreNodeConfig {
        CoreNodeConfig {
            backend: ChainBackend::LocalCore {
                url: url.to_owned(),
            },
            auth: RpcAuthMode::Cookie,
            username: None,
            tor_proxy: None,
        }
    }

    #[test]
    fn testnet4_cookie_policy_rejects_every_other_network_platform_and_route() {
        let local = config(TESTNET4_RPC_URL);
        for network in [
            Network::Bitcoin,
            Network::Regtest,
            Network::Signet,
            Network::Testnet,
        ] {
            assert!(validate_testnet4_cookie_endpoint(&local, network, true, false).is_err());
        }
        for (macos, mobile) in [(false, false), (true, true), (false, true)] {
            assert!(
                validate_testnet4_cookie_endpoint(&local, Network::Testnet4, macos, mobile)
                    .is_err()
            );
        }
        for url in [TESTNET4_RPC_URL, "http://127.0.0.1:48332/"] {
            validate_testnet4_cookie_endpoint(&config(url), Network::Testnet4, true, false)
                .unwrap();
        }
        for url in [
            "http://localhost:48332",
            "http://[::1]:48332",
            "http://127.0.0.1:8332",
            "http://127.0.0.1:48332/wallet/example",
            "http://127.0.0.1:48332/?x=1",
            "http://127.0.0.1:48332/#x",
            "http://user:secret@127.0.0.1:48332",
            "https://127.0.0.1:48332",
            "http://127.1:48332",
            "http://2130706433:48332",
            "http://192.0.2.1:48332",
        ] {
            assert!(
                validate_testnet4_cookie_endpoint(&config(url), Network::Testnet4, true, false)
                    .is_err(),
                "{url}"
            );
        }
        let mut remote = local.clone();
        remote.backend = ChainBackend::RemoteCore {
            url: TESTNET4_RPC_URL.into(),
        };
        assert!(
            validate_testnet4_cookie_endpoint(&remote, Network::Testnet4, true, false).is_err()
        );
        let mut manual = local.clone();
        manual.auth = RpcAuthMode::UserPass;
        manual.username = Some("synthetic".into());
        assert!(
            validate_testnet4_cookie_endpoint(&manual, Network::Testnet4, true, false).is_err()
        );
        let mut proxy = local;
        proxy.tor_proxy = Some("127.0.0.1:9050".into());
        assert!(validate_testnet4_cookie_endpoint(&proxy, Network::Testnet4, true, false).is_err());
    }

    #[test]
    fn unsaved_public_profiles_require_explicit_cookie_setup() {
        assert_eq!(
            default_node_config().auth,
            if is_regtest() {
                RpcAuthMode::Cookie
            } else {
                RpcAuthMode::UserPass
            }
        );
    }

    #[test]
    fn testnet4_cookie_metadata_and_contents_are_bounded_and_private() {
        for mode in [0o400, 0o600] {
            validate_cookie_metadata(true, 100, 100, mode, 75).unwrap();
        }
        for (regular, uid, mode, length) in [
            (false, 100, 0o600, 75),
            (true, 101, 0o600, 75),
            (true, 100, 0o640, 75),
            (true, 100, 0o604, 75),
            (true, 100, 0o700, 75),
            (true, 100, 0o000, 75),
            (true, 100, 0o600, 0),
            (true, 100, 0o600, MAX_COOKIE_BYTES + 1),
        ] {
            assert!(validate_cookie_metadata(regular, uid, 100, mode, length).is_err());
        }
        validate_cookie_contents("__cookie__:synthetic-cookie\n").unwrap();
        for value in [
            "",
            "other:secret",
            "__cookie__:",
            "__cookie__:with:colon",
            "__cookie__:has space",
            "__cookie__:has\nline",
            "__cookie__:secret\0",
        ] {
            assert!(validate_cookie_contents(value).is_err());
        }
        assert!(validate_cookie_contents(&format!(
            "__cookie__:{}",
            "a".repeat(MAX_CREDENTIAL_BYTES + 1)
        ))
        .is_err());
        assert!(standard_testnet4_cookie_path(Path::new("relative")).is_err());
    }

    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let home =
                std::env::temp_dir().join(format!("groot-testnet4-cookie-{}", Uuid::new_v4()));
            fs::create_dir_all(
                standard_testnet4_cookie_path(&home)
                    .unwrap()
                    .parent()
                    .unwrap(),
            )
            .unwrap();
            Self(home)
        }
        fn path(&self) -> PathBuf {
            standard_testnet4_cookie_path(&self.0).unwrap()
        }
        #[cfg(unix)]
        fn write(&self, value: &[u8]) {
            use std::os::unix::fs::PermissionsExt;
            fs::write(self.path(), value).unwrap();
            fs::set_permissions(self.path(), fs::Permissions::from_mode(0o600)).unwrap();
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            fs::remove_dir_all(&self.0).unwrap();
        }
    }

    #[cfg(unix)]
    #[test]
    fn standard_testnet4_cookie_is_reread_after_rotation_without_rewriting_it() {
        let fixture = Fixture::new();
        fixture.write(b"__cookie__:first-synthetic-token\n");
        let original = fs::read(fixture.path()).unwrap();
        assert_eq!(
            read_standard_testnet4_cookie(&fixture.0).unwrap().as_str(),
            "__cookie__:first-synthetic-token\n"
        );
        assert_eq!(fs::read(fixture.path()).unwrap(), original);
        fixture.write(b"__cookie__:second-synthetic-token\n");
        assert_eq!(
            read_standard_testnet4_cookie(&fixture.0).unwrap().as_str(),
            "__cookie__:second-synthetic-token\n"
        );
    }

    #[cfg(unix)]
    #[test]
    fn standard_testnet4_cookie_rejects_missing_malformed_large_or_public_files() {
        use std::os::unix::fs::PermissionsExt;
        let fixture = Fixture::new();
        assert_eq!(
            read_standard_testnet4_cookie(&fixture.0).unwrap_err().code,
            "network_unavailable"
        );
        for value in [
            b"not-a-cookie".as_slice(),
            b"__cookie__:\xff".as_slice(),
            &vec![b'x'; MAX_COOKIE_BYTES as usize + 1],
        ] {
            fixture.write(value);
            assert_eq!(
                read_standard_testnet4_cookie(&fixture.0).unwrap_err().code,
                "invalid_node_config"
            );
        }
        fixture.write(b"__cookie__:synthetic");
        fs::set_permissions(fixture.path(), fs::Permissions::from_mode(0o644)).unwrap();
        assert_eq!(
            read_standard_testnet4_cookie(&fixture.0).unwrap_err().code,
            "invalid_node_config"
        );
    }

    #[cfg(unix)]
    #[test]
    fn standard_testnet4_cookie_rejects_symlinks_directories_and_fifo_without_blocking() {
        use std::{
            ffi::CString,
            os::unix::{ffi::OsStrExt, fs::symlink},
        };
        let fixture = Fixture::new();
        let external = fixture.0.join("not-the-cookie");
        fs::write(&external, "__cookie__:synthetic").unwrap();
        symlink(&external, fixture.path()).unwrap();
        assert!(read_standard_testnet4_cookie(&fixture.0).is_err());
        fs::remove_file(fixture.path()).unwrap();
        fs::create_dir(fixture.path()).unwrap();
        assert!(read_standard_testnet4_cookie(&fixture.0).is_err());
        fs::remove_dir(fixture.path()).unwrap();
        let name = CString::new(fixture.path().as_os_str().as_bytes()).unwrap();
        // SAFETY: name is a valid NUL-terminated owned pathname; this creates a test FIFO only.
        assert_eq!(unsafe { libc::mkfifo(name.as_ptr(), 0o600) }, 0);
        let start = Instant::now();
        assert!(read_standard_testnet4_cookie(&fixture.0).is_err());
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    #[cfg(unix)]
    #[test]
    fn standard_testnet4_cookie_does_not_follow_a_symlinked_chain_directory() {
        use std::os::unix::fs::symlink;
        let fixture = Fixture::new();
        let chain = fixture.path().parent().unwrap().to_path_buf();
        let other = fixture.0.join("other-chain");
        fs::rename(&chain, &other).unwrap();
        symlink(&other, &chain).unwrap();
        assert_eq!(
            read_standard_testnet4_cookie(&fixture.0).unwrap_err().code,
            "invalid_node_config"
        );
    }

    #[cfg(unix)]
    #[test]
    fn held_directory_walk_cannot_be_redirected_by_parent_symlink_replacement() {
        use std::os::unix::fs::{symlink, OpenOptionsExt};
        let fixture = Fixture::new();
        fixture.write(b"__cookie__:original-synthetic-token");
        let bitcoin = fixture.0.join("Library/Application Support/Bitcoin");
        let flags = libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK;
        let held = OpenOptions::new()
            .read(true)
            .custom_flags(flags)
            .open(&bitcoin)
            .unwrap();
        let replacement = Fixture::new();
        replacement.write(b"__cookie__:replacement-synthetic-token");
        fs::rename(&bitcoin, fixture.0.join("original-bitcoin")).unwrap();
        symlink(
            replacement.0.join("Library/Application Support/Bitcoin"),
            &bitcoin,
        )
        .unwrap();
        let chain = open_cookie_child(&held, c"testnet4", flags).unwrap();
        let file =
            open_cookie_child(&chain, c".cookie", libc::O_NOFOLLOW | libc::O_NONBLOCK).unwrap();
        assert_eq!(
            read_cookie_file(file).unwrap().as_str(),
            "__cookie__:original-synthetic-token"
        );
        assert!(read_standard_testnet4_cookie(&fixture.0).is_err());
    }

    #[cfg(unix)]
    #[test]
    fn private_cookie_transport_still_rejects_wrong_chain_and_genesis_before_config_save() {
        use std::{net::TcpListener, thread};

        fn serve(results: Vec<serde_json::Value>) -> (String, thread::JoinHandle<()>) {
            let listener = TcpListener::bind("127.0.0.1:0").unwrap();
            let endpoint = format!("http://{}", listener.local_addr().unwrap());
            let handle = thread::spawn(move || {
                for result in results {
                    let (mut stream, _) = listener.accept().unwrap();
                    let mut request = [0; 4096];
                    let received = stream.read(&mut request).unwrap();
                    let header = format!(
                        "Authorization: Basic {}",
                        BASE64.encode("__cookie__:synthetic-rpc-token")
                    );
                    assert!(String::from_utf8_lossy(&request[..received]).contains(&header));
                    let body = serde_json::json!({
                        "result": result,
                        "error": null,
                        "id": "groot"
                    })
                    .to_string();
                    write!(
                        stream,
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                        body.len()
                    )
                    .unwrap();
                }
            });
            (endpoint, handle)
        }

        fn blockchain_info(chain: Network) -> serde_json::Value {
            let chain = match chain {
                Network::Bitcoin => "main",
                Network::Testnet => "test",
                Network::Testnet4 => "testnet4",
                Network::Signet => "signet",
                Network::Regtest => "regtest",
            };
            serde_json::json!({
                "chain": chain, "blocks": 1, "headers": 1,
                "bestblockhash": "0f9188f13cb7b2c71f2a335e3a4fc328bf5beb436012afca590b1a11466e2206",
                "difficulty": 1.0, "mediantime": 1, "verificationprogress": 1.0,
                "initialblockdownload": false, "chainwork": "00", "size_on_disk": 1,
                "pruned": false, "softforks": {}, "warnings": []
            })
        }

        let fixture = Fixture::new();
        fixture.write(b"__cookie__:synthetic-rpc-token\n");
        let config_path = fixture.0.join("node.json");
        let secret_path = fixture.0.join("node-secret.json");
        fs::write(&config_path, b"previous-working-config").unwrap();
        fs::write(&secret_path, b"previous-encrypted-secret").unwrap();
        let wrong = if network() == Network::Bitcoin {
            Network::Regtest
        } else {
            Network::Bitcoin
        };
        for responses in [
            vec![blockchain_info(wrong)],
            vec![
                blockchain_info(network()),
                serde_json::to_value(genesis_block(wrong).block_hash()).unwrap(),
            ],
        ] {
            let (endpoint, server) = serve(responses);
            let encoded = read_standard_testnet4_cookie(&fixture.0).unwrap();
            let (username, password) = encoded.trim().split_once(':').unwrap();
            // Only this synthetic transport fixture uses an ephemeral port;
            // production automatic discovery accepts the fixed endpoint above.
            let client = build_rpc_client_with_credentials(
                &endpoint,
                Some(username),
                Some(password),
                None,
                NODE_HEALTH_RPC_TIMEOUT,
            )
            .unwrap();
            let result = checked_node_status(&client, config(TESTNET4_RPC_URL)).and_then(|_| {
                save_cookie_config(&config_path, &secret_path, &config(TESTNET4_RPC_URL))
            });
            assert_eq!(result.unwrap_err().code, "wrong_network");
            server.join().unwrap();
            assert_eq!(fs::read(&config_path).unwrap(), b"previous-working-config");
            assert_eq!(
                fs::read(&secret_path).unwrap(),
                b"previous-encrypted-secret"
            );
        }
    }

    #[test]
    fn cookie_transition_preserves_old_credentials_when_config_commit_fails() {
        let fixture = Fixture::new();
        let config_path = fixture.0.join("node.json");
        let secret_path = fixture.0.join("node-secret.json");
        fs::write(&config_path, b"old-node-config").unwrap();
        fs::write(&secret_path, b"synthetic-old-encrypted-secret").unwrap();
        for after_rename in [false, true] {
            let result = save_cookie_config_with(
                &config_path,
                &secret_path,
                &config(TESTNET4_RPC_URL),
                |path, _| {
                    if after_rename {
                        fs::write(path, b"committed-cookie-config").unwrap();
                    }
                    Err(internal("synthetic config commit failure"))
                },
            );
            assert!(result.is_err());
            assert_eq!(
                fs::read(&secret_path).unwrap(),
                b"synthetic-old-encrypted-secret"
            );
            if !after_rename {
                assert_eq!(fs::read(&config_path).unwrap(), b"old-node-config");
            }
        }
        save_cookie_config(&config_path, &secret_path, &config(TESTNET4_RPC_URL)).unwrap();
        assert!(!secret_path.exists());
        let saved: CoreNodeConfig =
            serde_json::from_slice(&fs::read(config_path).unwrap()).unwrap();
        assert_eq!(saved, config(TESTNET4_RPC_URL));
        // A first setup or subsequent Cookie save has no former secret.
        save_cookie_config(
            &fixture.0.join("node.json"),
            &secret_path,
            &config(TESTNET4_RPC_URL),
        )
        .unwrap();
    }
}
