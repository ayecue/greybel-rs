use crate::support::{SETTINGS, declare, find_position};

#[test]
fn should_write_constants_before_types() {
    let text = declare(SETTINGS);

    assert!(
        find_position(&text, "public const uint MAX_CHARS = 160000u;")
            < find_position(&text, "public enum Level : uint")
    );
}

#[test]
fn should_give_trailing_omittable_parameters_their_defaults() {
    let text = declare(SETTINGS);

    assert!(text.contains(
        "public Settings(string name = \"tool\", uint maxChars = 160000u, Level? level = default)"
    ));
    assert!(text.contains("public Level? Level { get; }"));
}

#[test]
fn should_write_codec_members_after_the_properties() {
    let text = declare(SETTINGS);
    let settings = &text[text.find("public sealed class Settings").unwrap()..];

    assert!(
        find_position(settings, "public Level? Level { get; }")
            < find_position(settings, "// codec of Settings")
    );
}

#[test]
fn should_write_a_class_for_each_variant_after_the_codec_members_of_its_union() {
    let text = declare(SETTINGS);
    let output = &text[text.find("public abstract class Output").unwrap()..];

    assert!(
        find_position(output, "// codec of Output")
            < find_position(output, "public sealed class Text : Output")
    );
    assert!(output.contains("public string Value { get; }"));
    assert!(output.contains("public Nothing() { }"));
}

#[test]
fn should_write_the_enum_type_of_an_enumeration_in_its_static_class() {
    let text = declare(SETTINGS);
    let level = &text[text.find("public static class LevelCodec").unwrap()..];

    assert!(level.contains("new global::Typedef.Core.Tags.MemberType(\"Error\", 1u, "));
    assert!(find_position(level, "EnumType") < find_position(level, "// codec of Level"));
}
