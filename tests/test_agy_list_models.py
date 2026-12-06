from __future__ import annotations

from types import SimpleNamespace

import agy_list_models as list_models


def model(name: str, actions: list[str], display: str = "") -> SimpleNamespace:
    return SimpleNamespace(name=name, supported_actions=actions, display_name=display)


def test_model_rows_keep_gemini_text_models_sorted() -> None:
    rows = list_models.model_rows(
        [
            model("models/gemini-b", ["generateContent"], "Gemini B"),
            model("models/gemini-a", ["generateContent", "countTokens"]),
            model("models/gemini-embed", ["embedContent"]),
            model("models/imagen-4", ["generateContent"]),
        ]
    )
    assert rows == [["gemini-a", "gemini-a"], ["gemini-b", "Gemini B"]]


def test_client_options_only_when_base_url_is_set() -> None:
    assert list_models.client_options({}) == {}
    url = {list_models.BASE_URL_ENV: "http://127.0.0.1:9"}
    assert list_models.client_options(url) == {
        "http_options": {"base_url": "http://127.0.0.1:9"}
    }
    assert callable(list_models.main)
