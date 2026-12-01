"""Read-only Git attestation for the observed naturalistic journey end state.

This supplements Source-bound analysis/checkpoint evidence; it creates no
Product snapshot or canonical authority. Ignored content is outside its scope.
"""
from __future__ import annotations

from contextlib import contextmanager
import errno
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import stat
import subprocess
from typing import Any

from campaign_artifacts import CampaignError, read_evidence_set_artifact
from evidence_paths import bounded_read, decode_json_object, valid_capture_sha256


class StateError(ValueError):
    pass


def digest(data):
    return hashlib.sha256(data).hexdigest()


def encoded(value):
    return (json.dumps(value, sort_keys=True, ensure_ascii=True, separators=(",", ":")) + "\n").encode()


def git(repository, *arguments, allowed_returncodes=(0,)):
    result = subprocess.run(
        ["git", "--no-optional-locks", "-c", "core.fsmonitor=false",
         "-c", "core.filemode=true", "-c", "core.symlinks=true", "-c",
         "core.quotePath=true", *arguments], cwd=repository,
        env={**os.environ, "GIT_OPTIONAL_LOCKS": "0", "LC_ALL": "C"},
        stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.PIPE,
        check=False,
    )
    if result.returncode not in allowed_returncodes:
        raise StateError("cannot attest Git repository: " + result.stderr.decode(errors="replace"))
    return result.stdout


def git_line(repository, *arguments):
    raw = git(repository, *arguments)
    if not raw.endswith(b"\n") or b"\0" in raw:
        raise StateError("unverifiable Git line output")
    return os.fsdecode(raw[:-1])


def git_absolute_path(repository, *arguments):
    path = Path(git_line(repository, *arguments))
    if not path.is_absolute():
        raise StateError("Git did not return an absolute path")
    return path


def repository_origin(repository):
    try:
        return git_line(repository, "remote", "get-url", "origin")
    except (OSError, StateError):
        return None


def blob_sha256(repository, object_id):
    """Hash the exact Git blob without materializing its contents in memory."""
    with subprocess.Popen(["git", "--no-replace-objects", "cat-file", "blob", object_id],
            cwd=repository, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL) as process:
        try:
            identity = hashlib.file_digest(process.stdout, "sha256").hexdigest()
        except BaseException:
            process.kill()
            raise
        if process.wait() != 0:
            raise StateError("cannot attest Git blob contents")
    return identity


def path_text(raw):
    # Surrogate escaping preserves non-UTF8 Git filenames in deterministic JSON.
    value = os.fsdecode(raw)
    path = PurePosixPath(value)
    if not value or path.is_absolute() or any(p in {"", ".", "..", ".git"} for p in value.split("/")):
        raise StateError("unexpected repository path escape")
    return value


STATUS_ARGS = ("-c", "status.renames=false", "status", "--porcelain=v1", "-z", "--untracked-files=all")
INDEX_ARGS = ("ls-files", "--stage", "-z")
PATCH_ARGS = ("--binary", "--full-index", "--no-ext-diff", "--no-textconv",
    "--no-renames", "--src-prefix=a/", "--dst-prefix=b/")
HIDDEN_FLAGS = {"h": ("assume_unchanged",), "S": ("skip_worktree",),
    "s": ("assume_unchanged", "skip_worktree")}
FILE_KINDS = {"100644": "file", "100755": "executable", "120000": "symlink"}


def hidden_index_flags(repository):
    hidden = {}
    for record in git(repository, "ls-files", "-v", "-z").split(b"\0"):
        if record:
            if record[1:2] != b" ":
                raise StateError("unverifiable Git index flags")
            flags = HIDDEN_FLAGS.get(record[:1].decode("ascii"))
            if flags:
                hidden[path_text(record[2:])] = flags
    return hidden


def read_index(data):
    entries = {}
    for record in data.split(b"\0"):
        if record:
            metadata, name = record.split(b"\t", 1)
            mode, object_id, stage = metadata.decode().split()
            if stage != "0" or mode == "160000":
                raise StateError("unverifiable unmerged index or submodule")
            path = path_text(name)
            entries[path] = {"path": path, "mode": mode, "object_id": object_id}
    return entries


def hidden_worktree_file(repository, name, root_fd):
    record = read_worktree_entry(repository, name, root_fd, missing_allowed=True)
    if record["state"] == "deleted":
        record["state"] = "unavailable"
    return record


