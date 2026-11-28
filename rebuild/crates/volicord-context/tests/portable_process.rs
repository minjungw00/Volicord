use rusqlite::Connection;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use tempfile::tempdir;
use volicord_context::{
    DeterministicIdGenerator, ErrorKind, FixedClock, OperationId, Store, TimestampMicros,
};

const MODE: &str = "VOLICORD_PORTABLE_PROCESS_MODE";
const STORE_PATH: &str = "VOLICORD_PORTABLE_PROCESS_STORE";
const BUNDLE_PATH: &str = "VOLICORD_PORTABLE_PROCESS_BUNDLE";
const PROJECT_BYTE: u8 = 71;

fn operation(value: u8) -> OperationId {
    OperationId::from_bytes([value; 16])
}

#[test]
fn failed_first_export_does_not_establish_a_base_or_create_a_managed_file(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let mut store = Store::open(root.path().join("context.sqlite3"))?;
    let project = store
        .create_project(operation(44), "First confirmed export")?
        .value;
    let parent = root.path().join("destination");
    let moved = root.path().join("moved");
    fs::create_dir(&parent)?;
    let missing = parent.join("never-installed.json");
    let checks = std::cell::Cell::new(0);
    assert_eq!(
        store
            .export_bundle_with_destination_check(project.id, &missing, |_| {
                checks.set(checks.get() + 1);
                if checks.get() == 2 {
                    fs::rename(&parent, &moved)?;
                    fs::create_dir(&parent)?;
                }
                Ok(())
            })
            .unwrap_err()
            .kind(),
        ErrorKind::StorageUnavailable
    );
    assert_eq!(checks.get(), 2);
    assert_eq!(fs::read_dir(&parent)?.count(), 0);
    assert_eq!(fs::read_dir(&moved)?.count(), 0);
    assert!(!missing.exists());
    let connection = Connection::open(store.path())?;
    let outstanding: u64 = connection.query_row(
        "SELECT count(*) FROM managed_bundle_publications",
        [],
        |row| row.get(0),
    )?;
    assert_eq!(outstanding, 0);
    drop(connection);
    fs::create_dir(&missing)?;

    // Change the canonical snapshot after the first attempt, then establish
    // the first real common base at a different destination.
    use volicord_context::{Availability, Principal, PrincipalKind, SourceDraft, SourcePayload};
    let source = |text: &str| SourceDraft {
        expected_project_revision: project.revision,
        payload: SourcePayload::CurrentHostUserTurn {
            host: "fixture".into(),
            session: "fixture".into(),
            turn: text.into(),
        },
        actor: Principal {
            kind: PrincipalKind::User,
            identity: "operator".into(),
        },
        observer: None,
        availability: Availability::Available,
    };
    let record = store
        .record_source(operation(45), project.id, source("Delete this fixture"))?
        .value;
    let authorization = store
        .record_source(
            operation(46),
            project.id,
            source("Remove the earlier record"),
        )?
        .value;
    let final_path = root.path().join("confirmed.json");
    let result = store.export_bundle(project.id, &final_path)?;
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&final_path)?)?;
    assert_eq!(
        value["payload"]["lineage"]["common_base_basis"],
        result.history_basis
    );
    fs::remove_dir(&missing)?;
    store.forget_source(operation(47), project.id, record.id, authorization.id)?;
    assert!(!missing.exists());
    Ok(())
}

#[test]
fn export_protects_the_live_store_and_its_aliases() -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let database = root.path().join("store.sqlite3");
    let mut store = Store::open(&database)?;
    let project = store
        .create_project(operation(48), "Protected store")?
        .value;
    let alias = root.path().join("canonical-alias.json");
    fs::hard_link(&database, &alias)?;
    for path in [&database, &alias, &root.path().join("store.sqlite3-wal")] {
        assert_eq!(
            store.export_bundle(project.id, path).unwrap_err().kind(),
            ErrorKind::InvalidInput
        );
    }
    assert_eq!(
        Store::open(&database)?
            .get_project(project.id)?
            .display_name,
        "Protected store"
    );
    Ok(())
}

#[test]
fn comparison_rejects_an_input_over_the_portable_byte_limit(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let store = Store::open(root.path().join("context.sqlite3"))?;
    let bundle = root.path().join("large.json");
    fs::File::create(&bundle)?.set_len((64 << 20) + 1)?;
    let error = store.compare_bundle(None, &bundle, None).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::InvalidInput);
    assert!(error.to_string().contains("67108864 byte limit"));
    Ok(())
}

