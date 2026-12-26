"""Поставщик PO-токенов для yt-dlp: спрашивает их по HTTP у сервера bgutil.

Свой, а не плагин из пакета bgutil-ytdlp-pot-provider: тот под GPL-3.0 и загружался бы в процесс
загрузчика, а с лицензией DalyWave это несовместимо. Сервер bgutil остаётся отдельной программой:
контейнер `pot` или процесс под Deno (`pot.PotServer`).

Адрес сервера — extractor-args `youtubepot-dalywave:base_url=…`; без него токены не запрашиваются.
Подключается импортом модуля: yt-dlp ищет поставщиков в общем реестре.
"""

from __future__ import annotations

import json
from typing import Any

import yt_dlp  # noqa: F401 — реестр поставщиков собирается вместе с пакетом
from yt_dlp.extractor.youtube.pot.provider import (
    ExternalRequestFeature,
    PoTokenContext,
    PoTokenProvider,
    PoTokenProviderError,
    PoTokenProviderRejectedRequest,
    PoTokenRequest,
    PoTokenResponse,
    register_provider,
)
from yt_dlp.extractor.youtube.pot.utils import WEBPO_CLIENTS, get_webpo_content_binding
from yt_dlp.networking import Request
from yt_dlp.networking.exceptions import HTTPError, RequestError

ARGS_KEY = "youtubepot-dalywave"
# Первый токен после запуска сервера считается несколько секунд, дальше — доли секунды
TIMEOUT_S = 30.0


@register_provider
class DalyWavePTP(PoTokenProvider):
    PROVIDER_VERSION = "1.0.0"
    BUG_REPORT_LOCATION = "https://github.com/dalyhq/dalywave/issues"
    _SUPPORTED_CLIENTS = WEBPO_CLIENTS
    _SUPPORTED_CONTEXTS = (PoTokenContext.GVS, PoTokenContext.PLAYER, PoTokenContext.SUBS)
    # YouTube спрашивает сам сервер — с тем же прокси и адресом, что у yt-dlp
    _SUPPORTED_EXTERNAL_REQUEST_FEATURES = tuple(ExternalRequestFeature)

    @property
    def base_url(self) -> str | None:
        value = self._configuration_arg("base_url", [""], casesense=True)[0]
        return value.rstrip("/") or None

    def is_available(self) -> bool:
        return self.base_url is not None

    def _real_request_pot(self, request: PoTokenRequest) -> PoTokenResponse:
        binding, _ = get_webpo_content_binding(request)
        if not binding:
            raise PoTokenProviderRejectedRequest("нет данных, к которым привязать токен")
        body: dict[str, Any] = {
            "content_binding": binding,
            "bypass_cache": request.bypass_cache,
            "innertube_context": request.innertube_context,
            "proxy": request.request_proxy,
            "source_address": request.request_source_address,
            "disable_tls_verification": not request.request_verify_tls,
        }
        try:
            with self._request_webpage(
                Request(
                    f"{self.base_url}/get_pot",
                    data=json.dumps(body).encode(),
                    headers={"Content-Type": "application/json"},
                    # Сервер свой и рядом: прокси для YouTube к нему не относится
                    proxies={"all": None},
                    extensions={"timeout": TIMEOUT_S},
                ),
                note=f"PO-токен: {request.context.value}",
            ) as response:
                token = json.load(response).get("poToken")
        except HTTPError as e:
            raise PoTokenProviderError(f"сервер PO-токенов: HTTP {e.status}") from e
        except (RequestError, ValueError) as e:
            raise PoTokenProviderError(f"сервер PO-токенов не ответил: {e}") from e
        if not token:
            raise PoTokenProviderError("сервер PO-токенов не дал токен")
        return PoTokenResponse(po_token=token)
