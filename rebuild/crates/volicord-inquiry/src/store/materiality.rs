//! Pure validation and transition policy for retained Materiality Reviews.
use super::*;

pub(crate) fn validate_engineering_choice_discovery(
    discovery: &EngineeringChoiceDiscovery,
) -> Result<(), Error> {
    if discovery.choices.len() > MAX_LIST_ITEMS {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Engineering Choice Discovery exceeds the bounded choice set",
        ));
    }
    let mut identities = BTreeSet::new();
    for (choice_index, choice) in discovery.choices.iter().enumerate() {
        validate_text("engineering choice identity", &choice.choice_id)?;
        validate_text("engineering choice summary", &choice.summary)?;
        validate_list(&choice.affected_scope)?;
        validate_list(&choice.technical_consequences)?;
        validate_id_list(&choice.source_basis)?;
        if !identities.insert(choice.choice_id.as_str())
            || choice.affected_scope.is_empty()
            || choice.technical_consequences.is_empty()
            || choice.source_basis.is_empty()
            || choice.effect_categories.is_empty()
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "each engineering choice requires unique identity, scope, consequence, Source, and effect-category basis",
            ));
        }
        if choice.alternatives.len() < 2
            && matches!(
                choice.evidence_state,
                crate::EngineeringChoiceEvidenceState::Sufficient
            )
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "a discovery-worthy choice needs two credible alternatives or unresolved research/prototype evidence",
            ).at_authoring_field(format!("choices[{choice_index}].alternatives"), Some(&choice.choice_id)));
        }
        if choice.alternatives.len() > MAX_LIST_ITEMS {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "engineering choice alternatives exceed the bounded item limit",
            ));
        }
        let mut alternative_ids = BTreeSet::new();
        for alternative in &choice.alternatives {
            validate_text(
                "engineering alternative identity",
                &alternative.alternative_id,
            )?;
            validate_text("engineering alternative summary", &alternative.summary)?;
            validate_list(&alternative.technical_consequences)?;
            if !alternative_ids.insert(alternative.alternative_id.as_str())
                || alternative.technical_consequences.is_empty()
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "engineering alternatives require unique identity and technical consequences",
                ));
            }
        }
        if let crate::EngineeringChoiceRelationship::Coupled {
            choice_ids,
            rationale,
        } = &choice.relationship
        {
            validate_list(choice_ids)?;
            validate_text("engineering choice coupling rationale", rationale)?;
            if choice_ids.is_empty()
                || choice_ids.iter().any(|id| id == &choice.choice_id)
                || choice_ids.iter().collect::<BTreeSet<_>>().len() != choice_ids.len()
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "coupled choices require distinct peer identities and a necessary-joint-outcome rationale",
                ));
            }
        }
    }
    for choice in &discovery.choices {
        if let crate::EngineeringChoiceRelationship::Coupled { choice_ids, .. } =
            &choice.relationship
        {
            for peer_id in choice_ids {
                let peer = discovery
                    .choices
                    .iter()
                    .find(|candidate| &candidate.choice_id == peer_id)
                    .ok_or_else(|| {
                        Error::new(
                            ErrorKind::InvalidInput,
                            "coupled engineering choice references an unknown peer",
                        )
                    })?;
                let reciprocal = matches!(
                    &peer.relationship,
                    crate::EngineeringChoiceRelationship::Coupled { choice_ids, .. }
                        if choice_ids.contains(&choice.choice_id)
                );
                if !reciprocal {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        "coupled engineering choices must declare their relationship symmetrically",
                    ));
                }
            }
        }
    }
    crate::interaction::validate_interactions(discovery)?;
    validate_material_decomposition(discovery)?;
    let required_categories = crate::EngineeringEffectCategory::ALL
        .into_iter()
        .collect::<BTreeSet<_>>();
    let reviewed_categories = discovery
        .material_boundary_review
        .iter()
        .map(|review| review.effect_category)
        .collect::<BTreeSet<_>>();
    if reviewed_categories != required_categories
        || discovery.material_boundary_review.len() != required_categories.len()
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "material-boundary review must explicitly cover each bounded effect category exactly once",
        ));
    }
    for review in &discovery.material_boundary_review {
        validate_list(&review.reviewed_outcomes)?;
        if review.reviewed_outcomes.is_empty() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "material-boundary review requires concrete reviewed outcomes",
            ));
        }
        validate_id_list(&review.source_basis)?;
        if review.source_basis.is_empty() {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "each material-boundary conclusion requires a bounded Source basis",
            ));
        }
        match &review.conclusion {
            crate::MaterialBoundaryConclusion::RepresentedByChoices { choice_ids } => {
                validate_list(choice_ids)?;
                if choice_ids.is_empty()
                    || choice_ids.iter().collect::<BTreeSet<_>>().len() != choice_ids.len()
                    || choice_ids.iter().any(|choice_id| {
                        !discovery.choices.iter().any(|choice| {
                            &choice.choice_id == choice_id
                                && choice.effect_categories.contains(&review.effect_category)
                        })
                    })
                {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        "represented material boundaries require unique real choice identities carrying that effect category",
                    ));
                }
            }
            crate::MaterialBoundaryConclusion::NoIndependentFork { rationale, .. } => {
                validate_text("no-independent-fork rationale", rationale)?;
            }
        }
    }
    for choice in &discovery.choices {
        for effect_category in &choice.effect_categories {
            let represented = discovery.material_boundary_review.iter().any(|review| {
                review.effect_category == *effect_category
                    && matches!(
                        &review.conclusion,
                        crate::MaterialBoundaryConclusion::RepresentedByChoices { choice_ids }
                            if choice_ids.contains(&choice.choice_id)
                    )
            });
            if !represented {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "every discovered choice must be linked from each declared material-boundary category",
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_material_decomposition(
    discovery: &EngineeringChoiceDiscovery,
) -> Result<(), Error> {
    fn visit<'a>(
        id: &'a str,
        discovery: &'a EngineeringChoiceDiscovery,
        active: &mut BTreeSet<&'a str>,
        complete: &mut BTreeSet<&'a str>,
    ) -> Result<(), Error> {
        if complete.contains(id) {
            return Ok(());
        }
        if !active.insert(id) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "material decomposition cycle",
            ));
        }
        let choice = discovery
            .choices
            .iter()
            .find(|choice| choice.choice_id == id)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidInput,
                    "material decomposition references a missing choice",
                )
            })?;
        let choice_index = discovery
            .choices
            .iter()
            .position(|item| item.choice_id == id)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidInput,
                    "material decomposition choice missing",
                )
            })?;
        for (alternative_index, alternative) in choice.alternatives.iter().enumerate() {
            let path = format!(
                "choices[{choice_index}].alternatives[{alternative_index}].material_decomposition"
            );
            match &alternative.material_decomposition {
                crate::MaterialDecomposition::MateriallyAtomic {
                    rationale,
                    residual_fork_closure,
                } => {
                    crate::interaction::validate_atomic_interactions(
                        discovery,
                        choice,
                        residual_fork_closure,
                    )
                    .map_err(|error| {
                        error.at_authoring_field(
                            format!("{path}.residual_fork_closure.interaction_comparisons"),
                            Some(id),
                        )
                    })?;
                    validate_text("source-grounded material atomicity rationale", rationale)?;
                    validate_text(
                        "fixed material outcome",
                        &residual_fork_closure.fixed_outcome,
                    )?;
                    validate_list(&residual_fork_closure.credible_implementations)?;
                    validate_id_list(&residual_fork_closure.source_basis)?;
                    let invalid_field = if residual_fork_closure
                        .credible_implementations
                        .iter()
                        .collect::<BTreeSet<_>>()
                        .len()
                        < 2
                    {
                        Some("credible_implementations")
                    } else if !residual_fork_closure.remaining_material_outcomes.is_empty() {
                        Some("remaining_material_outcomes")
                    } else if residual_fork_closure.source_basis.is_empty()
                        || residual_fork_closure
                            .source_basis
                            .iter()
                            .any(|source| !choice.source_basis.contains(source))
                    {
                        Some("source_basis")
                    } else {
                        None
                    };
                    if let Some(field) = invalid_field {
                        return Err(Error::new(ErrorKind::InvalidInput,
                            "atomic residual-fork closure requires two credible implementations, current choice Sources and no remaining material outcome; decompose remaining outcomes into subordinate choices")
                            .at_authoring_field(format!("{path}.residual_fork_closure.{field}"),Some(id)));
                    }
                }
                crate::MaterialDecomposition::Decomposed { choice_ids } => {
                    validate_list(choice_ids)?;
                    if choice_ids.is_empty()
                        || choice_ids.iter().collect::<BTreeSet<_>>().len() != choice_ids.len()
                        || choice_ids.iter().any(|child| child == id)
                    {
                        return Err(Error::new(ErrorKind::InvalidInput,
                            "material decomposition requires non-empty unique subordinate choice identities without self-reference").at_authoring_field(format!("{path}.choice_ids"),Some(id)));
                    }
                    crate::interaction::validate_decomposed_interactions(
                        discovery, choice, choice_ids,
                    )?;
                    for child in choice_ids {
                        visit(child, discovery, active, complete)?;
                    }
                }
            }
        }
        active.remove(id);
        complete.insert(id);
        Ok(())
    }
    let mut active = BTreeSet::new();
    let mut complete = BTreeSet::new();
    for choice in &discovery.choices {
        visit(&choice.choice_id, discovery, &mut active, &mut complete)?;
    }
    crate::interaction::validate_result_coverage(discovery)
}

