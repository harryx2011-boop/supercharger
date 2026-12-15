use super::decode;

#[test]
fn decode_reads_ascii_and_utf16_with_or_without_a_byte_order_mark() {
    assert_eq!(decode(br"\Task One"), r"\Task One");
    let utf16: Vec<u8> = [0xfeffu16].iter().chain("<Task/>".encode_utf16().collect::<Vec<_>>().iter()).flat_map(|u| u.to_le_bytes()).collect();
    assert_eq!(decode(&utf16), "<Task/>");
    let bare: Vec<u8> = "ab".encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    assert_eq!(decode(&bare), "ab");
}

/// Live, read-only: `cargo test -p supercharge-cli lists_this_pc -- --nocapture`.
#[test]
fn lists_this_pc() {
    let t = super::list().expect("schtasks listing");
    let ms = t.iter().filter(|x| super::super::parse::is_microsoft(&x.path)).count();
    println!("{} tasks, {ms} Microsoft, {} third-party", t.len(), t.len() - ms);
    assert!(t.len() > 20 && ms > 0);
}
