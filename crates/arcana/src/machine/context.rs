//! Failure notes belong to the operation waiting for a result.
//! They require no continuation of their own.

use super::{Error, Machine, Pending, Site, Units};

#[derive(Default)]
pub(super) struct Context {
    calls: Option<(Site, Site)>,
    request: Option<(Site, &'static str)>,
}

impl Context {
    // Calls returning to the same frame are in tail position with respect
    // to one another. Keep the entry and the call nearest the failure.
    pub(super) fn call(&mut self, site: Site) {
        debug_assert!(self.request.is_none());
        let (_, last) = self.calls.get_or_insert((site, site));
        *last = site;
    }

    // A request ends this chain of calls. The demanded cell either
    // returns immediately or starts work under its own update frame.
    pub(super) fn request(&mut self, site: Site, message: &'static str) {
        debug_assert!(self.request.is_none());
        self.request = Some((site, message));
    }

    fn attach(&self, units: &Units, mut error: Error) -> Error {
        if let Some((site, message)) = self.request {
            error = units.context(error, site, message);
        }
        if let Some((first, last)) = self.calls {
            if first != last {
                error = units.context(error, last, "function called here");
            }
            error = units.context(error, first, "function called here");
        }
        error
    }
}

impl Machine<'_> {
    pub(super) fn context(&mut self) -> &mut Context {
        self.stack
            .last_mut()
            .expect("evaluation starts with a pending update")
            .context
            .get_or_insert_default()
    }

    pub(super) fn unwind(&mut self, mut error: Error) -> Error {
        while let Some(frame) = self.stack.pop() {
            if let Some(context) = frame.context {
                error = context.attach(self.units, error);
            }
            match frame.pending {
                Pending::Update { target, call } => {
                    if let Some(site) = call {
                        error = self.delayed_call(error, site);
                    }
                    // The requesting site belongs to the next outer frame.
                    // Cache only the part of the path inside this cell.
                    self.heap.complete(target, Err(error.clone()));
                },
                Pending::CompareLeft(comparison, _) | Pending::CompareRight(comparison, _) => {
                    error = comparison.context(self.units, error);
                },
                _ => {},
            }
        }
        error
    }

    fn delayed_call(&self, error: Error, site: Site) -> Error {
        // A cross-unit call may already have a note. Other failures
        // (e.g. arity errors) point to the call itself.
        let at = self.units.origin(site);
        let range = at.range();
        if error
            .context()
            .next()
            .is_some_and(|c| c.path() == at.path() && c.note().range == range)
            || (error.path() == at.path() && error.diagnostics().iter().any(|d| d.range == range))
        {
            return error;
        }
        self.units
            .context(error, site, "while evaluating this call")
    }
}