pub(super) fn validate_review_against_canonical(
    canonical: &CanonicalReadBasis,
    review: &MaterialityReview,
) -> Result<(), Error> {
    let current_goal = canonical
        .context_items
        .iter()
        .filter(|item| item.role == volicord_context::ContextItemRole::Goal)
        .max_by_key(|item| (item.recorded_at, item.id));
    let goal = current_goal
        .filter(|item| item.id == review.goal_context_id)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::StaleBasis,
                "Materiality Review must bind the current Goal Context",
            )
        })?;
    if goal.provenance_role != volicord_context::StatementProvenanceRole::UserStatement
        || goal.author.kind != volicord_context::PrincipalKind::User
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Materiality Review Goal must be a current user-stated Goal Context",
        ));
    }
    let available = canonical
        .sources
        .iter()
        .filter(|basis| basis.freshness == volicord_context::SourceFreshness::Current)
        .map(|basis| basis.source.id)
        .collect::<BTreeSet<_>>();
    let mut behavior_context = Vec::new();
    for context_id in &review.behavioral_context_basis.context_item_ids {
        let item = canonical
            .context_items
            .iter()
            .find(|item| item.id == *context_id)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidInput,
                    "behavioral Context basis contains an unknown Context identity",
                )
            })?;
        if !matches!(
            item.role,
            volicord_context::ContextItemRole::Learning
                | volicord_context::ContextItemRole::Preference
                | volicord_context::ContextItemRole::Constraint
        ) || item.provenance_role != volicord_context::StatementProvenanceRole::UserStatement
            || item.author.kind != volicord_context::PrincipalKind::User
            || item.source_basis.is_empty()
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "behavioral Context basis accepts only user-stated Learning, Preference, or Constraint Context",
            ));
        }
        for source_id in &item.source_basis {
            validate_current_host_user_source(canonical, *source_id)?;
        }
        behavior_context.push(item);
    }
    for dimension in &review.dimensions {
        for (account_index, account) in dimension.alternative_accounting.iter().enumerate() {
            if account
                .source_basis
                .iter()
                .any(|source| !available.contains(source))
            {
                return Err(Error::new(ErrorKind::StaleBasis,
                    "Materiality Review alternative accounting contains a missing or non-current Source basis")
                    .at_authoring_field(format!("alternative_accounting[{account_index}].source_basis"),Some(&account.choice_id)));
            }
        }
    }
    if review.dimensions.iter().any(|dimension| {
        dimension
            .basis
            .source_basis
            .iter()
            .chain(dimension.ownership.source_basis.iter())
            .chain(
                dimension
                    .alternative_accounting
                    .iter()
                    .flat_map(|account| account.source_basis.iter()),
            )
            .any(|source| !available.contains(source))
    }) {
        return Err(Error::new(
            ErrorKind::StaleBasis,
            "Materiality Review contains a missing or non-current Source basis",
        ));
    }
    if let Some(decision_id) = review
        .dimensions
        .iter()
        .flat_map(|dimension| dimension.basis.decision_basis.iter())
        .find(|decision_id| {
            !canonical
                .active_decisions
                .iter()
                .any(|lifecycle| lifecycle.decision.id == **decision_id)
        })
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            format!(
                "Materiality Review authority Decision {decision_id} is not active in the current Project"
            ),
        ));
    }
    if let crate::LearningParticipation::Active {
        user_turn_source_id,
        verbatim_statement,
    } = &review.learning_participation
    {
        validate_current_host_user_source(canonical, *user_turn_source_id).map_err(|error| {
            error.at_authoring_field("learning_participation.user_turn_source_id", None)
        })?;
        let source = canonical
            .sources
            .iter()
            .find(|basis| basis.source.id == *user_turn_source_id)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidInput,
                    "learning participation Source is missing",
                )
                .at_authoring_field("learning_participation.user_turn_source_id", None)
            })?;
        let volicord_context::SourcePayload::CurrentHostUserTurn { turn, .. } =
            &source.source.payload
        else {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "learning participation requires a current-host user-turn Source",
            )
            .at_authoring_field("learning_participation.user_turn_source_id", None));
        };
        if !turn.contains(verbatim_statement) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "learning participation must preserve the explicit user statement verbatim",
            )
            .at_authoring_field("learning_participation.verbatim_statement", None));
        }
        if !behavior_context.iter().any(|item| {
            matches!(
                item.role,
                volicord_context::ContextItemRole::Learning
                    | volicord_context::ContextItemRole::Preference
            ) && item.statement == verbatim_statement.as_str()
        }) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "active learning participation must bind its exact durable Learning or Preference Context",
            ).at_authoring_field("learning_participation.verbatim_statement", None));
        }
    }
    for dimension in &review.dimensions {
        let Some(delegation) = &dimension.basis.explicit_delegation else {
            continue;
        };
        if delegation.goal_context_id != review.goal_context_id
            || !dimension
                .basis
                .source_basis
                .contains(&delegation.user_turn_source_id)
            || !goal.source_basis.contains(&delegation.user_turn_source_id)
            || !goal.statement.contains(&delegation.verbatim_statement)
            || !delegation_scope_contains_dimension(
                &delegation.affected_scope,
                &dimension.affected_scope,
            )
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "explicit delegation evidence must bind the exact Goal, its user-turn Source, a verbatim Goal statement, and the dimension scope",
            ).at_authoring_field(
                if !goal.statement.contains(&delegation.verbatim_statement) { "delegation_statement" } else { "delegated_scope" },
                Some(&dimension.dimension_id),
            ));
        }
        let source = canonical
            .sources
            .iter()
            .find(|basis| basis.source.id == delegation.user_turn_source_id)
            .ok_or_else(|| {
                Error::new(
                    ErrorKind::InvalidInput,
                    "explicit delegation user-turn Source is missing",
                )
                .at_authoring_field("delegation_statement", Some(&dimension.dimension_id))
            })?;
        if source.freshness != volicord_context::SourceFreshness::Current
            || source.source.project_id != canonical.project.id
            || source.source.actor.kind != volicord_context::PrincipalKind::User
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "explicit delegation evidence requires the current Project user Source",
            )
            .at_authoring_field("delegation_statement", Some(&dimension.dimension_id)));
        }
        let volicord_context::SourcePayload::CurrentHostUserTurn { turn, .. } =
            &source.source.payload
        else {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "explicit delegation evidence requires a current-host user-turn Source",
            )
            .at_authoring_field("delegation_statement", Some(&dimension.dimension_id)));
        };
        if !turn.contains(&goal.statement) || !turn.contains(&delegation.verbatim_statement) {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "explicit delegation statement must remain verbatim-grounded in the exact current-host user turn",
            ).at_authoring_field("delegation_statement", Some(&dimension.dimension_id)));
        }
    }
    Ok(())
}