def may_normalize(repository, name):
    # The comparison uses exact on-disk bytes and never invokes a conversion
    # filter. If Git might normalize differing bytes, retain that limitation.
    attributes = git(repository, "check-attr", "-z",
        "filter", "text", "eol", "ident", "working-tree-encoding", "--", name)
    values = attributes.rstrip(b"\0").split(b"\0")
    if len(values) != 15:
        raise StateError("unverifiable Git worktree attributes")
    choices = dict(zip(values[1::3], values[2::3]))
    if any(value not in (b"unspecified", b"unset") for value in choices.values()):
        return True
    if choices[b"text"] == b"unset":
        return False
    return git(repository, "config", "--get", "core.autocrlf", allowed_returncodes=(0, 1)
        ).strip().lower() not in (b"", b"false", b"no", b"off", b"0")


def hidden_outcome(index_entry, actual, expected_sha256, normalization_possible):
    if actual["state"] in {"unavailable", "deleted"}:
        return "unverified"
    if actual["state"] != FILE_KINDS.get(index_entry["mode"]):
        return "different"
    if expected_sha256 is None:
        return "unverified"
    if expected_sha256 == actual.get("sha256"):
        return "matches"
    return "unverified" if normalization_possible else "different"


def check_hidden_index(repository, index, flags, tracked):
    checks = []
    for name, reasons in sorted(flags.items()):
        entry, actual = index.get(name), tracked.get(name)
        if entry is None or actual is None:
            raise StateError("Git index flags lack matching worktree evidence")
        expected = None
        if actual["state"] not in {"unavailable", "deleted"}:
            try:
                expected = blob_sha256(repository, entry["object_id"])
            except StateError:
                pass
        converts = False
        if (expected is not None and expected != actual.get("sha256")
                and actual["state"] == FILE_KINDS.get(entry["mode"]) and actual["state"] != "symlink"):
            try:
                converts = may_normalize(repository, name)
            except StateError:
                converts = True
        checks.append({"path": name, "flags": list(reasons), "index_sha256": expected,
            "normalization_possible": converts, "outcome": hidden_outcome(entry, actual, expected, converts)})
    return checks


def workspace_cleanliness(status, checks):
    if status or any(check["outcome"] == "different" for check in checks):
        return False
    return None if any(check["outcome"] == "unverified" for check in checks) else True


def clean_worktree(repository):
    if git(repository, *STATUS_ARGS):
        return False
    flags = hidden_index_flags(repository)
    if not flags:
        return True
    index_data = git(repository, *INDEX_ARGS)
    index = read_index(index_data)

    def check():
        with worktree_directory(repository) as root_fd:
            tracked = {name: hidden_worktree_file(repository, name, root_fd) for name in flags}
        return check_hidden_index(repository, index, flags, tracked)

    first = check()
    return (workspace_cleanliness([], first) is True and check() == first
        and git(repository, *INDEX_ARGS) == index_data and hidden_index_flags(repository) == flags
        and not git(repository, *STATUS_ARGS))


def ignored_path(repository, name):
    # Check one path's eligibility without enumerating or reading ignored content.
    return bool(git(repository, "check-ignore", "--no-index", "--", name,
        allowed_returncodes=(0, 1)))


def commit_history(repository, base, end):
    """Factual reachable revision interval; it assigns no commits to a Work."""
    if base is None or end is None:
        return {"state": "not_computable", "base": base, "end": end, "commits": []}
    commits = []
    for revision in git(repository, "rev-list", "--reverse", "--topo-order", f"{base}..{end}", "--").decode().splitlines():
        parents = git(repository, "show", "-s", "--format=%P", revision, "--").decode().strip().split()
        paths = sorted(path_text(path) for path in git(repository, "diff-tree", "--root", "-m",
            "--no-commit-id", "--name-only", "-r", "-z", "--no-renames", revision, "--").split(b"\0") if path)
        commits.append({"revision": revision, "parents": parents, "paths": sorted(set(paths))})
    return {"state": "computed", "base": base, "end": end, "commits": commits}


