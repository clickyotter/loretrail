"""Opt-in integration test. A fresh temp directory owns every generated session."""
import argparse
import json
import os
import subprocess
import tempfile
import uuid
from datetime import datetime, timedelta, timezone
from pathlib import Path


def test(base, ctl, codex, with_child):
    home = base / "profile"
    cwd = base / "project"
    cwd.mkdir(parents=True)
    now = datetime.now(timezone.utc) - timedelta(minutes=10)
    date = now.strftime("%Y-%m-%dT%H:%M:%S.000Z")
    root = home / "sessions" / now.strftime("%Y/%m/%d")
    root.mkdir(parents=True)
    keep = {"SYSTEMROOT", "WINDIR", "PATH", "TEMP", "TMP", "COMSPEC", "PATHEXT",
            "SYSTEMDRIVE", "PROCESSOR_ARCHITECTURE"}
    env = {k: v for k, v in os.environ.items() if k.upper() in keep}
    env.update(CODEX_HOME=str(home), CODEX_SQLITE_HOME=str(home), HOME=str(base),
               USERPROFILE=str(base), APPDATA=str(base / "roaming"),
               LOCALAPPDATA=str(base / "local"), CODEX_DISABLE_UPDATE_CHECK="1",
               LORETRAIL_CODEX_HOME=str(home), LORETRAIL_CODEX_BIN=str(codex))

    def command(*args, fail=False):
        result = subprocess.run(
            [ctl, "--domain", "lab", "--data-dir", base / "index",
             "--project", "parcel", *args],
            cwd=base, env=env, text=True, encoding="utf-8", capture_output=True, timeout=60)
        if fail:
            assert result.returncode != 0, "unexpected success"
            return None
        if result.returncode:
            raise RuntimeError(result.stderr[:240])
        return json.loads(result.stdout)

    def transcript(parent=None):
        sid = str(uuid.uuid4())
        path = root / (now.strftime("rollout-%Y-%m-%dT%H-%M-%S-") + sid + ".jsonl")
        source = {"subagent": {"thread_spawn": {"parent_thread_id": parent, "depth": 1}}}
        rows = [
            ("session_meta", dict(id=sid, timestamp=date, cwd=str(cwd / "other" if parent else cwd),
                                  originator="loretrail_test", cli_version="0.177.1",
                                  source=source if parent else "cli", model_provider="openai",
                                  base_instructions={"text": "synthetic"})),
            ("event_msg", dict(type="task_started", turn_id="fake")),
            ("event_msg", dict(type="user_message", message="Synthetic hello",
                               images=[], local_images=[], text_elements=[])),
            ("response_item", dict(type="message", role="user",
                                   content=[dict(type="input_text", text="Synthetic hello")])),
            ("event_msg", dict(type="task_complete", turn_id="fake",
                               last_agent_message="Synthetic hello")),
        ]
        with path.open("x", encoding="utf-8") as out:
            for kind, payload in rows:
                print(json.dumps(dict(timestamp=date, type=kind, payload=payload)), file=out)
        return sid, path

    native, original = transcript()
    command("source", "add", "codex", "--root", home, "--cwd", cwd, "--content")
    command("index", "refresh")
    key = command("search")[0]["id"]
    if with_child:
        transcript(native)
        assert command("index", "refresh")["excluded"] == 1
        preview = command("review", "native-archive", key)
        assert not preview["confirmation"] and original.exists()
        assert any("下级" in message for message in preview["blockers"])
        return

    assert not command("review", "native-delete", key)["confirmation"]
    for action in ["native-archive", "native-unarchive", "native-archive", "native-delete"]:
        preview = command("review", action, key)
        assert not preview["blockers"], preview["blockers"]
        args = ["review", action, key, "--confirm", preview["confirmation"]]
        if action == "native-delete":
            command(*args, "--value", "DELETE wrong", fail=True)
            assert next(home.rglob("*" + native + ".jsonl")).is_file()
            args.extend(["--value", "DELETE " + key[:8]])
        assert command(*args)["native_result"] == "verified"
        command(*args, fail=True)
        hits = command("search")
        if action == "native-delete":
            assert not hits and not list(home.rglob("*" + native + ".jsonl"))
        else:
            state = "active" if action == "native-unarchive" else "archived"
            assert hits[0]["native_archive"] == state
    assert sum(a["outcome"] == "verified" for a in command("audit")) == 4
    assert command("doctor")["integrity"] == "ok"


if __name__ == "__main__":
    if not __debug__:
        raise RuntimeError("Assertions must be enabled")
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("sessionctl", type=Path)
    parser.add_argument("codex", type=Path)
    opts = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="loretrail-lab-") as temp:
        for child in (False, True):
            test(Path(temp).resolve() / str(uuid.uuid4()), opts.sessionctl.resolve(strict=True),
                 opts.codex.resolve(strict=True), child)
    print("Isolated Codex lifecycle, replay, wrong phrase and cross-project child checks passed.")
