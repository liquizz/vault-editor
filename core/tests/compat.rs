use vault_core::*;
#[test]
fn matches_openssl() {
    let sample = include_str!("sample.b64");
    let result = verified_copy(format!(" \r\n{sample}\n").as_bytes()).unwrap();
    assert_eq!(result.file, sample.as_bytes());
    assert_eq!(result.sections, 2);
}
#[test]
fn rejects_bad_input() {
    for (input, expected) in [
        (&b""[..], Error::Size),
        (b"???", Error::Encoding),
        (b"AAAA", Error::Cipher),
        (include_bytes!("invalid.b64"), Error::Document),
        (include_bytes!("other.b64"), Error::Document),
    ] {
        assert_eq!(verified_copy(input).unwrap_err(), expected);
    }
    assert_eq!(
        verified_copy(&vec![0; MAX_BYTES + 1]).unwrap_err(),
        Error::Size
    );
}