DIRECTORY_FLAGS = os.O_DIRECTORY | os.O_NOFOLLOW
DIRECTORY_PATH_FLAGS = DIRECTORY_FLAGS | getattr(os, "O_PATH", os.O_RDONLY)
REGULAR_FILE_FLAGS = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
UNSUPPORTED_ENTRY = "unsupported repository entry (including submodule or special file)"
FILE_CHUNK_BYTES = 64 * 1024


@contextmanager
def worktree_directory(repository):
    # Pin the repository from the filesystem root. Opening an absolute path
    # with O_NOFOLLOW alone checks only its last component.
    path = Path(os.path.abspath(repository))
    directory = os.open(path.anchor, DIRECTORY_PATH_FLAGS)
    try:
        for part in path.parts[1:]:
            try:
                child = os.open(part, DIRECTORY_PATH_FLAGS, dir_fd=directory)
            except OSError as error:
                raise StateError("unexpected repository root path escape or unavailable directory") from error
            os.close(directory)
            directory = child
        yield directory
    finally:
        os.close(directory)


def entry_stat(directory, leaf):
    return os.stat(leaf, dir_fd=directory, follow_symlinks=False)


def node_identity(info):
    return info.st_dev, info.st_ino


def file_identity(info):
    return (*node_identity(info), info.st_mode, info.st_size, info.st_mtime_ns, info.st_ctime_ns)


def changed_entry(name):
    return StateError(f"repository entry changed during attestation: {name!r}")


def open_observed_entry(directory, leaf, flags, name):
    try:
        return os.open(leaf, flags, dir_fd=directory)
    except OSError as error:
        if error.errno in (errno.ENOENT, errno.ENOTDIR, errno.ELOOP, errno.ENXIO):
            raise changed_entry(name) from error
        raise StateError(f"cannot open attested repository entry {name!r}: {error.strerror}") from error


def open_checked_directory(directory, leaf, observed, name):
    child = open_observed_entry(directory, leaf, DIRECTORY_PATH_FLAGS, name)
    try:
        if node_identity(os.fstat(child)) != node_identity(observed):
            raise changed_entry(name)
    except BaseException:
        os.close(child)
        raise
    return child


def regular_file_record(directory, leaf, observed, name, *, output, expected_size):
    descriptor = open_observed_entry(directory, leaf, REGULAR_FILE_FLAGS, name)
    with os.fdopen(descriptor, "rb") as source:
        opened = os.fstat(source.fileno())
        if not stat.S_ISREG(opened.st_mode) or file_identity(opened) != file_identity(observed):
            raise changed_entry(name)
        size = opened.st_size
        if expected_size is not None and size != expected_size:
            raise changed_entry(name)
        hasher = hashlib.sha256()
        remaining = size
        while remaining:
            chunk = source.read(min(remaining, FILE_CHUNK_BYTES))
            if not chunk:
                raise changed_entry(name)
            hasher.update(chunk)
            if output is not None:
                output.write(chunk)
            remaining -= len(chunk)
        if source.read(1) or file_identity(os.fstat(source.fileno())) != file_identity(opened):
            raise changed_entry(name)
    kind = "executable" if opened.st_mode & stat.S_IXUSR else "file"
    return {"path": name, "state": kind, "bytes": size, "sha256": hasher.hexdigest()}


def read_link_target(repository, directory, leaf, observed, name):
    target = os.readlink(leaf, dir_fd=directory)
    # Resolve only to check containment. Evidence for a symlink is its text.
    path = (repository / name).parent / target
    try:
        try:
            resolved = path.resolve(strict=True)
        except (FileNotFoundError, NotADirectoryError):
            # Dangling in-scope links can still be attested by their link text.
            resolved = path.resolve()
    except RuntimeError as error:
        # Older Python releases report loops as RuntimeError.
        raise StateError(f"cannot resolve repository symlink {name!r}: symbolic link loop") from error
    except OSError as error:
        raise StateError(f"cannot resolve repository symlink {name!r}: {error.strerror}") from error
    if not resolved.is_relative_to(repository):
        raise StateError("unexpected repository symlink escape")
    if file_identity(entry_stat(directory, leaf)) != file_identity(observed):
        raise changed_entry(name)
    return target


