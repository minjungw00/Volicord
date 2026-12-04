use crate::model::{
    AdapterIdentity, AnalysisDiagnostic, AnalysisProvenance, AnalysisSnapshot, AnalyzerIdentity,
    AreaId, AreaKind, CanonicalReference, Capability, CapabilityReport, CapabilityState,
    CodeEntity, CodeEntityKind, Coverage, DiagnosticSeverity, FileAnalysisBasis, Language,
    ProvenanceClass, RangeMeaning, RelationTarget, SemanticAnalysisResult, SemanticProvenance,
    SemanticRefresh, SemanticRelation, SemanticRelationKind, SourceRange, StructuralRelationKind,
    Uncertainty, UncertaintyLevel, UnresolvedTarget, ANALYSIS_SNAPSHOT_FORMAT_VERSION,
};
use crate::{
    analyze_repository, AnalysisSnapshotId, RepositorySnapshot, StructuralAnalysisError,
    StructuralAnalysisRequest,
};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error as StdError;
use std::fmt;
use std::io::Read;
use std::path::Path;

const SEMANTIC_ANALYZER_NAME: &str = "volicord-source-semantic-index";
const SEMANTIC_ANALYZER_VERSION: &str = "8";

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct CanonicalLinkSelector {
    pub language: Language,
    pub locator: String,
    pub qualified_name: String,
}

impl CanonicalLinkSelector {
    pub fn new(
        language: Language,
        locator: impl Into<String>,
        qualified_name: impl Into<String>,
    ) -> Self {
        Self {
            language,
            locator: locator.into(),
            qualified_name: qualified_name.into(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct SemanticAnalysisRequest<'a> {
    pub structural: StructuralAnalysisRequest<'a>,
    selected_languages: BTreeSet<Language>,
    unavailable_languages: BTreeMap<Language, String>,
    canonical_links: Vec<(CanonicalLinkSelector, CanonicalReference)>,
}

impl<'a> SemanticAnalysisRequest<'a> {
    pub fn new(structural: StructuralAnalysisRequest<'a>) -> Self {
        Self {
            structural,
            selected_languages: [Language::Java, Language::TypeScript, Language::Rust]
                .into_iter()
                .collect(),
            unavailable_languages: BTreeMap::new(),
            canonical_links: Vec::new(),
        }
    }

    pub fn with_languages(mut self, languages: impl IntoIterator<Item = Language>) -> Self {
        self.selected_languages = languages.into_iter().collect();
        self
    }

    pub fn with_unavailable_language(
        mut self,
        language: Language,
        reason: impl Into<String>,
    ) -> Self {
        self.unavailable_languages.insert(language, reason.into());
        self
    }

    pub fn with_canonical_link(
        mut self,
        selector: CanonicalLinkSelector,
        target: CanonicalReference,
    ) -> Self {
        self.canonical_links.push((selector, target));
        self
    }
}

#[derive(Debug)]
pub struct SemanticAnalysisError {
    message: String,
    source: Option<StructuralAnalysisError>,
}

impl SemanticAnalysisError {
    fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            source: None,
        }
    }

    fn structural(source: StructuralAnalysisError) -> Self {
        Self {
            message: "structural analysis failed before semantic analysis".to_owned(),
            source: Some(source),
        }
    }
}

impl fmt::Display for SemanticAnalysisError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.message)
    }
}

impl StdError for SemanticAnalysisError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        self.source
            .as_ref()
            .map(|source| source as &(dyn StdError + 'static))
    }
}

pub fn analyze_repository_semantics(
    request: SemanticAnalysisRequest<'_>,
) -> Result<(RepositorySnapshot, AnalysisSnapshot), SemanticAnalysisError> {
    analyze_repository_semantics_inner(request, &BTreeSet::new())
}

