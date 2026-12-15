# Account setup and email verification

[JobHunter](../README.md) · [Local API](api.md) · [System design](architecture.md)

This installation uses the [JobHunter project in Mumbai](https://supabase.com/dashboard/project/pwitxjjznjtrqbipuveg) in mobashshir-ubn-zainuddin’s Org. Its profile table and private bucket are provisioned. The local `.env` already contains this project's URL and publishable key. **Resend delivery still needs a verified sender and SMTP configuration.** Do not overwrite existing local settings.

## 1. Connect a fresh installation

Skip this section on the configured computer. For an empty Supabase project, run [the migration](../supabase/migrations/20261215180126_private_jobhunter_profiles.sql) once using the project's SQL editor. Do not replay it on the provisioned project. The [isolation test](../supabase/tests/profile_isolation.sql) runs in one transaction and rolls back. Run it as one complete script with permission to set the authenticated role.

Copy `.env.example` to `.env` only if the file is missing. Set `SUPABASE_URL` to the project HTTPS origin with no trailing slash and `SUPABASE_PUBLISHABLE_KEY` to its `sb_publishable_…` value. The running service needs no database password, service role, management token or Resend key. Keep `.env` private.

## 2. Enable Resend for confirmation links

Supabase Auth generates and verifies the single-use token. Resend delivers the message over SMTP. [Supabase's built-in mailer restricts recipients](https://supabase.com/docs/guides/auth/auth-smtp). An existing domain verified in Resend is needed for general delivery. Check sender eligibility and free quotas before enabling a service.

1. Follow [Resend’s Supabase SMTP setup](https://resend.com/docs/send-with-supabase-smtp). Verify your sending domain, choose a sender on that domain and create a sending key. Disable email link tracking for confirmation messages.
2. Choose the script or dashboard method below. Both change only the selected project’s Auth configuration.
3. Open the app on the computer running JobHunter. Register with a Gmail inbox you control. Confirm the message comes from the configured sender and points to `http://127.0.0.1:8787/#confirm=…`. Open it on this computer and click **Verify email**. The app removes the fragment from browser history before submitting the hash. Never share a link or paste it into chat.

### PowerShell setup

From the repository root run the command with your real verified sender. The default project is JobHunter in Mumbai. For another project explicitly pass `-ProjectRef`. The script prompts privately for a [Supabase personal access token](https://supabase.com/dashboard/account/tokens) and the Resend key. It changes the local site URL, confirmation template and SMTP details, then reads back the configuration. Revoke a temporary personal access token after use. A successful readback does not establish inbox delivery.

```powershell
.\tools\configure-resend.ps1 -Sender 'jobs@your-verified-domain.example'
```

### Dashboard setup without a management token

In the JobHunter project open **Authentication**. Enable email/password signup and require **Confirm email**. Set Site URL to `http://127.0.0.1:8787/`. Under [email templates](https://supabase.com/docs/guides/auth/auth-email-templates), replace the Confirm signup body with [confirmation.html](../supabase/confirmation.html). Set the subject to **Verify your JobHunter email**. Enable custom SMTP with host `smtp.resend.com`, port `465`, username `resend`, password equal to your sending API key, sender name JobHunter and your verified sending address. Save and test the link. If mail fails, check the project's Auth logs and Resend delivery status. Request a fresh link from the sign-in screen after correcting settings.

## 3. First login and later edits

Choose **Create an account**. Use an `@gmail.com` address and a new JobHunter password of at least 10 characters, up to 72 UTF-8 bytes. Never enter your Google password. Confirmation and sign-in are separate steps. There is no Google OAuth or automatic Gmail inbox access.

After the first verified login, supply your name, college, graduation year, degree, branch, preferred role and total experience in months. Enter zero for no experience. The role initializes scoring preferences. If you later change matching roles in Preferences, the independent list takes priority. Experience is stored for reference. The résumé is optional. Upload a PDF or DOCX up to 5 MiB. To download, replace or remove it, open **Profile and résumé**. Replacement overwrites the current file. Keep your own original. The application checks the file structure and does no malware scanning or CV extraction.

Sign out on shared computers. Local sessions expire after at most one hour and are lost on restart. A connection to Supabase is required to open private pages. Credentials for the optional mailbox use a separate IMAP app password.

## 4. Bind local automation to one account

The computer owner should copy their verified **Account ID** from **Profile and résumé** into `JOBHUNTER_OWNER_ID` in the existing `.env`. Stop and restart JobHunter. Check **Local agent**. Only that UUID can use configured inbox, Telegram, WhatsApp and model workers. Until an owner is configured, all background connectors stay off. Other accounts can use manual imports, scoring and job tracking. Never assign the first registrant automatically.

## Storage and recovery

- Supabase Auth owns credentials. [Postgres row security](https://supabase.com/docs/guides/database/postgres/row-level-security) limits `jh_profiles` by user ID. [Storage policies](https://supabase.com/docs/guides/storage/security/access-control) limit `jobhunter-resumes` to `<user-id>/cv`. Profile reads return only file metadata.
- Local jobs, preferences and queue history reside in `data/accounts/<user-id>.sqlite3`. The older `data/jobs.sqlite3` is left unassigned. It may contain private history. Keep it backed up, and verify ownership before any manual migration. A second computer shares the hosted profile and résumé, with a separate job history.
- The Postgres update, local preference update and file upload commit separately. Retry a failed operation. A successfully saved profile remains available when an upload fails.
- Keep the server on loopback. Cookies and the local filesystem assume a trusted computer. Never expose this build through a public tunnel. A public deployment would require HTTPS, Secure cookies and separate operational controls.
