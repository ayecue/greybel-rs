use std::collections::BTreeSet;

use fancy_regex::{Regex, RegexBuilder};
use rustc_hash::FxHashMap;

use super::ast::{Assertion, Condition, GroupKind, Matcher, Node};
use super::capture::CaptureSet;
use super::emit::emit;
use super::groups::GroupTable;
use super::{to_compile_error, to_failure, to_match_error};
use crate::RegexError;

#[derive(Debug)]
pub struct LookbehindRegex {
    node: Node,
    backtrack_limit: usize,
}

impl LookbehindRegex {
    pub fn new(node: Node, backtrack_limit: usize) -> Self {
        Self {
            node,
            backtrack_limit,
        }
    }

    pub fn requires(node: &Node) -> bool {
        let mut references = BTreeSet::new();

        Self::collect_references(node, &mut references);
        if references.is_empty() {
            return false;
        }

        Self::has_stateful_variable(node, &references)
    }

    pub fn captures(
        &self,
        input: &str,
        groups: &GroupTable,
    ) -> Result<Vec<CaptureSet>, RegexError> {
        let mut captures = Vec::new();
        let mut position = 0;

        while let Some(result) = self.find(input, groups, position)? {
            let (start, end) = result.span(0).expect("group 0 is the match");

            position = if start == end {
                let Some(character) = input[end..].chars().next() else {
                    captures.push(result);
                    break;
                };

                end + character.len_utf8()
            } else {
                end
            };
            captures.push(result);
        }

        Ok(captures)
    }

    pub fn is_match(&self, input: &str, groups: &GroupTable) -> Result<bool, RegexError> {
        self.find(input, groups, 0).map(|result| result.is_some())
    }

    fn find(
        &self,
        input: &str,
        groups: &GroupTable,
        position: usize,
    ) -> Result<Option<CaptureSet>, RegexError> {
        let mut session = Session {
            input,
            groups,
            search_position: position,
            backtrack_limit: self.backtrack_limit,
            steps: 0,
            matchers: FxHashMap::default(),
        };

        for start in Self::positions(input)
            .into_iter()
            .filter(|&start| start >= position)
        {
            let state = State {
                position: start,
                captures: CaptureSet::new(groups.indices().count() + 1),
            };

            if let Some(mut result) = session.eval(&self.node, state)?.into_iter().next() {
                result.captures.set(0, start, result.position);

                return Ok(Some(result.captures));
            }
        }

        Ok(None)
    }

    fn collect_references(node: &Node, references: &mut BTreeSet<u32>) {
        match node {
            Node::Match {
                matcher: Matcher::Backreference(number),
                ..
            } => {
                references.insert(*number);
            }
            Node::Group { body, .. } | Node::Repeat { node: body, .. } => {
                Self::collect_references(body, references);
            }
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => {
                if let Condition::Expression(condition) = condition {
                    Self::collect_references(condition, references);
                }

                Self::collect_references(true_branch, references);
                if let Some(false_branch) = false_branch {
                    Self::collect_references(false_branch, references);
                }
            }
            Node::Concat(nodes) | Node::Alternation(nodes) => {
                for node in nodes {
                    Self::collect_references(node, references);
                }
            }
            Node::Match { .. } | Node::Assertion(_) => {}
        }
    }

    fn has_stateful_variable(node: &Node, references: &BTreeSet<u32>) -> bool {
        match node {
            Node::Group {
                kind: GroupKind::Lookbehind | GroupKind::NegativeLookbehind,
                body,
            } => {
                if Self::width(body).is_variable()
                    && (body
                        .captures()
                        .into_iter()
                        .any(|number| references.contains(&number))
                        || {
                            let mut inner_references = BTreeSet::new();

                            Self::collect_references(body, &mut inner_references);

                            !inner_references.is_empty()
                        })
                {
                    return true;
                }

                Self::has_stateful_variable(body, references)
            }
            Node::Group { body, .. } | Node::Repeat { node: body, .. } => {
                Self::has_stateful_variable(body, references)
            }
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => {
                condition
                    .as_expression()
                    .is_some_and(|condition| Self::has_stateful_variable(condition, references))
                    || Self::has_stateful_variable(true_branch, references)
                    || false_branch.as_ref().is_some_and(|false_branch| {
                        Self::has_stateful_variable(false_branch, references)
                    })
            }
            Node::Concat(nodes) | Node::Alternation(nodes) => nodes
                .iter()
                .any(|node| Self::has_stateful_variable(node, references)),
            Node::Match { .. } | Node::Assertion(_) => false,
        }
    }

