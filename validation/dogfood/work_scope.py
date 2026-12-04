"""Maintained repository, Work and session identities shared by validation."""

CLASSES = ("volicord", "small-python", "polyglot-medium")


WORK_SLOTS_BY_REPOSITORY = {
    "volicord": ("A", "B", "C"),
    "small-python": ("A",),
    "polyglot-medium": ("A",),
}
RESUME_WORK_SLOT_BY_REPOSITORY = {kind: "A" for kind in CLASSES}
QUALIFICATION_JOURNEY_COUNT = len(CLASSES)
QUALIFICATION_WORK_COUNT = sum(map(len, WORK_SLOTS_BY_REPOSITORY.values()))
QUALIFICATION_RESUME_PAIR_COUNT = len(RESUME_WORK_SLOT_BY_REPOSITORY)
QUALIFICATION_SESSION_COUNT = QUALIFICATION_WORK_COUNT + QUALIFICATION_RESUME_PAIR_COUNT


def journey_id(repository_class: str) -> str:
    if repository_class not in CLASSES:
        raise ValueError("repository class is not maintained")
    return f"journey-{repository_class}"


def work_slot_id(repository_class: str, work_label: str) -> str:
    if work_label not in WORK_SLOTS_BY_REPOSITORY.get(repository_class, ()):
        raise ValueError("Work slot is not maintained")
    return f"{journey_id(repository_class)}-work-{work_label.lower()}"


def session_roles(repository_class: str, work_label: str) -> tuple[str, ...]:
    work_slot_id(repository_class, work_label)
    return ("start", "resume") if RESUME_WORK_SLOT_BY_REPOSITORY[repository_class] == work_label else ("start",)


def session_slot_id(repository_class: str, work_label: str, role: str) -> str:
    if role not in session_roles(repository_class, work_label):
        raise ValueError("session role is not maintained for the Work slot")
    return f"{work_slot_id(repository_class, work_label)}-{role}"


def work_slots(repository_class: str) -> tuple[str, ...]:
    try:
        return WORK_SLOTS_BY_REPOSITORY[repository_class]
    except KeyError as error:
        raise ValueError("repository class is not maintained") from error
