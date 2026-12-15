# JobHunter HTTP API

[Setup](../README.md) · [Design](architecture.md)

The local server listens at `http://127.0.0.1:8787`. The website, stylesheet and JavaScript are served at `/`, `/app.css`, `/app.js` and `/account.js`. All data endpoints use `/api`.

- Use `127.0.0.1:8787` or `localhost:8787` as Host. An Origin header, if present, must exactly match the HTTP origin. Cross-origin access is disabled.
- Send `X-JobHunter: 1` on every write, including previews. This header is a browser request check. It is not a password.
- Login sets an HttpOnly, SameSite=Strict `jh_session` cookie. All routes except the five `/api/auth/*` **POST** routes require it. After login send `X-JobHunter-Account` with the returned `user.id` on every private request except `GET /api/auth/session`. Verify the response header of the same name. It is an account consistency check. Only Supabase can establish the identity.
- Send JSON as `application/json` with a 32 KiB request limit unless noted. Empty commands can send `{}`. Auth POST bodies have a 4 KiB limit. Résumé bytes have a 5 MiB limit. The email endpoint accepts raw bytes up to 2,000,000 bytes.
- Successful calls return HTTP 200 with JSON except for the résumé download. Domain errors use `{"error":"message"}`. Framework-level validation can return plain text. Local job timestamps are Unix seconds. Storage uses an ISO timestamp.

## Quick reference

| Method | Path | Effect |
| --- | --- | --- |
| POST | `/api/auth/signup` | Send email and password, expect verification_required |
| POST | `/api/auth/resend` | Send email to request another link |
| POST | `/api/auth/verify` | Exchange token_hash from the link for confirmation, then sign in separately |
| POST | `/api/auth/login` | Send email and password, receive user.id and user.email plus the session cookie |
| GET | `/api/auth/session` | Restore and check the current user using the cookie |
| POST | `/api/auth/logout` | Remove this session, expire the cookie and request local token revocation |
| GET | `/api/profile` | Read user, profile or null, and résumé metadata or null |
| PUT | `/api/profile` | Upsert the seven fields below and return user and profile |
| GET | `/api/resume` | Download the private attachment |
| PUT | `/api/resume` | Upload or replace raw binary bytes. Returns mime and size |
| DELETE | `/api/resume` | Remove the current account’s file |
| GET | `/api/status` | Read preferences, enabled services, last mailbox pass and task counts |
| GET | `/api/jobs` | Read a filtered page of up to 40 jobs |
| POST | `/api/jobs` | Validate and add a listing or report a duplicate |
| PATCH | `/api/jobs/{id}` | Change bookmark or state |
| PUT | `/api/preferences` | Replace all preference fields and recalculate scores |
| POST | `/api/email/preview` | Parse an original alert without saving or sending |
| POST | `/api/sync` | Request an asynchronous inbox pass |
| POST | `/api/preview/exit` | Hide the sample dataset |

## Registration and profile

Use an `@gmail.com` address and a separate JobHunter password of at least 10 characters and no more than 72 UTF-8 bytes. The page reads `#confirm=…` from the email link, immediately removes the fragment from the address bar and submits the hash only when the user confirms. Never log these values. The verification endpoint never issues a JobHunter cookie.

Example PUT body for a profile follows.

```json
{
  "full_name": "Example Candidate",
  "college": "Example College",
  "graduation_year": 2027,
  "degree": "B.Tech",
  "branch": "Computer Science",
  "preferred_role": "Backend Engineer",
  "experience_months": 0
}
```

All fields are required. Maximum character counts are 100 for name, 180 for college, 80 for degree, 100 for branch and 120 for role. Years range from 1950 through 2100 and months from 0 through 960. Unknown fields, including a supplied user_id, are rejected. The role seeds matching until the user edits roles independently. Send file bytes separately as `application/octet-stream`. The server checks PDF or DOCX structure. The server selects the object path. No filename or URL is accepted.

## Read the workspace

Use these PowerShell examples in the same console. Enter your JobHunter credentials in the prompt and log out when finished.