pub(super) fn validate_discovery_against_canonical(
    canonical: &CanonicalReadBasis,
    discovery: &EngineeringChoiceDiscovery,
) -> Result<(), Error> {
    let current_goal = canonical
        .context_items
        .iter()
        .filter(|item| item.role == volicord_context::ContextItemRole::Goal)
        .max_by_key(|item| (item.recorded_at, item.id));
    if current_goal.map(|goal| goal.id) != Some(discovery.goal_context_id) {
        return Err(Error::new(
            ErrorKind::StaleBasis,
            "Engineering Choice Discovery must bind the current Goal Context",
        ));
    }
    validate_discovery_source_basis(canonical, discovery)
}

pub(crate) fn validate_discovery_source_basis(
    canonical: &CanonicalReadBasis,
    discovery: &EngineeringChoiceDiscovery,
) -> Result<(), Error> {
    let current_sources = canonical
        .sources
        .iter()
        .filter(|basis| basis.freshness == volicord_context::SourceFreshness::Current)
        .map(|basis| basis.source.id)
        .collect::<BTreeSet<_>>();
    if discovery.choices.iter().any(|choice| {
        choice
            .source_basis
            .iter()
            .any(|source| !current_sources.contains(source))
    }) || discovery
        .interaction_review
        .iter()
        .flat_map(|review| &review.outcomes)
        .any(|outcome| {
            outcome
                .source_basis
                .iter()
                .any(|source| !current_sources.contains(source))
        })
        || discovery.material_boundary_review.iter().any(|review| {
            review
                .source_basis
                .iter()
                .any(|source| !current_sources.contains(source))
        })
    {
        return Err(Error::new(
            ErrorKind::StaleBasis,
            "Engineering Choice Discovery contains a missing or non-current Source basis",
        ));
    }
    Ok(())
}

