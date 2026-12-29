use glidefiles_core::archive::list_zip_dir;
use glidefiles_core::fs_ops::unique_dest_path;
use glidefiles_core::model::{format_bytes, sort_entries, EntryKind, FileEntry, SortColumn, SortDirection};
use glidefiles_core::search::matches_query;
use glidefiles_core::{FolderLoadEvent, FolderLoader, Location};
use std::io::Write;
use std::path::PathBuf;
use std::time::Duration;

fn dummy_entry(name: &str, is_dir: bool, size: u64, ext: &str) -> FileEntry {
    FileEntry {
        name: name.to_string(),
        path: PathBuf::from(name),
        kind: if is_dir {
            EntryKind::Directory
        } else {
            EntryKind::File
        },
        size,
        modified_epoch_secs: Some(1_700_000_000),
        extension: ext.to_string(),
        is_hidden: false,
        archive_root: None,
        archive_inner: None,
    }
}

#[test]
fn test_format_bytes() {
    assert_eq!(format_bytes(0), "0 B");
    assert_eq!(format_bytes(512), "512 B");
    assert_eq!(format_bytes(1024), "1.00 KB");
    assert_eq!(format_bytes(5 * 1024 * 1024), "5.00 MB");
}

#[test]
fn test_sort_dirs_first() {
    let mut entries = vec![
        dummy_entry("zebra.txt", false, 10, "txt"),
        dummy_entry("alpha", true, 0, ""),
        dummy_entry("beta.rs", false, 200, "rs"),
    ];
    sort_entries(&mut entries, SortColumn::Name, SortDirection::Ascending);
    assert_eq!(entries[0].name, "alpha");
    assert_eq!(entries[1].name, "beta.rs");
    assert_eq!(entries[2].name, "zebra.txt");

    sort_entries(&mut entries, SortColumn::Size, SortDirection::Descending);
    assert_eq!(entries[0].name, "alpha");
    assert_eq!(entries[1].name, "beta.rs");
    assert_eq!(entries[2].name, "zebra.txt");
}

#[test]
fn test_wildcard_query_matching() {
    assert!(matches_query("report_final.pdf", "report"));
    assert!(matches_query("report_final.pdf", "*.pdf"));
    assert!(matches_query("report_final.pdf", "report*pdf"));
    assert!(!matches_query("report_final.txt", "*.pdf"));
    assert!(matches_query("main.rs", ""));
}

#[test]
fn test_unique_dest_path_avoids_overwrite() {
    let dir = tempfile::tempdir().unwrap();
    let p1 = dir.path().join("notes.txt");
    std::fs::write(&p1, "hello").unwrap();
    let next = unique_dest_path(dir.path(), "notes.txt");
    assert_eq!(next.file_name().unwrap().to_str().unwrap(), "notes (1).txt");
}

#[test]
fn test_async_folder_loader() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("a.txt"), "abc").unwrap();
    std::fs::create_dir(dir.path().join("sub")).unwrap();

    let mut loader = FolderLoader::new();
    let id = loader.request_load(
        Location::Filesystem(dir.path().to_path_buf()),
        SortColumn::Name,
        SortDirection::Ascending,
    );

    let ev = loader.rx.recv_timeout(Duration::from_secs(5)).unwrap();
    match ev {
        FolderLoadEvent::Loaded {
            request_id,
            entries,
            ..
        } => {
            assert_eq!(request_id, id);
            assert_eq!(entries.len(), 2);
            assert_eq!(entries[0].name, "sub");
            assert_eq!(entries[1].name, "a.txt");
        }
        FolderLoadEvent::Error { message, .. } => panic!("unexpected error: {message}"),
    }
}

#[test]
fn test_zip_archive_browsing() {
    let dir = tempfile::tempdir().unwrap();
    let zip_path = dir.path().join("sample.zip");
    {
        let file = std::fs::File::create(&zip_path).unwrap();
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("hello.txt", opts).unwrap();
        zip.write_all(b"world").unwrap();
        zip.start_file("folder/nested.md", opts).unwrap();
        zip.write_all(b"# hi").unwrap();
        zip.finish().unwrap();
    }

    let root = list_zip_dir(&zip_path, "").unwrap();
    assert_eq!(root.len(), 2);
    assert!(root.iter().any(|e| e.name == "folder" && e.is_dir()));
    assert!(root.iter().any(|e| e.name == "hello.txt" && !e.is_dir()));

    let sub = list_zip_dir(&zip_path, "folder").unwrap();
    assert_eq!(sub.len(), 1);
    assert_eq!(sub[0].name, "nested.md");
}

