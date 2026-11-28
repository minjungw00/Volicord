//! Order and URL keys for the six Work states exposed by the Viewer.
use volicord_projections::UnderstandingWorkState;

pub(crate) const ORDER: [UnderstandingWorkState; 6] = [
    UnderstandingWorkState::InProgress,
    UnderstandingWorkState::Paused,
    UnderstandingWorkState::Completed,
    UnderstandingWorkState::Abandoned,
    UnderstandingWorkState::Open,
    UnderstandingWorkState::Superseded,
];

pub(crate) const fn key(state: UnderstandingWorkState) -> &'static str {
    match state {
        UnderstandingWorkState::Open => "open",
        UnderstandingWorkState::InProgress => "in_progress",
        UnderstandingWorkState::Paused => "paused",
        UnderstandingWorkState::Completed => "completed",
        UnderstandingWorkState::Abandoned => "abandoned",
        UnderstandingWorkState::Superseded => "superseded",
    }
}

pub(crate) fn from_key(value: &str) -> Option<UnderstandingWorkState> {
    ORDER.into_iter().find(|state| key(*state) == value)
}

pub(crate) fn visible_at_zero(state: UnderstandingWorkState) -> bool {
    !matches!(
        state,
        UnderstandingWorkState::Open | UnderstandingWorkState::Superseded
    )
}