pub(crate) fn validate_review_against_discovery(
    review: &MaterialityReview,
    discovery_candidate: &CandidateRecord,
) -> Result<(), Error> {
    if discovery_candidate.id != review.engineering_choice_discovery_candidate_id
        || discovery_candidate.kind != CandidateKind::EngineeringChoiceDiscovery
    {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Materiality Review must reference the exact Engineering Choice Discovery Candidate",
        ));
    }
    let discovery = discovery_candidate
        .content
        .as_ref()
        .and_then(|content| content.engineering_choice_discovery.as_ref())
        .ok_or_else(|| {
            Error::new(
                ErrorKind::CorruptState,
                "Engineering Choice Discovery content is unavailable",
            )
        })?;
    if discovery.goal_context_id != review.goal_context_id
        || discovery.baseline_analysis_snapshot_id != review.baseline_analysis_snapshot_id
    {
        return Err(Error::new(
            ErrorKind::StaleBasis,
            "Materiality Review and Engineering Choice Discovery Goal/baseline differ",
        ));
    }
    let discovered = discovery
        .choices
        .iter()
        .map(|choice| choice.choice_id.as_str())
        .collect::<BTreeSet<_>>();
    let mut reviewed = BTreeSet::new();
    for dimension in &review.dimensions {
        let expected_alternatives = dimension
            .discovered_choice_ids
            .iter()
            .filter_map(|choice_id| {
                discovery
                    .choices
                    .iter()
                    .find(|choice| &choice.choice_id == choice_id)
            })
            .flat_map(|choice| {
                choice
                    .alternatives
                    .iter()
                    .map(move |alternative| (&choice.choice_id, &alternative.alternative_id))
            })
            .collect::<BTreeSet<_>>();
        let accounted_alternatives = dimension
            .alternative_accounting
            .iter()
            .map(|account| (&account.choice_id, &account.alternative_id))
            .collect::<BTreeSet<_>>();
        if expected_alternatives != accounted_alternatives
            || accounted_alternatives.len() != dimension.alternative_accounting.len()
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "Materiality authority must account exactly once for every alternative of each referenced discovered choice",
            ).at_authoring_field("alternative_accounting", Some(&dimension.dimension_id)));
        }
        for choice_id in &dimension.discovered_choice_ids {
            let accounts = dimension
                .alternative_accounting
                .iter()
                .filter(|account| &account.choice_id == choice_id)
                .collect::<Vec<_>>();
            let selected = accounts
                .iter()
                .filter(|account| {
                    matches!(
                        account.resolution,
                        crate::DiscoveredAlternativeResolution::Selected
                    )
                })
                .count();
            if matches!(
                dimension.disposition,
                MaterialityDisposition::RepositoryOrEnvironmentFact
                    | MaterialityDisposition::SettledAuthority
                    | MaterialityDisposition::UnresolvedUserOwnedOutcome {
                        resolution_decision_id: Some(_)
                    }
            ) && selected != 1
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "each settling authority must select exactly one discovered alternative per choice",
                ));
            }
        }
        for choice_id in &dimension.discovered_choice_ids {
            if !discovered.contains(choice_id.as_str()) || !reviewed.insert(choice_id.as_str()) {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "each discovered choice must be referenced by exactly one Materiality dimension",
                ));
            }
        }
        if let Some(delegation) = &dimension.basis.explicit_delegation {
            let choices = dimension
                .discovered_choice_ids
                .iter()
                .filter_map(|choice_id| {
                    discovery
                        .choices
                        .iter()
                        .find(|choice| &choice.choice_id == choice_id)
                })
                .collect::<Vec<_>>();
            let effect_categories = choices
                .iter()
                .flat_map(|choice| choice.effect_categories.iter().copied())
                .collect::<BTreeSet<_>>();
            if delegation.dimension_id != dimension.dimension_id
                || delegation
                    .discovered_choice_ids
                    .iter()
                    .collect::<BTreeSet<_>>()
                    != dimension
                        .discovered_choice_ids
                        .iter()
                        .collect::<BTreeSet<_>>()
                || delegation
                    .material_consequences
                    .iter()
                    .collect::<BTreeSet<_>>()
                    != dimension
                        .material_consequences
                        .iter()
                        .collect::<BTreeSet<_>>()
                || delegation
                    .effect_categories
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    != effect_categories
            {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "explicit delegation evidence must name the exact dimension, discovered choices, material consequences, and discovery effect categories it claims to settle",
                ));
            }
        }
        if dimension.discovered_choice_ids.len() > 1 {
            let grouped = dimension
                .discovered_choice_ids
                .iter()
                .collect::<BTreeSet<_>>();
            for choice_id in &dimension.discovered_choice_ids {
                let Some(choice) = discovery
                    .choices
                    .iter()
                    .find(|choice| &choice.choice_id == choice_id)
                else {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        "grouped authority dimension references an unknown discovered choice",
                    ));
                };
                let crate::EngineeringChoiceRelationship::Coupled { choice_ids, .. } =
                    &choice.relationship
                else {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        "independent discovered choices cannot be collapsed into one authority dimension",
                    ));
                };
                let expected = choice_ids
                    .iter()
                    .chain(std::iter::once(choice_id))
                    .collect();
                if grouped != expected {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        "a grouped authority dimension must contain the complete declared coupled-choice set",
                    ));
                }
            }
        }
    }
    if reviewed != discovered {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "Materiality Review must classify every discovered engineering choice",
        ));
    }
    Ok(())
}

