//! Project-scoped privacy and optional background semantic-provider boundary.
//!
//! Local, current-host interactive, and background-provider authority remain
//! distinct. Background dispatch consumes a prepared authorization and checks
//! the current Project policy again, so interactive access and stale opt-in
//! state can never authorize transmission.

mod error;
mod model;
mod store;

pub use error::{Error, ErrorKind};
pub use model::{
    AnnotationProviderDeletion, AuthorityKind, AuthorityObservation, AuthorizedProviderDispatch,
    BackgroundSemanticRequest, BackgroundSource, CanonicalForgettingCleanup, FilterOutcome,
    LocalDeletion, ManagedCanonicalLink, ManagedDeletionResult, ManagedDeletionScope,
    ManagedDerivedDraft, ManagedDerivedId, ManagedDerivedKind, ManagedDerivedRecord,
    ManagedDerivedState, PreparationOutcome, ProjectPrivacyInspection, ProviderAvailability,
    ProviderConfigurationState, ProviderDeletionOutcome, ProviderDeletionRequest,
    ProviderExecution, ProviderGeneratedAnnotation, ProviderIdentity, ProviderIntentProvenance,
    ProviderInvocation, ProviderInvocationSource, ProviderOptInEvent, ProviderOptInPolicy,
    ProviderOptInState, ProviderRequestId, ProviderRequestOutcome, ProviderRequestRecord,
    ProviderRetentionPolicy, ScopeOutcome, SecretFilteringPolicy, SemanticAnnotationDeletion,
    SourceClass, SourceExclusionPolicy, SourceManifestEntry, SourceObservationDeadlines,
    TransmissionOutcome,
};
pub use store::{
    BackgroundDispatchStart, BackgroundSemanticProvider, ObservedProviderDispatch, PrivacyStore,
    StartedProviderDispatch, BACKGROUND_REQUEST_BYTE_LIMIT, BACKGROUND_SOURCE_BYTE_LIMIT,
    BACKGROUND_SOURCE_COUNT_LIMIT, MANAGED_DERIVED_CONTENT_BYTE_LIMIT, PRIVACY_SCHEMA_KIND,
    PRIVACY_SCHEMA_VERSION,
};
