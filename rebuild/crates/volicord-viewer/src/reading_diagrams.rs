//! Admitted article figures and their exact links to Source views.
use super::evidence::{evidence_question, reader_citations};
use super::{
    content_language_tag, escape, publication_scope, reader_claim_anchor, source_point_anchor,
    text, ReaderAnswers, ViewerRequest,
};

fn diagram_source_anchor(claim: &str, citation: usize) -> String {
    format!("{claim}-source-c{}", citation + 1)
}

/// Diagram selections keep their own return identity while sharing exact unit/citation payloads.
fn diagram_namespace(
    answers: &ReaderAnswers<'_>,
    d: &volicord_projections::GroundedDiagram,
) -> String {
    format!("reader-{}-diagram-{}", answers.namespace, d.id)
}

// A detail is an existing directed relationship, never a renderer-inferred
// subsystem, execution trace or reduced overview. Keep its original origin and
// claim; only repeat the admitted endpoints beside the selected wording.
fn diagram_connection_detail(
    html: &mut String,
    r: &ViewerRequest,
    d: &volicord_projections::GroundedDiagram,
    ns: &str,
    id: &str,
    texts: &[&str],
) {
    use volicord_projections::DiagramMeaning;
    let mut group = None;
    let (from, to, label, condition, kind) = match &d.meaning {
        DiagramMeaning::Sequence { groups, .. } => {
            let Some((g, m, gi, mi)) = groups.iter().enumerate().find_map(|(gi, g)| {
                g.messages
                    .iter()
                    .enumerate()
                    .find(|(_, m)| m.id == id)
                    .map(|(mi, m)| (g, m, gi, mi))
            }) else {
                return;
            };
            group = Some((g.order, gi + 1, mi + 1));
            (
                &m.from,
                &m.to,
                &m.label,
                g.condition.as_ref(),
                m.kind.localized_text(r.locale.fixed()),
            )
        }
        DiagramMeaning::Concept { relations, .. }
        | DiagramMeaning::Component { relations, .. }
        | DiagramMeaning::Flowchart { relations, .. }
        | DiagramMeaning::State { relations, .. } => {
            let Some(edge) = relations.iter().find(|edge| edge.id == id) else {
                return;
            };
            (
                &edge.from,
                &edge.to,
                &edge.label,
                edge.condition.as_ref(),
                edge.kind.localized_text(r.locale.fixed()),
            )
        }
    };
    let wording = |label| volicord_projections::diagram_label(label, texts).unwrap_or("");
    html.push_str(&format!(
        "<div class=\"diagram-connection\" data-connection=\"{}\"><p class=\"source-note\">{}</p>",
        escape(id),
        text(
            r.locale,
            "Selected connection from the full figure",
            "전체 도식에서 선택한 연결"
        )
    ));
    if let Some((order, gi, mi)) = group {
        let order = match order {
            volicord_projections::DiagramOrder::Sequential => text(r.locale, "sequential", "순차"),
            volicord_projections::DiagramOrder::Parallel => text(
                r.locale,
                "parallel · no relative order",
                "병렬 · 상대 순서 없음",
            ),
        };
        html.push_str(&format!(
            "<p class=\"connection-order\">{gi}.{mi} · {order}</p>"
        ));
    }
    if let DiagramMeaning::State { owner, .. } = &d.meaning {
        html.push_str(&format!(
            "<p>{} {}</p>",
            text(r.locale, "State owner:", "상태 소유자:"),
            escape(wording(owner))
        ));
    }
    let endpoint = |html: &mut String, node_id: &str| {
        if let Some(node) = d.nodes().iter().find(|n| n.id == node_id) {
            let identifier = node.identifier.as_ref().map(&wording).unwrap_or(node_id);
            html.push_str(&format!("<a class=\"connection-endpoint diagram-text-link\" data-element=\"{ns}-{}\" href=\"#{ns}-{}-claim\"><span>{}</span><small>{} · {}</small></a>",escape(node_id),escape(node_id),escape(wording(&node.label)),escape(identifier),node.kind.localized_text(r.locale.fixed())));
        }
    };
    endpoint(html, from);
    html.push_str(&format!("<div class=\"connection-arrow\" aria-hidden=\"true\">↓</div><p class=\"connection-wording\">{}<small>{}</small></p>",escape(wording(label)),kind));
    if let Some(condition) = condition {
        html.push_str(&format!(
            "<p class=\"connection-condition\">{} {}</p>",
            text(r.locale, "if", "조건:"),
            escape(wording(condition))
        ));
    }
    html.push_str("<div class=\"connection-arrow\" aria-hidden=\"true\">↓</div>");
    endpoint(html, to);
    html.push_str("</div>");
}

