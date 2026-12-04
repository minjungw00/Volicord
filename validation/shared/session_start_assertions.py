"""Verify the maintained SessionStart response at either installed CLI entry point."""
import json
import shlex


def guidance_bytes(context):
    return len("\n".join(line for line in context.splitlines()
                         if not line.startswith("CLI route:")).encode("utf-8"))


def checked_session_start(stdout, *, binary, runtime, repository):
    output = json.loads(stdout)["hookSpecificOutput"]
    if output["hookEventName"] != "SessionStart":
        raise AssertionError("unexpected hook event")
    context = output["additionalContext"]
    route_line = next((line for line in context.splitlines() if line.startswith("CLI route: ")), "")
    route, suffix, _ = route_line.removeprefix("CLI route: ").rpartition(". Use this prefix for CLI operations")
    if not suffix or shlex.split(route) != [str(binary), "--runtime", str(runtime), "--repository", str(repository)]:
        raise AssertionError("SessionStart did not bind the executable, Runtime and repository route")
    size = guidance_bytes(context)
    if size >= 4096:
        raise AssertionError(f"SessionStart guidance is {size} UTF-8 bytes; must be less than 4096")
    for rule in (
        "project_resolve using the MCP tool",
        "for implementation follow workflow.required_next_action",
        "workflow.required_next_action until blocks_ordinary_work is false",
        "Authorized explanation-only: no new Goal/Discovery/Decision/Checkpoint",
        "ordinary blockers remain",
        "MCP work_explanation produce",
        "editions/status",
        "Permitted Sources: work_source",
        "work_explanation read_source",
        "author/record exact bindings",
        "Prepare/read/GET never generate or transmit",
        "no server-side model dispatch or generation quota",
        "Missing host access/authority blocks",
        "Never infer user authority from agent recommendation",
        "transmit sources without separate exact provider authorization",
        "Record only observed outcomes; retain no raw arguments",
        "exact transient invocation and numeric exit/termination observable for the same execution through polling",
        "Verified completion/pause: rerun relevant bounded verification after the final meaningful mutation",
        "Pre-mutation success, inspection, prior Checkpoint or prose cannot certify later changes",
        "Use standalone bounded verification for terminal evidence",
        "Forward the unmodified tool result for each check and poll in separate calls",
        "mixed/ambiguous compound diagnostics cannot be sole terminal evidence",
        "Read-only/explanation-only/no-write continuation needs no post-mutation verification",
        "No-write research/prototype: completed bounded scratch experiment",
        "exact invocation/numeric exit/termination",
        "Diagnostics may precede it",
        "only read-only inspection/reporting until Checkpoint",
        "Later substantive diagnostics need a new bounded completed experiment",
        "Checkpoint: no changed paths and terminal experiment evidence, never a superseded run",
        "Preserve failed/indeterminate experiments; prose/output or arbitrary command success cannot certify repository validation",
        "call decision_record promptly",
        "existing valid presentation_receipt_id",
        "exact current user_turn",
        "No repeat confirmation of unchanged Questions",
        "Explanation is not a Decision; clarify ambiguity",
        "Changed revisions or stale/invalid receipts require current presentation",
        "caller-supplied current-host response",
        "Never infer a Decision from recommendation or silence",
        "stronger confirmation only for existing high-risk effects",
        "Recall is not completion",
        "Complete requested tests/build/lint/verification to termination before completion; report blockers",
        "Inspect/explain-only needs no execution",
        "Learning: assess the full request",
        "Explicit bounded requests to reason together about important trade-offs",
        "need no keyword",
        "exact Source/statement and matching Learning/Preference Context",
        "Routine dimensions need no Deliberation/Question/Decision",
        "Code/tests/docs or result reports alone stay inactive",
    ):
        if rule not in context:
            raise AssertionError(f"missing activation boundary: {rule}")
    return context