#[test]
fn portable_process_helper() -> Result<(), Box<dyn std::error::Error>> {
    let Some(mode) = std::env::var_os(MODE) else {
        return Ok(());
    };
    let store_path = PathBuf::from(std::env::var_os(STORE_PATH).ok_or("missing store path")?);
    let bundle_path = PathBuf::from(std::env::var_os(BUNDLE_PATH).ok_or("missing bundle path")?);
    let mut store = Store::open(&store_path)?;
    match mode.to_str().ok_or("non-UTF8 mode")? {
        "publication" => {
            let error = store
                .export_bundle(
                    volicord_context::ProjectId::from_bytes([PROJECT_BYTE; 16]),
                    bundle_path,
                )
                .err()
                .ok_or("publication fault did not occur")?;
            assert_eq!(error.kind(), ErrorKind::StorageUnavailable);
        }
        "import" => {
            let error = store
                .import_bundle(operation(90), bundle_path)
                .err()
                .ok_or("import fault did not occur")?;
            assert_eq!(error.kind(), ErrorKind::TransactionFailure);
        }
        _ => return Err("unknown helper mode".into()),
    }
    Ok(())
}

fn run_helper(
    mode: &str,
    store: &PathBuf,
    bundle: &PathBuf,
) -> Result<(), Box<dyn std::error::Error>> {
    let output = Command::new(std::env::current_exe()?)
        .arg("--exact")
        .arg("portable_process_helper")
        .arg("--nocapture")
        .env(MODE, mode)
        .env(STORE_PATH, store)
        .env(BUNDLE_PATH, bundle)
        .output()?;
    if !output.status.success() {
        return Err(format!(
            "portable helper failed\nstdout:\n{}\nstderr:\n{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        )
        .into());
    }
    Ok(())
}

#[test]
fn process_faults_preserve_published_bundle_and_prior_import_state(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let source_path = root.path().join("source.sqlite3");
    let bundle_path = root.path().join("context.json");
    let mut source = Store::open_with(
        &source_path,
        DeterministicIdGenerator::new([[PROJECT_BYTE; 16]]),
        FixedClock::new(TimestampMicros::from_unix_micros(1_770_000_000_000_000)),
    )?;
    let project = source
        .create_project(operation(1), "Process portable")?
        .value;
    source.export_bundle(project.id, &bundle_path)?;
    let published = fs::read(&bundle_path)?;
    drop(source);
    let publication_lock = fs::File::open(root.path())?;
    rustix::fs::flock(&publication_lock, rustix::fs::FlockOperation::LockExclusive)?;
    run_helper("publication", &source_path, &bundle_path)?;
    assert_eq!(fs::read(&bundle_path)?, published);
    drop(publication_lock);

    let destination_path = root.path().join("destination.sqlite3");
    let mut destination = Store::open_with(
        &destination_path,
        DeterministicIdGenerator::new([[72; 16]]),
        FixedClock::new(TimestampMicros::from_unix_micros(1_770_000_000_000_000)),
    )?;
    let prior = destination
        .create_project(operation(2), "Prior process state")?
        .value;
    drop(destination);
    let connection = Connection::open(&destination_path)?;
    connection.execute_batch(
        "CREATE TRIGGER interrupt_bundle_import BEFORE INSERT ON projects
         BEGIN SELECT RAISE(ABORT, 'process interruption'); END;",
    )?;
    drop(connection);
    run_helper("import", &destination_path, &bundle_path)?;
    let destination = Store::open(&destination_path)?;
    assert_eq!(
        destination
            .get_project(project.id)
            .err()
            .ok_or("interrupted process import mutated state")?
            .kind(),
        ErrorKind::NotFound
    );
    assert_eq!(
        destination.get_project(prior.id)?.display_name,
        "Prior process state"
    );
    Ok(())
}

#[test]
fn export_preserves_unrelated_files_and_accepts_long_destination_names(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let mut store = Store::open(root.path().join("context.sqlite3"))?;
    let project = store
        .create_project(operation(19), "Publication names")?
        .value;
    let unrelated = root.path().join(".context.json.volicord-context.tmp");
    fs::write(&unrelated, b"unrelated data")?;
    store.export_bundle(project.id, &root.path().join("context.json"))?;
    assert_eq!(fs::read(&unrelated)?, b"unrelated data");
    let long = root.path().join("a".repeat(248));
    store.export_bundle(project.id, &long)?;
    assert!(long.is_file());
    Ok(())
}

#[test]
fn all_bundle_consumers_reject_unpublished_temporary_candidates(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let mut store = Store::open(root.path().join("storage.sqlite3"))?;
    let project = store
        .create_project(operation(10), "Portable review")?
        .value;
    let published = root.path().join("context.json");
    store.export_bundle(project.id, &published)?;
    let temporary = root.path().join(".context.json.volicord-context.tmp");
    fs::copy(published, &temporary)?;
    let import = store.import_bundle(operation(11), &temporary).unwrap_err();
    let compare = store.compare_bundle(None, &temporary, None).unwrap_err();
    let merge = store
        .merge_bundle(operation(12), None, &temporary, None, None)
        .unwrap_err();
    assert_eq!(import.kind(), ErrorKind::InvalidInput);
    assert_eq!(compare.kind(), import.kind());
    assert_eq!(merge.kind(), import.kind());
    Ok(())
}

#[cfg(target_os = "linux")]
#[test]
fn portable_inputs_refuse_staging_aliases_and_special_files(
) -> Result<(), Box<dyn std::error::Error>> {
    use std::os::unix::fs::symlink;
    let root = tempdir()?;
    let mut store = Store::open(root.path().join("local.sqlite3"))?;
    let project = store.create_project(operation(15), "Input checks")?.value;
    let bundle = root.path().join("bundle.json");
    store.export_bundle(project.id, &bundle)?;
    let staged = root.path().join(".bundle.json.volicord-context.tmp");
    fs::copy(&bundle, &staged)?;
    let alias = root.path().join("alias.json");
    symlink(&staged, &alias)?;
    assert_eq!(
        store.compare_bundle(None, &alias, None).unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
    let fifo = root.path().join("fifo.json");
    let status = Command::new("mkfifo").arg(&fifo).status()?;
    assert!(status.success());
    assert_eq!(
        store.compare_bundle(None, &fifo, None).unwrap_err().kind(),
        ErrorKind::InvalidInput
    );
    Ok(())
}

#[test]
fn export_preserves_the_visible_effect_and_recovers_management_after_retry(
) -> Result<(), Box<dyn std::error::Error>> {
    let root = tempdir()?;
    let db = root.path().join("local.sqlite3");
    let mut store = Store::open(&db)?;
    let project = store
        .create_project(operation(18), "Publication checks")?
        .value;
    let connection = Connection::open(&db)?;
    connection.execute_batch(
        "CREATE TRIGGER deny_path BEFORE INSERT ON managed_bundle_paths
         BEGIN SELECT RAISE(ABORT, 'path unavailable'); END;",
    )?;
    let bundle = root.path().join("bundle.json");
    assert!(store.export_bundle(project.id, &bundle).is_err());
    assert!(!bundle.exists());
    connection.execute_batch(
        "DROP TRIGGER deny_path;
        CREATE TRIGGER deny_confirmation BEFORE UPDATE ON managed_bundle_publications
        WHEN NEW.pending_digest IS NULL
        BEGIN SELECT RAISE(ABORT, 'confirmation unavailable'); END;",
    )?;
    let failure = store.export_bundle(project.id, &bundle).unwrap_err();
    assert_eq!(failure.kind(), ErrorKind::RepairRequired);
    assert!(failure.to_string().contains("bundle published"));
    assert_eq!(
        store.compare_bundle(None, &bundle, None)?.project_id,
        project.id
    );
    let pending: Option<String> = connection.query_row(
        "SELECT pending_digest FROM managed_bundle_publications",
        [],
        |row| row.get(0),
    )?;
    assert!(pending.is_some());
    connection.execute_batch("DROP TRIGGER deny_confirmation")?;
    let previous = fs::read(&bundle)?;
    store.export_bundle(project.id, &bundle)?;
    assert_eq!(fs::read(bundle)?, previous);
    let confirmed: (Option<String>, Option<String>) = connection.query_row(
        "SELECT pending_digest, published_digest FROM managed_bundle_publications",
        [],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )?;
    assert_eq!(confirmed, (None, pending));
    Ok(())
}