pub(super) fn render_diagrams(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    index: usize,
    snapshot: bool,
    related: bool,
) {
    let claim_heading = if related { "h5" } else { "h3" };
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    for (ordinal, d) in answers
        .diagrams
        .iter()
        .filter(|d| d.caption_unit == index)
        .enumerate()
    {
        let ns = diagram_namespace(answers, d);
        let title = volicord_projections::diagram_label(&d.title, &texts).unwrap_or("");
        let realization = answers
            .provenance
            .as_ref()
            .map(|p| p.realization_fingerprint.as_str())
            .unwrap_or("");
        html.push_str(&format!("<figure class=\"admitted-diagram\" id=\"{ns}\" tabindex=\"-1\" data-realization=\"{}\" data-semantic-fingerprint=\"{}\" lang=\"{}\"{}><input class=\"native-figure-toggle\" type=\"checkbox\" id=\"{ns}-native-expand\" aria-label=\"{}\"><header class=\"reading-panel-header figure-panel-header\"><strong>{}</strong>{}<label class=\"panel-close native-panel-close\" for=\"{ns}-native-expand\">×</label></header><figcaption>{}</figcaption>",escape(realization),escape(&d.semantic_fingerprint),escape(&content_language_tag(&answers.language)),publication_scope(answers),text(r.locale,"Expand figure","도식 크게 보기"),text(r.locale,"Expanded figure","도식 크게 보기"),if snapshot {String::new()} else {format!("<button class=\"panel-close\" type=\"button\" data-figure-close aria-label=\"{}\">×</button>",text(r.locale,"Close figure","도식 닫기"))},escape(title)));
        let mut visual = String::new();
        visual.push_str(&format!(
            "<div class=\"diagram-full-view\" id=\"{ns}-visual\">"
        ));
        let mut has_graph = false;
        let controls = format!(concat!(
            "<div class=\"diagram-controls\" hidden><details class=\"diagram-movement\"><summary>{}</summary><div>",
            "<button type=\"button\" data-diagram-action=\"left\" aria-label=\"{}\">←</button>",
            "<button type=\"button\" data-diagram-action=\"right\" aria-label=\"{}\">→</button>",
            "<button type=\"button\" data-diagram-action=\"up\" aria-label=\"{}\">↑</button>",
            "<button type=\"button\" data-diagram-action=\"down\" aria-label=\"{}\">↓</button>",
            "<button type=\"button\" data-diagram-action=\"focus\">{}</button></div></details>",
            "<button type=\"button\" data-diagram-action=\"out\" aria-label=\"{}\">−</button>",
            "<button type=\"button\" data-diagram-action=\"in\" aria-label=\"{}\">+</button>",
            "<button type=\"button\" data-diagram-action=\"fit\" aria-label=\"{}\">{}</button>",
            "<button type=\"button\" data-diagram-action=\"reset\">75%</button>",
            "<button type=\"button\" data-diagram-action=\"expand\" aria-controls=\"{}-viewport\" aria-expanded=\"false\">{}</button>",
            "<label class=\"diagram-scale-control\"><input type=\"number\" data-diagram-scale min=\"3\" max=\"200\" step=\"1\" value=\"100\" aria-label=\"{}\"><span aria-hidden=\"true\">%</span></label>",
            "<output class=\"diagram-scale sr-only\" aria-live=\"polite\">100%</output></div>"),
            text(r.locale,"Move","이동"),text(r.locale,"Move left","왼쪽 이동"),text(r.locale,"Move right","오른쪽 이동"),text(r.locale,"Move up","위로 이동"),text(r.locale,"Move down","아래로 이동"),text(r.locale,"Selected relationship","선택 관계"),text(r.locale,"Zoom out","축소"),text(r.locale,"Zoom in","확대"),text(r.locale,"Fit width","가로 맞춤"),text(r.locale,"Width","가로"),ns,"↗",text(r.locale,"Diagram scale in percent","도식 배율 · 퍼센트"));
        if !snapshot {
            visual.push_str(&controls);
        }
        match crate::diagram::svg(
            d,
            &texts,
            &ns,
            &|id, _| format!("{ns}-{id}-claim"),
            r.locale.fixed(),
        ) {
            Ok(crate::diagram::DiagramSvg {
                markup: svg,
                layout,
            }) => {
                has_graph = true;
                if let Some(node) = d.nodes().first() {
                    let label =
                        volicord_projections::diagram_label(&node.label, &texts).unwrap_or("");
                    html.push_str(&format!(
                            "<p class=\"diagram-start\"><a data-diagram-start data-diagram-target=\"{ns}-{}\" href=\"#{ns}-{}\">{} {}</a></p>",
                            escape(&node.id),
                            escape(&node.id),
                            text(r.locale, "Locate in diagram:", "도식에서 찾기:"),
                            escape(label)
                        ));
                }
                if layout == crate::diagram::DiagramLayout::Spatial {
                    visual.push_str(&format!(
                        "<fieldset class=\"native-diagram-controls\"><legend>{}</legend>",
                        text(r.locale, "Figure view", "도식 보기")
                    ));
                    for (value, label) in [
                        ("auto", text(r.locale, "Fit width", "가로 맞춤")),
                        ("read", text(r.locale, "Read at 75%", "읽기 75%")),
                        ("full", "100%"),
                    ] {
                        visual.push_str(&format!("<label><input type=\"radio\" name=\"{ns}-native-scale\" data-native-scale=\"{value}\"{}>{label}</label>",if value=="auto" {" checked"} else {""}));
                    }
                    visual.push_str(&format!("<label for=\"{ns}-native-expand\">↗<span class=\"visually-hidden\">{}</span></label></fieldset>",text(r.locale,"Expand figure","도식 크게 보기")));
                }
                visual.push_str(&format!("<div id=\"{ns}-viewport\" class=\"diagram-viewport\" tabindex=\"0\" role=\"region\" aria-label=\"{}\">{svg}</div>",text(r.locale,"Diagram · use arrow keys to scroll; browser zoom is unchanged","도식 · 방향키로 스크롤; 브라우저 확대 기능은 그대로 사용")));
            }
            Err(_) => {
                visual.push_str(&format!(
                    "<p role=\"status\" data-render-failure>{}</p>",
                    text(
                        r.locale,
                        "Diagram rendering failed. Read the admitted text alternative below.",
                        "도식 렌더링에 실패했습니다. 아래 검증된 텍스트 표현을 읽으세요."
                    )
                ));
                if let Ok(value) =
                    volicord_projections::diagram_text_localized(d, &texts, r.locale.fixed())
                {
                    visual.push_str(&format!(
                        "<pre class=\"diagram-text\">{}</pre>",
                        escape(&value)
                    ));
                }
                for (id, _) in crate::diagram::elements(d) {
                    visual.push_str(&format!(
                        "<p><a href=\"#{ns}-{id}-claim\">{}</a></p>",
                        escape(&crate::diagram::element_caption(
                            d,
                            &id,
                            &texts,
                            r.locale.fixed()
                        ))
                    ));
                }
                for (id, _) in crate::diagram::elements(d) {
                    visual.push_str(&format!("<span id=\"{ns}-{id}\" tabindex=\"-1\"></span>"));
                }
            }
        }
        visual.push_str("</div>");
        let mut caption = String::new();
        let caption_open = if ordinal == 0 {
            format!("<div class=\"unit diagram-caption\" id=\"{}\" tabindex=\"-1\"><p class=\"unit-text\" data-question=\"{}\" lang=\"{}\" data-content-language=\"{}\">",reader_claim_anchor(answers,index),escape(&answers.prose[index].question),escape(&content_language_tag(&answers.language)),escape(&answers.language))
        } else {
            "<div class=\"diagram-caption\"><p>".into()
        };
        if ordinal == 0 {
            caption.push_str(&format!(
                "{caption_open}{}</p>",
                escape(texts.get(d.caption_unit).copied().unwrap_or(""))
            ));
            reader_citations(&mut caption, r, answers, d.caption_unit);
            caption.push_str("</div>");
        } else {
            caption.push_str(&format!(
                "<p class=\"shared-diagram-basis\"><a href=\"#{}\">{}</a></p>",
                reader_claim_anchor(answers, index),
                text(
                    r.locale,
                    "Shared basis and limits for these figures",
                    "이 도식들이 공유하는 근거와 한계"
                )
            ));
        }
        html.push_str(&caption);
        if let Ok(reading) =
            volicord_projections::diagram_reading_text_localized(d, &texts, r.locale.fixed())
        {
            html.push_str(&format!(
                "<div class=\"diagram-narrow-reading\"><pre>{}</pre></div>",
                escape(&reading)
            ));
        }
        if has_graph {
            html.push_str(&format!(
                "<label class=\"diagram-visibility\"><input type=\"checkbox\" data-diagram-visibility aria-controls=\"{ns}-visual\"><span>{}</span></label>",
                text(r.locale,"Show graphical diagram","그래픽 도식 보기")
            ));
        }
        html.push_str(&visual);
        html.push_str("<div class=\"diagram-claims\">");
        let connections = match &d.meaning {
            volicord_projections::DiagramMeaning::Sequence { groups, .. } => groups
                .iter()
                .flat_map(|g| g.messages.iter().map(|m| m.id.as_str()))
                .collect::<Vec<_>>(),
            volicord_projections::DiagramMeaning::Concept { relations, .. }
            | volicord_projections::DiagramMeaning::Component { relations, .. }
            | volicord_projections::DiagramMeaning::Flowchart { relations, .. }
            | volicord_projections::DiagramMeaning::State { relations, .. } => {
                relations.iter().map(|e| e.id.as_str()).collect()
            }
        };
        for (id, label) in crate::diagram::elements(d) {
            let origin = format!("{ns}-{id}");
            let claim = format!("{origin}-claim");
            let selected = volicord_projections::diagram_label(label, &texts).unwrap_or("");
            let unit = &answers.prose[label.unit];
            let position = connections.iter().position(|edge| *edge == id);
            html.push_str(&format!("<section class=\"diagram-claim\" id=\"{claim}\" tabindex=\"-1\" data-element=\"{origin}\" data-unit=\"{}\"><header class=\"diagram-claim-header\"><{claim_heading}>{}</{claim_heading}><a class=\"diagram-return\" href=\"#{origin}\">{}</a></header><p class=\"diagram-selected-label\">{}</p>",label.unit,escape(&crate::diagram::element_caption(d,&id,&texts,r.locale.fixed())),text(r.locale,"Return to figure","도식으로 돌아가기"),escape(selected)));
            if let Some(position) = position {
                html.push_str(&format!("<nav class=\"connection-navigation\" aria-label=\"{}\"><span>{} {} / {}</span>",text(r.locale,"Figure connections","도식의 연결"),text(r.locale,"Connection","연결"),position+1,connections.len()));
                for (other, title) in [
                    (
                        position.checked_sub(1),
                        text(r.locale, "Previous connection", "이전 연결"),
                    ),
                    (
                        (position + 1 < connections.len()).then_some(position + 1),
                        text(r.locale, "Next connection", "다음 연결"),
                    ),
                ] {
                    if let Some(other) = other {
                        let next = escape(connections[other]);
                        let direction = if other < position { "previous" } else { "next" };
                        html.push_str(&format!("<a class=\"button secondary diagram-text-link\" data-description-step=\"{direction}\" data-element=\"{ns}-{next}\" href=\"#{ns}-{next}-claim\">{title}</a>"));
                    }
                }
                html.push_str("</nav>");
            }
            diagram_connection_detail(html, r, d, &ns, &id, &texts);
            let original = text(
                r.locale,
                "Original claim and material qualification",
                "원래 주장과 중요한 조건",
            );
            if unit.text.trim() == texts.get(d.caption_unit).copied().unwrap_or("").trim() {
                // The full claim and its citation stay reachable. In the element
                // view give the selected span priority over a shared caption.
                let bound = unit
                    .text
                    .get(label.start_byte..label.end_byte)
                    .unwrap_or("")
                    .trim();
                if !bound.is_empty() && bound != unit.text.trim() && bound != selected.trim() {
                    html.push_str(&format!(
                        "<p class=\"diagram-claim-context\">{}</p>",
                        escape(bound)
                    ));
                }
                html.push_str(&format!("<details class=\"diagram-claim-context raw-disclosure\"><summary>{}</summary><p>{}</p></details>",escape(original),escape(&unit.text)));
            } else {
                html.push_str(&format!("<div class=\"diagram-claim-context\"><p class=\"source-note\">{}</p><p>{}</p></div>",escape(original),escape(&unit.text)));
            }
            html.push_str("<div class=\"evidence-actions\">");
            let covering = unit
                .citations
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.claim_start_byte <= label.start_byte && c.claim_end_byte >= label.end_byte
                })
                .collect::<Vec<_>>();
            let targets = covering
                .iter()
                .map(|(n, _)| format!("#{}", diagram_source_anchor(&claim, *n)))
                .collect::<Vec<_>>();
            if let Some(first) = targets.first() {
                html.push_str(&format!("<a class=\"evidence-link paragraph-evidence-action\" data-origin=\"{claim}\" data-citation-targets=\"{}\" href=\"{}\" aria-label=\"{} · {}\">{}</a>",escape(&serde_json::to_string(&targets).unwrap_or_default()),escape(first),text(r.locale,"Choose an exact range for the selected element","선택한 요소의 정확한 근거 범위 선택"),targets.len(),text(r.locale,"Evidence","근거 보기")));
            }
            html.push_str("</div></section>");
        }
        html.push_str("</div>");
        html.push_str("</figure>");
    }
}