#[test]
fn test_validate_entry_name() {
    use glidefiles_core::fs_ops::validate_entry_name;

    assert_eq!(validate_entry_name("notes.txt").unwrap(), "notes.txt");
    assert_eq!(validate_entry_name("  report  ").unwrap(), "report");
    assert!(validate_entry_name("").is_err());
    assert!(validate_entry_name("..").is_err());
    assert!(validate_entry_name("a/b").is_err());
    assert!(validate_entry_name("a\\b").is_err());
    assert!(validate_entry_name("C:\\Windows").is_err());
    assert!(validate_entry_name("CON").is_err());
    assert!(validate_entry_name("nul.txt").is_err());
    assert!(validate_entry_name("bad.").is_err());
}

#[test]
fn test_natural_sort_and_bulk_rename() {
    use glidefiles_core::compute_bulk_rename_name;

    let mut entries = vec![
        dummy_entry("file10.txt", false, 1, "txt"),
        dummy_entry("file2.txt", false, 1, "txt"),
        dummy_entry("file1.txt", false, 1, "txt"),
    ];
    sort_entries(&mut entries, SortColumn::Name, SortDirection::Ascending);
    assert_eq!(entries[0].name, "file1.txt");
    assert_eq!(entries[1].name, "file2.txt");
    assert_eq!(entries[2].name, "file10.txt");

    assert_eq!(
        compute_bulk_rename_name("photo_raw.png", false, "_raw", "", "trip_", "", Some(3)),
        "trip_photo_03.png"
    );
    assert_eq!(
        compute_bulk_rename_name("docs", true, "docs", "notes", "my_", "_v2", None),
        "my_notes_v2"
    );
}

#[test]
fn test_size_units_decimal_vs_binary() {
    use glidefiles_core::model::{format_bytes_with, SizeUnits};

    assert_eq!(format_bytes_with(1000, SizeUnits::Decimal), "1.00 KB");
    assert_eq!(format_bytes_with(1000, SizeUnits::Binary), "1000 B");
}

#[test]
fn test_atomic_copy_and_search_sync() {
    use glidefiles_core::fs_ops::copy_file_atomic;
    use glidefiles_core::search::search_dir_sync;
    use std::sync::atomic::AtomicBool;

    let dir = tempfile::tempdir().unwrap();
    let src = dir.path().join("source.bin");
    let dst = dir.path().join("sub").join("copied.bin");
    let payload = vec![42u8; 128 * 1024];
    std::fs::write(&src, &payload).unwrap();

    let cancel = AtomicBool::new(false);
    let mut reported = 0u64;
    let copied = copy_file_atomic(&src, &dst, &cancel, |n| reported += n).unwrap();
    assert_eq!(copied, payload.len() as u64);
    assert_eq!(reported, payload.len() as u64);
    assert_eq!(std::fs::read(&dst).unwrap(), payload);

    // Ensure node_modules is pruned during search_dir_sync.
    let nm = dir.path().join("node_modules");
    std::fs::create_dir_all(&nm).unwrap();
    std::fs::write(nm.join("ignored.bin"), b"x").unwrap();

    let hits = search_dir_sync(dir.path(), "*.bin", false, &cancel, 100);
    assert_eq!(hits.len(), 2);
    assert!(hits.iter().all(|h| !h.path.to_string_lossy().contains("node_modules")));

    let smart_hits = search_dir_sync(dir.path(), "ext:bin size:>100kb", false, &cancel, 100);
    assert_eq!(smart_hits.len(), 2);

    let miss_hits = search_dir_sync(dir.path(), "ext:bin size:<1kb", false, &cancel, 100);
    assert_eq!(miss_hits.len(), 0);
}
