"""The `affected_scope` module the `ci-push` test repositories commit.

`ci-push` plans in process; nothing in a test repository runs this file. The
real evidence helpers the tests commit beside it (`local_evidence.py`, which
`observation_notes.py` imports) still `import affected_scope` for the
gate-input classification, so the names they read are defined here, each
empty: no fixture repository holds a justfile or a global CI path.
"""

GLOBAL_PATHS_ALL_GATES = ()
GLOBAL_PATHS_BY_GATE = {"lint": (), "check": (), "test": ()}
GLOBAL_PREFIXES_ALL_GATES = ()
ORCHESTRATION_PATHS = ()
ORCHESTRATION_PREFIXES = ()
LOCKFILE_PATH = "Cargo.lock"
EVENT_NAMES = ("pull_request", "push", "schedule", "workflow_dispatch")
CI_RECIPES_BY_GATE = {"lint": (), "check": (), "test": ()}
CI_RECIPES_ALL_GATES = ()


def parse_just_recipes(text: str) -> tuple[dict, list]:
    return {}, []


def just_recipe_closure(recipes: dict, entries: tuple) -> set:
    return set()
