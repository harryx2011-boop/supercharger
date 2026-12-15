use super::*;

#[test]
fn events_split_across_chunks_come_out_whole() {
    let mut s = Sse::default();
    assert!(s.push(b"event: message_start\ndata: {\"a\"").is_empty());
    let got = s.push(b":1}\n\nevent: ping\r\ndata: {}\r\n\r\ndata: {\"b\":2}\n\n");
    assert_eq!(got, vec![("message_start".into(), r#"{"a":1}"#.into()), ("ping".into(), "{}".into()), (String::new(), r#"{"b":2}"#.into())]);
}

#[test]
fn a_multibyte_character_split_between_chunks_survives() {
    let mut s = Sse::default();
    let text = "data: café\n\n".as_bytes();
    let (a, b) = text.split_at(9);
    assert!(s.push(a).is_empty());
    assert_eq!(s.push(b), vec![(String::new(), "café".into())]);
}
