//! What ops mean, and the four functions that must agree about it:
//! [`apply`], [`canonical`], [`invert`] and [`compose`].
//!
//! These are proved with [Verus](https://github.com/verus-lang/verus): the
//! code that runs is the code that is proved. Each function's specification
//! is beside it in a `verus_spec` attribute, the model it speaks of and the
//! laws are in `algebra_proof.rs`, and all of it is behind
//! `verus_keep_ghost`, a cfg nothing but Verus sets, so an ordinary build
//! compiles plain Rust with no dependency. `scripts/proofs.sh` checks it.
//!
//! What is proved, for any source up to `usize::MAX` bytes:
//!
//! - nothing here panics or overflows, on any ops ([`invert`] asks that its
//!   ops fit its source);
//! - [`apply`] gives the text the ops describe, and `None` exactly when they
//!   read past the source's end;
//! - [`canonical`] gives ops that make the same text, in the one spelling;
//! - [`invert`] gives ops that turn the text made back into the source;
//! - [`compose`] gives ops that make what one edit and then the other makes.
//!
//! Verus is run on this file as a crate root, which is why it names nothing
//! else in twig.

#![cfg_attr(verus_keep_ghost, feature(proc_macro_hygiene, cfg_eval))]
#![cfg_attr(verus_keep_ghost, verifier::allow(autoderive_clone_without_spec))]

#[cfg(verus_keep_ghost)]
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
#[path = "algebra_proof.rs"]
pub mod proof;
#[cfg(verus_keep_ghost)]
use proof::*;

/// One step of an edit, read against the source from its start.
#[cfg_attr(verus_keep_ghost, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Op {
    /// Keep the next `n` bytes.
    Retain(usize),
    /// Write these bytes here.
    Insert(Vec<u8>),
    /// Remove the next `n` bytes.
    Delete(usize),
}

/// How many bytes of the source `ops` read: their retains and deletes. Held
/// at `usize::MAX` rather than wrapping, since no source is that long.
#[cfg_attr(verus_keep_ghost, verus_spec(sum =>
    ensures sum == at_most_max(reads(steps(ops@))),
))]
pub fn input_len(ops: &[Op]) -> usize {
    let mut sum = 0usize;
    let mut i = 0usize;
    #[cfg(verus_keep_ghost)]
    proof! { assert(steps(ops@).skip(0) =~= steps(ops@)); }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= ops@.len(),
            at_most_max(sum as nat + reads(steps(ops@).skip(i as int))) == at_most_max(reads(steps(ops@))),
        decreases ops@.len() - i,
    ))]
    while i < ops.len() {
        #[cfg(verus_keep_ghost)]
        proof! { lemma_next(ops@, i as int); }
        match &ops[i] {
            Op::Retain(n) | Op::Delete(n) => sum = sum.saturating_add(*n),
            Op::Insert(_) => {}
        }
        i += 1;
    }
    sum
}