def check_replacement_directory(repository, directory, name, replacement_leaves):
    # Git may omit special files from its untracked listing. Check metadata,
    # including empty containers, without turning excluded bytes into evidence.
    scan_fd = os.open(".", DIRECTORY_FLAGS | os.O_RDONLY, dir_fd=directory)
    try:
        children = os.listdir(scan_fd)
    finally:
        os.close(scan_fd)
    for child in sorted(children):
        child_name = path_text(os.fsencode(f"{name}/{child}"))
        observed = entry_stat(directory, child)
        mode = observed.st_mode
        if not (stat.S_ISDIR(mode) or stat.S_ISREG(mode) or stat.S_ISLNK(mode)):
            raise StateError(UNSUPPORTED_ENTRY)
        if stat.S_ISLNK(mode):
            read_link_target(repository, directory, child, observed, child_name)
        if ignored_path(repository, child_name):
            continue
        if stat.S_ISDIR(mode):
            nested = open_checked_directory(directory, child, observed, child_name)
            try:
                check_replacement_directory(repository, nested, child_name, replacement_leaves)
            finally:
                os.close(nested)
        elif child_name not in replacement_leaves:
            raise StateError("missing attested repository replacement file")


def read_worktree_entry(repository, name, root_fd, *, missing_allowed=False,
        replacement_leaves=(), git_deleted=False, output=None, expected_size=None):
    """Observe an entry, optionally writing the verified regular-file stream to staging."""
    repository = Path(os.path.abspath(repository))
    parts = path_text(os.fsencode(name)).split("/")
    deleted = {"path": name, "state": "deleted"}
    leaf = parts[-1]
    directory = os.dup(root_fd)
    try:
        try:
            for position, part in enumerate(parts[:-1], start=1):
                observed = entry_stat(directory, part)
                parent_name = "/".join(parts[:position])
                if stat.S_ISLNK(observed.st_mode):
                    raise StateError("unexpected repository path escape")
                if not stat.S_ISDIR(observed.st_mode):
                    # A regular ancestor may replace a Git-deleted leaf.
                    if missing_allowed and stat.S_ISREG(observed.st_mode) and (
                        parent_name in replacement_leaves or
                        (git_deleted and ignored_path(repository, parent_name))
                    ):
                        return deleted
                    raise StateError(UNSUPPORTED_ENTRY)
                child = open_checked_directory(directory, part, observed, parent_name)
                os.close(directory)
                directory = child
            observed = entry_stat(directory, leaf)
        except FileNotFoundError:
            if missing_allowed:
                return deleted
            raise StateError("missing attested repository file") from None

        mode = observed.st_mode
        if stat.S_ISLNK(mode):
            target = read_link_target(repository, directory, leaf, observed, name)
            if missing_allowed and git_deleted and ignored_path(repository, name):
                return deleted
            content = os.fsencode(target)
            return {"path": name, "state": "symlink", "bytes": len(content), "sha256": digest(content)}
        elif stat.S_ISREG(mode):
            if missing_allowed and git_deleted and ignored_path(repository, name):
                return deleted
            record = regular_file_record(directory, leaf, observed, name, output=output,
                expected_size=expected_size)
            if file_identity(entry_stat(directory, leaf)) != file_identity(observed):
                raise changed_entry(name)
            return record
        elif stat.S_ISDIR(mode) and missing_allowed and git_deleted:
            # Current nonignored descendants have already passed file checks.
            child = open_checked_directory(directory, leaf, observed, name)
            try:
                check_replacement_directory(repository, child, name, replacement_leaves)
            finally:
                os.close(child)
            return deleted
        else:
            raise StateError(UNSUPPORTED_ENTRY)
    except FileNotFoundError as error:
        raise changed_entry(name) from error
    finally:
        os.close(directory)


def untracked_worktree_names(repository, staged_path):
    raw = git(repository, "ls-files", "--others", "--exclude-standard", "-z")
    return [name for record in sorted(raw.split(b"\0")) if record
            and (name := path_text(record)) != staged_path]


