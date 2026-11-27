use std::rc::Rc;
use std::time::Duration;

use rustc_hash::FxHashMap;
use scheduler::Clock;

use super::Vm;
use crate::bytecode::{CodeId, Location};

impl Vm {
    /// `fallback_name` names code that wasn't assigned to a variable, such as `top level`.
    #[inline(always)]
    pub(super) fn profile_frame_push(&mut self, code: CodeId, fallback_name: &'static str) {
        let Some(profiler) = &mut self.profiler else {
            return;
        };
        let program = &self.program;

        profiler.push(FunctionKey::Script(code), || {
            let code_block = program.code(code);
            let location = code_block
                .sources
                .iter()
                .flatten()
                .next()
                .map(|source| program.location(*source));
            let name = code_block
                .name
                .as_ref()
                .map_or_else(|| fallback_name.to_owned(), |name| name.to_string());

            (name, location)
        });
    }

    #[inline(always)]
    pub(super) fn profile_frame_pop(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.pop();
        }
    }

    #[inline(always)]
    pub(super) fn profile_native_push(&mut self, label: Option<&'static str>) {
        if let Some(profiler) = &mut self.profiler {
            profiler.push(FunctionKey::Native(label), || {
                (format!("native {}", label.unwrap_or("anonymous")), None)
            });
        }
    }

    #[inline(always)]
    pub(super) fn profile_native_pop(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.pop();
        }
    }

    pub(super) fn profile_start_wait(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.start_wait();
        }
    }

    pub(super) fn profile_finish_wait(&mut self) {
        if let Some(profiler) = &mut self.profiler {
            profiler.finish_wait();
        }
    }

    pub(super) fn profile_depth(&self) -> usize {
        self.profiler.as_ref().map_or(0, CallProfiler::depth)
    }

    pub(super) fn profile_truncate(&mut self, depth: usize) {
        if let Some(profiler) = &mut self.profiler {
            profiler.truncate(depth);
        }
    }

    pub fn take_profile(&mut self) -> Option<Profile> {
        self.profiler.take().map(CallProfiler::take)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Profile {
    pub functions: Vec<FunctionProfile>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FunctionProfile {
    pub name: String,
    pub location: Option<Location>,
    pub calls: u32,
    pub total: Duration,
    pub self_time: Duration,
    pub wait_time: Duration,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
enum FunctionKey {
    Script(CodeId),
    Native(Option<&'static str>),
}

struct ProfileEntry {
    profile: FunctionProfile,
    active: u32,
}

struct ActiveCall {
    key: FunctionKey,
    start: Duration,
    segment: Duration,
    outermost: bool,
}

pub(crate) struct CallProfiler {
    clock: Rc<dyn Clock>,
    functions: FxHashMap<FunctionKey, ProfileEntry>,
    stack: Vec<ActiveCall>,
    wait_start: Option<Duration>,
}

impl CallProfiler {
    pub fn new(clock: Rc<dyn Clock>) -> Self {
        Self {
            clock,
            functions: FxHashMap::default(),
            stack: Vec::new(),
            wait_start: None,
        }
    }

    pub fn depth(&self) -> usize {
        self.stack.len()
    }

    /// `describe` names the function the first time it is called.
    fn push(&mut self, key: FunctionKey, describe: impl FnOnce() -> (String, Option<Location>)) {
        let now = self.clock.now();

        self.account_top(now);

        let entry = self.functions.entry(key).or_insert_with(|| {
            let (name, location) = describe();

            ProfileEntry {
                profile: FunctionProfile {
                    name,
                    location,
                    calls: 0,
                    total: Duration::ZERO,
                    self_time: Duration::ZERO,
                    wait_time: Duration::ZERO,
                },
                active: 0,
            }
        });
        let outermost = entry.active == 0;

        entry.active = entry.active.saturating_add(1);
        entry.profile.calls = entry.profile.calls.saturating_add(1);
        self.stack.push(ActiveCall {
            key,
            start: now,
            segment: now,
            outermost,
        });
    }

    pub fn pop(&mut self) {
        let now = self.clock.now();

        self.pop_at(now);
    }

    pub fn truncate(&mut self, depth: usize) {
        let now = self.clock.now();

        while self.stack.len() > depth {
            self.pop_at(now);
        }
    }

    fn pop_at(&mut self, now: Duration) {
        let Some(call) = self.stack.pop() else {
            return;
        };

        self.account(call.key, call.segment, now, |profile, elapsed| {
            profile.self_time = profile.self_time.saturating_add(elapsed);
        });

        let entry = self
            .functions
            .get_mut(&call.key)
            .expect("an active call has a profile");

        entry.active = entry.active.saturating_sub(1);
        if call.outermost {
            entry.profile.total = entry
                .profile
                .total
                .saturating_add(now.saturating_sub(call.start));
        }

        if let Some(parent) = self.stack.last_mut() {
            parent.segment = now;
        }
    }

    pub fn start_wait(&mut self) {
        let now = self.clock.now();

        self.account_top(now);
        self.wait_start = Some(now);
    }

    pub fn finish_wait(&mut self) {
        let now = self.clock.now();
        let Some(start) = self.wait_start.take() else {
            return;
        };
        let native = self
            .stack
            .last()
            .filter(|call| matches!(call.key, FunctionKey::Native(_)))
            .map(|call| call.key);
        let script = self
            .stack
            .iter()
            .rev()
            .find(|call| matches!(call.key, FunctionKey::Script(_)))
            .map(|call| call.key);

        if let Some(key) = native {
            self.account(key, start, now, |profile, elapsed| {
                profile.wait_time = profile.wait_time.saturating_add(elapsed);
            });
        }

        if let Some(key) = script {
            self.account(key, start, now, |profile, elapsed| {
                profile.wait_time = profile.wait_time.saturating_add(elapsed);
            });
        }

        if let Some(top) = self.stack.last_mut() {
            top.segment = now;
        }
    }

    fn account_top(&mut self, now: Duration) {
        let Some(call) = self.stack.last_mut() else {
            return;
        };
        let key = call.key;
        let start = call.segment;

        call.segment = now;
        self.account(key, start, now, |profile, elapsed| {
            profile.self_time = profile.self_time.saturating_add(elapsed);
        });
    }

    fn account(
        &mut self,
        key: FunctionKey,
        start: Duration,
        end: Duration,
        add: impl FnOnce(&mut FunctionProfile, Duration),
    ) {
        let profile = &mut self
            .functions
            .get_mut(&key)
            .expect("an active call has a profile")
            .profile;

        add(profile, end.saturating_sub(start));
    }

    pub fn take(mut self) -> Profile {
        self.truncate(0);

        let mut functions = self
            .functions
            .into_values()
            .map(|entry| entry.profile)
            .collect::<Vec<_>>();

        functions.sort_by(|left, right| {
            right
                .self_time
                .cmp(&left.self_time)
                .then_with(|| left.name.cmp(&right.name))
                .then_with(|| location_key(left).cmp(&location_key(right)))
        });

        Profile { functions }
    }
}

fn location_key(profile: &FunctionProfile) -> Option<(&Rc<str>, u32, u32)> {
    profile
        .location
        .as_ref()
        .map(|location| (&location.uri, location.line, location.character))
}
