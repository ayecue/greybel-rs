use std::path::Path;

use typedef_test_support::GeneratedFixture;

use crate::support::fill::create_task;
use crate::support::values::encode;

#[test]
fn should_match_the_csharp_fixture() {
    let text = encode(&create_task());
    let fixture = GeneratedFixture::with_path(
        "fill",
        Path::new(env!("TYPECAST")).join("dotnet/typecast-termbase/tests/Fixtures/Task.termbase"),
        "UPDATE_FIXTURES",
        "typecast-termbase",
    );

    fixture.assert_up_to_date(&text);
}
