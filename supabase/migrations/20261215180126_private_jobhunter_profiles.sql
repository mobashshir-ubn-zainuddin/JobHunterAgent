create table public.jh_profiles (
  user_id uuid primary key default auth.uid() references auth.users(id) on delete cascade deferrable initially deferred,
  full_name text not null check (char_length(trim(full_name)) between 1 and 100),
  college text not null check (char_length(trim(college)) between 1 and 180),
  graduation_year smallint not null check (graduation_year between 1950 and 2100),
  degree text not null check (char_length(trim(degree)) between 1 and 80),
  branch text not null check (char_length(trim(branch)) between 1 and 100),
  preferred_role text not null check (char_length(trim(preferred_role)) between 1 and 120),
  experience_months smallint not null check (experience_months between 0 and 960)
);
alter table public.jh_profiles enable row level security;
revoke all on public.jh_profiles from public,anon,authenticated;
grant select,insert,update on public.jh_profiles to authenticated;

create policy "Read own profile" on public.jh_profiles for select to authenticated
  using ((select auth.uid()) = user_id);
create policy "Create own profile" on public.jh_profiles for insert to authenticated
  with check ((select auth.uid()) = user_id);
create policy "Edit own profile" on public.jh_profiles for update to authenticated
  using ((select auth.uid()) = user_id) with check ((select auth.uid()) = user_id);

insert into storage.buckets (id,name,public,file_size_limit,allowed_mime_types)
  values ('jobhunter-resumes','jobhunter-resumes',false,5242880,
    array['application/pdf','application/vnd.openxmlformats-officedocument.wordprocessingml.document']);

create policy "Read own CV" on storage.objects for select to authenticated
  using (bucket_id='jobhunter-resumes' and name=(select auth.uid())::text || '/cv');
create policy "Create own CV" on storage.objects for insert to authenticated
  with check (bucket_id='jobhunter-resumes' and name=(select auth.uid())::text || '/cv');
create policy "Replace own CV" on storage.objects for update to authenticated
  using (bucket_id='jobhunter-resumes' and name=(select auth.uid())::text || '/cv')
  with check (bucket_id='jobhunter-resumes' and name=(select auth.uid())::text || '/cv');
create policy "Remove own CV" on storage.objects for delete to authenticated
  using (bucket_id='jobhunter-resumes' and name=(select auth.uid())::text || '/cv');

-- Only this caller's identity and small metadata cross the wire on profile loads.
create function public.jh_account() returns jsonb
language sql stable security invoker set search_path = '' as $$
  select jsonb_build_object(
    'user_id', (select auth.uid()),
    'profile', (select to_jsonb(p) from public.jh_profiles p where p.user_id=(select auth.uid())),
    'resume', (select jsonb_build_object('size',o.metadata->'size','mime',o.metadata->>'mimetype',
                    'updated_at',o.updated_at) from storage.objects o
               where o.bucket_id='jobhunter-resumes' and o.name=(select auth.uid())::text || '/cv')
  );
$$;
revoke all on function public.jh_account() from public,anon;
grant execute on function public.jh_account() to authenticated;