/// `ops` in their one spelling. Between two retains, every insert is written
/// first, as one, and every delete after it, as one. A run that would pass
/// `usize::MAX` is held there: it reads past any source either way.
#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures
        is_canonical(steps(out@)),
        refines(steps(ops@), steps(out@)),
))]
pub fn canonical(ops: &[Op]) -> Vec<Op> {
    let mut out: Vec<Op> = Vec::new();
    // What is read and not yet written: a retain, or an insert and a delete.
    let mut retain = 0usize;
    let mut insert: Vec<u8> = Vec::new();
    let mut delete = 0usize;
    let mut i = 0usize;
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(steps(out@) + held(0, insert@, 0) + steps(ops@).skip(0) =~= steps(ops@));
    }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= ops@.len(),
            retain == 0 || (insert@.len() == 0 && delete == 0),
            retain == 0 && insert@.len() == 0 && delete == 0 ==> out@.len() == 0,
            retain == 0 && out@.len() > 0 ==> steps(out@).last() is Retain,
            is_spelled(steps(out@) + held(retain as nat, insert@, delete as nat)),
            refines(
                steps(ops@),
                steps(out@) + held(retain as nat, insert@, delete as nat) + steps(ops@).skip(i as int),
            ),
        decreases ops@.len() - i,
    ))]
    while i < ops.len() {
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost before = steps(out@);
            let ghost was = held(retain as nat, insert@, delete as nat);
            let ghost rest = steps(ops@).skip(i as int + 1);
            let ghost (r, t, d) = (retain as nat, insert@, delete as nat);
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            lemma_next(ops@, i as int);
            assert(before + was + steps(ops@).skip(i as int) =~= before + (was + (seq![ops@[i as int]@] + rest)));
        }
        match &ops[i] {
            Op::Retain(n) => {
                if *n > 0 {
                    flush_run(&mut out, insert, delete);
                    insert = Vec::new();
                    delete = 0;
                    retain = retain.saturating_add(*n);
                }
            }
            Op::Insert(text) => {
                if !text.is_empty() {
                    flush_retain(&mut out, retain);
                    retain = 0;
                    insert.extend_from_slice(text);
                    #[cfg(verus_keep_ghost)]
                    proof! { assert(insert@ =~= t + text@); }
                }
            }
            Op::Delete(n) => {
                if *n > 0 {
                    flush_retain(&mut out, retain);
                    retain = 0;
                    delete = delete.saturating_add(*n);
                }
            }
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            lemma_hold(before, r, t, d, ops@[i as int]@, rest);
            let now = steps(out@) + held(retain as nat, insert@, delete as nat);
            assert(now =~= before + holding(r, t, d, ops@[i as int]@));
            assert(now + rest =~= before + (holding(r, t, d, ops@[i as int]@) + rest));
        }
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        let all = steps(out@) + held(retain as nat, insert@, delete as nat);
        assert(all + steps(ops@).skip(i as int) =~= all);
        lemma_drop_last_retain(steps(out@), retain as nat);
        let written = steps(out@) + held(0, insert@, delete as nat);
        if retain > 0 {
            assert(held(retain as nat, insert@, delete as nat) =~= held(retain as nat, seq![], 0));
            assert(written =~= steps(out@));
            assert(refines(all, written));
            assert forall|i: int| 0 <= i < written.len() implies #[trigger] written[i].len() > 0 by {
                assert(all[i].len() > 0);
            }
            assert forall|i: int| 0 < i < written.len() implies may_follow(written[i - 1], #[trigger] written[i]) by {
                assert(may_follow(all[i - 1], all[i]));
            }
            if written.len() > 0 {
                assert(may_follow(all[written.len() - 1], all[written.len() as int]));
            }
        } else {
            assert(written == all);
        }
        assert(refines(steps(ops@), written));
        assert(is_canonical(written));
    }
    flush_run(&mut out, insert, delete);
    out
}

#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures steps(final(out)@) == steps(old(out)@) + held(retain as nat, seq![], 0),
))]
fn flush_retain(out: &mut Vec<Op>, retain: usize) {
    if retain > 0 {
        out.push(Op::Retain(retain));
    }
    #[cfg(verus_keep_ghost)]
    proof! { assert(steps(out@) =~= steps(old(out)@) + held(retain as nat, seq![], 0)); }
}

#[cfg_attr(verus_keep_ghost, verus_spec(
    ensures steps(final(out)@) == steps(old(out)@) + held(0, insert@, delete as nat),
))]
fn flush_run(out: &mut Vec<Op>, insert: Vec<u8>, delete: usize) {
    #[cfg(verus_keep_ghost)]
    proof_decl! { let ghost text = insert@; }
    if !insert.is_empty() {
        out.push(Op::Insert(insert));
    }
    if delete > 0 {
        out.push(Op::Delete(delete));
    }
    #[cfg(verus_keep_ghost)]
    proof! { assert(steps(out@) =~= steps(old(out)@) + held(0, text, delete as nat)); }
}

/// The ops that replace the `len` bytes at `at` with `text`, as asked: all of
/// them deleted and the whole of `text` inserted.
#[cfg_attr(verus_keep_ghost, verus_spec(out =>
    ensures
        is_canonical(steps(out@)),
        forall|s: Seq<u8>| #![trigger run(s, steps(out@))] #![trigger fits(s, steps(out@))]
            at + len <= s.len() <= usize::MAX ==>
            fits(s, steps(out@)) && run(s, steps(out@)) == s.take(at as int) + text@ + s.skip(at + len),
))]
pub fn replace(at: usize, len: usize, text: &[u8]) -> Vec<Op> {
    let mut ops = Vec::with_capacity(3);
    ops.push(Op::Retain(at));
    ops.push(Op::Insert(copied(text)));
    ops.push(Op::Delete(len));
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost asked = steps(ops@);
        lemma_replace(asked, at as nat, len as nat, text@);
    }
    let out = canonical(&ops);
    #[cfg(verus_keep_ghost)]
    proof! {
        assert forall|s: Seq<u8>| #![trigger run(s, steps(out@))] #![trigger fits(s, steps(out@))]
            at + len <= s.len() <= usize::MAX implies
            fits(s, steps(out@)) && run(s, steps(out@)) == s.take(at as int) + text@ + s.skip(at + len) by {
            assert(run(s, asked) == run(s, steps(out@)));
        }
    }
    out
}

