//! Tool response shaping and recovery metadata.
use super::*;

#[derive(Clone, Copy, Eq, PartialEq)]
pub(super) enum ResponsePolicy {
    Plain,
    Compact,
    Repository,
    Explanation,
    Analysis,
    Discovery,
    Materiality,
    Candidate,
    Checkpoint,
}

impl HostAdapter {
    pub(super) fn tool_response(
        &mut self,
        policy: ResponsePolicy,
        name: &str,
        arguments: &Value,
        result: Result<Value, HostError>,
    ) -> Result<Value, HostError> {
        match result {
            Ok(value)
                if policy == ResponsePolicy::Repository
                    && (arguments["reading_focus"] == "repository_explanation"
                        || value["repository_explanation"]["explanation_state"] == "current") =>
            {
                repository_read_tool_result(value, arguments, |project, analysis, language| {
                    self.operations
                        .read_explanation_page(
                            project,
                            ExplanationSubject::Repository(analysis),
                            language,
                            0,
                            None,
                        )
                        .map_err(operation_error)
                })
            }
            Ok(value) if policy == ResponsePolicy::Explanation => explanation_tool_result(value),
            Ok(value) if policy == ResponsePolicy::Analysis => Ok(tool_result(
                volicord_operations::bounded_read_section(value, 24 * 1024),
                false,
            )),
            Ok(value)
                if policy == ResponsePolicy::Compact
                    || (matches!(
                        policy,
                        ResponsePolicy::Discovery | ResponsePolicy::Materiality
                    ) && arguments["action"] == "draft") =>
            {
                Ok(compact_read_tool_result(value))
            }
            Ok(value) => Ok(tool_result(value, false)),
            Err(mut error) => {
                if policy == ResponsePolicy::Materiality && error.details.is_none() {
                    error.details = Some(json!({
                        "diagnostic":"materiality_contract_failure",
                        "problem":error.to_string(),
                        "bound_identities":{
                            "project_id":arguments.get("project_id"),
                            "engineering_choice_discovery_candidate_id":arguments.get("engineering_choice_discovery_candidate_id"),
                            "materiality_review_candidate_id":arguments.get("review_candidate_id"),
                        },
                        "missing_prerequisite_or_evidence":"The problem names the failed typed invariant; call draft to recover current identities and disposition contracts.",
                    }));
                }
                if matches!(
                    policy,
                    ResponsePolicy::Discovery | ResponsePolicy::Materiality
                ) {
                    let problem = error.to_string();
                    let details = error.details.get_or_insert_with(|| {
                        json!({
                            "diagnostic":"authoring_contract_failure", "problem":problem,
                        })
                    });
                    if let Some(object) = details.as_object_mut() {
                        let mut bound = json!({"project_id":arguments.get("project_id")});
                        if policy == ResponsePolicy::Materiality {
                            let candidate_id = arguments
                                .get("engineering_choice_discovery_candidate_id")
                                .or_else(|| arguments.get("review_candidate_id"))
                                .and_then(Value::as_str);
                            if let (Ok(project_id), Some(Ok(candidate_id))) =
                                (project(arguments), candidate_id.map(parse_candidate))
                            {
                                if let Ok(candidate) = self
                                    .operations
                                    .inspect_workflow_candidate(project_id, candidate_id)
                                {
                                    if let Some(content) = candidate.content.as_ref() {
                                        if let Some(discovery) =
                                            content.engineering_choice_discovery.as_ref()
                                        {
                                            bound["goal_context_id"] =
                                                json!(discovery.goal_context_id.to_string());
                                            bound["baseline_analysis_snapshot_id"] =
                                                json!(discovery
                                                    .baseline_analysis_snapshot_id
                                                    .to_string());
                                            bound["engineering_choice_discovery_candidate_id"] =
                                                json!(candidate_id.to_string());
                                            bound["engineering_choice_discovery_revision"] =
                                                json!(candidate.revision);
                                        } else if let Some(review) =
                                            content.materiality_review.as_ref()
                                        {
                                            bound["goal_context_id"] =
                                                json!(review.goal_context_id.to_string());
                                            bound["baseline_analysis_snapshot_id"] = json!(review
                                                .baseline_analysis_snapshot_id
                                                .to_string());
                                            bound["engineering_choice_discovery_candidate_id"] =
                                                json!(review
                                                    .engineering_choice_discovery_candidate_id
                                                    .to_string());
                                            bound["review_candidate_id"] =
                                                json!(candidate_id.to_string());
                                            bound["review_revision"] = json!(candidate.revision);
                                        }
                                    }
                                }
                            }
                        } else {
                            bound["goal_context_id"] = arguments
                                .get("goal_context_id")
                                .cloned()
                                .unwrap_or(Value::Null);
                            bound["baseline_analysis_snapshot_id"] = arguments
                                .get("baseline_analysis_snapshot_id")
                                .cloned()
                                .unwrap_or(Value::Null);
                        }
                        object.insert("bound_identities".into(), bound.clone());
                        if object
                            .get("next_supported_action")
                            .is_none_or(|action| action["action"] == "draft")
                        {
                            let identity_field = if policy == ResponsePolicy::Materiality {
                                "engineering_choice_discovery_candidate_id"
                            } else {
                                "baseline_analysis_snapshot_id"
                            };
                            let next = if bound["project_id"].is_string()
                                && bound[identity_field].is_string()
                            {
                                let mut next = json!({"tool":name,"action":"draft","project_id":bound["project_id"]});
                                next[identity_field] = bound[identity_field].clone();
                                next
                            } else {
                                json!({"method":"tools/list"})
                            };
                            object.insert("next_supported_action".into(), next);
                        }
                        if let Some(location) = object.get("authoring_location") {
                            let domain_path = location["field_path"]
                                .as_str()
                                .unwrap_or_default()
                                .to_owned();
                            let host_path = if policy == ResponsePolicy::Materiality {
                                let choice_id = location["choice_id"].as_str();
                                if choice_id.is_none() {
                                    Some(format!("arguments.{domain_path}"))
                                } else {
                                    arguments["judgments"]
                                        .as_array()
                                        .and_then(|judgments| {
                                            judgments.iter().position(|judgment| {
                                                judgment["choice_id"].as_str() == choice_id
                                            })
                                        })
                                        .map(|index| {
                                            format!(
                                                "arguments.judgments[{index}].{}",
                                                domain_path.replace("source_basis", "source_ids")
                                            )
                                        })
                                }
                            } else {
                                Some(format!("arguments.{domain_path}"))
                            };
                            if let Some(host_path) = host_path {
                                object.insert("field_path".into(), json!(host_path));
                            }
                            if policy == ResponsePolicy::Materiality
                                && arguments["action"] == "record"
                                && domain_path == "baseline_analysis_snapshot_id"
                            {
                                object.insert(
                                    "field_path".into(),
                                    json!("arguments.engineering_choice_discovery_candidate_id"),
                                );
                                object.insert("next_supported_action".into(), json!({"tool":"candidate_inspect",
                                    "project_id":bound["project_id"],"candidate_id":bound["engineering_choice_discovery_candidate_id"]}));
                                object.insert("recovery_constraint".into(), json!("The first review is after repository mutation. Inspect the retained discovery/baseline and changed paths; restore only the bounded work's changes before reviewing. A post-write snapshot or a new review cannot authorize earlier writes. An unchanged record retry remains rejected."));
                            }
                        }
                        object.insert(
                            "request_contract".into(),
                            json!({"method":"tools/list","tool":name,"field":"inputSchema"}),
                        );
                    }
                }
                if policy == ResponsePolicy::Candidate {
                    let problem = error.to_string();
                    let details = error
                        .details
                        .get_or_insert_with(|| json!({"problem":problem}));
                    details["request_contract"] =
                        json!({"method":"tools/list","tool":name,"field":"inputSchema"});
                    details["next_supported_action"] = match (
                        arguments.get("project_id"),
                        arguments
                            .get("candidate_id")
                            .or_else(|| arguments.get("review_candidate_id")),
                    ) {
                        (Some(project), Some(candidate))
                            if project.is_string() && candidate.is_string() =>
                        {
                            json!({"tool":"candidate_inspect","project_id":project,"candidate_id":candidate})
                        }
                        _ => json!({"method":"tools/list"}),
                    };
                    if let Some(location) = details.get("authoring_location") {
                        details["field_path"] = json!(format!(
                            "arguments.{}",
                            location["field_path"].as_str().unwrap_or_default()
                        ));
                    }
                    if let (Ok(project_id), Some(Ok(candidate_id))) = (
                        project(arguments),
                        arguments
                            .get("candidate_id")
                            .or_else(|| arguments.get("review_candidate_id"))
                            .and_then(Value::as_str)
                            .map(parse_candidate),
                    ) {
                        match self
                            .operations
                            .inspect_workflow_candidate(project_id, candidate_id)
                        {
                            Ok(candidate) => {
                                let mut bound = json!({"project_id":project_id.to_string(),"candidate_id":candidate_id.to_string(),"revision":candidate.revision});
                                if let Some(review) = candidate
                                    .content
                                    .as_ref()
                                    .and_then(|content| content.materiality_review.as_ref())
                                {
                                    bound["goal_context_id"] =
                                        json!(review.goal_context_id.to_string());
                                    bound["baseline_analysis_snapshot_id"] =
                                        json!(review.baseline_analysis_snapshot_id.to_string());
                                }
                                details["bound_identities"] = bound;
                            }
                            Err(_) => {
                                details["next_supported_action"] = json!({"method":"tools/list"})
                            }
                        }
                    }
                }
                // Recovery metadata must itself satisfy the published schema.
                // This validates shape only; it never executes or retries a tool.
                if matches!(
                    policy,
                    ResponsePolicy::Discovery
                        | ResponsePolicy::Materiality
                        | ResponsePolicy::Candidate
                        | ResponsePolicy::Checkpoint
                ) {
                    if let Some(details) = error.details.as_mut() {
                        if let Some(next) = details.get("next_supported_action") {
                            if let Some(tool) = next.get("tool").and_then(Value::as_str) {
                                let mut args = next.clone();
                                if let Some(args) = args.as_object_mut() {
                                    args.remove("tool");
                                }
                                if tool_contract(tool)
                                    .is_none_or(|contract| contract.validate(&args).is_err())
                                {
                                    details["next_supported_action"] =
                                        json!({"method":"tools/list"});
                                }
                            }
                        }
                    }
                }
                let mut payload = json!({"error":error.to_string()});
                if let (Some(object), Some(details)) = (payload.as_object_mut(), error.details) {
                    object.insert("details".into(), details);
                }
                Ok(tool_result(payload, true))
            }
        }
    }
}