pub(super) fn validate_alternative_resolution_authority(
    dimension: &crate::MaterialityDimension,
    account: &crate::DiscoveredAlternativeAccounting,
) -> Result<(), Error> {
    use crate::DiscoveredAlternativeResolution as Resolution;

    let valid = match &account.resolution {
        Resolution::Selected | Resolution::Unresolved => true,
        Resolution::EliminatedByRepositoryOrEnvironmentFact => {
            matches!(
                dimension.disposition,
                MaterialityDisposition::RepositoryOrEnvironmentFact
            ) && dimension
                .basis
                .kinds
                .contains(&crate::WorkAuthorityBasisKind::RepositoryOrEnvironmentFact)
        }
        Resolution::EliminatedByAcceptedContract { contract_reference } => {
            matches!(
                dimension.disposition,
                MaterialityDisposition::SettledAuthority
            ) && dimension
                .basis
                .kinds
                .contains(&crate::WorkAuthorityBasisKind::AcceptedContract)
                && dimension.basis.contract_basis.contains(contract_reference)
        }
        Resolution::EliminatedByApplicableDecision { decision_id } => {
            dimension
                .basis
                .kinds
                .contains(&crate::WorkAuthorityBasisKind::ApplicableDecision)
                && dimension.basis.decision_basis.contains(decision_id)
                && match dimension.disposition {
                    MaterialityDisposition::SettledAuthority => true,
                    MaterialityDisposition::UnresolvedUserOwnedOutcome {
                        resolution_decision_id: Some(expected),
                    } => expected == *decision_id,
                    _ => false,
                }
        }
        Resolution::EliminatedByCurrentGoalUserSpecification => {
            matches!(
                dimension.disposition,
                MaterialityDisposition::SettledAuthority
            ) && dimension
                .basis
                .kinds
                .contains(&crate::WorkAuthorityBasisKind::CurrentGoalUserSpecification)
        }
    };
    if valid {
        Ok(())
    } else {
        Err(Error::new(
            ErrorKind::InvalidInput,
            "an eliminated alternative must cite the exact fact, accepted contract, applicable Decision, or current-Goal user specification that excludes it",
        ))
    }
}

