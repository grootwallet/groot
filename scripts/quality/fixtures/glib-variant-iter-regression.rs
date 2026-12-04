use glib::variant::ToVariant;

#[test]
fn optimized_variant_string_iterators_preserve_utf8_and_exhaustion() {
    let strings = ["", "bitcoin", "é", "日本語", "🪴", "tail"];
    for _ in 0..1_000 {
        let variant = strings.to_variant();
        assert_eq!(
            variant.array_iter_str().unwrap().collect::<Vec<_>>(),
            strings
        );
        assert_eq!(variant.array_iter_str().unwrap().next(), Some(""));
        assert_eq!(variant.array_iter_str().unwrap().nth(2), Some("é"));
        assert_eq!(variant.array_iter_str().unwrap().last(), Some("tail"));
        assert_eq!(variant.array_iter_str().unwrap().next_back(), Some("tail"));
        assert_eq!(
            variant.array_iter_str().unwrap().nth_back(2),
            Some("日本語")
        );
        let mut mixed = variant.array_iter_str().unwrap();
        assert_eq!(mixed.next(), Some(""));
        assert_eq!(mixed.next_back(), Some("tail"));
        assert_eq!(mixed.nth(1), Some("é"));
        assert_eq!(mixed.nth_back(1), Some("日本語"));
        assert_eq!(mixed.next(), None);
        assert_eq!(mixed.next_back(), None);
        assert_eq!(mixed.len(), 0);
        let mut forward = variant.array_iter_str().unwrap();
        assert_eq!(forward.nth(usize::MAX), None);
        assert_eq!(forward.next(), None);
        let mut reverse = variant.array_iter_str().unwrap();
        assert_eq!(reverse.nth_back(usize::MAX), None);
        assert_eq!(reverse.next_back(), None);
    }
    let empty: [&str; 0] = [];
    let variant = empty.to_variant();
    assert_eq!(variant.array_iter_str().unwrap().next(), None);
    assert_eq!(variant.array_iter_str().unwrap().nth(0), None);
    assert_eq!(variant.array_iter_str().unwrap().last(), None);
    assert_eq!(variant.array_iter_str().unwrap().next_back(), None);
    assert_eq!(variant.array_iter_str().unwrap().nth_back(0), None);
}