/// `source` with `ops` applied, or `None` when they read past its end.
#[cfg_attr(verus_keep_ghost, verus_spec(made =>
    ensures
        made is Some <==> fits(source@, steps(ops@)),
        made is Some ==> made->0@ == run(source@, steps(ops@)),
))]
pub fn apply(source: &[u8], ops: &[Op]) -> Option<Vec<u8>> {
    let mut out: Vec<u8> = Vec::with_capacity(source.len());
    let mut at = 0usize;
    let mut i = 0usize;
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(source@.skip(0) =~= source@);
        assert(steps(ops@).skip(0) =~= steps(ops@));
        assert(out@ + run(source@, steps(ops@)) =~= run(source@, steps(ops@)));
    }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= ops@.len(),
            at <= source@.len(),
            at + reads(steps(ops@).skip(i as int)) == reads(steps(ops@)),
            out@ + run(source@.skip(at as int), steps(ops@).skip(i as int)) == run(source@, steps(ops@)),
        decreases ops@.len() - i,
    ))]
    while i < ops.len() {
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost before = out@;
            let ghost left = source@.skip(at as int);
            let ghost rest = steps(ops@).skip(i as int + 1);
            lemma_next(ops@, i as int);
            assert(ops@[i as int]@ is Insert || at + ops@[i as int]@.len() + reads(rest) == at + reads(steps(ops@).skip(i as int)));
        }
        match &ops[i] {
            Op::Retain(n) => {
                if *n > source.len() - at {
                    return None;
                }
                out.extend_from_slice(&source[at..at + *n]);
                #[cfg(verus_keep_ghost)]
                proof! {
                    assert(out@ =~= before + left.take(*n as int));
                    assert(left.skip(*n as int) =~= source@.skip(at + *n));
                    assert(out@ + run(left.skip(*n as int), rest) =~= before + (left.take(*n as int) + run(left.skip(*n as int), rest)));
                }
                at += *n;
            }
            Op::Insert(t) => {
                out.extend_from_slice(t);
                #[cfg(verus_keep_ghost)]
                proof! {
                    assert(out@ =~= before + t@);
                    assert(out@ + run(left, rest) =~= before + (t@ + run(left, rest)));
                }
            }
            Op::Delete(n) => {
                if *n > source.len() - at {
                    return None;
                }
                #[cfg(verus_keep_ghost)]
                proof! { assert(left.skip(*n as int) =~= source@.skip(at + *n)); }
                at += *n;
            }
        }
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof_decl! { let ghost before = out@; }
    out.extend_from_slice(&source[at..]);
    #[cfg(verus_keep_ghost)]
    proof! { assert(out@ =~= before + source@.skip(at as int)); }
    Some(out)
}