fn analyze_repository_semantics_inner(
    request: SemanticAnalysisRequest<'_>,
    injected_failures: &BTreeSet<Language>,
) -> Result<(RepositorySnapshot, AnalysisSnapshot), SemanticAnalysisError> {
    let root = request.structural.inventory.root.to_path_buf();
    let selected_languages = request.selected_languages.clone();
    let unavailable_languages = request.unavailable_languages.clone();
    let canonical_links = request.canonical_links.clone();
    let canonical_grounding = request.structural.inventory.canonical_grounding.clone();
    let (repository, mut analysis) =
        analyze_repository(request.structural).map_err(SemanticAnalysisError::structural)?;
    let facts = std::mem::take(&mut analysis.structural_facts);
    let by_identity = facts
        .iter()
        .map(|fact| (fact.entity.identity.clone(), &fact.entity))
        .collect::<BTreeMap<_, _>>();
    let mut results = Vec::new();
    let mut diagnostics = Vec::new();
    let mut bases = Vec::new();
    let mut refresh = SemanticRefresh::default();

    for language in analysis.inventory.languages.clone() {
        if !is_selected_ecosystem(&language) || !selected_languages.contains(&language) {
            continue;
        }
        let language_bases = analysis
            .structural_bases
            .iter()
            .filter(|basis| basis.language == language)
            .cloned()
            .collect::<Vec<_>>();
        if let Some(reason) = unavailable_languages.get(&language) {
            refresh.unavailable_file_count += language_bases.len() as u64;
            let report = semantic_capability_report(
                &analysis,
                &language,
                CapabilityState::Unavailable,
                Some(reason.clone()),
                Vec::new(),
                0,
                0,
            );
            replace_semantic_capability(&mut analysis, report);
            continue;
        }
        if injected_failures.contains(&language) {
            let diagnostic = diagnostic(
                &language,
                repository_area(),
                "semantic.adapter_failed",
                "the semantic adapter failed before publishing any semantic relation",
                DiagnosticSeverity::Error,
                None,
            );
            let diagnostic_id = diagnostic.identity.clone();
            diagnostics.push(diagnostic);
            refresh.failed_file_count += language_bases.len() as u64;
            let report = semantic_capability_report(
                &analysis,
                &language,
                CapabilityState::Failed,
                Some("the selected semantic adapter failed".to_owned()),
                vec![diagnostic_id],
                0,
                0,
            );
            replace_semantic_capability(&mut analysis, report);
            continue;
        }

        let language_facts = facts
            .iter()
            .filter(|fact| fact.entity.language == language)
            .collect::<Vec<_>>();
        let mut language_results = Vec::new();
        let mut language_diagnostics = Vec::new();
        let source_text =
            read_sources(&root, &language_bases, &language, &mut language_diagnostics);
        let language_facts = language_facts
            .into_iter()
            .filter(|fact| source_text.contains_key(&fact.entity.area.path))
            .collect::<Vec<_>>();
        let mut facts_by_file: BTreeMap<&str, Vec<_>> = BTreeMap::new();
        for fact in &language_facts {
            facts_by_file
                .entry(&fact.entity.area.path)
                .or_default()
                .push(*fact);
        }
        let bindings = source_text
            .iter()
            .filter_map(|(path, text)| {
                let file_facts = facts_by_file.get(path.as_str())?;
                crate::bindings::BindingFile::new(text, &language, file_facts)
                    .map(|file| (path.as_str(), file))
            })
            .collect::<BTreeMap<_, _>>();
        add_definition_relations(&language_facts, &mut language_results, &analysis);
        add_structural_semantics(
            &language_facts,
            &by_identity,
            &bindings,
            &mut language_results,
            &analysis,
            supported_import_context(&root, &analysis, &language),
        );
        add_type_relations(&language_facts, &bindings, &mut language_results, &analysis);
        let imports = language_facts
            .iter()
            .flat_map(|f| &f.relations)
            .filter(|r| r.kind == StructuralRelationKind::Imports)
            .filter_map(|r| r.supporting_range.as_ref())
            .map(|r| (r.locator.as_str(), r.start.line, r.start.column))
            .collect::<BTreeSet<_>>();
        for result in &mut language_results {
            if let RelationTarget::Unresolved(target) = &result.relation.target {
                let area = by_identity
                    .get(&result.relation.source_entity)
                    .map(|e| e.area.clone())
                    .unwrap_or_else(repository_area);
                let is_dependency = result.relation.supporting_range.as_ref().is_some_and(|r| {
                    imports.contains(&(r.locator.as_str(), r.start.line, r.start.column))
                });
                let code = if is_dependency {
                    "semantic.unresolved_dependency"
                } else {
                    "semantic.unresolved_symbol"
                };
                let diagnostic = diagnostic(
                    &language,
                    area,
                    code,
                    &format!("unresolved symbol `{}`: {}", target.display, target.reason),
                    DiagnosticSeverity::Warning,
                    Some("other resolved semantic relations remain usable"),
                );
                result
                    .relation
                    .diagnostics
                    .push(diagnostic.identity.clone());
                language_diagnostics.push(diagnostic);
            }
        }
        language_results
            .sort_by(|left, right| left.relation.identity.cmp(&right.relation.identity));
        language_results.dedup_by(|left, right| left.relation.identity == right.relation.identity);
        language_diagnostics.sort_by(|left, right| left.identity.cmp(&right.identity));
        language_diagnostics.dedup_by(|left, right| left.identity == right.identity);

        let structural_state = structural_state(&analysis, &language);
        let state = if language_diagnostics
            .iter()
            .any(|item| item.severity == DiagnosticSeverity::Error)
            && language_results.is_empty()
        {
            CapabilityState::Failed
        } else if structural_state != CapabilityState::Available || !language_diagnostics.is_empty()
        {
            CapabilityState::Partial
        } else {
            CapabilityState::Available
        };
        let diagnostic_ids = language_diagnostics
            .iter()
            .map(|item| item.identity.clone())
            .collect::<Vec<_>>();
        let relation_count = language_results.len() as u64;
        let entity_count = language_results
            .iter()
            .map(|item| item.relation.source_entity.as_str())
            .collect::<BTreeSet<_>>()
            .len() as u64;
        let report = semantic_capability_report(
            &analysis,
            &language,
            state,
            (state != CapabilityState::Available).then(|| {
                "semantic results have unresolved, incomplete-build, or structural coverage limits"
                    .to_owned()
            }),
            diagnostic_ids.clone(),
            entity_count,
            relation_count,
        );
        replace_semantic_capability(&mut analysis, report);
        update_ecosystem_capability(&mut analysis, &language, state, &diagnostic_ids);
        let mut diagnostics_by_area: BTreeMap<&AreaId, Vec<String>> = BTreeMap::new();
        for diagnostic in &language_diagnostics {
            diagnostics_by_area
                .entry(&diagnostic.affected_area)
                .or_default()
                .push(diagnostic.identity.clone());
        }
        for mut basis in language_bases {
            basis.adapter = semantic_adapter(&language);
            basis.analyzer = semantic_analyzer();
            // File bases own file-scoped diagnostics. Repository-wide diagnostics remain
            // on the language capability and in the shared diagnostic catalog.
            if let Some(local) = diagnostics_by_area.get(&basis.area) {
                basis.diagnostic_ids.extend(local.iter().cloned());
                if !source_text.contains_key(&basis.area.path) {
                    basis.state = CapabilityState::Failed;
                } else if basis.state == CapabilityState::Available {
                    basis.state = CapabilityState::Partial;
                }
            }
            basis.diagnostic_ids.sort();
            basis.diagnostic_ids.dedup();
            bases.push(basis);
            refresh.analyzed_file_count += 1;
        }
        results.extend(language_results);
        diagnostics.extend(language_diagnostics);
    }

    drop(by_identity);
    crate::ordering::order_semantic_results(&facts, &mut results);
    analysis.structural_facts = facts;
    apply_canonical_links(&mut analysis, canonical_links, &canonical_grounding)?;
    analysis.semantic_results = results;
    analysis.semantic_bases = bases;
    analysis.semantic_refresh = refresh;
    analysis.diagnostics.extend(diagnostics);
    analysis
        .diagnostics
        .sort_by(|left, right| left.identity.cmp(&right.identity));
    analysis
        .diagnostics
        .dedup_by(|left, right| left.identity == right.identity);
    analysis.capabilities.sort_by(|left, right| {
        (&left.language, left.capability, &left.area).cmp(&(
            &right.language,
            right.capability,
            &right.area,
        ))
    });
    analysis.format_version = ANALYSIS_SNAPSHOT_FORMAT_VERSION;
    let identity = semantic_snapshot_identity(&analysis)?;
    rebind_analysis_snapshot(&mut analysis, identity);
    canonical_grounding
        .validate_repository_snapshot(&repository)
        .and_then(|()| canonical_grounding.validate_analysis_snapshot(&analysis))
        .map_err(|error| {
            SemanticAnalysisError::new(format!(
                "produced analysis has invalid canonical grounding: {error}"
            ))
        })?;
    Ok((repository, analysis))
}

