"""Agent tasks (WS-8): a separate free allowance, atomic, refunded once, server-only."""

from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import pytest
from fastapi.testclient import TestClient

from mew_api.config import Settings
from mew_api.main import create_app

from .conftest import internal_headers

HEADERS = internal_headers()


@pytest.fixture
def client(settings: Settings) -> TestClient:
    return TestClient(create_app(settings, None))


def test_ten_at_once_get_exactly_three_through(client: TestClient) -> None:
    def reserve(_: int) -> int:
        body = {"userId": "local", "limit": 3}
        code: int = client.post("/v1/agent-tasks/reserve", json=body, headers=HEADERS).status_code
        return code

    with ThreadPoolExecutor(max_workers=10) as pool:
        codes = list(pool.map(reserve, range(10)))
    assert codes.count(200) == 3
    assert codes.count(429) == 7
    left = client.get("/v1/agent-tasks/allowance?user=local&limit=3", headers=HEADERS).json()
    assert left == {"used": 3, "limit": 3, "unlimited": False, "remaining": 0}


def test_tasks_and_questions_are_counted_apart(client: TestClient) -> None:
    client.post("/v1/agent-tasks/reserve", json={"userId": "local", "limit": 3}, headers=HEADERS)
    questions = client.get("/v1/quota/allowance?user=local&limit=8", headers=HEADERS).json()
    assert questions["used"] == 0


def test_a_failed_task_is_refunded_once(client: TestClient) -> None:
    reserved = client.post(
        "/v1/agent-tasks/reserve", json={"userId": "local", "limit": 3}, headers=HEADERS
    ).json()
    assert reserved["remaining"] == 2
    task = reserved["taskId"]

    def refund() -> object:
        return client.post(f"/v1/agent-tasks/{task}/refund?user=local", headers=HEADERS).json()

    assert refund() == {"changed": True}
    assert refund() == {"changed": False}
    finished = client.post(f"/v1/agent-tasks/{task}/finish?user=local", headers=HEADERS).json()
    assert finished == {"changed": False}, "a refunded task can't be finished"
    left = client.get("/v1/agent-tasks/allowance?user=local&limit=3", headers=HEADERS).json()
    assert left["remaining"] == 3


def test_needs_the_internal_secret(client: TestClient) -> None:
    response = client.post("/v1/agent-tasks/reserve", json={"userId": "local", "limit": 3})
    assert response.status_code in (401, 403)


def test_the_functions_are_server_only() -> None:
    sql = (
        Path(__file__).parents[1] / "supabase/migrations/20261205000000_agent_tasks.sql"
    ).read_text(encoding="utf-8")
    for fn in ("reserve_agent_task", "refund_agent_task", "finish_agent_task"):
        assert f"revoke execute on function public.{fn}(" in sql
        assert "from public, anon, authenticated" in sql
    assert "q.used < q.limit_total" in sql, "the guard that makes reserving atomic"
    assert "enable row level security" in sql