/// The ops that undo `ops`: read against the text `ops` made from `source`,
/// they give `source` back. A delete becomes an insert of the bytes it took,
/// so `source` must be the text `ops` were applied to.
///
/// # Panics
///
/// When `ops` read past the end of `source`.
#[cfg_attr(verus_keep_ghost, verus_spec(back =>
    requires fits(source@, steps(ops@)),
    ensures
        is_canonical(steps(back@)),
        run(source@, steps(ops@)).len() <= usize::MAX ==>
            fits(run(source@, steps(ops@)), steps(back@))
            && run(run(source@, steps(ops@)), steps(back@)) == source@,
))]
pub fn invert(source: &[u8], ops: &[Op]) -> Vec<Op> {
    let mut out: Vec<Op> = Vec::with_capacity(ops.len());
    let mut at = 0usize;
    let mut i = 0usize;
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(source@.skip(0) =~= source@);
        assert(steps(ops@).skip(0) =~= steps(ops@));
        assert(steps(out@) + inverted(source@, steps(ops@)) =~= inverted(source@, steps(ops@)));
        assert(source.len() == source@.len());
    }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            i <= ops@.len(),
            at + reads(steps(ops@).skip(i as int)) <= source@.len() <= usize::MAX,
            steps(out@) + inverted(source@.skip(at as int), steps(ops@).skip(i as int))
                == inverted(source@, steps(ops@)),
        decreases ops@.len() - i,
    ))]
    while i < ops.len() {
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost before = out@;
            let ghost left = source@.skip(at as int);
            let ghost rest = steps(ops@).skip(i as int + 1);
            lemma_next(ops@, i as int);
            assert(ops@[i as int]@ is Insert || at + ops@[i as int]@.len() + reads(rest) == at + reads(steps(ops@).skip(i as int)));
        }
        match &ops[i] {
            Op::Retain(n) => {
                out.push(Op::Retain(*n));
                #[cfg(verus_keep_ghost)]
                proof! { assert(left.skip(*n as int) =~= source@.skip(at + *n)); }
                at += *n;
            }
            Op::Insert(t) => out.push(Op::Delete(t.len())),
            Op::Delete(n) => {
                out.push(Op::Insert(copied(&source[at..at + *n])));
                #[cfg(verus_keep_ghost)]
                proof! {
                    assert(source@.subrange(at as int, at + *n) =~= left.take(*n as int));
                    assert(left.skip(*n as int) =~= source@.skip(at + *n));
                }
                at += *n;
            }
        }
        #[cfg(verus_keep_ghost)]
        proof! {
            let done = out@[out@.len() - 1]@;
            let after = inverted(source@.skip(at as int), rest);
            lemma_push(before, out@[out@.len() - 1]);
            assert(steps(out@) + after =~= steps(before) + (seq![done] + after));
        }
        i += 1;
    }
    #[cfg(verus_keep_ghost)]
    proof! {
        assert(steps(out@) =~= inverted(source@, steps(ops@)));
        lemma_inverted(source@, steps(ops@));
    }
    canonical(&out)
}

/// The one list of ops that does `first` and then `then`, where `then` reads
/// the text `first` made.
#[cfg_attr(verus_keep_ghost, verus_spec(both =>
    ensures
        is_canonical(steps(both@)),
        forall|s: Seq<u8>|
            #![trigger run(run(s, steps(first@)), steps(then@))] #![trigger fits(s, steps(both@))]
            s.len() <= usize::MAX
            && fits(s, steps(first@))
            && fits(run(s, steps(first@)), steps(then@)) ==>
                fits(s, steps(both@))
                && run(run(s, steps(first@)), steps(then@)) == run(s, steps(both@)),
))]
pub fn compose(first: &[Op], then: &[Op]) -> Vec<Op> {
    let mut a = Cursor::new(first);
    let mut b = Cursor::new(then);
    let mut out: Vec<Op> = Vec::new();
    #[cfg(verus_keep_ghost)]
    proof! { assert(steps(out@) + composed(a@, b@) =~= composed(a@, b@)); }
    #[cfg_attr(verus_keep_ghost, verus_spec(
        invariant
            a.sound(),
            b.sound(),
            steps(out@) + composed(a@, b@) == composed(steps(first@), steps(then@)),
        ensures
            steps(out@) == composed(steps(first@), steps(then@)),
        decreases a@.len() + b@.len(),
    ))]
    loop {
        #[cfg(verus_keep_ghost)]
        proof_decl! {
            let ghost before = out@;
            let ghost (left, right) = (a@, b@);
        }
        // What `first` deleted never reaches `then`; what `then` inserts
        // reads nothing of `first`.
        if let Some(Op::Delete(n)) = a.peek() {
            out.push(Op::Delete(n));
            a.take(n);
            #[cfg(verus_keep_ghost)]
            proof! { lemma_composed_step(before, out@, left, right, a@, b@); }
            continue;
        }
        if let Some(Op::Insert(t)) = b.peek() {
            b.take(t.len());
            out.push(Op::Insert(t));
            #[cfg(verus_keep_ghost)]
            proof! { lemma_composed_step(before, out@, left, right, a@, b@); }
            continue;
        }
        // Past their ends both keep what is left, so once both are spent
        // the rest is a retain, which is left out.
        let (x, y) = match (a.peek(), b.peek()) {
            (None, None) => {
                #[cfg(verus_keep_ghost)]
                proof! { assert(steps(out@) + composed(a@, b@) =~= steps(out@)); }
                break;
            }
            (x, y) => (x.unwrap_or(Op::Retain(usize::MAX)), y.unwrap_or(Op::Retain(usize::MAX))),
        };
        let n = op_len(&x).min(op_len(&y));
        match (x, y) {
            (Op::Retain(_), Op::Retain(_)) => out.push(Op::Retain(n)),
            (Op::Retain(_), Op::Delete(_)) => out.push(Op::Delete(n)),
            (Op::Insert(t), Op::Retain(_)) => out.push(Op::Insert(copied(&t[..n]))),
            // `then` deletes what `first` inserted: neither reaches the result.
            (Op::Insert(_), Op::Delete(_)) => {}
            _ => unreachable!("deletes of `first` and inserts of `then` are taken above"),
        }
        a.take(n);
        b.take(n);
        #[cfg(verus_keep_ghost)]
        proof! { lemma_composed_step(before, out@, left, right, a@, b@); }
    }
    #[cfg(verus_keep_ghost)]
    proof_decl! {
        let ghost asked = steps(out@);
        lemma_composed(steps(first@), steps(then@));
    }
    let both = canonical(&out);
    #[cfg(verus_keep_ghost)]
    proof! {
        assert forall|s: Seq<u8>|
            #![trigger run(run(s, steps(first@)), steps(then@))] #![trigger fits(s, steps(both@))]
            s.len() <= usize::MAX && fits(s, steps(first@)) && fits(run(s, steps(first@)), steps(then@)) implies
            fits(s, steps(both@)) && run(run(s, steps(first@)), steps(then@)) == run(s, steps(both@)) by {
            assert(run(s, asked) == run(s, steps(both@)));
        }
    }
    both
}