fn is_selected_ecosystem(language: &Language) -> bool {
    matches!(
        language,
        Language::Java | Language::TypeScript | Language::Rust
    )
}

fn read_sources(
    root: &Path,
    bases: &[FileAnalysisBasis],
    language: &Language,
    diagnostics: &mut Vec<AnalysisDiagnostic>,
) -> BTreeMap<String, String> {
    let mut result = BTreeMap::new();
    for basis in bases {
        let mut text = String::new();
        match volicord_local_platform::open_regular_file(&root.join(&basis.area.path))
            .and_then(|mut file| file.read_to_string(&mut text).map(|_| text)) {
            Ok(text) if crate::inventory::matches_observed_content(Some(&basis.content_sha256), text.as_bytes()) => {
                result.insert(basis.area.path.clone(), text);
            }
            Ok(_) => diagnostics.push(diagnostic(language, basis.area.clone(), "semantic.source_changed", "source changed after structural observation; no semantic result may use the changed body", DiagnosticSeverity::Error, None)),
            Err(error) => diagnostics.push(diagnostic(
                language,
                basis.area.clone(),
                "semantic.source_unavailable",
                &format!("semantic source read failed: {error}"),
                DiagnosticSeverity::Error,
                None,
            )),
        }
    }
    result
}

fn add_definition_relations(
    facts: &[&crate::StructuralFact],
    results: &mut Vec<SemanticAnalysisResult>,
    analysis: &AnalysisSnapshot,
) {
    let files = facts
        .iter()
        .filter(|fact| fact.entity.kind == CodeEntityKind::File)
        .map(|fact| (&fact.entity.area, &fact.entity))
        .collect::<BTreeMap<_, _>>();
    for fact in facts.iter().filter(|fact| {
        !matches!(
            fact.entity.kind,
            CodeEntityKind::File | CodeEntityKind::Package | CodeEntityKind::Module
        )
    }) {
        let source = files
            .get(&fact.entity.area)
            .copied()
            .unwrap_or(&fact.entity);
        results.push(make_result(
            analysis,
            source,
            RelationTarget::ResolvedEntity(fact.entity.identity.clone()),
            SemanticRelationKind::Defines,
            semantic_range(fact.entity.source_range.as_ref(), &fact.entity.language),
            Uncertainty::none(),
        ));
    }
}

/// Only a supported observed module context can justify a cross-file binding.
/// Unknown configuration never becomes permission to choose the sole spelling.
fn supported_import_context(root: &Path, analysis: &AnalysisSnapshot, language: &Language) -> bool {
    if *language == Language::Java {
        // JPMS exports/readability and multi-module selection are not inferred.
        return !analysis.inventory.entries.iter().any(|entry| {
            Path::new(&entry.area.path)
                .file_name()
                .is_some_and(|n| n == "module-info.java")
        });
    }
    if *language != Language::TypeScript {
        return false;
    }
    for entry in &analysis.inventory.entries {
        let name = Path::new(&entry.area.path)
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        if !(name.starts_with("tsconfig") && name.ends_with(".json")) {
            continue;
        }
        let Some(size) = entry.size_bytes else {
            return false;
        };
        let Ok(bytes) =
            volicord_local_platform::read_regular_file_bounded(&root.join(&entry.area.path), size)
        else {
            return false;
        };
        if !crate::inventory::matches_observed_content(entry.content_sha256.as_deref(), &bytes) {
            return false;
        }
        let Ok(config) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
            return false;
        };
        let Some(config) = config.as_object() else {
            return false;
        };
        if config.contains_key("extends") || config.contains_key("references") {
            return false;
        }
        if let Some(options) = config.get("compilerOptions") {
            let Some(options) = options.as_object() else {
                return false;
            };
            if [
                "moduleSuffixes",
                "rootDirs",
                "paths",
                "baseUrl",
                "noResolve",
            ]
            .iter()
            .any(|key| options.contains_key(*key))
            {
                return false;
            }
            if options.get("moduleResolution").is_some_and(|value| {
                value.as_str().is_none_or(|v| {
                    !matches!(
                        v.to_ascii_lowercase().as_str(),
                        "node" | "node10" | "node16" | "nodenext" | "bundler" | "classic"
                    )
                })
            }) {
                return false;
            }
        }
    }
    true
}

