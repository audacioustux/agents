---
name: reviewing-unsafe-rust
description: Use when writing or reviewing an unsafe block, a safe wrapper over unsafe internals, a raw pointer, a union, or an FFI boundary — establishing what each unsafe operation requires and who is responsible for guaranteeing it.
uses:
  - name: writing-idiomatic-rust
    source: audacioustux/agents
  - name: hardening-rust-supply-chain
    source: audacioustux/agents
  - name: handling-rust-errors
    source: audacioustux/agents
  - name: configuring-rust-lints
    source: audacioustux/agents
  - name: optimizing-rust-hot-paths
    source: audacioustux/agents
---

# Reviewing Unsafe Rust

## Overview

`unsafe` does not switch off the borrow checker. It unlocks a specific, enumerable set
of operations the compiler cannot verify, and leaves every other rule in force.

Reviewing unsafe code is therefore not a search for danger in general. It is checking,
per operation, what that operation requires and whether something guarantees it.

## When to use

Use for:

- any `unsafe` block or `unsafe fn`
- a safe API whose implementation is unsafe
- raw pointers, unions, `static mut`, or manual `Send`/`Sync`
- any FFI boundary in either direction

Ordinary ownership and dispatch questions belong to `writing-idiomatic-rust`.
Auditing dependencies for unsafe code belongs to `hardening-rust-supply-chain`.
Where `unsafe` is allowed in a crate, and which lints check it, is
`configuring-rust-lints`.

## What unsafe actually grants

