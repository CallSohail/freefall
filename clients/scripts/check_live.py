"""Exercise a built Rust client against a loopback brain with no desktop or provider key."""

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path


def check(binary: Path) -> None:
    script = Path(__file__).with_name("fake_brain.py")
    with (
        tempfile.TemporaryDirectory() as data,
        subprocess.Popen(
            [sys.executable, str(script), "--data-dir", data],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            text=True,
        ) as brain,
    ):
        assert brain.stdout is not None
        port = int(brain.stdout.readline().split()[1])
        cmd = [str(binary.resolve()), "--fake", "--brain", f"ws://127.0.0.1:{port}/v1/session"]

        def run(*flags: str, pcm: bytes = b"", success: bool = True) -> str:
            result = subprocess.run([*cmd, *flags], input=pcm, capture_output=True, timeout=20)
            log = (result.stdout + result.stderr).decode()
            if (result.returncode == 0) != success:
                raise RuntimeError(log)
            return log

        live = ["--live-provider", "fake:fixture", "--refresh-ms", "250", "--seconds", "2"]
        # Twenty milliseconds of PCM16 mono per chunk. Keep audio silent.
        log = run(*live, "--pcm-stdin", pcm=bytes(960 * 20))
        print(log)
        match = re.search(r"Live sent (\d+) frames and 20 audio chunks", log)
        if not match or not 2 <= int(match[1]) <= 8:
            raise RuntimeError("Unexpected frame cadence or dropped audio")
        if "truncated PCM16" not in run(*live, "--pcm-stdin", pcm=b"x", success=False):
            raise RuntimeError("Malformed audio was not rejected")
        error = run("--live-provider", "missing:fixture", success=False)
        if "unknown live provider" not in error or "Live connected" in error:
            raise RuntimeError(error)
        if "ok=true" not in run("--text", "hi"):
            raise RuntimeError("Text demo failed after Live disconnect")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    check(parser.parse_args().binary)