pub(super) fn detect_late_work_authority_revisions(
    existing: &MaterialityReview,
    revised_learning_participation: &crate::LearningParticipation,
    revised_dimensions: &[crate::MaterialityDimension],
    baseline: &dyn RepositoryChangeView,
    current: &dyn RepositoryChangeView,
) -> Result<Vec<LateWorkAuthorityRevision>, Error> {
    let baseline_view = baseline.change_basis();
    let baseline = baseline_view.as_ref();
    let current_view = current.change_basis();
    let current = current_view.as_ref();
    let changed_paths = match crate::attribute_repository_changes(
        baseline.project.identity(),
        &crate::RepositoryWorkBasis {
            baseline,
            current,
            pre_existing_dirty_paths: baseline.repository_worktree.dirty_paths().to_vec(),
        },
    ) {
        crate::ChangeAttribution::Attributed { changed_paths, .. } => changed_paths,
        crate::ChangeAttribution::Unavailable { .. } => return Ok(Vec::new()),
    };
    let already_recorded = existing
        .late_work_authority_revisions
        .iter()
        .map(|revision| revision.dimension_id.as_str())
        .collect::<BTreeSet<_>>();
    let mut late_revisions = Vec::new();
    for revised in revised_dimensions {
        let Some(previous) = existing
            .dimensions
            .iter()
            .find(|dimension| dimension.dimension_id == revised.dimension_id)
        else {
            continue;
        };
        if already_recorded.contains(revised.dimension_id.as_str())
            || !work_authority_meaning_changed(
                &existing.learning_participation,
                previous,
                revised_learning_participation,
                revised,
            )
        {
            continue;
        }
        let affected_scope = previous
            .affected_scope
            .iter()
            .chain(&revised.affected_scope)
            .cloned()
            .collect::<BTreeSet<_>>();
        let affected_changed_paths = changed_paths
            .iter()
            .filter(|path| scope_overlaps_path(affected_scope.iter(), path))
            .cloned()
            .collect::<Vec<_>>();
        if !affected_changed_paths.is_empty() {
            late_revisions.push(LateWorkAuthorityRevision {
                dimension_id: revised.dimension_id.clone(),
                detected_analysis_snapshot_id: current.identity,
                affected_changed_paths,
            });
        }
    }
    Ok(late_revisions)
}

pub(super) fn work_authority_meaning_changed(
    previous_learning_participation: &crate::LearningParticipation,
    previous: &crate::MaterialityDimension,
    revised_learning_participation: &crate::LearningParticipation,
    revised: &crate::MaterialityDimension,
) -> bool {
    crate::learning_authority::meaning_changed(
        &previous.learning_authority,
        &revised.learning_authority,
    ) || previous.disposition != revised.disposition
        || previous.affected_scope.iter().collect::<BTreeSet<_>>()
            != revised.affected_scope.iter().collect::<BTreeSet<_>>()
        || authority_anchors_changed(previous, revised)
        || requires_learning_before_work(previous_learning_participation, previous)
            != requires_learning_before_work(revised_learning_participation, revised)
}