fn add_structural_semantics(
    facts: &[&crate::StructuralFact],
    entities: &BTreeMap<String, &CodeEntity>,
    bindings: &BTreeMap<&str, crate::bindings::BindingFile<'_>>,
    results: &mut Vec<SemanticAnalysisResult>,
    analysis: &AnalysisSnapshot,
    supported_import_context: bool,
) {
    let imports = crate::bindings::imports::ImportIndex::new(
        bindings,
        &analysis.inventory.entries,
        supported_import_context,
    );
    for fact in facts {
        for relation in &fact.relations {
            match relation.kind {
                StructuralRelationKind::Implements | StructuralRelationKind::Inherits => {
                    let target = bound_target(
                        &fact.entity,
                        &relation.target,
                        relation.supporting_range.as_ref(),
                        false,
                        bindings,
                        &imports,
                    );
                    let semantic_target = target.clone();
                    results.push(make_result(
                        analysis,
                        &fact.entity,
                        semantic_target,
                        SemanticRelationKind::Implements,
                        semantic_range(relation.supporting_range.as_ref(), &fact.entity.language),
                        uncertainty_for_target(&target),
                    ));
                    if let RelationTarget::ResolvedEntity(target_identity) = target {
                        add_overrides(
                            &fact.entity,
                            &target_identity,
                            facts,
                            entities,
                            bindings,
                            results,
                            analysis,
                        );
                    }
                }
                StructuralRelationKind::CallsSyntactically => {
                    let target = bound_target(
                        &fact.entity,
                        &relation.target,
                        relation.supporting_range.as_ref(),
                        true,
                        bindings,
                        &imports,
                    );
                    let range =
                        semantic_range(relation.supporting_range.as_ref(), &fact.entity.language);
                    results.push(make_result(
                        analysis,
                        &fact.entity,
                        target.clone(),
                        SemanticRelationKind::References,
                        range.clone(),
                        uncertainty_for_target(&target),
                    ));
                    if matches!(target, RelationTarget::ResolvedEntity(_)) {
                        results.push(make_result(
                            analysis,
                            &fact.entity,
                            target,
                            SemanticRelationKind::ResolvesTo,
                            range,
                            Uncertainty::none(),
                        ));
                    }
                }
                StructuralRelationKind::Imports => {
                    let target = resolve_import(
                        &fact.entity,
                        &relation.target,
                        facts,
                        analysis,
                        supported_import_context,
                    );
                    results.push(make_result(
                        analysis,
                        &fact.entity,
                        target.clone(),
                        SemanticRelationKind::ResolvesTo,
                        semantic_range(relation.supporting_range.as_ref(), &fact.entity.language),
                        uncertainty_for_target(&target),
                    ));
                }
                _ => {}
            }
        }
    }
}

fn add_overrides(
    implementing: &CodeEntity,
    target_identity: &str,
    facts: &[&crate::StructuralFact],
    entities: &BTreeMap<String, &CodeEntity>,
    bindings: &BTreeMap<&str, crate::bindings::BindingFile<'_>>,
    results: &mut Vec<SemanticAnalysisResult>,
    analysis: &AnalysisSnapshot,
) {
    let Some(target_type) = entities.get(target_identity) else {
        return;
    };
    let Some(binding) = bindings.get(implementing.area.path.as_str()) else {
        return;
    };
    if implementing.area != target_type.area {
        return;
    }
    let implementing_methods = facts.iter().filter(|fact| {
        fact.entity.kind == CodeEntityKind::Method && binding.member_of(&fact.entity, implementing)
    });
    for method in implementing_methods {
        let Some(target_method) = unique_match(facts.iter().filter(|candidate| {
            candidate.entity.kind == CodeEntityKind::Method
                && candidate.entity.display_name == method.entity.display_name
                && binding.member_of(&candidate.entity, target_type)
                && binding.signature(&method.entity).is_some()
                && binding.signature(&candidate.entity) == binding.signature(&method.entity)
        })) else {
            continue;
        };
        results.push(make_result(
            analysis,
            &method.entity,
            RelationTarget::ResolvedEntity(target_method.entity.identity.clone()),
            SemanticRelationKind::Overrides,
            semantic_range(method.entity.source_range.as_ref(), &method.entity.language),
            Uncertainty::none(),
        ));
    }
}

fn add_type_relations(
    facts: &[&crate::StructuralFact],
    bindings: &BTreeMap<&str, crate::bindings::BindingFile<'_>>,
    results: &mut Vec<SemanticAnalysisResult>,
    analysis: &AnalysisSnapshot,
) {
    for fact in facts {
        let Some(binding) = bindings.get(fact.entity.area.path.as_str()) else {
            continue;
        };
        let Some(type_name) = binding.declared_type(&fact.entity) else {
            continue;
        };
        let target = binding.type_target(&fact.entity, &type_name);
        results.push(make_result(
            analysis,
            &fact.entity,
            target.clone(),
            SemanticRelationKind::TypeOf,
            semantic_range(fact.entity.source_range.as_ref(), &fact.entity.language),
            uncertainty_for_target(&target),
        ));
    }
}