```powershell
$base = 'http://127.0.0.1:8787/api'
$headers = @{ 'X-JobHunter' = '1' }
$credential = Get-Credential -Message 'Sign in to JobHunter with your Gmail address and JobHunter password'
try {
    $payload = @{email=$credential.UserName; password=$credential.GetNetworkCredential().Password} | ConvertTo-Json
    $login = Invoke-RestMethod "$base/auth/login" -Method Post -Headers $headers -SessionVariable session -ContentType 'application/json' -Body $payload
} finally {
    Remove-Variable credential, payload -ErrorAction SilentlyContinue
}
$headers['X-JobHunter-Account'] = $login.user.id
$status = Invoke-RestMethod "$base/status" -WebSession $session -Headers $headers
$status.services
$page = Invoke-RestMethod "$base/jobs?view=inbox&remote=true&sort=match&threshold=70" -WebSession $session -Headers $headers
$page.items | Select-Object id, source, state, @{Name='title'; Expression={$_.job.title}}
```

### GET /api/status

```json
{
  "preferences": {
    "roles": "Developer, Backend",
    "skills": "Rust, PostgreSQL",
    "locations": "Remote, India",
    "minimum": 70,
    "telegram": true,
    "whatsapp": false
  },
  "services": {
    "mailbox": true,
    "telegram": true,
    "whatsapp": false,
    "models": ["OpenRouter", "Groq", "Magnitude"],
    "interval_minutes": 15
  },
  "sync": {
    "running": false,
    "time": 1797350400,
    "scanned": 2,
    "added": 1,
    "unmatched": 0
  },
  "tasks": [
    {"channel": "telegram", "status": "accepted", "count": 1, "problem": null}
  ]
}
```

This example shows a configured installation. Service flags indicate configuration presence, not successful authentication. Models are listed in attempted order. `sync` starts with only `running` and may return `error` on failure. `unmatched` counts skipped or unparseable messages. A duplicate job does not count as added.

Tasks are grouped by `channel` (`review`, `telegram` or `whatsapp`) and `status` (`pending`, `accepted` or `failed`). Canceled tasks are omitted. `problem` is a representative error label. The status endpoint does not expose credentials.

### GET /api/jobs

| Query parameter | Default | Meaning |
| --- | --- | --- |
| `view` | `inbox` | `inbox`, `saved`, `applied` or `archived` |
| `q` | empty | Case-insensitive substring across role, company, location, description, kind and salary using SQLite lowercasing |
| `source` | empty | `LinkedIn`, `Wellfound` or `Manual` |
| `kind` | empty | Exact job type, e.g. `Internship` or `Full-time` |
| `remote` | `false` | When true, location must contain “remote” |
| `threshold` | `0` | Minimum displayed score, normally 0–100. Does not change alert settings. |
| `sort` | `latest` | `match` sorts by descending score, then recency. Other values use newest first. |
| `offset` | `0` | Nonnegative record offset. Increment by 40 for each page. |

The response includes `preview`, `counts`, `total` and `items`. Counts cover the entire current dataset. Total applies all query filters. Saved and applied counts can overlap. Example of one item in `items` follows.

```json
{
  "id": 13,
  "source": "Manual",
  "added": 1797350400,
  "saved": false,
  "state": "inbox",
  "job": {
    "title": "Backend Developer",
    "company": "Example",
    "location": "Remote",
    "kind": "Full-time",
    "salary": "",
    "description": "Maintain Rust services.",
    "url": "https://example.com/jobs/123"
  },
  "fit": {
    "score": 85,
    "skills": ["Rust"],
    "reason": "The title matches “Developer”. Remote fits your location preferences. Skills in common include Rust."
  },
  "note": null,
  "provider": null
}
```

## Add and track a job

**Side effects.** The following examples write to the current workspace. Adding a new real job hides samples and may trigger enabled notification and model providers. Substitute an actual posting you want to track. Numerical IDs in responses are illustrative.

### POST /api/jobs

Required JSON strings are `title`, `company` and `url`. Optional strings are `location`, `kind`, `salary` and `description`. Unknown fields are rejected. The server trims short text, limits title to 140 characters, company to 100, location to 120, kind to 40, salary to 80 and description to 6,000. If kind is missing and the title contains “intern”, it infers `Internship`. Generic links must use HTTPS and contain a domain without embedded credentials. Known source links are canonicalized.

```powershell
$job = @{
    title = 'Backend Developer'
    company = 'Example'
    url = 'https://example.com/jobs/123'
    location = 'Remote'
    kind = 'Full-time'
    description = 'Maintain Rust services.'
} | ConvertTo-Json
$created = Invoke-RestMethod "$base/jobs" -Method Post -WebSession $session -Headers $headers -ContentType 'application/json' -Body $job
$created
```

A new entry returns `{"id":13,"duplicate":false}`. A duplicate returns `{"id":null,"duplicate":true}` and does not queue additional tasks. A recognized platform job ID is unique across slugs and tracking links. Cross-platform roles are separate records.

### PATCH /api/jobs/{id}