fn authority_anchors_changed(
    previous: &crate::MaterialityDimension,
    revised: &crate::MaterialityDimension,
) -> bool {
    previous
        .basis
        .kinds
        .iter()
        .copied()
        .collect::<BTreeSet<_>>()
        != revised.basis.kinds.iter().copied().collect::<BTreeSet<_>>()
        || previous
            .basis
            .contract_basis
            .iter()
            .collect::<BTreeSet<_>>()
            != revised.basis.contract_basis.iter().collect::<BTreeSet<_>>()
        || previous
            .basis
            .decision_basis
            .iter()
            .collect::<BTreeSet<_>>()
            != revised.basis.decision_basis.iter().collect::<BTreeSet<_>>()
        || authority_source_anchors(previous) != authority_source_anchors(revised)
        || explicit_delegation_changed(
            previous.basis.explicit_delegation.as_ref(),
            revised.basis.explicit_delegation.as_ref(),
        )
}

fn authority_source_anchors(
    dimension: &crate::MaterialityDimension,
) -> BTreeSet<(SourceId, &crate::AuthoritySourceRole)> {
    dimension
        .basis
        .exact_authority
        .iter()
        .flat_map(|authority| authority.source_evidence.iter())
        .map(|evidence| (evidence.source_id, &evidence.role))
        .collect()
}

fn explicit_delegation_changed(
    previous: Option<&crate::ExplicitDelegationEvidence>,
    revised: Option<&crate::ExplicitDelegationEvidence>,
) -> bool {
    match (previous, revised) {
        (None, None) => false,
        (Some(previous), Some(revised)) => {
            previous.goal_context_id != revised.goal_context_id
                || previous.user_turn_source_id != revised.user_turn_source_id
                || previous.verbatim_statement != revised.verbatim_statement
                || previous.dimension_id != revised.dimension_id
                || previous
                    .discovered_choice_ids
                    .iter()
                    .collect::<BTreeSet<_>>()
                    != revised
                        .discovered_choice_ids
                        .iter()
                        .collect::<BTreeSet<_>>()
                || previous.affected_scope.iter().collect::<BTreeSet<_>>()
                    != revised.affected_scope.iter().collect::<BTreeSet<_>>()
                || previous
                    .material_consequences
                    .iter()
                    .collect::<BTreeSet<_>>()
                    != revised
                        .material_consequences
                        .iter()
                        .collect::<BTreeSet<_>>()
                || previous
                    .effect_categories
                    .iter()
                    .copied()
                    .collect::<BTreeSet<_>>()
                    != revised
                        .effect_categories
                        .iter()
                        .copied()
                        .collect::<BTreeSet<_>>()
                || previous.semantic_rationale != revised.semantic_rationale
        }
        _ => true,
    }
}

pub(super) fn requires_learning_before_work(
    participation: &crate::LearningParticipation,
    dimension: &crate::MaterialityDimension,
) -> bool {
    matches!(participation, crate::LearningParticipation::Active { .. })
        && matches!(
            dimension.disposition,
            MaterialityDisposition::AgentOwnedImplementationChoice
                | MaterialityDisposition::DelegatedImplementationChoice
        )
        && matches!(
            dimension.learning_value,
            crate::LearningValueAssessment::DeliberationWorthy { .. }
        )
}

pub(super) fn validate_learning_value_revisions(
    existing: &MaterialityReview,
    revised_dimensions: &[crate::MaterialityDimension],
    requests: &[crate::LearningValueRevisionRequest],
    canonical: &CanonicalReadBasis,
    current: &dyn RepositoryChangeView,
) -> Result<Vec<crate::LearningValueRevision>, Error> {
    let current_view = current.change_basis();
    let current = current_view.as_ref();
    let mut indexed = std::collections::BTreeMap::new();
    for request in requests {
        validate_text(
            "learning-value revision dimension identity",
            &request.dimension_id,
        )?;
        validate_learning_value_revision_basis(&request.basis)?;
        if indexed
            .insert(request.dimension_id.as_str(), request)
            .is_some()
        {
            return Err(Error::new(
                ErrorKind::InvalidInput,
                "learning-value revision basis must be unique per dimension",
            ));
        }
    }
    let mut revisions = Vec::new();
    for revised in revised_dimensions {
        let Some(previous) = existing
            .dimensions
            .iter()
            .find(|dimension| dimension.dimension_id == revised.dimension_id)
        else {
            continue;
        };
        let downgrade = matches!(
            previous.learning_value,
            crate::LearningValueAssessment::DeliberationWorthy { .. }
        ) && matches!(
            revised.learning_value,
            crate::LearningValueAssessment::Routine { .. }
        );
        let request = indexed.remove(revised.dimension_id.as_str());
        if !downgrade {
            if request.is_some() {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "learning-value revision basis is accepted only for a deliberation-worthy-to-routine downgrade",
                ));
            }
            continue;
        }
        let request = request.ok_or_else(|| {
            Error::new(
                ErrorKind::DomainConflict,
                format!("deliberation-worthy learning cannot be downgraded to routine without a supported research, prototype, or current-user withdrawal basis for dimension {}", revised.dimension_id),
            )
            .at_authoring_field("learning_value_revision_bases", None)
        })?;
        validate_learning_value_revision_basis_against_canonical(&request.basis, canonical)?;
        revisions.push(crate::LearningValueRevision {
            dimension_id: revised.dimension_id.clone(),
            previous: previous.learning_value.clone(),
            current: revised.learning_value.clone(),
            basis: request.basis.clone(),
            revised_analysis_snapshot_id: current.identity,
        });
    }
    if !indexed.is_empty() {
        return Err(Error::new(
            ErrorKind::InvalidInput,
            "learning-value revision basis references a missing Materiality dimension",
        ));
    }
    Ok(revisions)
}

