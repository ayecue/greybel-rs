use greybel_core::syntax::Call;
use greybel_core::{Ast, LiteralValue, NodeId, NodeKind, UnaryOp};
use rustc_hash::{FxHashMap, FxHashSet};

/// Name of an identifier or member node, or the string key of an index node.
pub(crate) fn node_name(ast: &Ast, node: NodeId) -> Option<&str> {
    match ast.kind(node) {
        NodeKind::Index(index) => string_value(ast, index.index),
        _ => ast.name(node),
    }
}

pub(crate) fn string_value(ast: &Ast, node: NodeId) -> Option<&str> {
    match ast.kind(node) {
        NodeKind::Literal(literal) => match literal.value {
            LiteralValue::String(text) => Some(ast.slice(text.span())),
            _ => None,
        },
        _ => None,
    }
}

pub(crate) fn find_insertion_target(ast: &Ast, call: &Call) -> Option<NodeId> {
    if !matches!(node_name(ast, call.base)?, "push" | "insert") {
        return None;
    }

    match ast.kind(call.base) {
        NodeKind::Member(member) => Some(member.base),
        NodeKind::Index(index) => Some(index.base),
        _ => ast.list(call.arguments).first().copied(),
    }
}

#[derive(Debug, Default)]
pub(crate) struct TypeSourceSet {
    /// Names of variables and members whose assigned values can set the type.
    pub(crate) assigned_names: FxHashSet<String>,
    /// Names of functions whose arguments can set the type.
    pub(crate) callee_names: FxHashSet<String>,
    /// Names of variables, members and functions whose values have the searched type.
    pub(crate) owners: FxHashSet<String>,
}

#[derive(Debug, Default)]
struct ValueNameSet<'w> {
    names: FxHashSet<&'w str>,
    /// Whether values also come from untraced calls, such as a function passed with `@`.
    has_unknown_source: bool,
}

#[derive(Debug, Default)]
pub(super) struct NameIndex<'w> {
    all_names: FxHashSet<&'w str>,
    assigned_names: FxHashSet<&'w str>,
    /// Value names assigned to each variable or member name.
    values: FxHashMap<&'w str, ValueNameSet<'w>>,
    /// Value names passed to each function name.
    arguments: FxHashMap<&'w str, ValueNameSet<'w>>,
    /// Function names that take each parameter name.
    parameter_functions: FxHashMap<&'w str, FxHashSet<&'w str>>,
}

impl<'w> NameIndex<'w> {
    pub(super) fn new(ast: &'w Ast) -> Self {
        let mut index = Self::default();

        for (node, data) in ast.nodes().iter() {
            match &data.kind {
                NodeKind::Assignment(assignment) => {
                    index
                        .assigned_names
                        .extend(node_name(ast, assignment.variable));
                    index.add_values(ast, assignment.variable, assignment.init);
                }
                NodeKind::MapEntry(entry) => {
                    index.assigned_names.extend(string_value(ast, entry.key));
                    index.add_values(ast, entry.key, entry.value);
                }
                NodeKind::For(for_loop) => {
                    index.add_values(ast, for_loop.variable, for_loop.sequence);
                }
                NodeKind::Call(call) => {
                    let arguments = ast.list(call.arguments);

                    if let Some(function) = node_name(ast, call.base) {
                        let values = &mut index.arguments.entry(function).or_default().names;

                        for &argument in arguments {
                            Self::collect_value_names(ast, argument, values);
                        }
                    }

                    if let Some(receiver) = find_insertion_target(ast, call) {
                        index.assigned_names.extend(node_name(ast, receiver));

                        for &argument in arguments.iter().filter(|&&it| it != receiver) {
                            index.add_values(ast, receiver, argument);
                        }
                    }
                }
                NodeKind::Unary(unary) if unary.operator == UnaryOp::AddressOf => {
                    if let Some(function) = node_name(ast, unary.argument) {
                        index
                            .arguments
                            .entry(function)
                            .or_default()
                            .has_unknown_source = true;
                    }
                }
                NodeKind::Function(function) => {
                    let name = function.assignment.and_then(|node| match ast.kind(node) {
                        NodeKind::Assignment(assignment) => node_name(ast, assignment.variable),
                        _ => None,
                    });

                    for &parameter in ast.list(function.parameters) {
                        let parameter = match ast.kind(parameter) {
                            NodeKind::Assignment(assignment) => ast.name(assignment.variable),
                            _ => ast.name(parameter),
                        };
                        let Some(parameter) = parameter else {
                            continue;
                        };

                        match name {
                            Some(name) => {
                                index
                                    .parameter_functions
                                    .entry(parameter)
                                    .or_default()
                                    .insert(name);
                            }
                            None => {
                                index
                                    .values
                                    .entry(parameter)
                                    .or_default()
                                    .has_unknown_source = true;
                            }
                        }
                    }
                }
                NodeKind::Identifier(_) | NodeKind::Literal(_) => {
                    index
                        .all_names
                        .extend(ast.name(node).or_else(|| string_value(ast, node)));
                }
                _ => {}
            }
        }

        index
    }