#[cfg_attr(verus_keep_ghost, verus_spec(n => ensures n == op@.len()))]
fn op_len(op: &Op) -> usize {
    match op {
        Op::Retain(n) | Op::Delete(n) => *n,
        Op::Insert(t) => t.len(),
    }
}

/// `bytes`, owned. `to_vec`, for which Verus has no specification.
#[cfg_attr(verus_keep_ghost, verus_spec(out => ensures out@ == bytes@))]
fn copied(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    out.extend_from_slice(bytes);
    #[cfg(verus_keep_ghost)]
    proof! { assert(out@ =~= bytes@); }
    out
}

/// A walk over a list of ops that can take part of one.
#[cfg_attr(verus_keep_ghost, verus_verify)]
struct Cursor<'a> {
    ops: &'a [Op],
    /// How much of `ops[0]` is already taken.
    used: usize,
}

#[cfg_attr(verus_keep_ghost, cfg_eval, verus_verify)]
impl<'a> Cursor<'a> {
    #[cfg_attr(verus_keep_ghost, verus_spec(c => ensures c.sound(), c@ == steps(ops@)))]
    fn new(ops: &'a [Op]) -> Cursor<'a> {
        let c = Cursor { ops, used: 0 };
        #[cfg(verus_keep_ghost)]
        proof! { lemma_uncut(steps(ops@)); }
        c
    }

    /// What is left of the current op, or `None` past the end.
    #[cfg_attr(verus_keep_ghost, verus_spec(op =>
        requires self.sound(),
        ensures
            op is None <==> self@.len() == 0,
            op is Some ==> op->0@ == self@[0],
    ))]
    fn peek(&self) -> Option<Op> {
        let op = self.ops.first()?;
        Some(match op {
            Op::Retain(n) => Op::Retain(*n - self.used),
            Op::Delete(n) => Op::Delete(*n - self.used),
            Op::Insert(t) => Op::Insert(copied(&t[self.used..])),
        })
    }

    /// Take `n` of the current op, moving on when it is spent. Past the end
    /// it does nothing.
    #[cfg_attr(verus_keep_ghost, verus_spec(
        requires
            old(self).sound(),
            old(self)@.len() > 0 ==> n <= old(self)@[0].len(),
        ensures
            final(self).sound(),
            final(self)@ == advance(old(self)@, n as nat),
    ))]
    fn take(&mut self, n: usize) {
        let Some(op) = self.ops.first() else { return };
        #[cfg(verus_keep_ghost)]
        proof! {
            assert(self@[0] == steps(self.ops@)[0].cut(self.used as nat));
            assert(op@ == steps(self.ops@)[0]);
            lemma_cut_again(steps(self.ops@), self.used as nat, n as nat);
        }
        let len = op_len(op);
        self.used += n;
        if self.used >= len {
            #[cfg(verus_keep_ghost)]
            proof! { lemma_uncut(steps(self.ops@).skip(1)); }
            self.ops = &self.ops[1..];
            self.used = 0;
            #[cfg(verus_keep_ghost)]
            proof! { assert(steps(self.ops@) =~= steps(old(self).ops@).skip(1)); }
        }
    }
}
