//! The public API: the types and methods re-exported at the crate root, over
//! the engine modules. `twig-capi` states the same calls as a C ABI.

mod builder;
mod document;
mod editor;
mod format;
mod kind;

pub use builder::{Builder, BulletStyle, NodeId, OrderedDelim, OrderedNumbering, SmartPunctuation, TextKind, VoidKind};
pub use document::{
    Alignment, ContainerOrigin, DirectiveForm, Document, DocumentView, Fidelity, FlatNode, LinePrefix, QueryMatch,
    Warning,
};
pub use editor::{Change, Editor, Op};
pub use format::{
    abi_version, version, version_string, BlockContainerKind, BlockKind, Format, Gesture, InlineKind, MarkColor,
    Target, Version, ABI_VERSION, FORMAT_RUNTIME_BASE,
};
pub use kind::Kind;

/// A byte range `[start, end)` into the source; the C ABI's `TwigSpan`.
pub use crate::span::Span;

#[allow(unused_imports)]
use crate::error::Error; // for the intra-doc links above
