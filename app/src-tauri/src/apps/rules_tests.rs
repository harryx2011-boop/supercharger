use super::*;
use std::path::PathBuf;

const ONE: &str = r#"{"name":"Microsoft.BingNews","fullName":"Microsoft.BingNews_4.55.62231.0_x64__8wekyb3d8bbwe","family":"Microsoft.BingNews_8wekyb3d8bbwe","publisher":"CN=Microsoft Corporation, O=Microsoft Corporation, L=Redmond, S=Washington, C=US","version":"4.55.62231.0","location":"C:\\Program Files\\WindowsApps\\Microsoft.BingNews_4.55.62231.0_x64__8wekyb3d8bbwe","display":"News"}"#;

fn listing() -> String {
    let row = |name: &str, display: &str| {
        format!(r#"{{"name":"{name}","fullName":"{name}_1.0.0.0_x64__abc","family":"{name}_abc","publisher":"CN=Someone","version":"1.0.0.0","location":"C:\\Program Files\\WindowsApps\\{name}_1.0.0.0_x64__abc","display":{display}}}"#)
    };
    format!(
        "[{},{},{},{}]",
        row("Microsoft.WindowsStore", "null"),
        row("Contoso.Widget", r#""Widget""#),
        row("Microsoft.GamingApp", "null"),
        row("Microsoft.Getstarted", r#""""#)
    )
}

fn roots() -> Vec<PathBuf> {
    vec![PathBuf::from(r"C:\Program Files\WindowsApps"), PathBuf::from(r"C:\Windows\SystemApps")]
}

#[test]
fn s21_parses_an_array_a_single_object_and_nothing() {
    assert_eq!(parse("", known()).unwrap(), vec![]);
    let one = parse(ONE, known()).unwrap();
    assert_eq!(one.len(), 1);
    assert_eq!(one[0].display, "News", "the Start menu name wins");
    assert_eq!(one[0].publisher, "Microsoft Corporation");
    assert_eq!(one[0].tag, Some(Tag::Safe));
    assert_eq!(parse(&listing(), known()).unwrap().len(), 4);
    assert!(parse("{not json", known()).is_err());
}

#[test]
fn s22_tags_come_from_the_catalog_and_sort_safe_first() {
    let apps = parse(&listing(), known()).unwrap();
    let order: Vec<(&str, Option<Tag>)> = apps.iter().map(|a| (a.name.as_str(), a.tag)).collect();
    assert_eq!(
        order,
        [
            ("Microsoft.Getstarted", Some(Tag::Safe)),
            ("Microsoft.GamingApp", Some(Tag::Caution)),
            ("Contoso.Widget", None),
            ("Microsoft.WindowsStore", Some(Tag::LeaveOn)),
        ]
    );
    assert_eq!(apps[0].display, "Tips", "an empty Start name falls back to the catalog name");
    assert_eq!(apps[2].display, "Widget");
    assert!(apps[2].why.is_none());
}

#[test]
fn s23_remove_refuses_anything_but_a_package_name() {
    assert!(remove_script(&["a';Remove-Item C:\\ -Recurse;'"]).is_err());
    assert!(remove_script(&["Contoso.App_1.0_x64__abc", "has space"]).is_err());
    assert!(!valid_id("") && !valid_id(&"a".repeat(256)));
    let s = remove_script(&["Contoso.App_1.0_x64__abc", "Microsoft.Todos_2.1~x"]).unwrap();
    assert!(s.contains("@('Contoso.App_1.0_x64__abc','Microsoft.Todos_2.1~x')"), "{s}");
    assert!(s.contains("Remove-AppxPackage -Package $p") && !s.contains("-AllUsers"), "this user only");
}

#[test]
fn s24_restore_registers_only_install_folders() {
    let r = roots();
    let r: Vec<&Path> = r.iter().map(|p| p.as_path()).collect();
    let ok = r"C:\Program Files\WindowsApps\Microsoft.Todos_2.1_x64__8wekyb3d8bbwe";
    assert!(valid_location(ok, &r));
    assert!(valid_location(r"c:\windows\systemapps\Microsoft.Windows.Search_cw5n1h2txyewy", &r), "any case");
    for bad in [r"C:\Users\me\evil", r"C:\Program Files\WindowsApps", r"C:\Program Files\WindowsApps\..\..\evil", r"C:\Program Files\WindowsApps\x';calc;'", "C:\\Program Files\\WindowsApps\\x\u{2019};calc;\u{2019}", r"C:\Program Files\WindowsApps\a$(calc)", r"C:\Program Files\WindowsAppsX\y"] {
        assert!(!valid_location(bad, &r), "{bad}");
        assert!(restore_script(&[bad], &r).is_err());
    }
    let s = restore_script(&[ok], &r).unwrap();
    assert!(s.contains("Add-AppxPackage -Register (Join-Path $p 'AppxManifest.xml') -DisableDevelopmentMode"), "{s}");
}

#[test]
fn outcomes_read_one_or_many() {
    assert_eq!(outcomes(r#"{"id":"a","ok":true,"message":""}"#).unwrap().len(), 1);
    let many = outcomes(r#"[{"id":"a","ok":true,"message":""},{"id":"b","ok":false,"message":"in use"}]"#).unwrap();
    assert_eq!(many[1], Outcome { id: "b".into(), ok: false, message: "in use".into() });
}

#[test]
fn store_links_only_for_family_names() {
    assert_eq!(store_link("Microsoft.Todos_8wekyb3d8bbwe").unwrap(), "ms-windows-store://pdp/?PFN=Microsoft.Todos_8wekyb3d8bbwe");
    assert!(store_link("x&y").is_none());
}

#[test]
fn catalog_names_are_unique_package_names() {
    let mut names: Vec<String> = known().iter().map(|k| k.name.to_lowercase()).collect();
    assert!(known().iter().all(|k| valid_id(&k.name) && !k.display.is_empty() && !k.why.is_empty()));
    names.sort();
    names.dedup();
    assert_eq!(names.len(), known().len());
}
