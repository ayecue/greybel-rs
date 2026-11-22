use typedef_schema::Schema;

const OLDER: &str = "enum Channel { Screen, Log }\nstruct Limits { lines: u32 }\nstruct World { seed: string, port: u16 = 1, limits: Limits, channels: list<Channel> }\nstruct Pair { a: i64, b: i64 }";
const NEWER: &str = "enum Channel { Screen, Journal renames Log, Remote }\nstruct Limits { lines: u32 }\nstruct Daemon renames World { seed: string, daemon_port: u16 renames port = 2, idle: u32 = 600, limits: Limits, channels: list<Channel> }\nstruct Sum renames Pair { terms: list<i64> }";

pub fn parse_pair() -> (Schema, Schema) {
    (Schema::parse(OLDER).unwrap(), Schema::parse(NEWER).unwrap())
}
