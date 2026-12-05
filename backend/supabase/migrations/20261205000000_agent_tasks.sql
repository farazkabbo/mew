-- Agent tasks (master plan WS-8, behind BILLING): a separate free allowance for multi-step
-- Co-pilot / Do it tasks (each is 20–50 model calls), apart from the 8 questions. Same rules as
-- the question quota: the count lives in Postgres; only the API service writes, through these
-- functions (the secret key); a task is reserved before it runs and refunded if it fails before
-- doing anything; reserving is one statement guarded by "used < limit", so parallel requests can
-- never get more than the allowance through. Not applied anywhere yet: apply after the owner's OK.

create table public.agent_task_quota (
  user_id text primary key check (char_length(user_id) between 1 and 200),
  used integer not null default 0 check (used >= 0),
  limit_total integer not null default 3 check (limit_total between 0 and 100000),
  unlimited boolean not null default false,
  updated_at timestamptz not null default now()
);

create table public.agent_task_log (
  id uuid primary key default gen_random_uuid(),
  user_id text not null check (char_length(user_id) between 1 and 200),
  status text not null default 'reserved' check (status in ('reserved', 'done', 'refunded')),
  created_at timestamptz not null default now(),
  finished_at timestamptz
);

create index agent_task_log_user on public.agent_task_log (user_id, created_at desc);

alter table public.agent_task_quota enable row level security;
alter table public.agent_task_log enable row level security;
revoke all on public.agent_task_quota from anon, authenticated;
revoke all on public.agent_task_log from anon, authenticated;

-- A learner may read their own count (for "2 of 3 tasks left"); nobody writes it directly.
create policy "read own agent task quota" on public.agent_task_quota
  for select to authenticated using (user_id = (select auth.jwt() ->> 'sub'));
grant select (user_id, used, limit_total, unlimited) on public.agent_task_quota to authenticated;

create function public.reserve_agent_task(p_user text, p_limit integer, p_unlimited boolean default false)
returns uuid
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_id uuid;
begin
  insert into public.agent_task_quota (user_id, limit_total, unlimited)
  values (p_user, p_limit, p_unlimited)
  on conflict (user_id) do update set unlimited = excluded.unlimited
    where public.agent_task_quota.unlimited is distinct from excluded.unlimited;

  update public.agent_task_quota q
  set used = q.used + 1, updated_at = now()
  where q.user_id = p_user and (q.unlimited or q.used < q.limit_total);
  if not found then
    raise exception 'AGENT_TASKS_EXCEEDED' using errcode = 'P0001';
  end if;

  insert into public.agent_task_log (user_id) values (p_user) returning id into v_id;
  return v_id;
end;
$$;

create function public.refund_agent_task(p_id uuid)
returns boolean
language plpgsql
security definer
set search_path = ''
as $$
declare
  v_user text;
begin
  update public.agent_task_log set status = 'refunded', finished_at = now()
  where id = p_id and status = 'reserved'
  returning user_id into v_user;
  if not found then
    return false;
  end if;
  update public.agent_task_quota set used = greatest(used - 1, 0), updated_at = now()
  where user_id = v_user;
  return true;
end;
$$;

create function public.finish_agent_task(p_id uuid)
returns boolean
language plpgsql
security definer
set search_path = ''
as $$
begin
  update public.agent_task_log set status = 'done', finished_at = now()
  where id = p_id and status = 'reserved';
  return found;
end;
$$;

-- Server only (see 20261114000000_quota_functions_server_only.sql for why both revokes matter).
revoke execute on function public.reserve_agent_task(text, integer, boolean) from public, anon, authenticated;
revoke execute on function public.refund_agent_task(uuid) from public, anon, authenticated;
revoke execute on function public.finish_agent_task(uuid) from public, anon, authenticated;
grant execute on function public.reserve_agent_task(text, integer, boolean) to service_role;
grant execute on function public.refund_agent_task(uuid) to service_role;
grant execute on function public.finish_agent_task(uuid) to service_role;
