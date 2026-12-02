use greybel_terminal_extension::{CanvasScene, Command};
use serde_json::{Value, json};

mod command_fixture;

pub use command_fixture::CommandFixture;

/// A case of `fixtures/drawing.json`, shared with the message hook's tests: commands, the errors of the ones that
/// fail by command index, and the shown canvas placements afterwards with their pixels as `rrggbbaa`.
pub struct CanvasFixture {
    pub name: String,
    pub commands: Vec<Command>,
    pub errors: Vec<(usize, String)>,
    pub placements: Value,
    pub naive_reference: bool,
}

impl CanvasFixture {
    pub fn read_all() -> Vec<Self> {
        let fixtures: Vec<Value> =
            serde_json::from_str(include_str!("../../fixtures/drawing.json"))
                .expect("valid fixtures");

        fixtures
            .into_iter()
            .map(|fixture| Self {
                name: fixture["name"].as_str().expect("a name").to_owned(),
                commands: create_commands(&fixture["commands"]),
                errors: fixture
                    .get("errors")
                    .and_then(Value::as_array)
                    .map(|errors| {
                        errors
                            .iter()
                            .map(|error| {
                                (
                                    usize::try_from(error["index"].as_u64().expect("an index"))
                                        .expect("a small index"),
                                    error["message"].as_str().expect("a message").to_owned(),
                                )
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                placements: fixture["placements"].clone(),
                naive_reference: fixture["naive_reference"].as_bool().unwrap_or(false),
            })
            .collect()
    }

    pub fn describe(scene: &CanvasScene) -> Value {
        scene
            .placements
            .iter()
            .map(|canvas| {
                json!({
                    "x": canvas.area.x,
                    "y": canvas.area.y,
                    "width": canvas.area.width,
                    "height": canvas.area.height,
                    "scale": f64::from(canvas.scale),
                    "pixels": canvas
                        .pixels
                        .iter()
                        .map(|color| format!("{:02x}{:02x}{:02x}{:02x}", color.r, color.g, color.b, color.a))
                        .collect::<Vec<_>>(),
                })
            })
            .collect()
    }
}

/// Commands from their JSON form, such as `[{"Present": {"canvas": 1}}]`.
pub fn create_commands(values: &Value) -> Vec<Command> {
    CommandFixture::decode_json(values)
}

pub fn create_command(value: &Value) -> Command {
    CommandFixture::decode_json(value)
}