fn bound_target(
    source: &CodeEntity,
    target: &RelationTarget,
    range: Option<&SourceRange>,
    call: bool,
    bindings: &BTreeMap<&str, crate::bindings::BindingFile<'_>>,
    imports: &crate::bindings::imports::ImportIndex,
) -> RelationTarget {
    bindings
        .get(source.area.path.as_str())
        .map(|binding| binding.target(source, target, range, call, imports, bindings))
        .unwrap_or_else(|| {
            let display = match target {
                RelationTarget::Unresolved(u) => u.display.clone(),
                RelationTarget::ResolvedEntity(id) => id.clone(),
            };
            RelationTarget::Unresolved(UnresolvedTarget {
                display,
                language: Some(source.language.clone()),
                locator_hint: Some(source.area.path.clone()),
                reason: "source binding unavailable because syntax is unsupported or incomplete"
                    .to_owned(),
            })
        })
}

fn unique_match<T>(mut candidates: impl Iterator<Item = T>) -> Option<T> {
    let first = candidates.next()?;
    candidates.next().is_none().then_some(first)
}

fn resolve_import(
    source: &CodeEntity,
    target: &RelationTarget,
    facts: &[&crate::StructuralFact],
    analysis: &AnalysisSnapshot,
    supported_context: bool,
) -> RelationTarget {
    let RelationTarget::Unresolved(unresolved) = target else {
        return target.clone();
    };
    let display = unresolved.display.trim_matches(['"', '\'']);
    if supported_context && source.language == Language::TypeScript && display.starts_with('.') {
        let parent = Path::new(&source.area.path)
            .parent()
            .unwrap_or_else(|| Path::new(""));
        let mut normalized = std::path::PathBuf::new();
        for component in parent.join(display).components() {
            match component {
                std::path::Component::Normal(part) => normalized.push(part),
                std::path::Component::CurDir => {}
                std::path::Component::ParentDir if normalized.pop() => {}
                _ => return target.clone(),
            }
        }
        let joined = normalized.to_string_lossy().replace('\\', "/");
        let stem = joined
            .strip_suffix(".js")
            .or_else(|| joined.strip_suffix(".ts"))
            .unwrap_or(&joined);
        let candidate = format!("{stem}.ts");
        // Local .js specifier substitution is supported only for a sole .ts
        // source. A competing runtime file/TSX target requires module context.
        let competing = [format!("{stem}.js"), format!("{stem}.tsx")];
        if !analysis
            .inventory
            .entries
            .iter()
            .any(|entry| competing.contains(&entry.area.path))
        {
            if let Some(file) = unique_match(facts.iter().filter(|fact| {
                fact.entity.kind == CodeEntityKind::File && fact.entity.area.path == candidate
            })) {
                return RelationTarget::ResolvedEntity(file.entity.identity.clone());
            }
        }
    }
    RelationTarget::Unresolved(UnresolvedTarget {
        display: display.to_owned(),
        language: Some(source.language.clone()),
        locator_hint: Some(source.area.path.clone()),
        reason:
            "dependency is external, wildcard-based, absent, or its module context is unsupported"
                .to_owned(),
    })
}

fn make_result(
    analysis: &AnalysisSnapshot,
    source: &CodeEntity,
    target: RelationTarget,
    kind: SemanticRelationKind,
    supporting_range: Option<SourceRange>,
    uncertainty: Uncertainty,
) -> SemanticAnalysisResult {
    let adapter = semantic_adapter(&source.language);
    let analyzer = semantic_analyzer();
    let target_label = target_label(&target);
    let kind_label = semantic_kind_label(&kind);
    let range_basis = supporting_range
        .as_ref()
        .map(|r| {
            format!(
                "{}:{}:{}:{}",
                r.start.line, r.start.column, r.end.line, r.end.column
            )
        })
        .unwrap_or_default();
    let identity = digest_string(&[
        b"volicord.semantic_relation.v2",
        analysis.repository_snapshot.as_bytes(),
        analysis.identity.as_bytes(),
        source.identity.as_bytes(),
        kind_label.as_bytes(),
        target_label.as_bytes(),
        range_basis.as_bytes(),
    ]);
    let resolution_basis = match &target {
        RelationTarget::Unresolved(target) => format!("unresolved: {}", target.reason),
        RelationTarget::ResolvedEntity(_) => "same-file declaration identity supported by lexical namespace/owner binding, explicit implementation signature, or exact relative module path; no repository-wide name fallback".to_owned(),
    };
    SemanticAnalysisResult {
        relation: SemanticRelation {
            identity,
            repository_snapshot: analysis.repository_snapshot,
            analysis_snapshot: analysis.identity,
            source_entity: source.identity.clone(),
            target,
            kind,
            supporting_range,
            diagnostics: Vec::new(),
            uncertainty,
            freshness: source.freshness.clone(),
            extensions: Vec::new(),
        },
        provenance: SemanticProvenance {
            adapter: adapter.clone(),
            analyzer: analyzer.clone(),
            build_context: Some("local manifest plus source snapshot".to_owned()),
            resolution_basis,
            analysis: AnalysisProvenance {
                class: ProvenanceClass::SemanticResult,
                repository_snapshot: analysis.repository_snapshot,
                analysis_snapshot: analysis.identity,
                adapter: Some(adapter),
                analyzer: Some(analyzer),
                source_basis: vec![source.source.clone()],
                observed_or_generated_at_unix_micros: analysis.generated_at_unix_micros,
            },
        },
    }
}

fn semantic_range(range: Option<&SourceRange>, language: &Language) -> Option<SourceRange> {
    range.cloned().map(|mut value| {
        value.adapter = semantic_adapter(language);
        value.meaning = RangeMeaning::Symbol;
        value.precision_limit = Some(
            "source-semantic range; macro/generated expansion and compiler-only coordinates are unavailable"
                .to_owned(),
        );
        value
    })
}

fn semantic_adapter(language: &Language) -> AdapterIdentity {
    AdapterIdentity {
        name: format!("{}-source-semantic", language_label(language)),
        version: env!("CARGO_PKG_VERSION").to_owned(),
    }
}

