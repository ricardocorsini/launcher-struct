use base64::{engine::general_purpose::STANDARD, Engine as _};
use ed25519_dalek::{Signer, SigningKey};
use launcher_core::{platform, storage, Catalog, Installed, Package, Trust};
use std::{collections::BTreeMap, env, fs, path::PathBuf, process::Command};

#[test]
#[ignore = "uses two real desktop installers and a graphical session on a disposable runner"]
fn whiteboard_install_update_remove() -> anyhow::Result<()> {
    let tmp = tempfile::tempdir()?;
    let root = tmp.path().join("apps");
    fs::create_dir(&root)?;
    let library = tmp.path().join("Biblioteca");
    fs::create_dir(&library)?;
    let lesson = library.join("Aula salva.wbs");
    let original = fs::read(env::var("WBS_FIXTURE")?)?;
    let catalog: Catalog = serde_json::from_str(include_str!("../../../catalog/bundled.json"))?;
    let app = catalog
        .apps
        .iter()
        .find(|p| p.id == "whiteboardstruct")
        .unwrap();
    // This key exists only in the isolated smoke test.
    let key = SigningKey::from_bytes(&[1; 32]);
    let trust = Trust {
        catalog_url: None,
        keys: BTreeMap::from([(
            "smoke".into(),
            STANDARD.encode(key.verifying_key().as_bytes()),
        )]),
        allowed_hosts: vec![],
    };
    let mut last = None;
    let candidate = env::var("WBS_VERSION")?;
    for (version, location) in [
        ("0.0.99", "WBS_PREVIOUS"),
        (candidate.as_str(), "WBS_CANDIDATE"),
    ] {
        let source = PathBuf::from(env::var(location)?);
        let mut asset = Package {
            platform: env::consts::OS.into(),
            arch: "x86_64".into(),
            kind: if cfg!(windows) { "nsis" } else { "appimage" }.into(),
            url: String::new(),
            size: fs::metadata(&source)?.len(),
            sha256: storage::digest(&source)?,
            signature: String::new(),
            key_id: "smoke".into(),
            min_launcher_version: "0.2.0".into(),
            executable: cfg!(windows).then(|| "whiteboard-struct.exe".into()),
        };
        asset.signature = STANDARD.encode(
            key.sign(asset.signed_message(&app.id, version).as_bytes())
                .to_bytes(),
        );
        asset.verify_signature(&trust, &app.id, version)?;
        let executable = platform::install(&source, &root, app, version, &asset)?;
        let item = Installed {
            app_id: app.id.clone(),
            name: app.name.clone(),
            version: version.into(),
            kind: asset.kind,
            root: root.to_string_lossy().into(),
            executable: executable.to_string_lossy().into(),
            executable_sha256: storage::digest(&executable)?,
            installed_at: chrono::Utc::now().to_rfc3339(),
            present: true,
            modified: false,
            previous_version: last.as_ref().map(|i: &Installed| i.version.clone()),
        };
        if last.is_none() {
            fs::write(&lesson, &original)?;
        }
        assert_eq!(fs::read(&lesson)?, original);
        let mut child = platform::launch(&item)?;
        let status = Command::new(env::var("WBS_PYTHON")?)
            .arg(env::var("WBS_PROBE")?)
            .arg(child.id().to_string())
            .arg(&executable)
            .arg(&lesson)
            .status()?;
        let _ = child.kill();
        let _ = child.wait();
        anyhow::ensure!(status.success(), "O quadro salvo não abriu em {version}");
        last = Some(item);
    }
    let installed = last.unwrap();
    platform::uninstall(&installed)?;
    assert!(!PathBuf::from(installed.executable).exists());
    assert_eq!(fs::read(&lesson)?, original);
    Ok(())
}
