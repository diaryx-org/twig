//! The model `algebra.rs` is held to, and the laws of it. Only Verus
//! compiles this file.
//!
//! An op is a [`Step`], whose lengths have no ceiling. [`run`] is what a list
//! of steps makes of a text, and [`fits`] whether they read past its end;
//! every law is a statement about those two.

use vstd::prelude::*;

use super::{Cursor, Op};

verus! {

/// An [`Op`] as the proofs see it.
pub enum Step {
    Retain(nat),
    Insert(Seq<u8>),
    Delete(nat),
}

impl Step {
    pub open spec fn len(self) -> nat {
        match self {
            Step::Retain(n) | Step::Delete(n) => n,
            Step::Insert(t) => t.len(),
        }
    }

    /// What is left once `n` of it is taken.
    pub open spec fn cut(self, n: nat) -> Step {
        match self {
            Step::Retain(m) => Step::Retain((m - n) as nat),
            Step::Delete(m) => Step::Delete((m - n) as nat),
            Step::Insert(t) => Step::Insert(t.skip(n as int)),
        }
    }
}

impl View for Op {
    type V = Step;

    open spec fn view(&self) -> Step {
        match self {
            Op::Retain(n) => Step::Retain(*n as nat),
            Op::Insert(t) => Step::Insert(t@),
            Op::Delete(n) => Step::Delete(*n as nat),
        }
    }
}

pub open spec fn steps(ops: Seq<Op>) -> Seq<Step> {
    Seq::new(ops.len(), |i: int| ops[i]@)
}

pub open spec fn at_most_max(n: nat) -> nat {
    if n > usize::MAX { usize::MAX as nat } else { n }
}

// ── what steps mean ────────────────────────────────────────────────────────

/// How many bytes of the source the steps read.
pub open spec fn reads(ops: Seq<Step>) -> nat
    decreases ops.len(),
{
    if ops.len() == 0 {
        0
    } else {
        (match ops[0] {
            Step::Retain(n) | Step::Delete(n) => n,
            Step::Insert(_) => 0,
        }) + reads(ops.skip(1))
    }
}

pub open spec fn fits(s: Seq<u8>, ops: Seq<Step>) -> bool {
    reads(ops) <= s.len()
}

/// The text the steps make of `s`. What they do not reach is kept.
pub open spec fn run(s: Seq<u8>, ops: Seq<Step>) -> Seq<u8>
    decreases ops.len(),
{
    if ops.len() == 0 {
        s
    } else {
        match ops[0] {
            Step::Retain(n) => s.take(n as int) + run(s.skip(n as int), ops.skip(1)),
            Step::Insert(t) => t + run(s, ops.skip(1)),
            Step::Delete(n) => run(s.skip(n as int), ops.skip(1)),
        }
    }
}

/// `b` does all that `a` does: it fits every text `a` fits, and makes the
/// same of it. It may fit more, since a retain at the end is left out.
pub open spec fn refines(a: Seq<Step>, b: Seq<Step>) -> bool {
    forall|s: Seq<u8>| #![trigger run(s, a)] #![trigger fits(s, b)]
        s.len() <= usize::MAX && fits(s, a) ==> fits(s, b) && run(s, a) == run(s, b)
}

// ── the one spelling ───────────────────────────────────────────────────────

/// Whether `b` may follow `a`: never two of a kind, and never an insert
/// after a delete.
pub open spec fn may_follow(a: Step, b: Step) -> bool {
    match (a, b) {
        (Step::Retain(_), Step::Retain(_)) => false,
        (Step::Insert(_), Step::Insert(_)) => false,
        (Step::Delete(_), Step::Delete(_)) => false,
        (Step::Delete(_), Step::Insert(_)) => false,
        _ => true,
    }
}

pub open spec fn is_spelled(ops: Seq<Step>) -> bool {
    &&& forall|i: int| 0 <= i < ops.len() ==> #[trigger] ops[i].len() > 0
    &&& forall|i: int| 0 < i < ops.len() ==> may_follow(ops[i - 1], #[trigger] ops[i])
}

pub open spec fn is_canonical(ops: Seq<Step>) -> bool {
    is_spelled(ops) && (ops.len() > 0 ==> !(ops.last() is Retain))
}

// ── canonical ──────────────────────────────────────────────────────────────

/// The steps `canonical` has read and not written.
pub open spec fn held(retain: nat, insert: Seq<u8>, delete: nat) -> Seq<Step> {
    (if retain > 0 { seq![Step::Retain(retain)] } else { seq![] })
    + (if insert.len() > 0 { seq![Step::Insert(insert)] } else { seq![] })
    + (if delete > 0 { seq![Step::Delete(delete)] } else { seq![] })
}

/// What it has once it reads `op` as well, written or not.
pub open spec fn holding(retain: nat, insert: Seq<u8>, delete: nat, op: Step) -> Seq<Step> {
    if op.len() == 0 {
        held(retain, insert, delete)
    } else {
        match op {
            Step::Retain(n) => held(0, insert, delete) + held(at_most_max(retain + n), seq![], 0),
            Step::Insert(t) => held(retain, seq![], 0) + held(0, insert + t, delete),
            Step::Delete(n) => held(retain, seq![], 0) + held(0, insert, at_most_max(delete + n)),
        }
    }
}

/// The step at `i` and the steps after it.
pub proof fn lemma_next(ops: Seq<Op>, i: int)
    requires
        0 <= i < ops.len(),
    ensures
        steps(ops).skip(i).len() > 0,
        steps(ops).skip(i)[0] == ops[i]@,
        steps(ops).skip(i).skip(1) == steps(ops).skip(i + 1),
        steps(ops).skip(i) == seq![ops[i]@] + steps(ops).skip(i + 1),
        reads(steps(ops).skip(i))
            == (if ops[i]@ is Insert { 0 } else { ops[i]@.len() }) + reads(steps(ops).skip(i + 1)),
{
    assert(steps(ops).skip(i).skip(1) =~= steps(ops).skip(i + 1));
    assert(steps(ops).skip(i) =~= seq![ops[i]@] + steps(ops).skip(i + 1));
}

pub proof fn lemma_push(ops: Seq<Op>, op: Op)
    ensures
        steps(ops.push(op)) == steps(ops) + seq![op@],
{
    assert(steps(ops.push(op)) =~= steps(ops) + seq![op@]);
}

/// One step, then the rest.
pub proof fn lemma_step(s: Seq<u8>, op: Step, rest: Seq<Step>)
    ensures
        reads(seq![op] + rest) == (if op is Insert { 0 } else { op.len() }) + reads(rest),
        run(s, seq![op] + rest) == (match op {
            Step::Retain(n) => s.take(n as int) + run(s.skip(n as int), rest),
            Step::Insert(t) => t + run(s, rest),
            Step::Delete(n) => run(s.skip(n as int), rest),
        }),
{
    assert((seq![op] + rest).skip(1) =~= rest);
}

/// What the held steps make, then the rest.
proof fn lemma_held(s: Seq<u8>, retain: nat, insert: Seq<u8>, delete: nat, rest: Seq<Step>)
    ensures
        reads(held(retain, insert, delete) + rest) == retain + delete + reads(rest),
        retain + delete <= s.len() ==>
            run(s, held(retain, insert, delete) + rest)
                == s.take(retain as int) + insert + run(s.skip((retain + delete) as int), rest),
{
    let d = (if delete > 0 { seq![Step::Delete(delete)] } else { Seq::<Step>::empty() }) + rest;
    let i = (if insert.len() > 0 { seq![Step::Insert(insert)] } else { Seq::<Step>::empty() }) + d;
    let all = held(retain, insert, delete) + rest;
    let after = s.skip(retain as int);
    lemma_step(after, Step::Delete(delete), rest);
    lemma_step(after, Step::Insert(insert), d);
    lemma_step(s, Step::Retain(retain), i);
    if delete == 0 { assert(d =~= rest); }
    if insert.len() == 0 { assert(i =~= d); }
    if retain == 0 { assert(all =~= i); } else { assert(all =~= seq![Step::Retain(retain)] + i); }
    if retain + delete <= s.len() {
        assert(after.skip(delete as int) =~= s.skip((retain + delete) as int));
        let end = run(s.skip((retain + delete) as int), rest);
        assert(s.skip(0) =~= s);
        assert(after.skip(0) =~= after);
        assert(run(after, d) == end);
        assert(run(after, i) =~= insert + end);
        assert(run(s, all) =~= s.take(retain as int) + (insert + end));
        assert(run(s, all) =~= s.take(retain as int) + insert + end);
    }
}

/// Steps that come before two lists do not tell them apart.
proof fn lemma_after(x: Seq<Step>, a: Seq<Step>, b: Seq<Step>)
    requires
        refines(a, b),
    ensures
        refines(x + a, x + b),
    decreases x.len(),
{
    if x.len() == 0 {
        assert(x + a =~= a);
        assert(x + b =~= b);
    } else {
        let rest = x.skip(1);
        lemma_after(rest, a, b);
        assert(x + a =~= seq![x[0]] + (rest + a));
        assert(x + b =~= seq![x[0]] + (rest + b));
        assert forall|s: Seq<u8>| #![trigger run(s, x + a)] #![trigger fits(s, x + b)]
            s.len() <= usize::MAX && fits(s, x + a) implies
            fits(s, x + b) && run(s, x + a) == run(s, x + b) by {
            lemma_step(s, x[0], rest + a);
            lemma_step(s, x[0], rest + b);
            let left = if x[0] is Insert { s } else { s.skip(x[0].len() as int) };
            assert(fits(left, rest + a));
            assert(run(left, rest + a) == run(left, rest + b));
        }
    }
}

/// [`lemma_hold`], for one text and nothing written yet.
proof fn lemma_hold_on(s: Seq<u8>, retain: nat, insert: Seq<u8>, delete: nat, op: Step, rest: Seq<Step>)
    requires
        retain == 0 || (insert.len() == 0 && delete == 0),
        s.len() <= usize::MAX,
        fits(s, held(retain, insert, delete) + (seq![op] + rest)),
    ensures
        fits(s, holding(retain, insert, delete, op) + rest),
        run(s, held(retain, insert, delete) + (seq![op] + rest))
            == run(s, holding(retain, insert, delete, op) + rest),
{
    let now = holding(retain, insert, delete, op);
    let left = s.skip((retain + delete) as int);
    lemma_held(s, retain, insert, delete, seq![op] + rest);
    lemma_step(left, op, rest);
    if op.len() == 0 {
        lemma_held(s, retain, insert, delete, rest);
        assert(left.skip(0) =~= left);
        assert(left.take(0) + run(left, rest) =~= run(left, rest));
        if op is Insert {
            assert(op->Insert_0 + run(left, rest) =~= run(left, rest));
        }
    } else {
        match op {
            Step::Retain(n) => {
                let last = held(n, seq![], 0);
                let end = run(s.skip((retain + delete + n) as int), rest);
                assert(left.skip(n as int) =~= s.skip((retain + delete + n) as int));
                if retain > 0 {
                    assert(now + rest =~= held(retain + n, seq![], 0) + rest);
                    lemma_held(s, retain + n, seq![], 0, rest);
                    assert(s.take(retain as int) + insert + (left.take(n as int) + end)
                        =~= s.take((retain + n) as int) + Seq::<u8>::empty() + end);
                } else {
                    assert(now + rest =~= held(0, insert, delete) + (last + rest));
                    lemma_held(s, 0, insert, delete, last + rest);
                    lemma_held(left, n, seq![], 0, rest);
                    assert(left.take(n as int) + Seq::<u8>::empty() + end =~= left.take(n as int) + end);
                }
            },
            Step::Insert(t) => {
                assert(now + rest =~= held(retain, insert + t, delete) + rest);
                lemma_held(s, retain, insert + t, delete, rest);
                assert(s.take(retain as int) + insert + (t + run(left, rest))
                    =~= s.take(retain as int) + (insert + t) + run(left, rest));
            },
            Step::Delete(n) => {
                assert(now + rest =~= held(retain, insert, delete + n) + rest);
                lemma_held(s, retain, insert, delete + n, rest);
                assert(left.skip(n as int) =~= s.skip((retain + delete + n) as int));
            },
        }
    }
}

/// [`lemma_hold`]'s second half: the spelling.
proof fn lemma_hold_spelled(before: Seq<Step>, retain: nat, insert: Seq<u8>, delete: nat, op: Step)
    requires
        retain == 0 || (insert.len() == 0 && delete == 0),
        retain == 0 && insert.len() == 0 && delete == 0 ==> before.len() == 0,
        // What is written is written up to a retain, unless one is held.
        retain == 0 && before.len() > 0 ==> before.last() is Retain,
        is_spelled(before + held(retain, insert, delete)),
    ensures
        is_spelled(before + holding(retain, insert, delete, op)),
{
    let old_all = before + held(retain, insert, delete);
    let all = before + holding(retain, insert, delete, op);
    assert forall|i: int| 0 <= i < all.len() implies #[trigger] all[i].len() > 0 by {
        if i < before.len() {
            assert(old_all[i].len() > 0);
        }
    }
    assert forall|i: int| 0 < i < all.len() implies may_follow(all[i - 1], #[trigger] all[i]) by {
        if i <= before.len() && i < old_all.len() {
            assert(may_follow(old_all[i - 1], old_all[i]));
        }
    }
}

/// Reading one more step changes neither what is made nor the spelling.
pub proof fn lemma_hold(before: Seq<Step>, retain: nat, insert: Seq<u8>, delete: nat, op: Step, rest: Seq<Step>)
    requires
        retain == 0 || (insert.len() == 0 && delete == 0),
        // Something is held as soon as anything is written.
        retain == 0 && insert.len() == 0 && delete == 0 ==> before.len() == 0,
        // What is written is written up to a retain, unless one is held.
        retain == 0 && before.len() > 0 ==> before.last() is Retain,
        is_spelled(before + held(retain, insert, delete)),
    ensures
        refines(
            before + (held(retain, insert, delete) + (seq![op] + rest)),
            before + (holding(retain, insert, delete, op) + rest),
        ),
        is_spelled(before + holding(retain, insert, delete, op)),
{
    let was = held(retain, insert, delete) + (seq![op] + rest);
    let now = holding(retain, insert, delete, op) + rest;
    assert forall|s: Seq<u8>| #![trigger run(s, was)] #![trigger fits(s, now)]
        s.len() <= usize::MAX && fits(s, was) implies fits(s, now) && run(s, was) == run(s, now) by {
        lemma_hold_on(s, retain, insert, delete, op, rest);
    }
    lemma_after(before, was, now);
    lemma_hold_spelled(before, retain, insert, delete, op);
}

/// A retain with nothing after it says nothing.
pub proof fn lemma_drop_last_retain(before: Seq<Step>, retain: nat)
    ensures
        refines(before + held(retain, seq![], 0), before),
{
    let none = Seq::<Step>::empty();
    let last = held(retain, seq![], 0);
    assert forall|s: Seq<u8>| #![trigger run(s, last)] #![trigger fits(s, none)]
        s.len() <= usize::MAX && fits(s, last) implies
        fits(s, none) && run(s, last) == run(s, none) by {
        lemma_held(s, retain, seq![], 0, none);
        assert(last + none =~= last);
        assert(s.take(retain as int) + Seq::<u8>::empty() + s.skip(retain as int) =~= s);
    }
    lemma_after(before, last, none);
    assert(before + none =~= before);
}

pub proof fn lemma_replace(ops: Seq<Step>, at: nat, len: nat, text: Seq<u8>)
    requires
        ops =~= seq![Step::Retain(at), Step::Insert(text), Step::Delete(len)],
    ensures
        forall|s: Seq<u8>| #![trigger run(s, ops)] #![trigger fits(s, ops)] at + len <= s.len() ==>
            fits(s, ops) && run(s, ops) == s.take(at as int) + text + s.skip((at + len) as int),
{
    let none = Seq::<Step>::empty();
    let end = seq![Step::Delete(len)];
    let mid = seq![Step::Insert(text)] + end;
    assert(ops =~= seq![Step::Retain(at)] + mid);
    assert(end =~= seq![Step::Delete(len)] + none);
    assert forall|s: Seq<u8>| #![trigger run(s, ops)] #![trigger fits(s, ops)] at + len <= s.len() implies
        fits(s, ops) && run(s, ops) == s.take(at as int) + text + s.skip((at + len) as int) by {
        let left = s.skip(at as int);
        lemma_step(s, Step::Retain(at), mid);
        lemma_step(left, Step::Insert(text), end);
        lemma_step(left, Step::Delete(len), none);
        assert(left.skip(len as int) =~= s.skip((at + len) as int));
        assert(run(s, ops) =~= s.take(at as int) + text + s.skip((at + len) as int));
    }
}

// ── invert ─────────────────────────────────────────────────────────────────

/// The steps that undo `ops`, one for one.
pub open spec fn inverted(s: Seq<u8>, ops: Seq<Step>) -> Seq<Step>
    decreases ops.len(),
{
    if ops.len() == 0 {
        seq![]
    } else {
        match ops[0] {
            Step::Retain(n) => seq![Step::Retain(n)] + inverted(s.skip(n as int), ops.skip(1)),
            Step::Insert(t) => seq![Step::Delete(t.len())] + inverted(s, ops.skip(1)),
            Step::Delete(n) => seq![Step::Insert(s.take(n as int))] + inverted(s.skip(n as int), ops.skip(1)),
        }
    }
}

/// An edit and then its inverse is no edit.
pub proof fn lemma_inverted(s: Seq<u8>, ops: Seq<Step>)
    requires
        fits(s, ops),
    ensures
        fits(run(s, ops), inverted(s, ops)),
        run(run(s, ops), inverted(s, ops)) == s,
    decreases ops.len(),
{
    if ops.len() > 0 {
        let rest = ops.skip(1);
        let made = run(s, ops);
        match ops[0] {
            Step::Retain(n) => {
                let left = s.skip(n as int);
                lemma_inverted(left, rest);
                lemma_step(made, Step::Retain(n), inverted(left, rest));
                assert(made.skip(n as int) =~= run(left, rest));
                assert(made.take(n as int) + left =~= s);
            },
            Step::Insert(t) => {
                lemma_inverted(s, rest);
                lemma_step(made, Step::Delete(t.len()), inverted(s, rest));
                assert(made.skip(t.len() as int) =~= run(s, rest));
            },
            Step::Delete(n) => {
                let left = s.skip(n as int);
                lemma_inverted(left, rest);
                lemma_step(made, Step::Insert(s.take(n as int)), inverted(left, rest));
                assert(s.take(n as int) + left =~= s);
            },
        }
    }
}

// ── compose ────────────────────────────────────────────────────────────────

/// `ops` with `n` of the first one taken.
pub open spec fn advance(ops: Seq<Step>, n: nat) -> Seq<Step> {
    if ops.len() == 0 {
        ops
    } else if n >= ops[0].len() {
        ops.skip(1)
    } else {
        seq![ops[0].cut(n)] + ops.skip(1)
    }
}

/// How much one turn of `compose` takes of each, when `a` does not begin with
/// a delete nor `b` with an insert.
pub open spec fn turn(a: Seq<Step>, b: Seq<Step>) -> nat {
    if a.len() == 0 {
        b[0].len()
    } else if b.len() == 0 || a[0].len() <= b[0].len() {
        a[0].len()
    } else {
        b[0].len()
    }
}

/// What that turn writes.
pub open spec fn written(a: Seq<Step>, b: Seq<Step>) -> Seq<Step> {
    let n = turn(a, b);
    let deletes = b.len() > 0 && b[0] is Delete;
    if a.len() > 0 && a[0] is Insert {
        if deletes { seq![] } else { seq![Step::Insert(a[0]->Insert_0.take(n as int))] }
    } else {
        if deletes { seq![Step::Delete(n)] } else { seq![Step::Retain(n)] }
    }
}

/// The steps `compose` writes, before they are put in their one spelling.
pub open spec fn composed(a: Seq<Step>, b: Seq<Step>) -> Seq<Step>
    decreases a.len() + b.len(),
{
    if a.len() > 0 && a[0] is Delete {
        seq![a[0]] + composed(a.skip(1), b)
    } else if b.len() > 0 && b[0] is Insert {
        seq![b[0]] + composed(a, b.skip(1))
    } else if a.len() == 0 && b.len() == 0 {
        seq![]
    } else {
        written(a, b) + composed(advance(a, turn(a, b)), advance(b, turn(a, b)))
    }
}

/// One turn of `compose`'s loop is one unfolding of [`composed`].
pub proof fn lemma_composed_step(
    before: Seq<Op>, after: Seq<Op>, a: Seq<Step>, b: Seq<Step>, a2: Seq<Step>, b2: Seq<Step>,
)
    requires
        a.len() + b.len() > 0,
        ({
            if a.len() > 0 && a[0] is Delete {
                &&& steps(after) =~= steps(before) + seq![a[0]]
                &&& a2 == advance(a, a[0].len())
                &&& b2 == b
            } else if b.len() > 0 && b[0] is Insert {
                &&& steps(after) =~= steps(before) + seq![b[0]]
                &&& a2 == a
                &&& b2 == advance(b, b[0].len())
            } else {
                &&& steps(after) =~= steps(before) + written(a, b)
                &&& a2 == advance(a, turn(a, b))
                &&& b2 == advance(b, turn(a, b))
            }
        }),
    ensures
        steps(after) + composed(a2, b2) == steps(before) + composed(a, b),
        a2.len() + b2.len() < a.len() + b.len(),
{
    assert(steps(after) + composed(a2, b2) =~= steps(before) + composed(a, b));
}

/// Taking `n` of the first step, where it is not a delete, takes that much
/// from the front of what the steps make.
proof fn lemma_advance(s: Seq<u8>, a: Seq<Step>, n: nat)
    requires
        fits(s, a),
        a.len() > 0,
        !(a[0] is Delete),
        n <= a[0].len(),
    ensures
        n <= run(s, a).len(),
        a[0] is Retain ==> {
            &&& run(s, a).take(n as int) == s.take(n as int)
            &&& fits(s.skip(n as int), advance(a, n))
            &&& run(s, a).skip(n as int) == run(s.skip(n as int), advance(a, n))
        },
        a[0] is Insert ==> {
            &&& run(s, a).take(n as int) == a[0]->Insert_0.take(n as int)
            &&& fits(s, advance(a, n))
            &&& run(s, a).skip(n as int) == run(s, advance(a, n))
        },
{
    let rest = a.skip(1);
    let made = run(s, a);
    match a[0] {
        Step::Retain(m) => {
            let left = s.skip(n as int);
            lemma_step(left, a[0].cut(n), rest);
            assert(left.skip(m - n) =~= s.skip(m as int));
            assert(made.take(n as int) =~= s.take(n as int));
            assert(made.skip(n as int) =~= left.take(m - n) + run(s.skip(m as int), rest));
            if n == m {
                assert(left.take(0) + run(left, rest) =~= run(left, rest));
            }
        },
        Step::Insert(t) => {
            lemma_step(s, a[0].cut(n), rest);
            assert(made.take(n as int) =~= t.take(n as int));
            assert(made.skip(n as int) =~= t.skip(n as int) + run(s, rest));
            if n == t.len() {
                assert(t.skip(n as int) + run(s, rest) =~= run(s, rest));
            }
        },
        Step::Delete(_) => {},
    }
}

/// Reading `n` bytes with the first step of `b`, a retain or a delete.
proof fn lemma_read(m: Seq<u8>, b: Seq<Step>, n: nat)
    requires
        fits(m, b),
        b.len() > 0,
        !(b[0] is Insert),
        n <= b[0].len(),
    ensures
        fits(m.skip(n as int), advance(b, n)),
        run(m, b) == (if b[0] is Retain { m.take(n as int) } else { seq![] })
            + run(m.skip(n as int), advance(b, n)),
{
    let rest = b.skip(1);
    let left = m.skip(n as int);
    lemma_step(left, b[0].cut(n), rest);
    match b[0] {
        Step::Retain(k) => {
            assert(left.skip(k - n) =~= m.skip(k as int));
            assert(left.take(0) + run(left, rest) =~= run(left, rest));
            assert(run(m, b) =~= m.take(n as int) + (left.take(k - n) + run(m.skip(k as int), rest)));
        },
        Step::Delete(k) => {
            assert(left.skip(k - n) =~= m.skip(k as int));
            assert(run(m, b) =~= Seq::<u8>::empty() + run(m, b));
        },
        Step::Insert(_) => {},
    }
}

/// The composed steps make what `a` and then `b` make.
proof fn lemma_composed_on(s: Seq<u8>, a: Seq<Step>, b: Seq<Step>)
    requires
        fits(s, a),
        fits(run(s, a), b),
    ensures
        fits(s, composed(a, b)),
        run(s, composed(a, b)) == run(run(s, a), b),
    decreases a.len() + b.len(),
{
    let mid = run(s, a);
    if a.len() > 0 && a[0] is Delete {
        let left = s.skip(a[0].len() as int);
        lemma_composed_on(left, a.skip(1), b);
        lemma_step(s, a[0], composed(a.skip(1), b));
    } else if b.len() > 0 && b[0] is Insert {
        lemma_composed_on(s, a, b.skip(1));
        lemma_step(s, b[0], composed(a, b.skip(1)));
    } else if a.len() + b.len() > 0 {
        let n = turn(a, b);
        let (a2, b2) = (advance(a, n), advance(b, n));
        let after = composed(a2, b2);
        // What `b` makes of the middle text, in two parts.
        let kept = if b.len() > 0 && b[0] is Delete { Seq::<u8>::empty() } else { mid.take(n as int) };
        if a.len() > 0 {
            lemma_advance(s, a, n);
        }
        if b.len() > 0 {
            lemma_read(mid, b, n);
        } else {
            assert(mid =~= mid.take(n as int) + mid.skip(n as int));
        }
        assert(run(mid, b) == kept + run(mid.skip(n as int), b2));
        let left = if a.len() > 0 && a[0] is Insert { s } else { s.skip(n as int) };
        assert(mid.skip(n as int) == run(left, a2));
        lemma_composed_on(left, a2, b2);
        if written(a, b).len() > 0 {
            lemma_step(s, written(a, b)[0], after);
            assert(written(a, b) =~= seq![written(a, b)[0]]);
        } else {
            assert(written(a, b) + after =~= after);
            assert(kept + run(left, after) =~= run(left, after));
        }
    }
}

pub proof fn lemma_composed(a: Seq<Step>, b: Seq<Step>)
    ensures
        forall|s: Seq<u8>| #![trigger run(run(s, a), b)] #![trigger fits(s, composed(a, b))]
            fits(s, a) && fits(run(s, a), b) ==>
            fits(s, composed(a, b)) && run(run(s, a), b) == run(s, composed(a, b)),
{
    assert forall|s: Seq<u8>| #![trigger run(run(s, a), b)] #![trigger fits(s, composed(a, b))]
            fits(s, a) && fits(run(s, a), b) implies
        fits(s, composed(a, b)) && run(run(s, a), b) == run(s, composed(a, b)) by {
        lemma_composed_on(s, a, b);
    }
}

// ── the cursor ─────────────────────────────────────────────────────────────

impl<'a> Cursor<'a> {
    /// It never stands at the end of an op, unless the op is empty.
    pub open(super) spec fn sound(&self) -> bool {
        if self.ops@.len() == 0 {
            self.used == 0
        } else {
            self.used == 0 || self.used < self.ops@[0]@.len()
        }
    }
}

impl<'a> View for Cursor<'a> {
    type V = Seq<Step>;

    /// The steps it has not taken.
    open(super) spec fn view(&self) -> Seq<Step> {
        cut_first(steps(self.ops@), self.used as nat)
    }
}

pub open spec fn cut_first(ops: Seq<Step>, n: nat) -> Seq<Step> {
    if ops.len() == 0 { ops } else { seq![ops[0].cut(n)] + ops.skip(1) }
}

pub proof fn lemma_uncut(ops: Seq<Step>)
    ensures
        cut_first(ops, 0) == ops,
{
    if ops.len() > 0 {
        if let Step::Insert(t) = ops[0] {
            assert(t.skip(0) =~= t);
        }
        assert(cut_first(ops, 0) =~= ops);
    }
}

pub proof fn lemma_cut_again(ops: Seq<Step>, m: nat, n: nat)
    requires
        ops.len() > 0,
        m + n <= ops[0].len(),
    ensures
        ops[0].cut(m).len() == ops[0].len() - m,
        ops[0].cut(m).cut(n) == ops[0].cut(m + n),
        cut_first(ops, m).skip(1) == ops.skip(1),
{
    if let Step::Insert(t) = ops[0] {
        assert(t.skip(m as int).skip(n as int) =~= t.skip((m + n) as int));
    }
    assert(cut_first(ops, m).skip(1) =~= ops.skip(1));
}

} // verus!