pub(crate) fn current_analyzer(analyzer: &AnalyzerIdentity) -> bool {
    analyzer.name == SEMANTIC_ANALYZER_NAME && analyzer.version == SEMANTIC_ANALYZER_VERSION
}

fn semantic_analyzer() -> AnalyzerIdentity {
    AnalyzerIdentity {
        name: SEMANTIC_ANALYZER_NAME.to_owned(),
        version: SEMANTIC_ANALYZER_VERSION.to_owned(),
    }
}

fn semantic_capability_report(
    analysis: &AnalysisSnapshot,
    language: &Language,
    state: CapabilityState,
    reason: Option<String>,
    diagnostics: Vec<String>,
    entities: u64,
    relations: u64,
) -> CapabilityReport {
    let included = analysis
        .inventory
        .entries
        .iter()
        .filter(|entry| entry.language.as_ref() == Some(language))
        .map(|entry| entry.area.clone())
        .collect::<Vec<_>>();
    CapabilityReport {
        repository_snapshot: analysis.repository_snapshot,
        language: Some(language.clone()),
        area: repository_area(),
        capability: Capability::Semantic,
        state,
        reason,
        usable_remainder: (relations > 0)
            .then(|| "source-ranged, unambiguously resolved relations remain usable".to_owned()),
        user_visible_consequence: (state != CapabilityState::Available).then(|| {
            "semantic impact is candidate evidence only; inspect diagnostics and omitted scope"
                .to_owned()
        }),
        coverage: Coverage {
            included: included.clone(),
            unavailable: if state == CapabilityState::Unavailable {
                included.clone()
            } else {
                Vec::new()
            },
            failed: if state == CapabilityState::Failed {
                included.clone()
            } else {
                Vec::new()
            },
            covered_file_count: if matches!(
                state,
                CapabilityState::Unavailable | CapabilityState::Failed
            ) {
                0
            } else {
                included.len() as u64
            },
            covered_entity_count: entities,
            covered_relation_count: relations,
            ..Coverage::default()
        },
        diagnostics,
        adapter: Some(semantic_adapter(language)),
        analyzer: Some(semantic_analyzer()),
        provenance_class: ProvenanceClass::SemanticResult,
        observed_at_unix_micros: analysis.generated_at_unix_micros,
        freshness: analysis.freshness.clone(),
        uncertainty: if state == CapabilityState::Available {
            Uncertainty::none()
        } else {
            Uncertainty {
                level: UncertaintyLevel::Medium,
                reasons: vec!["semantic coverage is incomplete for the declared scope".to_owned()],
            }
        },
    }
}

fn replace_semantic_capability(analysis: &mut AnalysisSnapshot, report: CapabilityReport) {
    analysis.capabilities.retain(|current| {
        !(current.language == report.language && current.capability == Capability::Semantic)
    });
    analysis.capabilities.push(report);
}

fn update_ecosystem_capability(
    analysis: &mut AnalysisSnapshot,
    language: &Language,
    semantic_state: CapabilityState,
    diagnostics: &[String],
) {
    if let Some(report) = analysis.capabilities.iter_mut().find(|report| {
        report.language.as_ref() == Some(language) && report.capability == Capability::Ecosystem
    }) {
        report.state = if report.coverage.included.is_empty() {
            CapabilityState::Unavailable
        } else if semantic_state == CapabilityState::Available {
            CapabilityState::Available
        } else {
            CapabilityState::Partial
        };
        report.reason = (report.state != CapabilityState::Available).then(|| {
            "manifest context was observed, but semantic dependency resolution is incomplete"
                .to_owned()
        });
        report.usable_remainder =
            Some("local manifest and source-module context is available".to_owned());
        report.adapter = Some(semantic_adapter(language));
        report.analyzer = Some(semantic_analyzer());
        report.diagnostics = diagnostics.to_vec();
        report.provenance_class = ProvenanceClass::SemanticResult;
    }
}

fn apply_canonical_links(
    analysis: &mut AnalysisSnapshot,
    links: Vec<(CanonicalLinkSelector, CanonicalReference)>,
    canonical_grounding: &crate::CanonicalGrounding,
) -> Result<(), SemanticAnalysisError> {
    for (selector, target) in links {
        canonical_grounding
            .validate_reference(&target)
            .map_err(|error| {
                SemanticAnalysisError::new(format!(
                    "canonical link target is not grounded: {error}"
                ))
            })?;
        let Some(entity) = analysis.structural_facts.iter_mut().find(|fact| {
            fact.entity.language == selector.language
                && fact.entity.area.path == selector.locator
                && fact.entity.qualified_name.as_deref() == Some(selector.qualified_name.as_str())
        }) else {
            return Err(SemanticAnalysisError::new(format!(
                "canonical link selector did not match an analysis entity: {}:{}",
                selector.locator, selector.qualified_name
            )));
        };
        entity.entity.canonical_links.push(target);
        entity.entity.canonical_links.sort();
        entity.entity.canonical_links.dedup();
    }
    Ok(())
}