    fn width(node: &Node) -> Width {
        match node {
            Node::Match { .. } => Width::constant(1),
            Node::Assertion(_)
            | Node::Group {
                kind:
                    GroupKind::Lookahead
                    | GroupKind::NegativeLookahead
                    | GroupKind::Lookbehind
                    | GroupKind::NegativeLookbehind,
                ..
            } => Width::constant(0),
            Node::Group { body, .. } => Self::width(body),
            Node::Conditional {
                true_branch,
                false_branch,
                ..
            } => {
                let true_width = Self::width(true_branch);
                let false_width = false_branch
                    .as_ref()
                    .map_or(Width::constant(0), |branch| Self::width(branch));

                Width::alternate(true_width, false_width)
            }
            Node::Repeat { node, min, max, .. } => Self::width(node).repeat(*min, *max),
            Node::Concat(nodes) => nodes.iter().fold(Width::constant(0), |width, node| {
                width.concat(Self::width(node))
            }),
            Node::Alternation(nodes) => nodes
                .iter()
                .map(Self::width)
                .reduce(Width::alternate)
                .unwrap_or(Width::constant(0)),
        }
    }

    fn positions(input: &str) -> Vec<usize> {
        let mut positions: Vec<usize> = input.char_indices().map(|(index, _)| index).collect();

        positions.push(input.len());

        positions
    }
}

#[derive(Debug, Clone, Copy)]
struct Width {
    min: usize,
    max: Option<usize>,
}

impl Width {
    fn constant(size: usize) -> Self {
        Self {
            min: size,
            max: Some(size),
        }
    }

    fn is_variable(self) -> bool {
        self.max != Some(self.min)
    }

    fn concat(self, other: Self) -> Self {
        Self {
            min: self.min.saturating_add(other.min),
            max: match (self.max, other.max) {
                (Some(left), Some(right)) => Some(left.saturating_add(right)),
                _ => None,
            },
        }
    }

    fn alternate(self, other: Self) -> Self {
        Self {
            min: self.min.min(other.min),
            max: match (self.max, other.max) {
                (Some(left), Some(right)) => Some(left.max(right)),
                _ => None,
            },
        }
    }

    fn repeat(self, min: u32, max: Option<u32>) -> Self {
        Self {
            min: self.min.saturating_mul(min as usize),
            max: match (self.max, max) {
                (Some(size), Some(max)) => Some(size.saturating_mul(max as usize)),
                _ if max == Some(0) => Some(0),
                _ => None,
            },
        }
    }
}

impl Condition {
    fn as_expression(&self) -> Option<&Node> {
        match self {
            Self::Expression(node) => Some(node),
            Self::Group(_) => None,
        }
    }
}

#[derive(Debug, Clone)]
struct State {
    position: usize,
    captures: CaptureSet,
}

struct Session<'r> {
    input: &'r str,
    groups: &'r GroupTable,
    search_position: usize,
    backtrack_limit: usize,
    steps: usize,
    matchers: FxHashMap<usize, Regex>,
}

