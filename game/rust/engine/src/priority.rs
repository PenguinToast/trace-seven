//! Paid ability windows. A prompt is observable even when the other player
//! cannot see its options. Resolve automatic passes before consulting the
//! hidden card callbacks, and never suppress a public movement opportunity.

#[repr(u32)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Decision {
    Pass,
    Held,
    CheckRoot,
    CheckInstall,
    Evaluate,
    Always,
    Able,
    Movement,
    Preview,
    Prompt,
}

#[derive(Clone, Copy)]
struct Window(u32);
const RUNNER: u32 = 1;
const ACTIVE: u32 = 2;
const SMART: u32 = 4;
const START: u32 = 8;
const RESPONSE: u32 = 16;
const MOVEMENT: u32 = 32;
const HELD: u32 = 64;
const KEPT: u32 = 128;
const REQUESTED: u32 = 256;
const ACTION: u32 = 512;
const RUNNER_PASSED: u32 = 1024;
const ALWAYS: u32 = 2048;
const ABLE: u32 = 4096;
const OPTIONS: u32 = 8192;
const DISPLACED: u32 = 16384;
const COMBINE_MOVEMENT: u32 = 32768;
const QUEUED: u32 = 65536;
const PREVIEW: u32 = 131072;
const STOP: u32 = 262144;

impl Window {
    fn all(self, mask: u32) -> bool {
        self.0 & mask == mask
    }

    fn stop(self) -> Decision {
        use Decision::*;
        // The click menu already supplied the active seat's first pass when
        // Respond arrived. A saved turn pass applies only to a matching quote.
        if self.all(KEPT) || self.all(REQUESTED | ACTIVE | ACTION | SMART) {
            return Pass;
        }
        if self.all(HELD) {
            return Held;
        }
        if self.all(ALWAYS) {
            return Always;
        }
        if self.all(ABLE | OPTIONS) {
            return Able;
        }
        if !self.all(SMART) {
            return Pass;
        }
        if self.all(RESPONSE | ACTIVE) && !self.all(RUNNER) {
            return CheckRoot;
        }
        if self.all(RUNNER | RUNNER_PASSED) {
            return Pass;
        }
        if self.all(START | RUNNER) && !self.all(ACTIVE) {
            return CheckInstall;
        }
        Evaluate
    }

    fn prompt(self) -> Decision {
        use Decision::*;
        if self.all(SMART) && !self.all(DISPLACED) && !self.all(HELD) {
            if self.all(MOVEMENT | RUNNER | COMBINE_MOVEMENT)
                && (!self.all(STOP) || self.all(QUEUED))
            {
                return Movement;
            }
            if self.all(PREVIEW) && !self.all(KEPT) {
                return Preview;
            }
        }
        if self.all(STOP) { Prompt } else { Pass }
    }
}

// Each entry is a fresh observation of the current window. No borrowed
// ability, hidden title, or mutable plan survives a callback across the ABI.
#[unsafe(no_mangle)]
pub extern "C" fn trace7_priority(prompt: u32, facts: u32) -> u32 {
    let window = Window(facts);
    let result = if prompt == 0 {
        window.stop()
    } else {
        window.prompt()
    };
    result as u32
}

#[cfg(test)]
mod tests {
    use super::Decision::*;
    use super::*;

    #[test]
    fn first_pass_in_combined_menu_and_fresh_holds() {
        let opportunity = SMART | ACTIVE | RESPONSE | REQUESTED;
        assert_eq!(Window(opportunity | ACTION).stop(), Pass);
        assert_eq!(Window(opportunity).stop(), CheckRoot);
        assert_eq!(Window(opportunity | HELD).stop(), Held);
        let start = SMART | START | RUNNER;
        assert_eq!(Window(start).stop(), CheckInstall);
        assert_eq!(Window(start | RUNNER_PASSED).stop(), Pass);
        assert_eq!(Window(start | RUNNER_PASSED | HELD).stop(), Held);
    }

    #[test]
    fn movement_hides_an_empty_grip_and_respects_hold_and_displacement() {
        let movement = SMART | RUNNER | MOVEMENT | COMBINE_MOVEMENT;
        assert_eq!(Window(movement).prompt(), Movement);
        assert_eq!(Window(movement | STOP).prompt(), Prompt);
        assert_eq!(Window(movement | STOP | QUEUED).prompt(), Movement);
        assert_eq!(Window(movement | STOP | QUEUED | HELD).prompt(), Prompt);
        assert_eq!(Window(movement | DISPLACED).prompt(), Pass);
    }
}