pub(super) fn diagram_source_returns(
    html: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
    unit: usize,
    citation: usize,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    let c = &answers.prose[unit].citations[citation];
    let mut links = String::new();
    for d in &answers.diagrams {
        let ns = diagram_namespace(answers, d);
        for (id, _) in crate::diagram::elements(d).into_iter().filter(|(_, l)| {
            l.unit == unit && c.claim_start_byte <= l.start_byte && c.claim_end_byte >= l.end_byte
        }) {
            links.push_str(&format!(
                "<li><a class=\"button secondary\" href=\"#{ns}-{id}-claim\">{}</a></li>",
                escape(&crate::diagram::element_caption(
                    d,
                    &id,
                    &texts,
                    r.locale.fixed()
                ))
            ));
        }
    }
    if !links.is_empty() {
        html.push_str(&format!("<details class=\"diagram-return-index\"><summary>{}</summary><ul>{links}</ul></details>",text(r.locale,"Diagram return positions · browser Back also returns to the selected claim","도식 복귀 위치 · 브라우저 뒤로 가기로 선택한 설명에 돌아갈 수도 있습니다")));
    }
}

/// A fragment binds one citation to an origin; its presentation is shared by
/// every range of that origin. Neither the context nor its bytes grant access.
pub(super) fn diagram_source_origins(
    html: &mut String,
    answers: &ReaderAnswers<'_>,
    unit: usize,
    citation: usize,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    let c = &answers.prose[unit].citations[citation];
    let point = source_point_anchor(answers, unit, citation);
    for d in &answers.diagrams {
        let ns = diagram_namespace(answers, d);
        for (id, label) in crate::diagram::elements(d).into_iter().filter(|(_, l)| {
            l.unit == unit && c.claim_start_byte <= l.start_byte && c.claim_end_byte >= l.end_byte
        }) {
            let claim = format!("{ns}-{id}-claim");
            let alias = diagram_source_anchor(&claim, citation);
            let body_context =
                Some(volicord_projections::diagram_label(label, &texts).unwrap_or(""))
                    != answers.prose[unit]
                        .text
                        .get(c.claim_start_byte..c.claim_end_byte);
            // Retain both native fragment interfaces, without duplicating
            // headers, wording, range menus or styles for the second alias.
            for suffix in ["", "-shared-code"] {
                html.push_str(&format!("<span class=\"source-origin-target\" id=\"{alias}{suffix}\" data-selected-point=\"{point}\" data-origin=\"{claim}\" data-citation-index=\"{citation}\" data-body-context=\"{body_context}\" tabindex=\"-1\"></span>"));
            }
        }
    }
}

