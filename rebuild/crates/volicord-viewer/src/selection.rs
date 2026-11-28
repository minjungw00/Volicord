use crate::{ViewerError, ViewerRequest};
use std::collections::BTreeMap;
use volicord_context::ContextItemId;
use volicord_projections::{
    WorkCatalogueOrder, WorkCatalogueQuery, WorkSelector, WORK_CATALOGUE_SEARCH_MAX_BYTES,
};

pub(crate) struct RejectedCatalogueSearch {
    pub(crate) submitted: ViewerRequest,
    pub(crate) display: WorkCatalogueQuery,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub enum ViewerView {
    Overview,
    WorkQuery {
        query: WorkCatalogueQuery,
    },
    RepositoryExplanation,
    WorkContext {
        work: ContextItemId,
        query: WorkCatalogueQuery,
    },
    Work {
        work: Option<ContextItemId>,
    },
    WorkPage {
        page: usize,
    },
    WorkFilter {
        state: volicord_projections::UnderstandingWorkState,
        page: usize,
    },
}

/// Normalized reader input. The public view variants also describe compact URL
/// forms, but all catalogue consumers read the same typed query.
pub(crate) enum ReadSelection {
    Overview,
    Repository,
    Work(ContextItemId),
    Catalogue(WorkCatalogueQuery),
}

impl ReadSelection {
    pub(crate) fn work_selector(&self) -> WorkSelector {
        match self {
            Self::Work(id) => WorkSelector::ExactWork(*id),
            Self::Repository => WorkSelector::Repository,
            Self::Overview | Self::Catalogue(_) => WorkSelector::LatestWork,
        }
    }
}

impl ViewerView {
    pub fn named(name: &str) -> Result<Self, ViewerError> {
        match name {
            "overview" => Ok(Self::Overview),
            "repository" => Ok(Self::RepositoryExplanation),
            "work" => Ok(Self::Work { work: None }),
            "tools" | "decisions" | "code" => {
                let mut error = ViewerError::new("retired Viewer view");
                error.not_found = true;
                Err(error)
            }
            _ => Err(ViewerError::new("unknown Viewer view")),
        }
    }
    pub fn parse(values: &BTreeMap<String, String>, default: &Self) -> Result<Self, ViewerError> {
        Self::parse_page(values, default, false)
    }

