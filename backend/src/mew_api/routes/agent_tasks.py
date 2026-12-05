"""Agent tasks (master plan WS-8): the free allowance for multi-step Co-pilot / Do it tasks, for
the Next.js server only (internal secret, like every /v1 route). Local mode keeps the count in
memory.
"""

from collections.abc import Callable
from typing import Annotated
from uuid import UUID

from fastapi import APIRouter, HTTPException, Request, status
from pydantic import BaseModel, ConfigDict, Field, StringConstraints
from pydantic.alias_generators import to_camel

from ..config import Settings
from ..deps import LOCAL_USER_ID, SettingsDep
from ..quota.tasks import AgentTasksExceededError, AgentTaskStore, SupabaseAgentTaskStore
from ..supabase_rest import StoreError

router = APIRouter(prefix="/agent-tasks", tags=["agent-tasks"])

UserId = Annotated[str, StringConstraints(min_length=1, max_length=200, pattern=r"^[A-Za-z0-9_]+$")]


class _Camel(BaseModel):
    model_config = ConfigDict(alias_generator=to_camel, populate_by_name=True, extra="forbid")


class ReserveRequest(_Camel):
    user_id: UserId
    limit: int = Field(ge=0, le=100_000)
    unlimited: bool = False


class Reserved(_Camel):
    task_id: UUID
    remaining: int


class AllowanceOut(_Camel):
    used: int
    limit: int
    unlimited: bool
    remaining: int


class Done(_Camel):
    changed: bool


def _store(request: Request, settings: Settings, user: str | None) -> AgentTaskStore:
    if user == LOCAL_USER_ID or (user is None and settings.is_development):
        store: AgentTaskStore = request.app.state.local_agent_tasks
        return store
    if not settings.supabase_url or settings.supabase_secret_key is None:
        raise HTTPException(status.HTTP_503_SERVICE_UNAVAILABLE, "Quota isn't configured")
    return SupabaseAgentTaskStore(
        settings.supabase_url,
        api_key=settings.supabase_secret_key.get_secret_value(),
        user_token=None,
    )


def _call[T](work: Callable[[], T]) -> T:
    try:
        return work()
    except StoreError:
        raise HTTPException(status.HTTP_502_BAD_GATEWAY, "Quota store failed") from None


@router.post("/reserve")
def reserve(body: ReserveRequest, request: Request, settings: SettingsDep) -> Reserved:
    store = _store(request, settings, body.user_id)
    try:
        task = _call(lambda: store.reserve(body.user_id, body.limit, body.unlimited))
    except AgentTasksExceededError:
        raise HTTPException(status.HTTP_429_TOO_MANY_REQUESTS, "AGENT_TASKS_EXCEEDED") from None
    left = _call(lambda: store.allowance(body.user_id, body.limit))
    return Reserved(task_id=task, remaining=left.remaining)


@router.post("/{task_id}/refund")
def refund(task_id: UUID, request: Request, settings: SettingsDep, user: UserId) -> Done:
    store = _store(request, settings, user)
    return Done(changed=_call(lambda: store.refund(task_id)))


@router.post("/{task_id}/finish")
def finish(task_id: UUID, request: Request, settings: SettingsDep, user: UserId) -> Done:
    store = _store(request, settings, user)
    return Done(changed=_call(lambda: store.finish(task_id)))


@router.get("/allowance")
def allowance(user: UserId, limit: int, request: Request, settings: SettingsDep) -> AllowanceOut:
    store = _store(request, settings, user)
    found = _call(lambda: store.allowance(user, limit))
    return AllowanceOut(
        used=found.used, limit=found.limit, unlimited=found.unlimited, remaining=found.remaining
    )
