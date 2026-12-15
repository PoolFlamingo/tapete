//! **Page geometry.** `grid` counts slots; `plan` places each card on each side of each
//! sheet. See `plan.rs` for the duplex and DFC rules.

pub mod arrange;
pub mod grid;
pub mod plan;

pub use arrange::arrange;
pub use grid::{Grid, RectMm};
pub use plan::{plan, LineMm, Page, PagePlan, PlanWarning, SheetSide, Slot, SlotFace};

/// What can fail when computing the geometry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LayoutError {
    /// The card does not fit on the paper with those margins.
    #[error("the card does not fit on the paper")]
    CardDoesNotFit,
    /// Impossible dimensions (negative or zero).
    #[error("invalid page settings")]
    InvalidSettings,
}
