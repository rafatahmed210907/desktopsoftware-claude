// End-to-end checks against the real filesystem (Windows-only parts).
use core_cleaner::quarantine::Quarantine;
use core_cleaner::{CleanTarget, FixedEnv, MIN_AGE, execute, now_ms, plan};

#[test]
fn plan_execute_restore_round_trip() {
    let root = std::env::temp_dir().join(format!("cleaner-e2e-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(root.join("nested")).unwrap();
    let a = root.join("a.tmp");
    let b = root.join("nested").join("b.log");
    std::fs::write(&a, b"aaaa").unwrap();
    std::fs::write(&b, b"bbbbbb").unwrap();

    let env = FixedEnv(vec![(
        "TEMP".to_owned(),
        root.to_string_lossy().to_string(),
    )]);
    let dry_run = plan(
        &env,
        CleanTarget::UserTemp,
        now_ms() + MIN_AGE.as_millis() as i64,
        &[],
    );
    assert_eq!(dry_run.files.len(), 2);

    let quarantine = Quarantine::new(root.join("q"));
    let report = execute(&dry_run, &quarantine, now_ms());
    assert_eq!(report.freed_bytes, 10);
    assert!(!a.exists() && !b.exists());

    for receipt in &report.receipts {
        let id = receipt.restore_id.clone().unwrap();
        quarantine
            .restore(&id, &core_cleaner::restorable(&env))
            .unwrap();
    }
    assert_eq!(std::fs::read(&a).unwrap(), b"aaaa");
    assert_eq!(std::fs::read(&b).unwrap(), b"bbbbbb");
    let _ = std::fs::remove_dir_all(root);
}

/// Between the preview and the click, a folder becomes a way to another one.
#[cfg(windows)]
#[test]
fn a_folder_replaced_after_the_preview_is_left_alone() {
    let base = std::env::temp_dir().join(format!("cleaner-swap-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let (root, outside) = (base.join("root"), base.join("outside"));
    std::fs::create_dir_all(root.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(root.join("sub").join("report.txt"), b"old").unwrap();
    std::fs::write(outside.join("report.txt"), b"keep me").unwrap();
    let temp = root.to_string_lossy().to_string();
    let env = FixedEnv(vec![("TEMP".to_owned(), temp)]);
    let later = now_ms() + MIN_AGE.as_millis() as i64;
    let preview = plan(&env, CleanTarget::UserTemp, later, &[]);
    assert_eq!(preview.files.len(), 1);
    std::fs::remove_dir_all(root.join("sub")).unwrap();
    let made = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(root.join("sub"))
        .arg(&outside)
        .output()
        .unwrap();
    assert!(made.status.success());
    let report = execute(&preview, &Quarantine::new(base.join("q")), now_ms());
    assert_eq!(report.freed_bytes, 0);
    assert_eq!(
        std::fs::read(outside.join("report.txt")).unwrap(),
        b"keep me"
    );
    let _ = std::fs::remove_dir(root.join("sub"));
    let _ = std::fs::remove_dir_all(base);
}

#[cfg(windows)]
#[test]
fn junction_inside_root_is_skipped() {
    let base = std::env::temp_dir().join(format!("cleaner-junction-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let root = base.join("root");
    let outside = base.join("outside");
    std::fs::create_dir_all(&root).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("precious.txt"), b"keep me").unwrap();

    let status = std::process::Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(root.join("link"))
        .arg(&outside)
        .status()
        .unwrap();
    if !status.success() {
        // Not permitted in this environment; nothing to assert.
        let _ = std::fs::remove_dir_all(base);
        return;
    }

    let env = FixedEnv(vec![(
        "TEMP".to_owned(),
        root.to_string_lossy().to_string(),
    )]);
    let dry_run = plan(
        &env,
        CleanTarget::UserTemp,
        now_ms() + MIN_AGE.as_millis() as i64,
        &[],
    );
    // The file behind the junction must never be planned.
    assert!(dry_run.files.iter().all(|f| !f.path.contains("precious")));
    assert!(
        dry_run
            .skipped
            .iter()
            .any(|s| s.reason == core_model::SkipReason::ReparsePoint)
    );
    assert!(outside.join("precious.txt").exists());

    let _ = std::fs::remove_dir_all(base);
}
