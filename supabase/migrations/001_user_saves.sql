create table public.user_profiles (
  user_id uuid primary key references auth.users(id) on delete cascade,
  state_json text not null,
  updated_at timestamptz not null default now()
);
create table public.user_runs (
  user_id uuid not null references auth.users(id) on delete cascade,
  slot text not null check (slot in ('campaign')),
  state_json text not null,
  developer_run boolean not null default false,
  updated_at timestamptz not null default now(),
  primary key (user_id, slot)
);
alter table public.user_profiles enable row level security;
alter table public.user_runs enable row level security;
revoke all on public.user_profiles, public.user_runs from public, anon;
grant select, insert, update, delete on public.user_profiles, public.user_runs to authenticated;
create policy "Own profile" on public.user_profiles for all to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);
create policy "Own campaign" on public.user_runs for all to authenticated
  using ((select auth.uid()) = user_id)
  with check ((select auth.uid()) = user_id);
-- Import both guest slots atomically; never overwrite either remote record.
create function public.migrate_guest_saves(
  expected_user_id uuid, guest_profile text, guest_run text, guest_developer_run boolean
) returns boolean
language plpgsql security invoker set search_path = ''
as $$
begin
  if auth.uid() is null or auth.uid() <> expected_user_id then
    raise exception 'Account changed';
  end if;
  if guest_profile is null and guest_run is null then return false; end if;
  if exists (select 1 from public.user_profiles where user_id = expected_user_id)
    or exists (select 1 from public.user_runs where user_id = expected_user_id and slot = 'campaign') then
    return false;
  end if;
  if guest_profile is not null then
    insert into public.user_profiles (user_id, state_json) values (expected_user_id, guest_profile);
  end if;
  if guest_run is not null then
    insert into public.user_runs (user_id, slot, state_json, developer_run)
      values (expected_user_id, 'campaign', guest_run, coalesce(guest_developer_run, false));
  end if;
  return true;
exception when unique_violation then
  -- Roll back the entire import if another session created the record meanwhile.
  return false;
end;
$$;
revoke all on function public.migrate_guest_saves(uuid, text, text, boolean) from public, anon;
grant execute on function public.migrate_guest_saves(uuid, text, text, boolean) to authenticated;
