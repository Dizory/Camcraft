//! Linux-runnable pins of the destination spelling and comparison rules.
//! Provenance: CamCraft’s post-job review and the existing file writer.

use super::*;

fn windows_path(path: &str) -> Option<String> {
    windows_link_units(&path.encode_utf16().collect::<Vec<_>>())
        .map(|path| String::from_utf16(&path).unwrap())
}

#[test]
fn the_typed_windows_name_keeps_trailing_dots_and_spaces() {
    for name in [r"C:\output\O1234.", r"\\server\share\O1234 "] {
        let typed = Path::new(name);
        assert_eq!(write_spelling(typed, None), typed);
    }
    let link = Link {
        written: PathBuf::from(r"C:\shared\O1234"),
        resolved: Some(PathBuf::from(r"\\?\C:\SHARED\O1234")),
        parent: None,
    };
    assert_eq!(write_spelling(Path::new("selected.nc"), Some(link)), Path::new(r"C:\shared\O1234"));
}

#[test]
fn windows_link_payloads_use_drive_or_unc_spelling_for_writes() {
    assert_eq!(windows_path(r"\\?\C:\output\O1234."), Some(r"C:\output\O1234.".into()));
    assert_eq!(windows_path(r"\\?\UNC\server\share\O1234 "), Some(r"\\server\share\O1234 ".into()));
    assert_eq!(windows_path(r"relative\O1234."), Some(r"relative\O1234.".into()));
    assert_eq!(windows_path(r"\\?\Volume{abc}\O1234"), None);
}

#[test]
fn missing_canonical_identity_uses_the_available_directory_identity() {
    assert!(available_identity_agrees(Some(&1), None));
    assert!(available_identity_agrees(None, Some(&1)));
    assert!(available_identity_agrees::<u8>(None, None));
    assert!(!available_identity_agrees(Some(&1), Some(&2)));
}

#[test]
fn generated_names_accept_case_aliases_only_when_the_filesystem_resolved_them() {
    let save = |case_alias| SavedLink { target: Err(io::ErrorKind::NotFound), case_alias, dos_alias: false };
    let mut links = Links::from([(OsString::from("JOB_01.NC"), save(false))]);
    assert!(matching_link(&links, OsStr::new("job_01.nc")).is_none());
    links.get_mut(OsStr::new("JOB_01.NC")).unwrap().case_alias = true;
    assert!(matching_link(&links, OsStr::new("job_01.nc")).is_some());
    links.insert(OsString::from("job_01.nc"), save(false));
    assert!(!matching_link(&links, OsStr::new("job_01.nc")).unwrap().case_alias);
}

#[test]
fn generated_unicode_and_dos_aliases_require_native_lookup_evidence() {
    let name = OsStr::new("ÉBAUCHE.NC");
    let mut links = Links::from([(name.to_owned(), SavedLink {
        target: Err(io::ErrorKind::NotFound), case_alias: false, dos_alias: false,
    })]);
    assert!(matching_link(&links, OsStr::new("ébauche.nc")).is_none());
    assert!(matching_link(&links, OsStr::new("ÉBAUCHE.NC.")).is_none());

    links.get_mut(name).unwrap().case_alias = true;
    assert!(matching_link(&links, OsStr::new("ébauche.nc")).is_some());
    assert!(matching_link(&links, OsStr::new("ébauche.nc.")).is_none());

    links.get_mut(name).unwrap().dos_alias = true;
    assert!(matching_link(&links, OsStr::new("ÉBAUCHE.NC.")).is_some());
    assert!(matching_link(&links, OsStr::new("ébauche.nc.")).is_some());
}
