"""Cold PDF reads use the owner's session and preserve Storage error semantics."""

import logging
from uuid import UUID, uuid4

import httpx
import pytest

from mew_api.pdfs.store import SupabasePdfStore, storage_path
from mew_api.supabase_rest import StoreError


def reader(
    response: httpx.Response, *, has_metadata: bool = True
) -> tuple[SupabasePdfStore, list[httpx.Request], UUID]:
    pdf_id = uuid4()
    requests: list[httpx.Request] = []

    def handle(request: httpx.Request) -> httpx.Response:
        requests.append(request)
        if request.url.path == "/rest/v1/notebook_pdfs":
            rows = [{"storage_path": storage_path("user_owner", pdf_id)}] if has_metadata else []
            return httpx.Response(200, json=rows)
        return response

    client = httpx.Client(transport=httpx.MockTransport(handle))
    store = SupabasePdfStore(
        "https://example.supabase.co",
        api_key="public-key",
        user_token="owner-session",
        client=client,
    )
    return store, requests, pdf_id


def test_cold_download_keeps_the_owner_filter_and_session() -> None:
    store, requests, pdf_id = reader(httpx.Response(200, content=b"%PDF-test"))
    assert store.data("user_owner", pdf_id) == b"%PDF-test"
    assert requests[0].url.params["user_id"] == "eq.user_owner"
    assert requests[0].url.params["id"] == f"eq.{pdf_id}"
    assert requests[1].url.path == f"/storage/v1/object/authenticated/pdfs/user_owner/{pdf_id}.pdf"
    assert all(request.headers["Authorization"] == "Bearer owner-session" for request in requests)
    assert all(request.headers["apikey"] == "public-key" for request in requests)


@pytest.mark.parametrize("code", ["NoSuchKey", "not_found"])
@pytest.mark.parametrize("field", ["code", "error"])
def test_only_a_missing_object_is_missing(code: str, field: str) -> None:
    store, _, pdf_id = reader(
        httpx.Response(400, json={field: code, "message": "Object not found"})
    )
    assert store.data("user_owner", pdf_id) is None


@pytest.mark.parametrize(
    "code", ["InvalidJWT", "Invalid JWT", "AccessDenied", "unauthorized", "Unauthorized"]
)
@pytest.mark.parametrize("field", ["code", "error"])
def test_storage_auth_errors_do_not_become_missing_pdfs(code: str, field: str) -> None:
    store, _, pdf_id = reader(httpx.Response(400, json={field: code, "message": "private detail"}))
    with pytest.raises(PermissionError):
        store.data("user_owner", pdf_id)


@pytest.mark.parametrize(
    "payload",
    [
        {"code": "InternalError", "message": "private detail"},
        {"code": "InvalidKey"},
        [],
        {"code": {"unexpected": True}},
    ],
)
def test_unexpected_storage_failures_are_unavailable_not_missing(
    payload: object, caplog: pytest.LogCaptureFixture
) -> None:
    store, _, pdf_id = reader(httpx.Response(400, json=payload))
    with caplog.at_level(logging.WARNING), pytest.raises(StoreError):
        store.data("user_owner", pdf_id)
    assert "private detail" not in caplog.text


def test_invalid_error_json_is_unavailable() -> None:
    store, _, pdf_id = reader(httpx.Response(400, text="upstream unavailable"))
    with pytest.raises(StoreError):
        store.data("user_owner", pdf_id)


def test_invisible_metadata_never_fetches_storage_bytes() -> None:
    store, requests, pdf_id = reader(httpx.Response(200, content=b"%PDF-test"), has_metadata=False)
    assert store.data("user_owner", pdf_id) is None
    assert len(requests) == 1


def test_http_404_is_still_missing() -> None:
    store, _, pdf_id = reader(httpx.Response(404, json={"code": "NoSuchKey"}))
    assert store.data("user_owner", pdf_id) is None
