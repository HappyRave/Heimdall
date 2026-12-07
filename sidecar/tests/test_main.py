import json
import subprocess
import sys
from pathlib import Path


def test_the_sidecar_reads_utf8_answers_each_line_and_quits_when_the_app_does():
    request = json.dumps({"id": 1, "cmd": "rue de l'Été"}, ensure_ascii=False) + "\n"
    done = subprocess.run(
        [sys.executable, "-m", "polestar_sidecar"],
        input=request.encode("utf-8"),
        capture_output=True,
        cwd=Path(__file__).parent.parent,
        timeout=30,
    )
    assert done.returncode == 0, done.stderr.decode("utf-8", "replace")
    assert json.loads(done.stdout) == {"id": 1, "ok": False, "error": "Unknown command \"rue de l'Été\""}
