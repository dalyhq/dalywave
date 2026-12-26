"""Свой поставщик PO-токенов: yt-dlp его видит, а сервер получает всё нужное."""

import json
import threading
from http.server import BaseHTTPRequestHandler, HTTPServer
from typing import Any

import pytest
import yt_dlp
from yt_dlp.extractor.youtube.pot._registry import _pot_providers
from yt_dlp.extractor.youtube.pot.provider import (
    PoTokenContext,
    PoTokenProviderError,
    PoTokenProviderRejectedRequest,
    PoTokenRequest,
)

from dalywave_fetcher.pot_provider import DalyWavePTP


class _Logger:
    def __getattr__(self, _name: str) -> Any:
        return lambda *a, **k: None


@pytest.fixture
def server():
    seen: list[dict[str, Any]] = []
    answer: dict[str, Any] = {"status": 200, "body": {"poToken": "tok"}}

    class Handler(BaseHTTPRequestHandler):
        def do_POST(self) -> None:
            body = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
            seen.append({"path": self.path, "body": body})
            data = json.dumps(answer["body"]).encode()
            self.send_response(answer["status"])
            self.send_header("Content-Length", str(len(data)))
            self.end_headers()
            self.wfile.write(data)

        def log_message(self, *args: Any) -> None:
            pass

    http = HTTPServer(("127.0.0.1", 0), Handler)
    threading.Thread(target=http.serve_forever, daemon=True).start()
    yield f"http://127.0.0.1:{http.server_port}", seen, answer
    http.shutdown()


def provider(base_url: str | None) -> DalyWavePTP:
    ie = yt_dlp.YoutubeDL({"quiet": True}).get_info_extractor("Youtube")
    settings = {"base_url": [base_url]} if base_url else {}
    return DalyWavePTP(ie, _Logger(), settings)  # type: ignore[arg-type]


def request(client: str = "MWEB", **kwargs: Any) -> PoTokenRequest:
    return PoTokenRequest(
        context=PoTokenContext.GVS,
        innertube_context={"client": {"clientName": client}},
        visitor_data="visitor",
        video_id="video",
        **kwargs,
    )


def test_registered_under_the_key_the_downloader_uses() -> None:
    assert _pot_providers.value["DalyWave"] is DalyWavePTP


def test_token_comes_from_the_server(server) -> None:
    url, seen, _ = server
    pot = provider(url + "/")
    response = pot.request_pot(request(request_proxy="socks5://proxy:1080", bypass_cache=True))
    assert response.po_token == "tok"
    assert seen[0]["path"] == "/get_pot"
    body = seen[0]["body"]
    assert body["content_binding"] == "visitor"
    assert body["proxy"] == "socks5://proxy:1080"
    assert body["bypass_cache"] is True
    assert body["disable_tls_verification"] is False


def test_errors_are_errors_of_the_provider(server) -> None:
    url, _, answer = server
    answer["status"] = 500
    with pytest.raises(PoTokenProviderError, match="HTTP 500"):
        provider(url).request_pot(request())
    answer.update(status=200, body={})
    with pytest.raises(PoTokenProviderError, match="не дал токен"):
        provider(url).request_pot(request())


def test_without_an_address_or_for_other_clients_nothing_is_asked(server) -> None:
    url, seen, _ = server
    with pytest.raises(PoTokenProviderRejectedRequest):
        provider(None).request_pot(request())
    with pytest.raises(PoTokenProviderRejectedRequest):
        provider(url).request_pot(request("ANDROID"))
    assert not seen
