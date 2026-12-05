"""Agent tasks (master plan WS-8): a separate free allowance for multi-step Co-pilot / Do it
tasks, apart from the questions. The count lives in Postgres (`agent_task_quota`,
`agent_task_log`), written only through the migration's functions with the secret key. Local
mode keeps the same rules in memory.
"""

import threading
from typing import Protocol
from uuid import UUID, uuid4

from ..supabase_rest import StoreError, SupabaseRest
from . import Allowance


class AgentTasksExceededError(Exception):
    """The learner's free agent tasks are used up."""


class AgentTaskStore(Protocol):
    def reserve(self, user: str, limit: int, unlimited: bool) -> UUID: ...
    def refund(self, task: UUID) -> bool: ...
    def finish(self, task: UUID) -> bool: ...
    def allowance(self, user: str, limit: int) -> Allowance: ...


class MemoryAgentTaskStore:
    """Local mode: the same rules, in this process."""

    def __init__(self) -> None:
        self._used: dict[str, tuple[int, bool]] = {}
        self._log: dict[UUID, tuple[str, str]] = {}
        self._lock = threading.Lock()

    def reserve(self, user: str, limit: int, unlimited: bool) -> UUID:
        with self._lock:
            used, _ = self._used.get(user, (0, unlimited))
            if not unlimited and used >= limit:
                raise AgentTasksExceededError
            self._used[user] = (used + 1, unlimited)
            task = uuid4()
            self._log[task] = (user, "reserved")
            return task

    def refund(self, task: UUID) -> bool:
        with self._lock:
            entry = self._log.get(task)
            if entry is None or entry[1] != "reserved":
                return False
            user = entry[0]
            used, unlimited = self._used.get(user, (0, False))
            self._used[user] = (max(used - 1, 0), unlimited)
            self._log[task] = (user, "refunded")
            return True

    def finish(self, task: UUID) -> bool:
        with self._lock:
            entry = self._log.get(task)
            if entry is None or entry[1] != "reserved":
                return False
            self._log[task] = (entry[0], "done")
            return True

    def allowance(self, user: str, limit: int) -> Allowance:
        with self._lock:
            used, unlimited = self._used.get(user, (0, False))
            return Allowance(used=used, limit=limit, unlimited=unlimited)


class SupabaseAgentTaskStore(SupabaseRest):
    """The migration's functions, with the secret key (only the API service holds it)."""

    def reserve(self, user: str, limit: int, unlimited: bool) -> UUID:
        response = self.http.post(
            f"{self.base}/rest/v1/rpc/reserve_agent_task",
            headers=self.headers,
            json={"p_user": user, "p_limit": limit, "p_unlimited": unlimited},
        )
        if response.status_code >= 400 and "AGENT_TASKS_EXCEEDED" in response.text:
            raise AgentTasksExceededError
        if response.status_code >= 400:
            raise StoreError(f"reserve failed ({response.status_code})")
        return UUID(str(response.json()))

    def refund(self, task: UUID) -> bool:
        return bool(
            self._request("POST", "/rest/v1/rpc/refund_agent_task", json={"p_id": str(task)}).json()
        )

    def finish(self, task: UUID) -> bool:
        return bool(
            self._request("POST", "/rest/v1/rpc/finish_agent_task", json={"p_id": str(task)}).json()
        )

    def allowance(self, user: str, limit: int) -> Allowance:
        rows = self._get(
            "agent_task_quota", {"user_id": f"eq.{user}", "select": "used,limit_total,unlimited"}
        )
        if not rows:
            return Allowance(used=0, limit=limit, unlimited=False)
        row = rows[0]
        return Allowance(used=int(row["used"]), limit=limit, unlimited=bool(row["unlimited"]))
