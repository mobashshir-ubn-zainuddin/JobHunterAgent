begin;
set local role authenticated;
select set_config('request.jwt.claims','{"sub":"11111111-1111-4111-8111-111111111111","role":"authenticated"}',true);
insert into public.jh_profiles(full_name,college,graduation_year,degree,branch,preferred_role,experience_months) values ('Account A','Test',2026,'BS','CS','Developer',0);
do $$ begin if (public.jh_account()->'profile'->>'full_name') is distinct from 'Account A' then raise exception 'Owner could not read profile'; end if; end $$;
select set_config('request.jwt.claims','{"sub":"22222222-2222-4222-8222-222222222222","role":"authenticated"}',true);
do $$ begin
    if exists(select from public.jh_profiles) or (public.jh_account()->'profile') <> 'null'::jsonb then raise exception 'Unexpected visible rows'; end if;
    update public.jh_profiles set full_name='Other';
    if found then raise exception 'Unexpected update'; end if;
    begin
       insert into public.jh_profiles values ('11111111-1111-4111-8111-111111111111','Other','Test',2026,'BS','CS','Developer',0);
       raise exception 'Forged write';
    exception when insufficient_privilege then null;
    end;
end $$;
select 'owner read, foreign read, update, forged insert checks passed' as result;
rollback;
