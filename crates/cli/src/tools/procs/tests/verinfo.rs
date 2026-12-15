use super::*;

#[test]
fn version_resource_strings_come_from_the_file() {
    let explorer = format!(r"{}\explorer.exe", std::env::var("windir").unwrap());
    assert_eq!(description(&explorer).as_deref(), Some("Windows Explorer"));
    assert_eq!(company(&explorer).as_deref(), Some("Microsoft Corporation"));
    assert_eq!(description(r"C:\definitely\not\here.exe"), None);
}
