# Volicord local explanation reader

The Viewer has precisely three reading destinations: **Overview / Repository
explanation / Work**. The shared project sidebar contains the brand and the three destinations. Read-only status sits outside navigation. The maintained contract is
[D-01–D-37 / AC-01–AC-35](../../docs/design/reader-experience-design.md).

```sh
volicord viewer open --view overview
volicord viewer open --view repository --language en
volicord viewer open --view work --language ko --locale ko
volicord viewer export --output /absolute/new/viewer.html --language ko --locale ko
```

Run these from a bound repository, or supply global `--runtime` and `--project`
options. `--language` selects the published reading language. `--locale` sets
the fixed Viewer interface language and the HTML document's default language.
Both options default to English and can be selected independently.
The standalone executable supports `--runtime`, `--project`, `--locale`,
`--language`, `--bind` and `--view overview|repository|work`. `--snapshot` exports
one complete bounded publication without opening a listener; it cannot be combined
with `--view`, `--bind` or `--guarded`.

The Viewer supplies a bundled Hangul fallback when the browser lacks Korean
glyphs. The live page loads it from the local Viewer. HTML exports that contain
Hangul embed the font and its license and can be read offline.

Overview preserves the canonical Project name and Purpose (or truthful absence),
plus recent Work. Work lists and exact Work URLs use Goal identity and explicit
Checkpoint association. Cards retain independent generated names/summaries and
original creation/latest-work-record times. Missing, stale, expired, deleted,
withheld and unsupported explanation states never become invented prose.

Work detail shows actual related Decisions and permitted Learning records for
that exact Work in **Related Decisions and Learning**. Both use native cards
that open from the Work outline or their exact links. Decision cards lead with
the recorded question, choice and response rationale. Learning cards keep the
recorded selection, alternatives, feedback and evidence with their Candidate.
The repository explanation and Decision cards use a collapsible **Explanation
and repository status** box.

Only explicit Work scope or applied Decision relations admit Decisions.
Project-wide and unassociated Decisions remain readable through CLI `decisions`, MCP
`canonical_inspect` and Operations; Viewer never fabricates a Work relation.

Repository explanation is independent of Work. Its authored narrative explains
system purpose, material responsibilities, their cooperation and distinct significant
operations proportionate to the actual repository, with analysis scope, coverage,
freshness and uncertainty. A generic Code catalog is outside this reader. Relevant code is
accessible through the explanation's exact claim-specific Source panel.

Citations preserve Project, subject, language, managed publication, realization, unit/range and original
bytes. Desktop panels and narrow focused reading return to the exact claim. Live
`GET /citation` reads bounded permitted copies, rechecking currentness, lifetime,
hashes and scope on every chunk. It never opens an arbitrary path, captures new
Sources, extends retention, generates prose or invokes a provider. Untrusted text
is escaped. Host/Origin and fetch-metadata protections remain enforced.

Links from a local review file or another site can open the Viewer when the
browser reports an explicit user navigation to the top-level document. This is
limited to `GET /`; cross-origin fetch, iframe entry, citation API reads and
mutation requests retain their existing restrictions.

Static output contains the three destinations, bounded Work/Decision explanations,
selected admitted Sources and truthful omissions/currentness. Native fragments and
disclosures work without JavaScript or Runtime access. Native page-kind and
current-destination cues follow the fragment's owning document, including figure,
citation, shared-code and return targets. Unknown fragments show Overview with an
unavailable-link notice. Live no-JS pages retain their request-owned context.
The export shares the live Overview and Work catalogue layout, including the featured
Work, recent rows, record dates and reading-state cues. Its rows link only to Work
included in the file. Search, filtering and sorting are available on live pages.
It includes no management
forms, authenticity token, live endpoints, document previews, bulk Code/diagnostic
catalog or Tools fragments. Atomic publication refuses relative/existing targets
and revalidates canonical, explanation and verification dependencies. Export
performs no upload and grants no sharing/provider authority.

General inspection and administration remain outside Viewer:

| Task | Existing interface |
| --- | --- |
| Canonical records / exact fields | CLI `advanced records list`; MCP `canonical_inspect` |
| Correction / supersession / forgetting | CLI `advanced records correct-context`, `correct-decision`, `supersede-decision`, `forget`; MCP `canonical_mutate` |
| Analysis / privacy / recovery | CLI `status`, `analyze`, `privacy`, `doctor`; MCP repository/health/privacy operations |
| Documents | CLI `document preview` / `document export`; MCP `document_preview` and existing realization operations |
| Scoped record query / relationships | Operations `inspect_project_records`, `inspect_record_relationships`, `inspect_project_record_field` |

`/inspection`, `/inspection.json`, memory management POSTs and `/documents/export`
are retired and return not-found without effects. `view=tools`, `view=decisions`
and `view=code` fail explicitly; they never fall back to Overview. No compatibility
aliases or alternate renderer exist.

Guarded confirmation is a separate, non-navigable request-scoped fallback. MCP
without host elicitation returns a launch command with the exact Runtime, Project
and `--guarded REQUEST_ID`. The executable prints `/guarded/REQUEST_ID`; that page
shows the exact effect, revision, fingerprint, scope and expiration. Only the
same-origin authenticated `POST /guarded/confirm` records an explicit user response;
it neither dispatches an effect nor grants general consent. CLI `advanced guarded` and host
elicitation retain their independent authority.