    /// Records value names for each name in the target expression (both map and member).
    fn add_values(&mut self, ast: &'w Ast, target: NodeId, value: NodeId) {
        let mut targets = FxHashSet::default();
        let mut values = FxHashSet::default();

        Self::collect_value_names(ast, target, &mut targets);
        Self::collect_value_names(ast, value, &mut values);

        for target in targets {
            self.values.entry(target).or_default().names.extend(&values);
        }
    }

    /// Names in `node`, treating a function literal by the names in its return expressions.
    fn collect_value_names(ast: &'w Ast, node: NodeId, names: &mut FxHashSet<&'w str>) {
        let mut nodes = ast.descendants(node);

        while let Some(node) = nodes.next() {
            if !matches!(ast.kind(node), NodeKind::Function(_)) {
                names.extend(ast.name(node).or_else(|| string_value(ast, node)));

                continue;
            }

            nodes.skip_children();

            let mut body = ast.descendants(node);
            let _ = body.next();

            while let Some(child) = body.next() {
                match ast.kind(child) {
                    NodeKind::Function(_) => body.skip_children(),
                    NodeKind::Return(statement) => {
                        body.skip_children();

                        if let Some(argument) = statement.argument {
                            Self::collect_value_names(ast, argument, names);
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    /// Whether `sources` connect to an owner or an untraced source through assignments and calls in `files`.
    pub(super) fn can_reach(files: &[&Self], sources: &TypeSourceSet) -> bool {
        let is_owner = |names: &FxHashSet<&str>| {
            sources
                .owners
                .iter()
                .any(|name| names.contains(name.as_str()))
        };

        if !files.iter().any(|file| is_owner(&file.all_names)) {
            return false;
        }

        let mut functions: Vec<&str> = sources.callee_names.iter().map(String::as_str).collect();
        let mut names: Vec<&str> = sources
            .assigned_names
            .iter()
            .map(String::as_str)
            .filter(|name| files.iter().any(|file| file.assigned_names.contains(name)))
            .collect();
        let mut visited_functions: FxHashSet<&str> = functions.iter().copied().collect();
        let mut visited_names: FxHashSet<&str> = names.iter().copied().collect();

        loop {
            let values: Vec<&ValueNameSet<'w>> = if let Some(function) = functions.pop() {
                files
                    .iter()
                    .filter_map(|file| file.arguments.get(function))
                    .collect()
            } else if let Some(name) = names.pop() {
                for file in files {
                    for &function in file.parameter_functions.get(name).into_iter().flatten() {
                        if visited_functions.insert(function) {
                            functions.push(function);
                        }
                    }
                }

                files
                    .iter()
                    .filter_map(|file| file.values.get(name))
                    .collect()
            } else {
                return false;
            };

            for value in values {
                if value.has_unknown_source || is_owner(&value.names) {
                    return true;
                }

                for &name in &value.names {
                    if visited_names.insert(name) {
                        names.push(name);
                    }
                }
            }
        }
    }
}