pub(super) fn diagram_source_contexts(
    html: &mut String,
    styles: &mut String,
    r: &ViewerRequest,
    answers: &ReaderAnswers<'_>,
) {
    let texts = answers
        .prose
        .iter()
        .map(|p| p.text.as_str())
        .collect::<Vec<_>>();
    let language = content_language_tag(
        answers
            .provenance
            .as_ref()
            .map_or("", |p| p.language.as_str()),
    );
    for n in 0..answers
        .prose
        .iter()
        .map(|p| p.citations.len())
        .max()
        .unwrap_or(0)
    {
        styles.push_str(&format!(".appendix:has(.source-origin-target[data-citation-index=\"{n}\"]:target) .native-range-links [data-citation-index=\"{n}\"]{{background:var(--wash);color:var(--strong)}}"));
    }
    for d in &answers.diagrams {
        let ns = diagram_namespace(answers, d);
        for (id, label) in crate::diagram::elements(d) {
            let covering = answers.prose[label.unit]
                .citations
                .iter()
                .enumerate()
                .filter(|(_, c)| {
                    c.claim_start_byte <= label.start_byte && c.claim_end_byte >= label.end_byte
                })
                .collect::<Vec<_>>();
            if covering.is_empty() {
                continue;
            }
            let element = format!("{ns}-{id}");
            let claim = format!("{element}-claim");
            let context = format!("{claim}-evidence-context");
            let wording = volicord_projections::diagram_label(label, &texts).unwrap_or("");
            let caption = crate::diagram::element_caption(d, &id, &texts, r.locale.fixed());
            html.push_str(&format!("<section class=\"source-origin-context\" id=\"{context}\"{}><div class=\"point-bar reading-panel-header\"><strong>{}</strong><a class=\"return panel-close\" href=\"#{element}\" aria-label=\"{}\">×</a></div><p class=\"point-title\">{}</p><h2 class=\"evidence-claim\" lang=\"{language}\">{}</h2><p class=\"evidence-selection-context\">{}</p>",publication_scope(answers),text(r.locale,"Evidence","근거"),text(r.locale,"Return to explanation","설명으로 돌아가기"),evidence_question(r,answers),escape(wording),escape(&caption)));
            if covering.len() > 1 {
                html.push_str(&format!("<details class=\"native-range-selector\"><summary>{} · {}</summary><nav class=\"native-range-links\">",text(r.locale,"Choose evidence range","근거 범위 선택"),covering.len()));
                for (n, other) in &covering {
                    let alias = diagram_source_anchor(&claim, *n);
                    html.push_str(&format!(
                        "<a href=\"#{alias}\" data-citation-index=\"{n}\">{}:{}–{}</a>",
                        escape(&other.locator),
                        other.start_line,
                        other.end_line
                    ));
                }
                html.push_str("</nav></details>");
            }
            html.push_str("</section>");
            // Match the immutable origin, independently of which citation
            // fragment (or retained shared-code alias) selected it.
            styles.push_str(&format!("body:not([data-reader-enhanced=true]) .appendix:has([data-origin=\"{claim}\"]:target)>[id=\"{context}\"]{{display:block}}body:not([data-reader-enhanced=true]):has([data-origin=\"{claim}\"]:target,[id=\"{element}\"]:target) [id=\"{claim}\"]{{display:block}}"));
        }
    }
}
