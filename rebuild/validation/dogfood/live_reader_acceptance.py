"""Bound ordinary reader acceptance to the actual local live delivery."""
from hashlib import sha256
from html.parser import HTMLParser
from http.client import HTTPConnection, HTTPException
from urllib.parse import parse_qs, urlencode

from evidence_paths import MAX_FILE_BYTES, decode_json_object
import resource_observer
from viewer_observation import hex_value, local_url, require, validate_context

SURFACE = "live_reader_delivery"


class Render(HTMLParser):
    def __init__(self, data):
        super().__init__()
        self.contexts = []
        self.bodies = []
        self.revisions = []
        self.in_revision = False
        self.feed(data.decode("utf-8"))
        self.close()

    def handle_starttag(self, tag, attributes):
        attrs = dict(attributes)
        if tag == "meta" and attrs.get("name") == "volicord-observation":
            require(isinstance(attrs.get("content"), str), "missing live Viewer context")
            self.contexts.append(decode_json_object(attrs["content"].encode(), "live Viewer context"))
        if tag == "body":
            self.bodies.append(attrs)
        if tag == "span" and "data-project-revision" in attrs:
            self.in_revision = True
            self.revisions.append("")

    def handle_endtag(self, tag):
        if tag == "span":
            self.in_revision = False

    def handle_data(self, data):
        if self.in_revision:
            self.revisions[-1] += data


def scope(index, bundle):
    sample = index["live_viewer_sample"]
    project = bundle.project_id
    works = [row for row in index["samples"] if row["journey_id"] == sample]
    require(works and all(row["project_id"] == project for row in works),
        "live delivery lacks the retained campaign Project and Works")
    revision = bundle.one("projects", id=project)["revision"]
    return {"project_id": project, "project_revision": revision,
        "work_ids": sorted({row["work_item_id"] for row in works})}


def routes(url, scope, locale):
    parsed = local_url(url)
    query = parse_qs(parsed.query, keep_blank_values=True)
    common = {"project": scope["project_id"], "locale": locale, "language": locale}
    overview = {"view": "overview", **common}
    require(parsed.path == "/" and not parsed.fragment
        and query == {k: [v] for k, v in overview.items()},
        "live reader URL must identify the campaign Project and locale in Overview")
    views = [overview, {"view": "repository", **common}, {"view": "work", **common}]
    views.extend({"view": "work", "work": work, **common} for work in scope["work_ids"])
    return [parsed._replace(query=urlencode(fields)).geturl() for fields in views]


def get(url):
    parsed = local_url(url)
    conn = HTTPConnection(parsed.hostname, parsed.port, timeout=20)
    try:
        conn.request("GET", "/?" + parsed.query)
        response = conn.getresponse()
        require(response.status == 200
            and response.headers.get_content_type() == "text/html",
            "live reader did not serve the expected HTML from its local address")
        body = response.read(MAX_FILE_BYTES + 1)
        require(0 < len(body) <= MAX_FILE_BYTES, "live reader response exceeded the byte bound")
        return body
    except HTTPException as error:
        raise ValueError("live reader response was interrupted") from error
    finally:
        conn.close()


def validate(value, scope, candidate, viewer_sha256):
    require(isinstance(value, dict) and set(value) == {
        "kind", "schema_version", "scope", "candidate_head", "viewer_sha256", "locale", "url", "renders"}
        and value["kind"] == SURFACE and value["schema_version"] == 1
        and value["candidate_head"] == candidate and value["scope"] == scope
        and value["viewer_sha256"] == viewer_sha256 and value["locale"] in ("en", "ko"),
        "live reader delivery differs from the prepared candidate or campaign scope")
    expected = routes(value["url"], scope, value["locale"])
    renders = value["renders"]
    require(isinstance(renders, list) and len(renders) == len(expected), "live reader surface coverage changed")
    first = None
    for observed, url in zip(renders, expected):
        require(isinstance(observed, dict) and set(observed) == {"url", "context", "project_revision", "html_sha256"}
            and observed["url"] == url and hex_value(observed["html_sha256"])
            and type(observed["project_revision"]) is int and observed["project_revision"] == scope["project_revision"],
            "live reader route or canonical Project revision changed")
        context = validate_context(observed["context"], url, viewer_sha256=viewer_sha256,
            project=scope["project_id"], locale=value["locale"])
        query = {key: items[0] for key, items in parse_qs(local_url(url).query).items()}
        expected_view = {key: query[key] for key in ("view", "work") if key in query}
        if expected_view == {"view": "work"}:
            expected_view.update(page="0", q="", sort="recent")
        require(context["view"] == expected_view and context["selected_work"] == query.get("work")
            and context["language"] == value["locale"], "live reader returned a different view or language")
        identity = (context["process"], context["runtime_binding"], context["canonical_read_fingerprint"])
        if first is None:
            first = identity
        require(identity == first, "live reader process or canonical basis changed across views")
    return value


def capture(url, locale, scope, candidate, viewer_sha256):
    renders = []
    expected = routes(url, scope, locale)
    cache = {}
    for target in expected:
        data = get(target)
        reader = Render(data)
        require(len(reader.contexts) == len(reader.bodies) == len(reader.revisions) == 1
            and reader.bodies[0].get("data-viewer-mode") == "live"
            and reader.bodies[0].get("data-project-id") == scope["project_id"]
            and reader.bodies[0].get("data-requested-language") == locale
            and reader.revisions[0].isdigit(), "response lacks the bound live Viewer render")
        context = validate_context(reader.contexts[0], target, viewer_sha256=viewer_sha256,
            project=scope["project_id"], locale=locale)
        try:
            resource_observer.sample(context["process"], viewer_sha256, cache)
        except resource_observer.ObservationError as error:
            raise ValueError("live reader process failed candidate verification") from error
        renders.append({"url": target, "context": context, "project_revision": int(reader.revisions[0]),
            "html_sha256": sha256(data).hexdigest()})
    value = {"kind": SURFACE, "schema_version": 1, "scope": scope, "candidate_head": candidate,
        "viewer_sha256": viewer_sha256, "locale": locale, "url": expected[0], "renders": renders}
    return validate(value, scope, candidate, viewer_sha256)


def recheck(value, url):
    require(routes(url, value["scope"], value["locale"])[0] == value["url"],
        "live reader acceptance URL differs from the verified delivery")
    current = capture(url, value["locale"], value["scope"], value["candidate_head"], value["viewer_sha256"])
    def profile(item):
        return [{k: v for k, v in record["context"].items() if k != "render_id"}
            for record in item["renders"]]
    require(profile(current) == profile(value), "live reader delivery changed since preparation")