fn semantic_snapshot_identity(
    analysis: &AnalysisSnapshot,
) -> Result<AnalysisSnapshotId, SemanticAnalysisError> {
    #[derive(Serialize)]
    struct Basis<'a> {
        format_version: u32,
        repository_snapshot: crate::RepositorySnapshotId,
        repository_worktree: &'a crate::RepositoryWorktreeObservation,
        capabilities: &'a [CapabilityReport],
        diagnostics: &'a [AnalysisDiagnostic],
        structural_bases: &'a [FileAnalysisBasis],
        semantic_bases: &'a [FileAnalysisBasis],
        semantic_results: &'a [SemanticAnalysisResult],
        links: Vec<(&'a str, &'a [CanonicalReference])>,
    }
    let links = analysis
        .structural_facts
        .iter()
        .filter(|fact| fact.entity.canonical_links.len() > 1)
        .map(|fact| {
            (
                fact.entity.identity.as_str(),
                fact.entity.canonical_links.as_slice(),
            )
        })
        .collect();
    let basis = Basis {
        format_version: ANALYSIS_SNAPSHOT_FORMAT_VERSION,
        repository_snapshot: analysis.repository_snapshot,
        repository_worktree: &analysis.repository_worktree,
        capabilities: &analysis.capabilities,
        diagnostics: &analysis.diagnostics,
        structural_bases: &analysis.structural_bases,
        semantic_bases: &analysis.semantic_bases,
        semantic_results: &analysis.semantic_results,
        links,
    };
    let identity = crate::identity::analysis_identity_from_json(
        &[
            b"volicord.semantic_analysis_snapshot.v5",
            analysis.repository_snapshot.as_bytes(),
        ],
        &basis,
    )
    .map_err(|error| {
        SemanticAnalysisError::new(format!(
            "semantic analysis basis serialization failed: {error}"
        ))
    })?;
    #[cfg(test)]
    {
        let bytes = serde_json::to_vec(&basis).map_err(|error| {
            SemanticAnalysisError::new(format!("identity oracle serialization failed: {error}"))
        })?;
        assert_eq!(
            identity,
            AnalysisSnapshotId::digest(&[
                b"volicord.semantic_analysis_snapshot.v5",
                analysis.repository_snapshot.as_bytes(),
                &bytes,
            ]),
        );
    }
    Ok(identity)
}

fn rebind_analysis_snapshot(analysis: &mut AnalysisSnapshot, identity: AnalysisSnapshotId) {
    let entity_map = analysis
        .structural_facts
        .iter()
        .map(|fact| {
            (
                fact.entity.identity.clone(),
                digest_string(&[
                    b"volicord.semantic_snapshot_entity.v4",
                    identity.as_bytes(),
                    fact.entity.identity.as_bytes(),
                ]),
            )
        })
        .collect::<BTreeMap<_, _>>();
    for fact in &mut analysis.structural_facts {
        fact.entity.identity = entity_map
            .get(&fact.entity.identity)
            .cloned()
            .unwrap_or_else(|| fact.entity.identity.clone());
        fact.entity.analysis_snapshot = identity;
        fact.provenance.analysis.analysis_snapshot = identity;
        for relation in &mut fact.relations {
            relation.identity = digest_string(&[
                b"volicord.semantic_snapshot_structural_relation.v4",
                identity.as_bytes(),
                relation.identity.as_bytes(),
            ]);
            relation.analysis_snapshot = identity;
            rebind_target(&mut relation.target, &entity_map);
            relation.source_entity = entity_map
                .get(&relation.source_entity)
                .cloned()
                .unwrap_or_else(|| relation.source_entity.clone());
        }
    }
    for result in &mut analysis.semantic_results {
        result.relation.identity = digest_string(&[
            b"volicord.semantic_snapshot_relation.v4",
            identity.as_bytes(),
            result.relation.identity.as_bytes(),
        ]);
        result.relation.analysis_snapshot = identity;
        result.relation.source_entity = entity_map
            .get(&result.relation.source_entity)
            .cloned()
            .unwrap_or_else(|| result.relation.source_entity.clone());
        rebind_target(&mut result.relation.target, &entity_map);
        result.provenance.analysis.analysis_snapshot = identity;
    }
    for annotation in &mut analysis.semantic_annotations {
        annotation.analysis_snapshot = identity;
    }
    for interpretation in &mut analysis.agent_interpretations {
        interpretation.analysis_snapshot = identity;
    }
    analysis.identity = identity;
}

fn rebind_target(target: &mut RelationTarget, entity_map: &BTreeMap<String, String>) {
    if let RelationTarget::ResolvedEntity(identity) = target {
        if let Some(rebound) = entity_map.get(identity) {
            *identity = rebound.clone();
        }
    }
}

fn structural_state(analysis: &AnalysisSnapshot, language: &Language) -> CapabilityState {
    analysis
        .capabilities
        .iter()
        .find(|report| {
            report.language.as_ref() == Some(language)
                && report.capability == Capability::Structural
        })
        .map_or(CapabilityState::Unavailable, |report| report.state)
}

fn uncertainty_for_target(target: &RelationTarget) -> Uncertainty {
    match target {
        RelationTarget::ResolvedEntity(_) => Uncertainty::none(),
        RelationTarget::Unresolved(unresolved) => Uncertainty {
            level: UncertaintyLevel::High,
            reasons: vec![unresolved.reason.clone()],
        },
    }
}

fn target_label(target: &RelationTarget) -> &str {
    match target {
        RelationTarget::ResolvedEntity(identity) => identity,
        RelationTarget::Unresolved(target) => &target.display,
    }
}

fn semantic_kind_label(kind: &SemanticRelationKind) -> &'static str {
    match kind {
        SemanticRelationKind::Defines => "defines",
        SemanticRelationKind::References => "references",
        SemanticRelationKind::ResolvesTo => "resolves_to",
        SemanticRelationKind::TypeOf => "type_of",
        SemanticRelationKind::Implements => "implements",
        SemanticRelationKind::Overrides => "overrides",
        SemanticRelationKind::InstantiatedBy => "instantiated_by",
        SemanticRelationKind::LanguageSpecific(_) => "language_specific",
    }
}

fn language_label(language: &Language) -> &'static str {
    match language {
        Language::Java => "java",
        Language::TypeScript => "typescript",
        Language::Rust => "rust",
        _ => "unsupported",
    }
}

