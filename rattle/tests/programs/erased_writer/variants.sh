# Copyright 2026 Anthropic PBC
# SPDX-License-Identifier: Apache-2.0

# The cases of variants.sh for a writer whose type is hidden. Each refusal is a limit that `std::fmt` would meet, so one that
# starts to prove means that `quest/m4/stream-display-and-debug-into-writers.md` can go further.

check_erased() {
    local ending=erased_writer/src/ending.rt erased=erased_writer/src/erased.rt limits=erased_writer/specs/Allows.antt
    local known='pub fn show_capped(' shows='-> Result { show(word, &mut PlainFormatter { out }) } #[total] pub fn show_capped('

    edit $ending "$known" "pub fn show_too(word: &Word, out: &mut Capped) $shows"
    proves erased_writer 'total code that hides a writer whose type it knows'

    edit $ending 'total_if { CallsEnd this-call f.old.out.old }' 'total_if { ⊤ }'
    fails erased_writer 'claiming to end whatever the hidden writer does' 'goal put-ends'

    edit $ending 'f.out.put(word' "f.out.put(\"'\")?; f.out.put(word"
    fails erased_writer 'claiming to end after a second write' 'goal put-2-ends'

    edit $ending "$known" "pub fn show_any<W: Plain>(word: &Word, out: &mut W) $shows"
    fails erased_writer 'total code that hides a writer which it knows by a bound' 'goal show-ends'

    edit $ending 'fn put(&mut self, text: &str) -> Result;' 'fn put(&mut self, text: &str) -> Result ensures { ⊤ };'
    fails erased_writer 'total code that hides a writer behind a trait with a clause' 'goal show-ends'

    edit $erased 'partial (λ _ _ _. specs.only_allocations)' 'total (λ _ _ _. any_effects)'
    edit $erased $'impl ErasedDisplay for Word {\n    #[never_panics]' $'impl ErasedDisplay for Word {\n    #[total]'
    edit $erased '#[never_panics]' ''
    edit $erased 'self.out.put(text)' 'let _ = text; Ok(())'
    edit $limits '  ("erased", allocations),' ''
    fails erased_writer "relying on a trait's spec to end" 'goal put-ends'

    local effectful='impl Erased for crate::writers::ToOutput {'
    local puts='fn put(&mut self, text: &str) -> Result { self.write_str(text) } #[never_panics] fn hide(&mut self) -> ErasedFormatter<'"'_"'> { ErasedFormatter { out: self } } } impl Erased for Silent {'

    edit $erased 'impl Erased for Silent {' "$effectful $puts"
    fails erased_writer 'a writer that does IO behind such a spec' 'may do any IO'

    edit $erased 'impl Erased for Silent {' "$effectful #[unconfined] $puts"
    fails erased_writer 'the same, marked as the compiler asks' 'takes the place of every other clause and mark'

    edit $erased "impl Erased for Bracketing<'_, String>" "impl<W: Write> Erased for Bracketing<'_, W>"
    fails erased_writer 'such a spec for a writer known by a bound' 'goal write_str-allowed'

    edit $erased $'#[never_panics]\n    fn hide' $'#[total]\n    fn hide'
    fails erased_writer 'hiding a writer in total code, by a method of the same trait' 'in the same cycle of total calls'

    edit $limits '("erased", allocations)' '("ending", allocations)'
    fails erased_writer 'a total call to a hidden writer under a limit' 'whose caller limits its effects'

    edit $erased 'specs.only_allocations' 'all_but panics'
    fails erased_writer "a limit that the hidden writer's trait doesn't have" 'goal put-allowed'
}