def worktree_files(repository, *, index, head_names, flags, status, untracked_names, staged_path):
    index_names = set(index)
    deleted_head = {item["path"] for item in status if item["index"] == "D"} & (head_names - index_names)
    deleted_index = {item["path"] for item in status if item["worktree"] == "D"} & index_names
    deleted = deleted_head | deleted_index
    # Current leaves determine which replacements may coexist with a Git deletion.
    with worktree_directory(repository) as root_fd:
        current = {
            name: hidden_worktree_file(repository, name, root_fd) if name in flags
            else read_worktree_entry(repository, name, root_fd)
            for name in sorted((index_names - deleted_index) | set(untracked_names))
        }
        replacement_leaves = current.keys() | ({staged_path} if staged_path is not None else set())
        tracked = [
            current[name] if name in current else read_worktree_entry(repository, name, root_fd,
                missing_allowed=name in deleted, replacement_leaves=replacement_leaves, git_deleted=name in deleted)
            for name in sorted(head_names | index_names)
        ]
    untracked = [current[name] for name in untracked_names]
    checks = check_hidden_index(repository, index, flags, {item["path"]: item for item in tracked})
    return tracked, untracked, checks


def worktree_patches(repository, head):
    return {"staged": git(repository, "diff", "--cached", *PATCH_ARGS, head, "--"),
            "unstaged": git(repository, "diff", *PATCH_ARGS, "--")}


def observe(repository: Path, *, publication_stage: Path | None = None):
    if repository.is_symlink() or any(parent.is_symlink() for parent in repository.parents):
        raise StateError("unexpected repository root path escape")
    repository = repository.resolve(strict=True)
    top = git_absolute_path(repository, "rev-parse", "--show-toplevel").resolve(strict=True)
    if top != repository:
        raise StateError("wrong repository identity: journey root is not the Git worktree root")
    staged_path = None
    if publication_stage is not None:
        staged = publication_stage.resolve(strict=True)
        if staged.is_relative_to(repository):
            staged_path = path_text(os.fsencode(staged.relative_to(repository)))
    head = git(repository, "rev-parse", "HEAD").decode().strip()
    status_raw = git(repository, *STATUS_ARGS)
    status = []
    for record in status_raw.split(b"\0"):
        if not record:
            continue
        if len(record) < 4 or record[2:3] != b" ":
            raise StateError("unverifiable Git status")
        path = path_text(record[3:])
        if record[:2] != b"??" or path != staged_path:
            status.append({"path": path, "index": chr(record[0]), "worktree": chr(record[1])})
    status.sort(key=lambda item: item["path"])
    index_data = git(repository, *INDEX_ARGS)
    index = read_index(index_data)
    flags = hidden_index_flags(repository)
    head_names = set()
    for record in git(repository, "ls-tree", "-r", "-z", head).split(b"\0"):
        if record:
            metadata, name = record.split(b"\t", 1)
            if metadata.split()[0] == b"160000":
                raise StateError("unverifiable HEAD submodule")
            head_names.add(path_text(name))
    untracked_names = untracked_worktree_names(repository, staged_path)
    leaf_scope = dict(index=index, head_names=head_names, flags=flags, status=status,
                      untracked_names=untracked_names, staged_path=staged_path)
    files = worktree_files(repository, **leaf_scope)
    patches = worktree_patches(repository, head)

    # Porcelain can stay identical while an already dirty file changes.
    # First recheck the captured leaves, then confirm the scope they describe.
    # A new path has no leaf to read in the captured scope.
    try:
        unchanged = (worktree_patches(repository, head) == patches
                     and worktree_files(repository, **leaf_scope) == files
                     and git(repository, "rev-parse", "HEAD").decode().strip() == head
                     and git(repository, *STATUS_ARGS) == status_raw
                     and git(repository, *INDEX_ARGS) == index_data
                     and hidden_index_flags(repository) == flags
                     and untracked_worktree_names(repository, staged_path) == untracked_names)
    except (OSError, StateError) as error:
        raise StateError("repository changed during attestation") from error
    if not unchanged:
        raise StateError("repository changed during attestation")

    tracked, untracked, checks = files
    value = {"kind": "dogfood_journey_repository_state", "schema_version": 1,
             "final_head": head, "status": status, "index": [index[name] for name in sorted(index)],
             "tracked": tracked, "untracked": untracked,
             "diffs": {key: {"bytes": len(data), "sha256": digest(data)} for key, data in patches.items()},
             "workspace_clean": workspace_cleanliness(status, checks),
             "boundary": "HEAD_index_tracked_and_nonignored_untracked; ignored_content_excluded"}
    if checks:
        value["index_checks"] = checks
    value["fingerprint"] = digest(b"dogfood-journey-repository-state\0" + encoded(value))
    return value, patches