Reads load required explanation/context projections, without generating four
documents or loading privacy inventories, bulk graphs or global health diagnostics.
Important Work verification, historical adversity and material Source limits stay
visible in context. CLI doctor supplies bulk diagnostics.

Explicit host production remains `work explain prepare/compose/record` and
`repository explain prepare/compose/record`; reading does not author content.
Use `work source` / `repository source` to explicitly observe/read permitted
Sources. Existing current formats, privacy, correction and forgetting apply to
all generated fields. See the Projection and Privacy owners for exact admission.

Focused controls run through `scripts/validate focused`: Viewer reading,
navigation, grounded reader, citation, scoped checks, publication and executable
HTTP tests; Operations inspection/memory/documents; Host guarded and explanation
callers. Actual browser and script-free captures support technical assessment.
Record direct user observations with the inspected candidate and display context.

The compact native TOC stays sticky while expanded, with bounded internal scrolling
and script-free fragment offsets. Heading/lead citations stay in the optional
evidence index; technical claims retain adjacent exact Source actions. Independent
summary provenance remains available when its article is unavailable. Routine
repository coverage is in supporting records; concise scope and important analysis
failures remain visible. Current explanation admission and Source authority apply
to these views. Semantic and human acceptance require independent evidence.

Live citation reading checks the response's Project, subject, language,
`publication_id`, realization, unit and citation against the selected request.
Equal wording recorded again has a different publication ID. Reload the current
explanation after replacement. Invalid optional syntax decoration falls back to
plain text and preserves the authorized original bytes.

Human CLI Repository/Work reading includes the admitted diagram's complete text
meaning, distinct element IDs, conditions, order and Source coordinates. `--json`
preserves exact bytes and provenance; terminal control characters are visibly
escaped in human output. Offline repeated citations share a complete code window
through a native link with an exact return to the selected Source claim.

Normally admitted explanations remain readable on their original basis after
ordinary Source TTL expiry, repository changes or unavailable comparison. Shared
`applicability` separates publication readability, scoped repository comparison
and exact unit/citation body availability. Changed comparison establishes no
semantic impact result. Expired bodies are absent from delivered HTML/JSON and
new exports; other permitted ranges remain exact historical bytes. Explicit
deletion/forgetting/access withdrawal and damaged publication integrity still
block all dependent meaning. New authoring keeps current-evidence admission.
Export rechecks captured Source availability, so an older rendered page cannot
publish code after its body expires. Static files cannot revoke distributed bytes.

Live Work catalogue GET selectors are `view=work`, optional `project=ID`, `q=TERM`,
`state=open|in_progress|paused|completed|abandoned|superseded`,
`sort=recent|oldest|name`, and zero-based `page=N`. Fixed `locale=en|ko` and
requested content `language` remain separate. Search is literal over independently
permitted names/summaries in that content language. Pages contain eight entries;
state/sidebar counts cover the Project, while result count/range cover the query.
Native paging links carry `basis` for explicit refresh detection; changed data
returns the first page with a notice. Article metadata is checked on opening,
and catalogue reads prepare no articles or Source bodies.

Catalogue links carry typed list-origin selectors into exact Work detail. Native
return links preserve the query; the local script restores row focus and visible
position across return/reload/history using UI coordinates only. A direct Work URL
has a Project-list return. Missing/deleted detail keeps that return, while changed
query data explicitly restarts paging. Work detail and fresh static exports show
actual recorded Checkpoint history independently of article availability. Reported
checks, Work state, review and acceptance remain separate.

Reader enhancement uses local scoped modules over the same server-rendered HTML.
One lifetime controls listeners/observers/requests, and one coordinator owns modal
focus and inert state. Navigation, code reading, figures, contents and the project
drawer have explicit owners. Native links remain usable when JavaScript or required
enhancement primitives are unavailable. Back-forward restoration revalidates
selected evidence. All CSS/JavaScript and runtime diagram rendering are embedded
in installed executables; later publications/export need no frontend build or
remote asset. See the Reader owner for the bounded framework decision and limits.


Complete generated prose units can author fenced code examples or pipe tables
(header/separator and consistent columns). The reader escapes all content and
never executes embedded HTML or arbitrary links. Malformed or mixed notation is
shown as complete literal text. Original Source panels, quotations, exact claim
coordinates and publication lifecycle remain separate and unchanged.

Evidence selections keep examples/tables in the same form. Exact row claim spans
can expose row-specific evidence actions and identify selected rows within the
table context. The raw claim remains separate for exact byte validation.
An exact cell subclaim may name the evidence purpose; a row-wide claim uses the
file/line range instead of an inferred role. Diagram captions have one primary
location for all substantive roles, including observations and ordered steps.
Generated prose may explicitly use `[displayed title](work:32-hex-id)` to navigate
within the same Project/language; the ordinary destination read validates the Work.
Native exports only link to included pages and label absent destinations. Bare IDs,
other URL schemes, code examples and Source/canonical quotations never activate
links. Labels remain authored publication text, not inferred canonical relations.

Live and native Overview use an available same-language repository synopsis as an introduction,
separate from the user's recorded Project Purpose. Work situation text connects
typed completion/history and the latest state; failed report counts never become
test or defect counts. A short textual note identifies claims whose code evidence
is omitted/unavailable before opening it. Repository match does not imply public
release availability. These are scoped reading controls, not quality approval.