Send one or both fields. `saved` accepts a boolean. `state` accepts `inbox`, `applied` or `archived`. A successful response is `{"updated":true}`. The application button opens the URL in the browser. This endpoint only updates local tracking.

```powershell
if ($created.id) {
    $change = @{ saved = $true; state = 'applied' } | ConvertTo-Json
    Invoke-RestMethod "$base/jobs/$($created.id)" -Method Patch -WebSession $session -Headers $headers -ContentType 'application/json' -Body $change
}
```

### PUT /api/preferences

Send the complete `preferences` object from the status response. There are three comma-separated strings, each with up to 30 nonempty terms and 500 UTF-8 bytes, two channel booleans and an integer minimum from 0 to 100. The response echoes the saved preferences. All jobs are rescored. This operation does not backfill alerts.

```powershell
$p = (Invoke-RestMethod "$base/status" -WebSession $session -Headers $headers).preferences
$p.minimum = 80
Invoke-RestMethod "$base/preferences" -Method Put -WebSession $session -Headers $headers -ContentType 'application/json' -Body ($p | ConvertTo-Json)
```

## Email and sync

### POST /api/email/preview

Pass raw email bytes with content type `message/rfc822`. This endpoint returns `{"jobs":[...]}` with zero to 60 listing objects. After the Auth check it parses locally without writing jobs. Inspect the results, then submit only approved records to `POST /api/jobs`.

```powershell
$preview = Invoke-RestMethod "$base/email/preview" -Method Post -WebSession $session -Headers $headers -ContentType 'message/rfc822' -InFile '.\alert.eml'
$preview.jobs | Select-Object title, company, location, url
```

### POST /api/sync

Returns `{"queued":true}` for a configured inbox. Concurrent requests may share a pass. Poll `GET /api/status` to see the new report. If no inbox is configured, expect HTTP 409.

```powershell
Invoke-RestMethod "$base/sync" -Method Post -WebSession $session -Headers $headers -ContentType 'application/json' -Body '{}'
```

### POST /api/preview/exit

Pass an empty object. Returns `{"preview":false}`. This hides the samples even when no real listings exist. Repeating the call is safe. There is no endpoint to re-enable them.

## End the session

```powershell
Invoke-RestMethod "$base/auth/logout" -Method Post -WebSession $session -Headers $headers
Remove-Variable headers, session, login
```

## Error handling

| HTTP status | Meaning |
| --- | --- |
| 400 | Invalid URL, state, preferences, query string or malformed request |
| 401 | Missing, expired, unverified or mismatched identity |
| 403 | Host, Origin or required request header failed validation |
| 404 | Job ID or route does not exist |
| 409 | Inbox sync requested without a configured mailbox |
| 413 | Request body exceeds its limit |
| 415 / 422 | JSON content type or shape mismatch |
| 429 | Authentication attempt limit reached |
| 502 / 503 | Account service unavailable or email confirmation misconfigured |
| 500 | Storage or server task failure |

Notification, mailbox and model failures are asynchronous and appear under `sync` or `tasks` in status. They do not roll back a committed job.

## Outbound protocol reference

| Destination | Operation |
| --- | --- |
| Supabase | Auth signup, resend, verify, password grant, user and logout. PostgREST jh_account RPC and jh_profiles upsert. Private Storage object read, upsert and delete. |
| Resend | Supabase Auth submits confirmation mail over SMTP after configuration |
| Configured mailbox | IMAP over implicit TLS port 993, LOGIN, EXAMINE, UID SEARCH, UID FETCH, LOGOUT |
| [Telegram](https://core.telegram.org/bots/api#sendmessage) | `POST https://api.telegram.org/bot{token}/sendMessage` |
| [WhatsApp Cloud](https://developers.facebook.com/docs/whatsapp/cloud-api/reference/messages) | `POST https://graph.facebook.com/{version}/{phone_id}/messages` with bearer authorization and plain text |
| [OpenRouter](https://openrouter.ai/openrouter/free) | `POST https://openrouter.ai/api/v1/chat/completions` using `openrouter/free` |
| [Groq](https://console.groq.com/docs/openai) | `POST https://api.groq.com/openai/v1/chat/completions` using the configured model |
| [Magnitude](https://github.com/magnitudedev/magnitude/blob/main/docs/api/overview.mdx) | `GET http://127.0.0.1:10100/inference/v1/models` for automatic selection, then `POST http://127.0.0.1:10100/inference/v1/chat/completions` |

No public webhook is required. The browser never needs to receive these service keys.
