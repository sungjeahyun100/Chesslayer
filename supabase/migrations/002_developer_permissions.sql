-- Developer privileges are server-owned, not a client preference.
create table public.developer_permissions (
  user_id uuid primary key references auth.users(id) on delete cascade
);
alter table public.developer_permissions enable row level security;
revoke all on public.developer_permissions from public, anon, authenticated;
grant select on public.developer_permissions to authenticated;
create policy "Read own developer permission" on public.developer_permissions
  for select to authenticated using ((select auth.uid()) = user_id);

-- Keep existing ownership policies; add an independent restriction on marked
-- developer saves, including the SECURITY INVOKER guest migration RPC.
create policy "Restrict developer campaigns" on public.user_runs
  as restrictive for all to authenticated
  using (true)
  with check (not developer_run or exists (
    select 1 from public.developer_permissions where user_id = (select auth.uid())
  ));
create policy "Restrict developer formations" on public.user_profiles
  as restrictive for all to authenticated
  using (true)
  with check (
    coalesce(state_json::jsonb #>> '{starting_position,developer_modified}', 'false') <> 'true'
    or exists (select 1 from public.developer_permissions where user_id = (select auth.uid()))
  );
-- Grant the actual owner's UUID separately in the deployment database.
-- This is not an anti-cheat system: regular game snapshots remain client-authored.
