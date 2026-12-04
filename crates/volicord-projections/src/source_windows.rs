//! Source-window inclusion is a reading scope, independent of prose role.
use crate::{
    explanation_text_hash, ExplanationCitation, ExplanationSourceUse, QuestionAnswers,
    EXPLANATION_SOURCE_RANGE_BYTE_LIMIT, EXPLANATION_SOURCE_WINDOW_BYTE_LIMIT,
};
use serde::Serialize;

/// Exact identity of a retained Source range shared across claim occurrences.
/// Field order and zeroed claim fields preserve existing Viewer fragment IDs.
#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
pub struct SourceRangeBinding<'a> {
    source_id: &'a str,
    source_revision: u64,
    observation_fingerprint: &'a str,
    analysis_snapshot_id: &'a str,
    repository_snapshot_id: &'a str,
    repository_source_id: &'a str,
    locator: &'a str,
    start_line: usize,
    end_line: usize,
    field: &'a str,
    start_byte: usize,
    end_byte: usize,
    range_sha256: &'a str,
    claim_start_byte: usize,
    claim_end_byte: usize,
    claim_sha256: &'a str,
    use_kind: ExplanationSourceUse,
}

impl ExplanationCitation {
    pub fn source_range_binding(&self) -> SourceRangeBinding<'_> {
        SourceRangeBinding {
            source_id: &self.source_id,
            source_revision: self.source_revision,
            observation_fingerprint: &self.observation_fingerprint,
            analysis_snapshot_id: &self.analysis_snapshot_id,
            repository_snapshot_id: &self.repository_snapshot_id,
            repository_source_id: &self.repository_source_id,
            locator: &self.locator,
            start_line: self.start_line,
            end_line: self.end_line,
            field: &self.field,
            start_byte: self.start_byte,
            end_byte: self.end_byte,
            range_sha256: &self.range_sha256,
            claim_start_byte: 0,
            claim_end_byte: 0,
            claim_sha256: "",
            use_kind: self.use_kind,
        }
    }

    /// Claim coordinates deliberately differ for repeated citations. Source
    /// authority and observed payload must agree before a window can be shared.
    pub fn same_source_range(&self, other: &Self) -> bool {
        self.source_range_binding() == other.source_range_binding()
    }
}

/// Digest of a bounded UTF-8 page derived from the admitted retained range.
#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct CitationPageDigest {
    offset: usize,
    bytes: usize,
    sha256: String,
}

pub fn citation_page(range: &str, offset: usize) -> Option<&str> {
    let suffix = range.get(offset..).filter(|s| !s.is_empty())?;
    let mut bytes = suffix.len().min(EXPLANATION_SOURCE_RANGE_BYTE_LIMIT);
    while !suffix.is_char_boundary(bytes) {
        bytes -= 1;
    }
    Some(&suffix[..bytes])
}

/// A one-page citation already carries a digest for the entire response.
pub fn citation_page_digests(range: &str) -> Vec<CitationPageDigest> {
    let mut pages = Vec::new();
    if range.len() > EXPLANATION_SOURCE_RANGE_BYTE_LIMIT {
        let mut offset = 0;
        while let Some(page) = citation_page(range, offset) {
            let end = offset + page.len();
            if end > EXPLANATION_SOURCE_WINDOW_BYTE_LIMIT {
                break;
            }
            pages.push(CitationPageDigest {
                offset,
                bytes: page.len(),
                sha256: explanation_text_hash(page),
            });
            offset = end;
        }
    }
    pages
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SourceWindowState {
    Complete,
    InitialOmission,
    OfflineOmission,
    Unavailable,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize)]
pub struct ClaimSourceWindows {
    pub unit_index: usize,
    pub state: SourceWindowState,
    pub included_citation_indices: Vec<usize>,
    pub omitted_citation_indices: Vec<usize>,
    pub unavailable_citation_indices: Vec<usize>,
}

impl QuestionAnswers {
    /// Complete scope requires every cited window for the claim, not merely a
    /// representative prefix. Uncited records establish no embedded code scope.
    pub fn source_reading_scope(&self, offline: bool) -> Vec<ClaimSourceWindows> {
        self.prose
            .iter()
            .enumerate()
            .filter(|(_, u)| !u.citations.is_empty())
            .map(|(unit_index, unit)| {
                let (included_citation_indices, omitted_citation_indices): (Vec<_>, Vec<_>) =
                    (0..unit.citations.len()).partition(|&i| {
                        self.source_excerpts.iter().any(|e| {
                            e.citation.same_source_range(&unit.citations[i])
                                && e.omitted_utf8_bytes == 0
                                && e.text.len()
                                    == unit.citations[i].end_byte - unit.citations[i].start_byte
                        })
                    });
                let unavailable_citation_indices: Vec<_> = omitted_citation_indices
                    .iter()
                    .copied()
                    .filter(|&i| {
                        self.applicability
                            .source_ranges
                            .iter()
                            .any(|r| r.citation == unit.citations[i] && !r.available)
                    })
                    .collect();
                let state = if !unavailable_citation_indices.is_empty() {
                    SourceWindowState::Unavailable
                } else if omitted_citation_indices.is_empty() {
                    SourceWindowState::Complete
                } else if offline {
                    SourceWindowState::OfflineOmission
                } else {
                    SourceWindowState::InitialOmission
                };
                ClaimSourceWindows {
                    unit_index,
                    state,
                    included_citation_indices,
                    omitted_citation_indices,
                    unavailable_citation_indices,
                }
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn source_range_binding_preserves_fragment_input() {
        let mut citation = ExplanationCitation {
            source_id: "source".into(),
            source_revision: 3,
            observation_fingerprint: "observation".into(),
            analysis_snapshot_id: "analysis".into(),
            repository_snapshot_id: "repository".into(),
            repository_source_id: "repository-source".into(),
            locator: "src/한글.rs".into(),
            start_line: 4,
            end_line: 7,
            field: "body".into(),
            start_byte: 20,
            end_byte: 89,
            range_sha256: "range".into(),
            claim_start_byte: 9,
            claim_end_byte: 16,
            claim_sha256: "claim".into(),
            use_kind: ExplanationSourceUse::BeforeCode,
        };
        let fragment_input = serde_json::to_string(&citation.source_range_binding()).unwrap();
        citation.claim_start_byte = 0;
        citation.claim_end_byte = 0;
        citation.claim_sha256.clear();
        assert_eq!(fragment_input, serde_json::to_string(&citation).unwrap());
        assert_eq!(
            fragment_input,
            serde_json::to_string(&citation.source_range_binding()).unwrap()
        );
    }

    #[test]
    fn citation_digests_follow_endpoint_utf8_boundaries() {
        let prefix = "a".repeat(EXPLANATION_SOURCE_RANGE_BYTE_LIMIT - 1);
        let range = format!("{prefix}한\r\n");
        let pages = citation_page_digests(&range);
        let last_offset = prefix.len();
        assert_eq!(citation_page(&range, 0), Some(prefix.as_str()));
        assert_eq!(citation_page(&range, last_offset), Some("한\r\n"));
        assert_eq!(citation_page(&range, last_offset + 1), None);
        assert_eq!(citation_page(&range, range.len()), None);
        assert!(citation_page_digests(&prefix).is_empty());
        assert_eq!(
            pages,
            [
                CitationPageDigest {
                    offset: 0,
                    bytes: last_offset,
                    sha256: explanation_text_hash(&prefix),
                },
                CitationPageDigest {
                    offset: last_offset,
                    bytes: "한\r\n".len(),
                    sha256: explanation_text_hash("한\r\n"),
                }
            ]
        );
    }
}
