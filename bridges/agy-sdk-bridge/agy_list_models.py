from __future__ import annotations

import json
import os
import sys
from typing import Any

BASE_URL_ENV = "MALVIN_AGY_BASE_URL"
GENERATE_ACTION = "generateContent"
MODEL_PREFIX = "models/"
FAMILY_PREFIX = "gemini"


def model_rows(models: list[Any]) -> list[list[str]]:
    rows = []
    for model in models:
        name = str(getattr(model, "name", "") or "").removeprefix(MODEL_PREFIX)
        actions = getattr(model, "supported_actions", None) or []
        if not name.startswith(FAMILY_PREFIX) or GENERATE_ACTION not in actions:
            continue
        rows.append([name, str(getattr(model, "display_name", "") or name)])
    return sorted(rows)


def client_options(env: dict[str, str]) -> dict[str, Any]:
    base_url = env.get(BASE_URL_ENV)
    return {"http_options": {"base_url": base_url}} if base_url else {}


def main() -> int:
    from google import genai

    try:
        client = genai.Client(**client_options(dict(os.environ)))
        rows = model_rows(list(client.models.list()))
    except (ValueError, OSError, RuntimeError, genai.errors.APIError) as error:
        sys.stderr.write(f"{error}\n")
        return 1
    sys.stdout.write(json.dumps(rows) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
