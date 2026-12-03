"""CAMPAIGN-SAVE-01 (ADR-0013, EXT-Q14): no script that launches the game can write a campaign save.

Every file under `scripts/` that names `floor01_scene` or `f01-run` must set `FLOORBREAK_SAVE=off`
(a shell script exports it at its top; a Python script sets it in its environment before it
launches anything), and every shell call of the game binary through the usual variables
(`"$bin"`, `"$BIN"`, `./target/debug/floor01_scene`) must also pass `--no-save`.
"""
from __future__ import annotations

import re
import unittest
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SCRIPTS = ROOT / "scripts"
NAMES_THE_GAME = re.compile(r"floor01_scene|f01-run")
SHELL_EXPORT = re.compile(r"^export FLOORBREAK_SAVE=off\s*$", re.M)
PYTHON_SET = re.compile(r'^_?os\.environ\["FLOORBREAK_SAVE"\] = "off"', re.M)
# The same call shapes the scripts use for the binary: a quoted or bare variable, or the debug path,
# followed by an argument.
CALL = re.compile(
    r'(?<![\w/=])("\$\{?(?:bin|BIN|FLOORBREAK_BIN|LLAMA_BIN)\}?"|\$\{?(?:bin|BIN)\}?'
    r"|\./target/debug/floor01_scene)(?= +[^\]|&;)>\s])"
)
# Scripts that run an *older* build of the binary (a pinned commit) cannot pass a flag it does not
# know; they rely on the environment switch alone, which every build of the game honours (or
# ignores) and which the replay mode never reads.
NO_FLAG_OK = {"replay_session_pinned.sh"}


def launching_scripts() -> list[Path]:
    return sorted(
        p
        for p in SCRIPTS.rglob("*")
        if p.is_file() and p.suffix in {".sh", ".py"} and NAMES_THE_GAME.search(p.read_text(encoding="utf-8"))
    )


class ScriptsNeverWriteASaveTests(unittest.TestCase):
    def test_the_list_is_not_empty(self) -> None:
        scripts = launching_scripts()
        self.assertGreater(len(scripts), 50, "the scripts that launch the game were not found")
        self.assertIn(SCRIPTS / "ci_floor01_combat.sh", scripts)
        self.assertIn(SCRIPTS / "f01_run_smoke.sh", scripts)

    def test_every_script_sets_the_environment_switch(self) -> None:
        missing = []
        for path in launching_scripts():
            text = path.read_text(encoding="utf-8")
            pattern = SHELL_EXPORT if path.suffix == ".sh" else PYTHON_SET
            match = pattern.search(text)
            # "at its top": before the first command that is not a comment, a blank line, `set` or
            # an import (a launch can only come after the switch).
            if not match or (path.suffix == ".sh" and match.start() > 400 + len(text.split("\n", 1)[0])):
                missing.append(path.relative_to(ROOT).as_posix())
        self.assertEqual(missing, [], "these scripts must set FLOORBREAK_SAVE=off at their top")

    def test_every_shell_call_of_the_binary_passes_no_save(self) -> None:
        bad = []
        for path in launching_scripts():
            if path.suffix != ".sh" or path.name in NO_FLAG_OK:
                continue
            for number, line in enumerate(path.read_text(encoding="utf-8").split("\n"), 1):
                code = line.lstrip()
                if code.startswith("#") or re.match(r"(export\s+)?(bin|BIN|FLOORBREAK_BIN|LLAMA_BIN)=", code):
                    continue
                if code.startswith("cp ") or '-x "$bin"' in code or '-x "$BIN"' in code:
                    continue
                for call in CALL.finditer(line):
                    rest = line[call.end():]
                    if not rest.lstrip().startswith("--no-save"):
                        bad.append(f"{path.relative_to(ROOT).as_posix()}:{number}")
        self.assertEqual(bad, [], "these calls of the binary lack --no-save")

    def test_the_agent_shell_line_names_the_switch(self) -> None:
        for rel in ("AGENTS.md", "docs/07-agents/agent-orchestration.md"):
            text = (ROOT / rel).read_text(encoding="utf-8")
            self.assertIn("FLOORBREAK_SAVE=off", text, rel)


if __name__ == "__main__":
    unittest.main()