    pub(crate) fn parse_page(
        values: &BTreeMap<String, String>,
        default: &Self,
        allow_rejected_search: bool,
    ) -> Result<Self, ViewerError> {
        let value = |key: &str| values.get(key).map(String::as_str);
        let name = value("view").unwrap_or(default.key());
        let mut view = Self::named(name)?;
        for key in ["scope", "entity", "decision", "tool"] {
            if value(key).is_some() {
                return Err(ViewerError::new("retired Viewer selector"));
            }
        }
        let has_query = ["q", "state", "sort", "page", "basis"]
            .iter()
            .any(|key| value(key).is_some());
        if name != "work" && (value("work").is_some() || has_query || value("from").is_some()) {
            return Err(ViewerError::new("selector does not belong to this view"));
        }
        let work = value("work")
            .map(|id| match WorkSelector::exact(id) {
                Ok(WorkSelector::ExactWork(id)) => Ok(id),
                _ => Err(ViewerError::new("invalid Work identity")),
            })
            .transpose()?;
        let from_list = match value("from") {
            None => false,
            Some("list") if work.is_some() => true,
            _ => return Err(ViewerError::new("invalid Work origin")),
        };
        if work.is_some() && has_query && !from_list {
            return Err(ViewerError::new("detail query requires a list origin"));
        }
        if name == "work" {
            let page = match value("page") {
                None => 0,
                Some(page) if !page.is_empty() && page.bytes().all(|b| b.is_ascii_digit()) => page
                    .parse::<usize>()
                    .ok()
                    .filter(|p| *p < 1_000_000)
                    .ok_or_else(|| ViewerError::new("invalid list page"))?,
                _ => return Err(ViewerError::new("invalid list page")),
            };
            let state = value("state")
                .map(|value| {
                    crate::work_state::from_key(value)
                        .ok_or_else(|| ViewerError::new("unknown Work state"))
                })
                .transpose()?;
            let order = match value("sort").unwrap_or("recent") {
                "recent" => WorkCatalogueOrder::Recent,
                "oldest" => WorkCatalogueOrder::Oldest,
                "name" => WorkCatalogueOrder::Name,
                _ => return Err(ViewerError::new("unknown Work ordering")),
            };
            let query = WorkCatalogueQuery {
                term: value("q").unwrap_or_default().into(),
                state,
                order,
                page,
                expected_basis: value("basis").map(str::to_owned),
            };
            if allow_rejected_search
                && work.is_none()
                && query.term.len() > WORK_CATALOGUE_SEARCH_MAX_BYTES
                && !query.term.chars().any(char::is_control)
            {
                // Keep the submitted term for the editable HTTP error. All
                // other selectors must still pass normal query validation.
                WorkCatalogueQuery {
                    term: String::new(),
                    state,
                    order,
                    page,
                    expected_basis: query.expected_basis.clone(),
                }
                .validate()
                .map_err(ViewerError::new)?;
            } else {
                query.validate().map_err(ViewerError::new)?;
            }
            view = match work {
                Some(work) if from_list => Self::WorkContext { work, query },
                Some(work) => Self::Work { work: Some(work) },
                None => Self::WorkQuery { query },
            };
        } else if value("view").is_none() {
            view = default.clone();
        }
        Ok(view)
    }
    pub fn key(&self) -> &'static str {
        match self {
            Self::Overview => "overview",
            Self::RepositoryExplanation => "repository",
            Self::WorkContext { .. }
            | Self::WorkQuery { .. }
            | Self::Work { .. }
            | Self::WorkPage { .. }
            | Self::WorkFilter { .. } => "work",
        }
    }
    pub(crate) fn exact_work(&self) -> Option<ContextItemId> {
        match self {
            Self::Work { work: Some(id) } | Self::WorkContext { work: id, .. } => Some(*id),
            _ => None,
        }
    }
    pub(crate) fn list_return(&self) -> Self {
        match self {
            Self::WorkContext { query, .. } => Self::WorkQuery {
                query: query.clone(),
            },
            _ => Self::Work { work: None },
        }
    }
    pub(crate) fn read_selection(&self) -> ReadSelection {
        match self {
            Self::Overview => ReadSelection::Overview,
            Self::RepositoryExplanation => ReadSelection::Repository,
            Self::Work { work: Some(id) } | Self::WorkContext { work: id, .. } => {
                ReadSelection::Work(*id)
            }
            Self::Work { work: None } => ReadSelection::Catalogue(WorkCatalogueQuery::default()),
            Self::WorkPage { page } => ReadSelection::Catalogue(WorkCatalogueQuery {
                page: *page,
                ..WorkCatalogueQuery::default()
            }),
            Self::WorkFilter { state, page } => ReadSelection::Catalogue(WorkCatalogueQuery {
                state: Some(*state),
                page: *page,
                ..WorkCatalogueQuery::default()
            }),
            Self::WorkQuery { query } => ReadSelection::Catalogue(query.clone()),
        }
    }
    pub(crate) fn catalogue_state(&self) -> Option<volicord_projections::UnderstandingWorkState> {
        match self.read_selection() {
            ReadSelection::Catalogue(query) => query.state,
            _ => None,
        }
    }
    pub(crate) fn fields(&self) -> Vec<(&'static str, String)> {
        if let Self::WorkContext { work, query } = self {
            let mut fields = Self::WorkQuery {
                query: query.clone(),
            }
            .fields();
            fields.push(("work", work.to_string()));
            fields.push(("from", "list".into()));
            return fields;
        }
        let mut fields = vec![("view", self.key().into())];
        match self {
            Self::WorkQuery { query } => {
                fields.push(("q", query.term.clone()));
                fields.push(("page", query.page.to_string()));
                fields.push((
                    "sort",
                    match query.order {
                        WorkCatalogueOrder::Recent => "recent",
                        WorkCatalogueOrder::Oldest => "oldest",
                        WorkCatalogueOrder::Name => "name",
                    }
                    .into(),
                ));
                if let Some(state) = query.state {
                    fields.push(("state", crate::work_state::key(state).into()));
                }
                if let Some(basis) = &query.expected_basis {
                    fields.push(("basis", basis.clone()));
                }
            }
            Self::WorkPage { page } => fields.push(("page", page.to_string())),
            Self::WorkFilter { state, page } => {
                fields.push(("page", page.to_string()));
                fields.push(("state", crate::work_state::key(*state).into()));
            }
            Self::Work { work: Some(id) } => fields.push(("work", id.to_string())),
            _ => {}
        }
        fields
    }
}
