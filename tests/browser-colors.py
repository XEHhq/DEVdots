"""Run the policy writer against a temporary root without privilege changes."""
import importlib.machinery
import importlib.util
import json
from pathlib import Path
import tempfile

script = Path(__file__).resolve().parents[1] / "scripts/devdots-browser-color"
spec = importlib.util.spec_from_loader("browser_color", importlib.machinery.SourceFileLoader("browser_color", str(script)))
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)

with tempfile.TemporaryDirectory() as temporary:
    root = Path(temporary)
    legacy = root / "chromium/policies/managed"
    legacy.mkdir(parents=True)
    legacy.chmod(0o777)
    assert not module.publish(root, "#123456")
    expected = {"BrowserThemeColor": "#123456"}
    for directory in module.POLICY_DIRS:
        path = root / directory / "color.json"
        assert json.loads(path.read_text()) == expected
        assert path.stat().st_mode & 0o777 == 0o644
    assert legacy.stat().st_mode & 0o777 == 0o755
    try:
        module.publish(root, "#abcdef\n{}")
    except ValueError:
        pass
    else:
        raise AssertionError("Invalid policy color was accepted")
    untouched = root / "elsewhere.json"
    untouched.write_text("{}")
    chromium = legacy / "color.json"
    chromium.unlink()
    chromium.symlink_to(untouched)
    assert module.publish(root, "#445566")
    assert untouched.read_text() == "{}"
