use greybel_interpreter::{Native, NativeDefault, ValueType};
use meta_utils::{ArgumentDefault, Container, Definition};

use crate::game::client::object::Kind;

pub(super) const GREYBEL_TAG: &str = "greybel";

pub(super) fn to_value_type_name(kind: ValueType) -> &'static str {
    match kind {
        ValueType::String => "string",
        ValueType::Number => "number",
        ValueType::List => "list",
        ValueType::Map => "map",
        ValueType::Function => "function",
    }
}

pub(super) fn to_reference_type(kind: Kind) -> &'static str {
    match kind {
        Kind::FtpShell => "ftpShell",
        Kind::Metaxploit => "metaxploit",
        Kind::MetaLib => "metaLib",
        Kind::NetSession => "netSession",
        Kind::Crypto => "crypto",
        Kind::AptClient => "aptClient",
        Kind::Blockchain => "blockchain",
        Kind::SubWallet => "subWallet",
        Kind::MetaMail => "metaMail",
        Kind::SmartAppliance => "smartAppliance",
        Kind::TrafficNet => "trafficNet",
        _ => kind.class_id(),
    }
}

pub(super) fn is_greybel_only(kind: Kind) -> bool {
    matches!(kind, Kind::Admin | Kind::AdminNetwork | Kind::AdminComputer)
}

pub(super) fn find_differences(
    owner: &str,
    name: &str,
    native: &Native,
    definition: Option<&Definition>,
    receiver: bool,
) -> Vec<String> {
    let Some(function) = definition.and_then(Definition::as_function) else {
        return vec![format!("{owner}.{name}: missing")];
    };
    let mut expected_params: Vec<(&str, Option<String>)> = Vec::new();
    let has_receiver_param = native
        .params()
        .first()
        .is_some_and(|param| param.name() == "self");

    if receiver && native.is_method() && !has_receiver_param {
        expected_params.push(("self", None));
    }

    expected_params.extend(
        native
            .params()
            .iter()
            .filter(|param| receiver || param.name() != "self")
            .map(|param| {
                let default = match param.default() {
                    NativeDefault::Null => None,
                    NativeDefault::Number(number) => Some(number.to_string()),
                    NativeDefault::String(text) => Some(format!("{text:?}")),
                };

                (param.name(), default)
            }),
    );

    let actual_params: Vec<(&str, Option<String>)> = function
        .arguments()
        .iter()
        .map(|argument| {
            let default = argument.default().map(|default| match default {
                ArgumentDefault::Number(number) => number.to_string(),
                ArgumentDefault::String(text) => format!("{text:?}"),
            });

            (argument.label(), default)
        })
        .collect();

    if actual_params == expected_params {
        Vec::new()
    } else {
        vec![format!(
            "{owner}.{name}: native {expected_params:?}, reference {actual_params:?}"
        )]
    }
}

pub(super) fn container() -> &'static Container {
    greyscript_meta::container()
}