Check [who owes the proof](https://doc.rust-lang.org/reference/unsafe-keyword.html),
not just where `unsafe {` appears:

- An `unsafe fn` states what its caller must guarantee. An `unsafe trait` does
  the same for each `unsafe impl`. Document the requirements under `# Safety`;
  justify them at each call or implementation.
- Review raw dereferences, unsafe calls, mutable or unsafe external static access,
  union reads and inline assembly. Even a safe [`#[target_feature]` function](https://doc.rust-lang.org/reference/attributes/codegen.html#r-attributes.codegen.target_feature.safety-restrictions)
  can require an unsafe call: an ordinary x86 dispatcher calling an AVX2 routine
  must establish CPU support first.
- Rust 2024 requires [`unsafe extern` blocks](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-extern.html)
  for imports. Verify the declarations against the foreign ABI. Imported functions
  default to unsafe; mark one `safe` only if callers owe no extra conditions.
  [Unsafe attributes](https://doc.rust-lang.org/edition-guide/rust-2024/unsafe-attributes.html)
  also require the wrapper: for `#[unsafe(no_mangle)]`, check that the exported
  symbol cannot collide. `cargo fix` cannot prove either claim.

Everything else follows safe rules inside the block. Borrowing, lifetimes, and
allocation behave as they always do — a use-after-borrow inside an `unsafe` block is
still `E0502`. This matters because a block wrapping fifty lines to cover one
dereference tells a reviewer nothing about which line is load-bearing. Keep the block
around the operation that needs it.

That principle has a consequence worth stating on its own: `unsafe` is not an escape
hatch. Reaching for it because the borrow checker rejected a design converts a
compile-time error into a runtime one and moves the proof obligation from the compiler
to a person who may not know they inherited it.

Nor is it a performance tool by default. Measure before trading a guarantee for a
number nobody has seen, and try the safe ways to drop a bounds check first; they are
`optimizing-rust-hot-paths` § Bounds checks.

That leaves three valid reasons: a new abstraction std and the ecosystem do not
already provide (a container, an allocator); a measured performance gain; and FFI
or platform calls. `unsafe` used ad hoc to shorten safe code, to `transmute` an enum,
to stretch a lifetime, or to `unsafe impl Send` past a bound has none of them.

## Write the argument down

Every `unsafe` block or `unsafe impl` carries a `// SAFETY:` comment above it, stating why
each precondition holds *here* — not what the operation does. Clippy's
`undocumented_unsafe_blocks` enforces the comment's presence, and
`multiple_unsafe_ops_per_block` keeps each block to one operation, so each comment
answers for one obligation. Neither lint can judge the argument; a comment saying
"this is safe" passes both. Lint configuration is `configuring-rust-lints`.

Where the reason is performance, the justification also says why the safe version
was not enough, and which benchmark showed it.

Keep unsafe code small and isolated, ideally in a module or crate of its own with few
dependencies, so business logic never sits inside a block. Deny `unsafe_code`
everywhere else, and the build shows where the obligations live.

## Preconditions, per operation

A pointer is valid **for a particular access**. For a nonzero byte range, prove
that the pointer comes from a live allocation covering it, that the access is
permitted and that no conflicting access occurs. A null or alignment check alone
establishes none of this.

- [`ptr::read`](https://doc.rust-lang.org/std/ptr/fn.read.html#safety) needs an
  initialised, valid `T`. For a non-`Copy` value, account for who will drop it.
  `read_unaligned` relaxes alignment, not validity; do not form an unaligned
  reference to get the pointer.
- [`ptr::write`](https://doc.rust-lang.org/std/ptr/fn.write.html#safety) can initialise
  fresh storage. It neither reads nor drops the old value. Assignment through
  `*p` can drop the old value and is not a substitute for initialising a `String`.
- `ptr::read` and `ptr::write` both require alignment. For zero-sized `T`,
  [Rust 1.100.1 permits null for these two operations](https://doc.rust-lang.org/1.100.1/std/ptr/index.html#safety).
  Never extend that exception to a [reference](https://doc.rust-lang.org/std/ptr/index.html#pointer-to-reference-conversion):
  it must be non-null, aligned and valid even if unused. Respect aliasing for
  its whole lifetime; a second independent live `&mut` to the same data violates it.

A manual `Send` or `Sync` implementation is a claim about every field, transitively.
The compiler derives these automatically wherever it can, so writing one by hand means
overriding a decision it declined to make, and the reason belongs in a comment beside
it.

[Rust unions](https://doc.rust-lang.org/reference/items/unions.html#reading-and-writing-union-fields)
have no active field. For each `unsafe` read, prove that the storage at the field’s
offset holds a valid value of the type **read**. Check the layout and which bytes
that type requires initialised. A short write can leave bytes untouched, and a
struct’s [padding](https://doc.rust-lang.org/std/mem/union.MaybeUninit.html#initializing-a-struct-field-by-field)
can become uninitialised on copy. Neither supplies evidence for a `[u8; N]` read.
In a `#[repr(C)]` union both fields start at offset zero: writing `1u8` then reading
`bool` is valid; writing `2u8` then reading `bool` is undefined behaviour.

## Safe abstractions

The purpose of a safe wrapper is to make the unsafe operation unreachable in a way
that violates its preconditions. If a caller can trigger undefined behaviour without
writing `unsafe` themselves, the wrapper is unsound, however small the gap.

Which means a safe function containing unsafe code owes an argument that no input can
break it. Validate at the boundary — lengths, null, alignment, ranges — rather than
documenting the requirement and hoping. A documented precondition on a safe function
is not enforcement; the safety marker the caller would have seen is exactly what the
wrapper removed.

Where the caller genuinely must uphold something, the function should be `unsafe fn`
and say so in a `# Safety` section. That is not a formality: it is the only mechanism
that puts the obligation where the caller can see it, and it restores the marker the
wrapper would otherwise have deleted.

The converse holds too: mark a function `unsafe` only when misuse risks undefined
behaviour. A function that is merely dangerous — deleting data, ending the process —
stays safe and says so in its docs. Spending the marker on hazards it does not mean
teaches readers to ignore it.

For the same reason, do not alias, re-export, or wrap unsafe operations under names
that hide their nature, and do not let a macro expand to an `unsafe` block the caller
never wrote. The word is a warning channel, and renaming or generating it away closes
the channel while leaving the hazard.

Soundness has no "theoretical" exemption. A safe function is unsound if *any* call
from safe code can cause undefined behaviour, however contrived the call. The
boundary of the argument is the module and its descendants, because private fields
are visible to both — including an inline `mod tests`. A safe method may rely on an
invariant that all of that code upholds, plus any code given wider access through
`pub(crate)`, `pub(super)`, or `pub(in path)`. Code outside those scopes gets no such
trust.

Assume caller-supplied code misbehaves. A `Clone`, `Deref`, `Drop`, `Ord`, or `Hash`
implementation on a user's type can return nonsense, panic, or be inconsistent between
calls, and safe code is allowed to do all of that. So an unsafe abstraction must stay
sound when it does. A closure that panics halfway through an operation must leave the
structure valid: restore the invariant in a guard's `Drop`, or have that guard set a
poisoned flag the structure owns and checks. Lock poisoning itself is no help here; std
documents that unsafe code cannot rely on it for soundness.

## FFI boundaries

Foreign code has none of Rust's guarantees, so the boundary is where they have to be
re-established.

For [`slice::from_raw_parts`](https://doc.rust-lang.org/std/slice/fn.from_raw_parts.html#safety),
`len` counts elements. The pointer must be aligned and non-null even for an empty
slice or zero-sized elements. If the ABI permits `(NULL, 0)`, return `&[]` for
that case before constructing a slice. The byte count must fit in `isize::MAX`
without overflowing the multiplication or wrapping the end address.

Prove that `len` consecutive, initialised `T` values are readable. A nonempty
byte range must lie in one allocation; adjacent addresses are not enough.
Keep the borrow within the owner’s lifetime;
the data must stay readable and unmodified except inside `UnsafeCell`. Where only
the foreign caller can guarantee this, put it in the unsafe contract.

Ownership has to be settled explicitly and in one direction. Which side allocates,
which side frees, and with which allocator. Freeing foreign memory with Rust's
allocator, or the reverse, is undefined behaviour that usually appears to work.

A Rust panic must not unwind into foreign frames that do not expect it. Since Rust
1.81 a panic reaching an `extern "C"` boundary aborts the process, rather than causing
undefined behaviour. What to do beyond that depends on the panic strategy and on
whether the caller can live with an abort:

| Situation | Rule |
| --- | --- |
| Abort is acceptable | Plain `extern "C"` is enough; std's own docs say no `catch_unwind` is needed |
| Caller must get an error, and the build uses `panic = "unwind"` | Wrap the body in `catch_unwind` and return an error code |
| `panic = "abort"` | Prevent panics on that path: validate inputs, return `Result` internally. `handling-rust-errors` § A panic stops the program explains why a catch cannot help |
| Unwinding is meant to cross into frames that handle it | `extern "C-unwind"`, on both sides |

A library cannot know which strategy its final binary uses, so an FFI entry point that
must not abort should not panic at all. The `catch_unwind` is the backstop, not the
design. Foreign exceptions are worse than Rust panics. One entering Rust through a
non-unwind ABI is undefined behaviour, and catching one with `catch_unwind` has
unspecified results. Panic handling elsewhere is `handling-rust-errors`.

Types crossing the boundary need a guaranteed layout. Rust's default representation
promises nothing about field order or padding, and it genuinely reorders: a struct of
`u8, u32, u8` lays out as `a` at offset 4, `b` at 0, `c` at 5 under `repr(Rust)`,
against 0/4/8 under `repr(C)`. Anything shared with C needs the explicit C
representation rather than an assumption that fields land where they look like they do.

## Verification

Miri interprets Rust and detects undefined behaviour that testing alone will not
surface: out-of-bounds access, use-after-free, misaligned access, and aliasing
violations. The gap is not theoretical. A crate containing an out-of-bounds read and
a double-`&mut` passes `cargo test` green on both, and `cargo miri test` fails with
"error: Undefined Behavior" on each. Miri runs only the code paths your tests reach,
so its coverage is your tests' coverage — and it stops at the first violation, so a
clean second run after a fix is not proof that there was only one.

Clippy catches only a small share of unsafe defects, and that is by design rather
than a gap to be closed — most soundness obligations are not lint-shaped. On the same
out-of-bounds read, Clippy exits zero with no warnings at all. Treat a clean lint run
as no evidence whatsoever about unsafe correctness.

Sanitisers are the third layer, catching at run time what static analysis cannot
reach. None of these substitute for the per-operation argument; they check it.

## Detection patterns

| Symptom | Fix |
| --- | --- |
| `unsafe` block spanning many lines for one operation | Shrink it to the operation; the rest follows safe rules anyway |
| `unsafe` added after a borrow-checker rejection | Revisit the design; the obligation moved from compiler to reader |
| `unsafe` used for speed with no measurement | Measure first; see `optimizing-rust-hot-paths` |
| `unsafe` block with no `// SAFETY:` comment, or one that restates the operation | State why each precondition holds here |
| One `unsafe` block covering several unsafe operations | One operation per block, one argument per comment |
| `transmute` between enums, or `unsafe impl Send` to get past a bound | Use the safe conversion; fix the type, or build a sound abstraction |
| Macro expanding to an `unsafe` block the caller never wrote | Make the caller write `unsafe`, or expose an `unsafe fn` |
| Safe method trusting a field code outside its module tree can set | Make the field private; the module and its descendants are the soundness boundary |
| Unsafe abstraction calling user `Clone`/`Ord`/`Drop` or a closure mid-update | Stay sound if they lie or panic: restore in a drop guard, or have the guard set a self-managed poisoned flag |
| Raw access justified by a null check alone | Prove the operation’s requirements for the entire range |
| Independent `&mut` borrows overlap in time and memory | Keep one exclusive borrow; reborrow from it or split disjoint regions |
| `unsafe impl Send`/`Sync` with no comment | State the per-field argument beside it |
| Safe `fn` that documents a precondition it does not check | Validate at the boundary, or make the function `unsafe fn` |
| `unsafe fn` with no `# Safety` section | Add one; it is the only channel the caller sees |
| Wrapper or alias that hides `unsafe` in its name | Keep the word; renaming closes the warning channel |
| Length from foreign code used unvalidated | Bound it, upper limit included |
| `extern "C"` entry point that can panic, where abort is unacceptable | Remove the panic path; under `unwind`, also `catch_unwind` into an error code |
| `catch_unwind` at an FFI boundary in a `panic = "abort"` build | Make the path panic-free; see `handling-rust-errors` |
| Struct shared with C using the default representation | `#[repr(C)]`; the default reorders fields |
| Unsafe paths covered only by `cargo test` | Run them under Miri; Clippy sees none of this |

## Review checklist

- Which declaration or operation needs `unsafe`, and who must uphold its contract?
- Is the reason one of the three valid ones, and does a `// SAFETY:` comment argue each precondition?
- Does the abstraction stay sound if user trait impls or closures misbehave or panic?
- Does each pointer argument cover the actual access: read, initialising write, or borrow?
- Does any safe function let a caller reach undefined behaviour with valid-looking input?
- Does every `unsafe fn` carry a `# Safety` section stating the caller's obligation?
- Is every manual `Send`/`Sync` justified against every field?
- At each FFI boundary: lengths bounded, ownership assigned, panics handled for the actual panic strategy, layout guaranteed?
- Has Miri run over tests that actually reach the unsafe paths under review?

## Anti-patterns

- A large `unsafe` block wrapping one unsafe line.
- Reaching for `unsafe` because the borrow checker rejected the design.
- A null check presented as a soundness argument.
- A safe function documenting a precondition it does not enforce.
- Trusting a clean Clippy run as evidence about unsafe code.
- Reviewing only `unsafe {}` blocks and missing declarations and attributes.
- Assuming an escaping panic is UB rather than an abort.
- `// SAFETY: this is safe` — a comment that satisfies the lint and argues nothing.

## Sources

The 2026-11-05 additions were verified against:

- The Rustonomicon: FFI (unwinding, `C-unwind`).
- std: `panic::catch_unwind`, `sync::Mutex` (Poisoning).
- Google Rust Style Guide: "Unsafe code".
- Microsoft Pragmatic Rust Guidelines: M-UNSAFE, M-UNSOUND, M-UNSAFE-IMPLIES-UB.
- Clippy: `undocumented_unsafe_blocks`, `multiple_unsafe_ops_per_block`.
- Safety-Critical Rust Coding Guidelines (draft): do not hide `unsafe` within macro expansions.