pub(super) fn validate_learning_value_revision_basis(
    basis: &crate::LearningValueRevisionBasis,
) -> Result<(), Error> {
    match basis {
        crate::LearningValueRevisionBasis::ResearchEvidence {
            source_basis,
            evidence_basis,
            rationale,
        }
        | crate::LearningValueRevisionBasis::PrototypeEvidence {
            source_basis,
            evidence_basis,
            rationale,
        } => {
            validate_id_list(source_basis)?;
            validate_list(evidence_basis)?;
            validate_text("learning-value revision rationale", rationale)?;
            if source_basis.is_empty() || evidence_basis.is_empty() {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "research/prototype learning-value revision requires current Source identities and bounded evidence",
                ));
            }
        }
        crate::LearningValueRevisionBasis::CurrentUserWithdrawal {
            verbatim_statement,
            rationale,
            ..
        } => {
            validate_text("learning withdrawal statement", verbatim_statement)?;
            validate_text("learning-value revision rationale", rationale)?;
        }
    }
    Ok(())
}

fn validate_learning_value_revision_basis_against_canonical(
    basis: &crate::LearningValueRevisionBasis,
    canonical: &CanonicalReadBasis,
) -> Result<(), Error> {
    match basis {
        crate::LearningValueRevisionBasis::ResearchEvidence { source_basis, .. }
        | crate::LearningValueRevisionBasis::PrototypeEvidence { source_basis, .. } => {
            for source_id in source_basis {
                let source = canonical
                    .sources
                    .iter()
                    .find(|candidate| {
                        candidate.source.id == *source_id
                            && candidate.freshness == volicord_context::SourceFreshness::Current
                    })
                    .ok_or_else(|| {
                        Error::new(
                            ErrorKind::StaleBasis,
                            "learning-value revision evidence contains a missing or non-current Source",
                        )
                    })?;
                if matches!(
                    source.source.payload,
                    volicord_context::SourcePayload::CurrentHostUserTurn { .. }
                ) {
                    return Err(Error::new(
                        ErrorKind::InvalidInput,
                        "research/prototype learning-value revision requires current non-user evidence Sources",
                    ));
                }
            }
        }
        crate::LearningValueRevisionBasis::CurrentUserWithdrawal {
            user_turn_source_id,
            verbatim_statement,
            ..
        } => {
            validate_current_host_user_source(canonical, *user_turn_source_id)?;
            let source = canonical
                .sources
                .iter()
                .find(|candidate| candidate.source.id == *user_turn_source_id)
                .ok_or_else(|| {
                    Error::new(
                        ErrorKind::InvalidInput,
                        "learning withdrawal Source is missing",
                    )
                })?;
            let volicord_context::SourcePayload::CurrentHostUserTurn { turn, .. } =
                &source.source.payload
            else {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "learning withdrawal requires a current-host user-turn Source",
                ));
            };
            if !turn.contains(verbatim_statement) {
                return Err(Error::new(
                    ErrorKind::InvalidInput,
                    "learning withdrawal must preserve the current user's statement verbatim",
                ));
            }
        }
    }
    Ok(())
}

fn scope_overlaps_path<'a>(scope: impl Iterator<Item = &'a String>, path: &str) -> bool {
    scope.into_iter().any(|item| {
        item == path
            || path
                .strip_prefix(item)
                .is_some_and(|suffix| suffix.starts_with('/'))
            || item
                .strip_prefix(path)
                .is_some_and(|suffix| suffix.starts_with('/'))
    })
}

fn delegation_scope_contains_dimension(
    delegation_scope: &[String],
    affected_scope: &[String],
) -> bool {
    affected_scope.iter().all(|affected| {
        delegation_scope.iter().any(|delegated| {
            delegated == affected
                || affected
                    .strip_prefix(delegated)
                    .is_some_and(|suffix| suffix.starts_with('/'))
        })
    })
}