fn repository_area() -> AreaId {
    AreaId {
        kind: AreaKind::Repository,
        path: ".".to_owned(),
    }
}

fn diagnostic(
    language: &Language,
    area: AreaId,
    code: &str,
    message: &str,
    severity: DiagnosticSeverity,
    usable_remainder: Option<&str>,
) -> AnalysisDiagnostic {
    AnalysisDiagnostic {
        identity: digest_string(&[
            b"volicord.semantic_diagnostic.v1",
            language_label(language).as_bytes(),
            area.path.as_bytes(),
            code.as_bytes(),
            message.as_bytes(),
        ]),
        severity,
        code: code.to_owned(),
        message: message.to_owned(),
        affected_area: area,
        capability: Capability::Semantic,
        adapter: Some(semantic_adapter(language)),
        analyzer: Some(semantic_analyzer()),
        usable_remainder: usable_remainder.map(str::to_owned),
    }
}

fn digest_string(parts: &[&[u8]]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update((part.len() as u64).to_be_bytes());
        hasher.update(part);
    }
    let digest = hasher.finalize();
    let mut output = String::with_capacity(digest.len() * 2);
    for byte in digest {
        use fmt::Write as _;
        let _ = write!(output, "{byte:02x}");
    }
    output
}

#[cfg(test)]
mod tests {
    use super::{analyze_repository_semantics_inner, SemanticAnalysisRequest};
    use crate::{
        Capability, CapabilityState, InventoryRequest, Language, StructuralAnalysisRequest,
    };
    use std::collections::BTreeSet;
    use std::error::Error;
    use std::fmt::Write as _;
    use std::path::Path;
    use volicord_context::{ProjectId, SourceId};

    #[test]
    fn semantic_source_change_cannot_supply_current_source_text(
    ) -> Result<(), Box<dyn std::error::Error>> {
        let root = tempfile::tempdir()?;
        std::fs::write(root.path().join("lib.rs"), "pub fn changed() {}")?;
        let basis = crate::FileAnalysisBasis {
            area: crate::AreaId {
                kind: crate::AreaKind::File,
                path: "lib.rs".into(),
            },
            language: crate::Language::Rust,
            content_sha256: "different observed hash".into(),
            adapter: super::semantic_adapter(&crate::Language::Rust),
            analyzer: super::semantic_analyzer(),
            dependency_locators: Vec::new(),
            build_context_sha256: None,
            state: crate::CapabilityState::Available,
            diagnostic_ids: Vec::new(),
        };
        let mut diagnostics = Vec::new();
        let sources = super::read_sources(
            root.path(),
            &[basis],
            &crate::Language::Rust,
            &mut diagnostics,
        );
        assert!(sources.is_empty());
        assert_eq!(diagnostics.len(), 1);
        assert_eq!(diagnostics[0].code, "semantic.source_changed");
        assert_eq!(diagnostics[0].severity, crate::DiagnosticSeverity::Error);
        Ok(())
    }

    #[test]
    fn indexed_bindings_preserve_a_thousand_independent_calls() -> Result<(), Box<dyn Error>> {
        let root = tempfile::tempdir()?;
        let mut source_text = String::from("fn target() {}\n");
        for index in 0..1000 {
            writeln!(source_text, "fn caller_{index}() {{ target(); }}")?;
        }
        std::fs::write(root.path().join("lib.rs"), source_text)?;
        let project = ProjectId::from_bytes([0x91; 16]);
        let source = SourceId::from_bytes([0x92; 16]);
        let grounding = crate::canonical::test_repository_grounding(project, source)?;
        let inventory =
            InventoryRequest::new(root.path(), &grounding, source, 1_725_000_000_000_000)?;
        let (_, analysis) = super::analyze_repository_semantics(SemanticAnalysisRequest::new(
            StructuralAnalysisRequest::new(inventory),
        ))?;
        let target = analysis
            .structural_facts
            .iter()
            .find(|fact| fact.entity.display_name.as_deref() == Some("target"))
            .ok_or("missing target declaration")?;
        assert_eq!(
            analysis
                .semantic_results
                .iter()
                .filter(|result| {
                    result.relation.kind == crate::SemanticRelationKind::ResolvesTo
                        && result.relation.target
                            == crate::RelationTarget::ResolvedEntity(target.entity.identity.clone())
                })
                .count(),
            1000
        );
        Ok(())
    }

    #[test]
    fn injected_adapter_failure_publishes_no_semantic_fact_for_failed_language(
    ) -> Result<(), Box<dyn Error>> {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../validation/repository-intelligence/polyglot-structural/fixtures/rust");
        let grounding = crate::canonical::test_repository_grounding(
            ProjectId::from_bytes([0x91; 16]),
            SourceId::from_bytes([0x92; 16]),
        )?;
        let inventory = InventoryRequest::new(
            &root,
            &grounding,
            SourceId::from_bytes([0x92; 16]),
            1_725_000_000_000_000,
        )?;
        let request = SemanticAnalysisRequest::new(StructuralAnalysisRequest::new(inventory));
        let (_, analysis) = analyze_repository_semantics_inner(
            request,
            &[Language::Rust].into_iter().collect::<BTreeSet<_>>(),
        )?;
        assert!(analysis.semantic_results.is_empty());
        assert!(analysis.capabilities.iter().any(|report| {
            report.language == Some(Language::Rust)
                && report.capability == Capability::Semantic
                && report.state == CapabilityState::Failed
        }));
        assert!(analysis
            .diagnostics
            .iter()
            .any(|diagnostic| diagnostic.code == "semantic.adapter_failed"));
        Ok(())
    }
}
