import json
import sys
from pathlib import Path

from jinja2 import Environment, FileSystemLoader


ROOT = Path(__file__).parents[1]
sys.path.insert(0, str(ROOT))
import generate  # noqa: E402


def load_protocol():
    with (ROOT / "protocol.json").open(encoding="utf-8") as handle:
        return json.load(handle)


def render_typescript(protocol):
    env = Environment(loader=FileSystemLoader(str(ROOT / "templates")))
    env.filters["snake_to_camel"] = generate.snake_to_camel
    env.filters["snake_case"] = generate.snake_case
    env.filters["ts_type"] = generate.ts_type
    fields = protocol["event"]["fields"]
    return env.get_template("types.ts.j2").render(
        fields=fields,
        required=[name for name, value in fields.items() if value.get("required")],
        optional=[name for name, value in fields.items() if not value.get("required")],
        methods=protocol["methods"],
        daemon=protocol["daemon"],
    )


def test_protocol_declares_event_v2_wire_fields():
    fields = load_protocol()["event"]["fields"]
    required = {name for name, value in fields.items() if value.get("required")}

    assert {
        "event_id",
        "session_id",
        "project_id",
        "sequence",
        "utc_timestamp",
        "source",
        "kind",
        "severity",
        "monotonic_ns",
        "payload",
        "payload_version",
        "envelope_version",
        "schema_version",
        "correlation_ids",
        "classification",
    } <= required
    assert {"previous_hash", "current_hash"} <= fields.keys()
    assert not required.intersection({"previous_hash", "current_hash"})


def test_generated_types_use_snake_case_event_keys():
    rendered = render_typescript(load_protocol())

    for field in (
        "event_id",
        "session_id",
        "project_id",
        "utc_timestamp",
        "payload_version",
        "envelope_version",
        "schema_version",
        "correlation_ids",
    ):
        assert f"  {field}:" in rendered
    assert "eventId:" not in rendered
    assert "utcTimestamp:" not in rendered


def test_generated_clients_import_generated_types():
    assert 'import { EventV2, DAEMON_URL } from "./types.js";' in (ROOT / "templates/client.ts.j2").read_text()
    assert "from ._types import DAEMON_URL, EventV2" in (ROOT / "templates/client.py.j2").read_text()


def test_emit_methods_keep_rpc_names_and_nested_params():
    methods = load_protocol()["methods"]
    assert set(methods) == {"session.start", "session.stop", "event.emit", "event.emit_batch", "daemon.status"}

    for template_name in ("client.ts.j2", "client.py.j2", "client.go.j2"):
        template = (ROOT / "templates" / template_name).read_text()
        assert "event.emit" in template
        assert "event.emit_batch" in template
        assert "event" in template
        assert "events" in template