impl Session<'_> {
    fn eval(&mut self, node: &Node, state: State) -> Result<Vec<State>, RegexError> {
        self.steps += 1;
        if self.steps > self.backtrack_limit {
            return Err(RegexError::Timeout);
        }

        match node {
            Node::Match {
                matcher,
                ignores_case,
            } => self.eval_matcher(node, matcher, *ignores_case, state),
            Node::Assertion(assertion) => Ok(if self.matches_assertion(*assertion, &state) {
                vec![state]
            } else {
                Vec::new()
            }),
            Node::Group { kind, body } => self.eval_group(*kind, body, state),
            Node::Conditional {
                condition,
                true_branch,
                false_branch,
            } => self.eval_conditional(condition, true_branch, false_branch.as_deref(), state),
            Node::Repeat {
                node,
                min,
                max,
                is_lazy,
            } => self.eval_repeat(node, *min, *max, *is_lazy, state),
            Node::Concat(nodes) => {
                let mut states = vec![state];

                for node in nodes {
                    let mut next_states = Vec::new();

                    for state in states {
                        next_states.extend(self.eval(node, state)?);
                    }

                    if next_states.is_empty() {
                        return Ok(next_states);
                    }

                    states = next_states;
                }

                Ok(states)
            }
            Node::Alternation(branches) => {
                let mut states = Vec::new();

                for branch in branches {
                    states.extend(self.eval(branch, state.clone())?);
                }

                Ok(states)
            }
        }
    }

    fn eval_matcher(
        &mut self,
        node: &Node,
        matcher: &Matcher,
        ignores_case: bool,
        mut state: State,
    ) -> Result<Vec<State>, RegexError> {
        if let Matcher::Backreference(number) = matcher {
            let Some(index) = self.groups.find_index(*number) else {
                return Ok(Vec::new());
            };
            let Some((start, end)) = state.captures.span(index) else {
                return Ok(Vec::new());
            };

            if ignores_case {
                let value = self.input[start..end].to_owned();

                return self.match_literal(&value, state);
            }

            let value = &self.input[start..end];

            if self.input[state.position..].starts_with(value) {
                state.position += value.len();

                return Ok(vec![state]);
            }

            return Ok(Vec::new());
        }

        let key = std::ptr::from_ref(node) as usize;

        if !self.matchers.contains_key(&key) {
            let source = emit(node, self.groups, false).map_err(|error| to_failure(&error))?;
            let regex = RegexBuilder::new(&format!(r"\G(?:{source})"))
                .backtrack_limit(self.backtrack_limit)
                .build()
                .map_err(|error| to_compile_error(&error))?;

            self.matchers.insert(key, regex);
        }

        let result = self.matchers[&key]
            .find_from_pos(self.input, state.position)
            .map_err(|error| to_match_error(&error))?;

        if let Some(result) = result.filter(|result| result.start() == state.position) {
            state.position = result.end();

            return Ok(vec![state]);
        }

        Ok(Vec::new())
    }

    fn match_literal(&self, value: &str, mut state: State) -> Result<Vec<State>, RegexError> {
        let nodes = value
            .chars()
            .map(|character| Node::Match {
                matcher: Matcher::Char(character),
                ignores_case: true,
            })
            .collect();
        let source =
            emit(&Node::concat(nodes), self.groups, false).map_err(|error| to_failure(&error))?;
        let regex = RegexBuilder::new(&format!(r"\G(?:{source})"))
            .backtrack_limit(self.backtrack_limit)
            .build()
            .map_err(|error| to_compile_error(&error))?;
        let result = regex
            .find_from_pos(self.input, state.position)
            .map_err(|error| to_match_error(&error))?;

        if let Some(result) = result.filter(|result| result.start() == state.position) {
            state.position = result.end();

            return Ok(vec![state]);
        }

        Ok(Vec::new())
    }

    fn eval_group(
        &mut self,
        kind: GroupKind,
        body: &Node,
        state: State,
    ) -> Result<Vec<State>, RegexError> {
        match kind {
            GroupKind::Capture(number) => {
                let start = state.position;
                let index = self
                    .groups
                    .find_index(number)
                    .expect("the parser defines capture indices");
                let states = self.eval(body, state)?;

                Ok(states
                    .into_iter()
                    .map(|mut state| {
                        state.captures.set(index, start, state.position);

                        state
                    })
                    .collect())
            }
            GroupKind::NonCapture => self.eval(body, state),
            GroupKind::Lookahead => {
                let position = state.position;
                let mut states = self.eval(body, state)?;

                if let Some(state) = states.first_mut() {
                    state.position = position;

                    return Ok(vec![state.clone()]);
                }

                Ok(Vec::new())
            }
            GroupKind::NegativeLookahead => {
                let states = self.eval(body, state.clone())?;

                Ok(if states.is_empty() {
                    vec![state]
                } else {
                    Vec::new()
                })
            }
            GroupKind::Lookbehind => self.eval_lookbehind(body, state, false),
            GroupKind::NegativeLookbehind => self.eval_lookbehind(body, state, true),
            GroupKind::Atomic => Ok(self.eval(body, state)?.into_iter().take(1).collect()),
        }
    }

    fn eval_lookbehind(
        &mut self,
        body: &Node,
        state: State,
        negative: bool,
    ) -> Result<Vec<State>, RegexError> {
        let position = state.position;

        for start in LookbehindRegex::positions(self.input)
            .into_iter()
            .filter(|&start| start <= position)
        {
            let probe = State {
                position: start,
                captures: state.captures.clone(),
            };
            let states = self.eval(body, probe)?;

            if let Some(mut result) = states.into_iter().find(|state| state.position == position) {
                if negative {
                    return Ok(Vec::new());
                }

                result.position = position;

                return Ok(vec![result]);
            }
        }

        Ok(if negative { vec![state] } else { Vec::new() })
    }

    fn eval_conditional(
        &mut self,
        condition: &Condition,
        true_branch: &Node,
        false_branch: Option<&Node>,
        state: State,
    ) -> Result<Vec<State>, RegexError> {
        match condition {
            Condition::Group(number) => {
                let active = self
                    .groups
                    .find_index(*number)
                    .and_then(|index| state.captures.span(index))
                    .is_some();

                self.eval_branch(active, true_branch, false_branch, state)
            }
            Condition::Expression(condition) => {
                let position = state.position;
                let states = self.eval(condition, state.clone())?;

                if let Some(mut result) = states.into_iter().next() {
                    result.position = position;

                    self.eval(true_branch, result)
                } else {
                    self.eval_branch(false, true_branch, false_branch, state)
                }
            }
        }
    }

    fn eval_branch(
        &mut self,
        active: bool,
        true_branch: &Node,
        false_branch: Option<&Node>,
        state: State,
    ) -> Result<Vec<State>, RegexError> {
        if active {
            self.eval(true_branch, state)
        } else if let Some(false_branch) = false_branch {
            self.eval(false_branch, state)
        } else {
            Ok(vec![state])
        }
    }

    fn eval_repeat(
        &mut self,
        node: &Node,
        min: u32,
        max: Option<u32>,
        lazy: bool,
        state: State,
    ) -> Result<Vec<State>, RegexError> {
        let mut levels = vec![vec![state]];
        let max = max.map_or(usize::MAX, |max| max as usize);

        for count in 0..max {
            let mut next_level = Vec::new();

            for state in &levels[count] {
                for next in self.eval(node, state.clone())? {
                    if next.position != state.position || count == 0 || count < min as usize {
                        next_level.push(next);
                    }
                }
            }

            self.steps = self.steps.saturating_add(next_level.len());
            if self.steps > self.backtrack_limit {
                return Err(RegexError::Timeout);
            }

            if next_level.is_empty() {
                break;
            }

            levels.push(next_level);
        }

        let eligible = levels.into_iter().skip(min as usize);

        if lazy {
            Ok(eligible.flatten().collect())
        } else {
            Ok(eligible.rev().flatten().collect())
        }
    }

    fn matches_assertion(&self, assertion: Assertion, state: &State) -> bool {
        let position = state.position;
        let previous = self.input[..position].chars().next_back();
        let next = self.input[position..].chars().next();

        match assertion {
            Assertion::Start => position == 0,
            Assertion::LineStart => position == 0 || previous == Some('\n'),
            Assertion::End => position == self.input.len(),
            Assertion::EndOrFinalNewline => {
                position == self.input.len()
                    || (position + 1 == self.input.len() && next == Some('\n'))
            }
            Assertion::LineEnd => position == self.input.len() || next == Some('\n'),
            Assertion::Boundary => {
                previous.is_some_and(super::cursor::is_word_character)
                    != next.is_some_and(super::cursor::is_word_character)
            }
            Assertion::NonBoundary => {
                previous.is_some_and(super::cursor::is_word_character)
                    == next.is_some_and(super::cursor::is_word_character)
            }
            Assertion::Continue => position == self.search_position,
        }
    }
}
