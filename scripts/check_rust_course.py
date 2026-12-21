"""Verify the bundled Rust examples and reference solutions using Lore's sandbox.

Run against a local Lore API. No course is created or modified.
"""
import json
from local_session import session
from pathlib import Path
from urllib.request import Request, urlopen


def verify(lesson, field, target):
    task = {
        "title": lesson["name"],
        "filename": "main.rs",
        "starter_code": lesson["code"],
        "expected_stdout": lesson[target],
        "instructions": lesson["practice"],
        "required_tokens": [],
        "success_hint": "",
    }
    data = {"task": task, "answer": lesson[field], "run_only": True}
    request = Request(
        "http://127.0.0.1:8880/api/review/practical",
        data=json.dumps(data).encode(),
        headers={"Content-Type": "application/json", "Authorization": "Bearer " + session()},
    )
    with urlopen(request, timeout=40) as response:
        feedback = json.load(response)["feedback"]
    if not feedback.startswith("Ran successfully"):
        raise RuntimeError(f"{lesson['name']} ({field}) — {feedback}")


if __name__ == "__main__":
    root = Path(__file__).resolve().parents[1] / "lore-api" / "lessons"
    count = 0
    for path in sorted(root.glob("rust-*.json")):
        for unit in json.loads(path.read_text(encoding="utf-8")):
            for lesson in unit["lessons"]:
                verify(lesson, "code", "output")
                verify(lesson, "solution", "expected")
                count += 1
            print(unit["title"], flush=True)
    if count != 52:
        raise RuntimeError(f"Expected 52 lessons, found {count}")
    print(f"Verified {count} examples and {count} solutions.")