def verify(repository, expected, *, publication_stage=None):
    observed, _ = observe(repository, publication_stage=publication_stage)
    if observed != expected:
        raise StateError("attested repository state changed before publication")


def verify_retained(value, patches):
    """Verify portable immutable evidence without requiring the original workspace."""
    if not isinstance(value, dict) or value.get("kind") != "dogfood_journey_repository_state" or value.get("schema_version") != 1:
        raise StateError("unverifiable repository-state attestation")
    body = {key: item for key, item in value.items() if key != "fingerprint"}
    if value.get("fingerprint") != digest(b"dogfood-journey-repository-state\0" + encoded(body)):
        raise StateError("tampered repository-state fingerprint")
    for key in ("staged", "unstaged"):
        data = patches[key]
        if value.get("diffs", {}).get(key) != {"bytes": len(data), "sha256": digest(data)}:
            raise StateError("tampered repository-state diff")
    for item in value.get("tracked", []) + value.get("untracked", []):
        path_text(os.fsencode(item["path"]))
    tracked = {item["path"]: item for item in value["tracked"]}
    index = {item["path"]: item for item in value["index"]}
    checks = value.get("index_checks", [])
    names = []
    if not isinstance(checks, list):
        raise StateError("invalid retained Git index checks")
    for check in checks:
        if not isinstance(check, dict) or set(check) != {
                "path", "flags", "index_sha256", "normalization_possible", "outcome"}:
            raise StateError("invalid retained Git index check")
        name, expected = check["path"], check["index_sha256"]
        if (not isinstance(name, str) or name not in tracked or name not in index
                or not isinstance(check["flags"], list) or tuple(check["flags"]) not in HIDDEN_FLAGS.values()
                or (expected is not None and not valid_capture_sha256(expected))
                or type(check["normalization_possible"]) is not bool
                or (tracked[name]["state"] in FILE_KINDS.values()
                    and not valid_capture_sha256(tracked[name].get("sha256")))
                or check["outcome"] != hidden_outcome(index[name], tracked[name], expected,
                    check["normalization_possible"])):
            raise StateError("invalid retained Git index check")
        names.append(name)
    if (names != sorted(set(names))
            or any(item["state"] == "unavailable" and item["path"] not in names for item in tracked.values())
            or value["workspace_clean"] is not workspace_cleanliness(value["status"], checks)):
        raise StateError("retained Git worktree cleanliness contradicts its evidence")


def verify_final_repository_states(
    root: Path, manifest: dict[str, Any], *, live: bool, read_member=bounded_read,
    require_git_observations: bool = False,
) -> None:
    """Live recheck only at publication; historical consumers verify retained bytes."""
    for entry in manifest["journey_final_evidence"]:
        lineage = entry["repository_revision_lineage"]
        binding = lineage.get("attestation_artifacts")
        required = {"state", "staged", "unstaged"}
        if require_git_observations:
            required.add("git_observations")
        if not isinstance(binding, dict) or not required.issubset(binding):
            raise CampaignError("journey repository attestation is missing required members")
        def read(name):
            return read_evidence_set_artifact(root, manifest, binding[name], read_member=read_member)

        state = decode_json_object(read("state"), binding["state"])
        patches = {key: read(key) for key in ("staged", "unstaged")}
        verify_retained(state, patches)
        if (state != lineage["repository_state"] or state["final_head"] != lineage["final_revision"]
                or "workspace_clean" not in lineage or state["workspace_clean"] is not lineage["workspace_clean"]):
            raise CampaignError("journey repository-state binding changed")
        if "git_observations" in binding:
            observation = decode_json_object(read("git_observations"), binding["git_observations"])
            if observation != journey_git_projection(entry["journey_id"], lineage):
                raise CampaignError("journey Git observation binding changed")
        if live:
            verify(Path(manifest["journeys"][entry["journey_id"]]["repository_path"]), state)


def journey_git_projection(identity: str, lineage: dict[str, Any]) -> dict[str, Any]:
    observation = {key: value for key, value in lineage.items()
        if key not in {"repository_state", "attestation_artifacts"}}
    if checks := lineage["repository_state"].get("index_checks"):
        observation["index_checks"] = checks
    return {"kind": "dogfood_journey_git_observations", "schema_version": 1,
            "journey_id": identity, "observation": observation}
