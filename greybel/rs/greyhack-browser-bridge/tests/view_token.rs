use greyhack_browser_bridge::security::ViewToken;

#[test]
fn should_generate_lowercase_hexadecimal_tokens() {
    let token = ViewToken::generate().expect("the token is generated");

    assert_eq!(token.as_str().len(), ViewToken::LENGTH);
    assert!(
        token
            .as_str()
            .bytes()
            .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
    );
}

#[test]
fn should_generate_distinct_tokens() {
    let first = ViewToken::generate().expect("the token is generated");
    let second = ViewToken::generate().expect("the token is generated");

    assert!(first != second);
}
