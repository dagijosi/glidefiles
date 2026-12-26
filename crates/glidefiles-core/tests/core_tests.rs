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
