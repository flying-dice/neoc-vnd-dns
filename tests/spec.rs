//! The executable spec: the Gherkin features in `features/`, plus the standard ones neoc-module-spec ships (require,
//! types, performance), run against the built module as a black box by the neoc module kit (`neoc-kit spec`).
//!
//! What answers on the wire is the unit tests' (they send real queries); a script cannot send one.

use cucumber::gherkin::Step;
use cucumber::when;
use neoc_module_spec::Spec;

/// The call of a scenario: the Luau its step wrote.
#[when(regex = r"^I run$")]
fn run(world: &mut Spec, step: &Step) {
    world.call = Some(format!(
        "(function()\n{}\nend)()",
        step.docstring
            .clone()
            .expect("the step has a docstring of Luau")
    ));
}

#[when(regex = r"^I get the error kind of (.+)$")]
fn error_kind(world: &mut Spec, expression: String) {
    world.call = Some(format!(
        "(function()\nlocal ok, err = {expression}\n\
         if ok ~= nil or err == nil then return \"no error\" end\n\
         return err.kind\nend)()"
    ));
}

fn main() {
    neoc_module_spec::run(env!("CARGO_MANIFEST_DIR"));
}
