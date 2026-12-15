# JobHunter system design

[Setup](../README.md) · [API](api.md)

## High-level design

One local Rust process serves separate signed-in accounts. Supabase Auth verifies identity, Postgres stores profiles and private Storage holds résumés. A verified UUID selects the local workspace. [Account setup and verification](accounts.md) covers the trust boundary. LinkedIn and Wellfound generate alerts for searches set up in your signed-in accounts. JobHunter accepts those alerts and manual input. It makes no authenticated requests to either jobs website.

```mermaid
flowchart LR
    LinkedIn[LinkedIn saved search] --> Mail[Alert mailbox]
    Wellfound[Wellfound saved search] --> Mail
    Mail -->|IMAP over TLS| Import[Mail worker]
    User[Local browser] -->|HTTP on loopback| API[Axum API and web assets]
    API <-->|Confirm and check each session| Auth[Supabase Auth]
    Auth -->|Confirmation link via configured SMTP| Resend[Resend]
    API <-->|User token and row policies| Postgres[(Postgres profiles)]
    API <-->|Private user path| Storage[(Supabase Storage)]
    API -->|Manual input or reviewed email| Domain[Normalize, deduplicate and score]
    Import --> Domain
    Domain --> DB[(SQLite per account)]
    API <-->|Listings, settings and activity| DB
    DB --> TG[Telegram worker]
    DB --> WA[WhatsApp worker]
    TG -->|Bot API| Phone[Your phone]
    WA -->|Cloud API service reply| Phone
    DB --> Tips[Application tips worker]
    Tips -->|First configured option| OR[OpenRouter free]
    Tips -->|Second option| G[Groq free plan]
    Tips -->|Local fallback| M[Magnitude on loopback]
    Tips -->|Tip and provider| DB
    User -->|Open original URL| Apply[Review and apply manually]
```

Supabase connectivity is required for account and dashboard requests. Only the explicitly selected owner has mailbox, messaging and model workers. The server owns credentials and sends fixed-format reminders. A model cannot modify a listing, select a recipient, trigger a message, change the score or apply for a job.

## Stack and responsibilities

| Component | Implementation | Why it is here |
| --- | --- | --- |
| HTTP server | Rust 2024, Tokio, Axum, Serde | JSON types and routes. Two async runtime threads handle loopback traffic. |
| Accounts | Supabase Auth, Resend SMTP, PostgREST, private Storage | Confirm email, enforce profile and object ownership, and keep tokens server-side. |
| Persistence | rusqlite, bundled SQLite, WAL | Durable per-account data and transactional work queues without an external service. |
| Email | imap 3.0.0-alpha.15, native-tls, mailparse, scraper | TLS mailbox access, MIME parsing and extraction from downloaded HTML. The IMAP dependency is pinned to a pre-release. |
| Domain | Rust, url | URL parsing, allowlisted alert hosts, job identity and deterministic matching. |
| Notifications and models | reqwest blocking client, native TLS, serde_json | Worker threads with separate timeouts for external I/O. No outbound requests from the browser except links you open. |
| Website | HTML, CSS, JavaScript, inline SVG | Embedded into the executable. Works without a frontend build server, third-party scripts, analytics or remote fonts. |
| Local inference | Separate Magnitude Desktop or CLI process | Keeps model memory outside the agent and delegates hardware-specific choices to the inference engine. |
| Settings | dotenvy and environment variables | Credentials stay on the server. Existing environment variables take precedence over `.env`. |

## Low-level design

### Request and worker boundaries

| Module | Boundary |
| --- | --- |
| [main.rs](../src/main.rs) | Reads configuration, binds the loopback port, initializes storage, creates routes, enforces request checks and starts workers. API database operations run on Tokio's blocking pool. |
| [auth.rs](../src/auth.rs) | Validates login against Supabase, stores short-lived sessions and rejects stale account headers. |
| [profile.rs](../src/profile.rs) | Reads the caller’s profile and file metadata, validates updates, checks file format and manages a private object. |
| [account.js](../web/account.js) | Handles verification, login, profile editing, cross-tab session changes and sign-out. |
| [model.rs](../src/model.rs) | Defines listing and preference types, normalizes fields, removes tracking from known URLs and calculates fit. |
| [mail.rs](../src/mail.rs) | Handles mailbox UIDs, read-only fetches, MIME, HTML anchors and plain-text URLs. Manual email previews share the parser. |
| [db.rs](../src/db.rs) | Initializes the schema, reads filtered pages, writes changes, recalculates scores and queues work. |
| [workers.rs](../src/workers.rs) | Builds enabled providers, claims tasks, sends reminders, manages model cooldowns and records results. |
| [web/app.js](../web/app.js) | Renders cards and the selected role. Uses the HTTP API for all state changes. Refreshes visible pages every 30 seconds while dialogs are closed. |

### Account isolation

Friday Cab’s engineering report, section 3.2, describes a global response cache keyed by a shared login request value before authentication. That project scoped cached writes to caller, method, URL and key, removed the identity read’s key, and added a browser identity check. JobHunter has no identity replay cache. It uses database uniqueness within each account for retryable imports.

1. After signup, the user confirms the link. Confirmation alone creates no local login. The server checks the email, UUID and confirmed state from Supabase Auth before it issues a random browser cookie.
2. On private calls Rust resolves the session and asks Auth for the current user. It compares the browser’s expected account ID, resolves a workspace from the verified UUID and checks session validity again before returning data. Responses use private, no-store caching. Session handles expire within one hour or on restart.
3. The browser verifies the response account and profile owner, rejects stale requests and clears the current workspace on sign-out. Changes are broadcast across tabs. A mismatched successful response triggers sign-out.
4. Postgres restricts profile rows and Storage paths to the authenticated UUID. The invoker function returns profile and file metadata together. Saving profile text, copying its role to SQLite and uploading a résumé are separate writes. Retry a failed save or upload without assuming all changes rolled back.

### Import sequence

```mermaid
sequenceDiagram
    participant W as Mail worker
    participant I as IMAP server
    participant P as Parser and scorer
    participant S as SQLite
    participant D as Delivery workers
    W->>I: TLS, LOGIN, EXAMINE folder
    W->>S: Read last UID for this mailbox and UIDVALIDITY
    W->>I: Search matching From headers above cursor
    loop Up to 30 matching messages
        W->>I: Fetch size then BODY.PEEK for bounded message
        W->>P: Parse sender, MIME parts and direct job links
        loop Up to 60 unique roles
            P->>S: Begin immediate transaction and read preferences
            P->>S: Insert by unique identity
            alt Inserted
                P->>S: Hide samples and enqueue eligible tasks
                P->>S: Commit
            else Duplicate
                P->>S: Discard transaction
            end
        end
        W->>S: Advance cursor after processing message
    end
    W->>I: LOGOUT
    D->>S: Claim due task and commit lease
    D->>D: Execute external request without DB lock
    D->>S: Record outcome or next retry
```

1. The worker wakes at startup, on its poll timer or on a manual request. A one-slot channel coalesces additional requests. Blocking IMAP runs independently of the dashboard.
2. The cursor includes host, mailbox user, folder and IMAP `UIDVALIDITY`. A changed validity starts a fresh scan of the newest 30 matches. A second UID check filters old results that can be returned for an open-ended range.
3. Mailbox reads use `EXAMINE` and `BODY.PEEK`. Messages over 2,000,000 bytes are skipped. The parser extracts the displayed sender domain, then accepts direct HTTPS links to the corresponding platform. A sender string is not proof of authenticity. Configure spam and sender checks in the mail provider.
4. LinkedIn accepts `/jobs/view/<id>`, `/comm/jobs/view/<id>` and title slugs ending in a numeric ID. Wellfound accepts `/jobs/<id>-<slug>` and bare numeric IDs. Known URLs lose their query string. For arbitrary manual links the full normalized HTTPS URL, minus fragment, is the identity. Distinct tracking queries on manual links can produce separate jobs. The app never fetches listing pages.
5. A matching identity leaves the first record and its saved or applied state intact. A crash between insertion and cursor update can replay the email safely. Unsupported messages advance the cursor, so use manual import to retry after a parser update.
6. Original email bytes are discarded after parsing. The app stores extracted text and links. Manual preview returns parsed candidates without writing. The browser saves selected rows one at a time, so retrying after a partial import is safe.

### Data model

```mermaid
erDiagram
    ACCOUNT ||--o| JH_PROFILES : owns
    ACCOUNT ||--o| RESUME : owns
    ACCOUNT ||--o{ JOBS : isolates
    JOBS ||--o{ TASKS : queues
    CONFIG {
        text k PK
        text v
    }
    JOBS {
        integer id PK
        text identity UK
        text listing
        text source
        integer added
        integer demo
        integer saved
        text state
        integer score
        text note
        text provider
    }
    TASKS {
        integer job PK,FK
        text channel PK
        text status
        integer attempts
        integer due
        text problem
    }
```

- `config` holds the serialized preferences, sample visibility and mailbox cursors. The latest sync report and provider cooldowns are in memory and reset on restart.
- `jobs.listing` is a JSON object with title, company, location, kind, salary, description and URL. Stored scores support filtering and sorting. Visible match details are computed for the current page. Sample rows have a separate identity namespace.
- `state` is one of `inbox`, `applied` and `archived`. The independent saved flag can remain set while applied. Archived items are excluded from Saved. Restoring sets the state to `inbox`.
- `tasks` uses a composite primary key to prevent double queueing for a job and channel. The two indexes support feed reads by preview mode and state, and queue selection by status and due time. Dates are Unix seconds.

### Matching rules

Match terms are comma-separated, case-insensitive and bounded by non-alphanumeric characters. A skill such as `Go` will not match `Google`. Let `R` be 50 if any role term matches the title, `L` be 20 if any location matches and `S` be the skill contribution.

```text
skill_target = min(5, number of configured skill terms)
S = floor(30 × min(distinct matching skills, skill_target) / skill_target)
score = floor(100 × (R + L + S) / sum of enabled category weights)
```

Missing matches contribute zero. Empty categories are removed from the denominator. With every category empty, the score is zero. Skills are sought in the title and description. A role and location match with four of five skills earns 94. This is a preference score, not a probability of an offer or a measure of employer authenticity.

Editing preferences runs a single transaction over the stored jobs and cancels pending messages that no longer qualify. It creates no new tasks for existing jobs. Applying or archiving cancels pending reminders. In-flight requests may still finish. For very large histories, move rescoring to batches and add full-text indexing after measuring query times.

### Delivery and model resilience

Each enabled channel has one worker and its own HTTP client. A conditional SQLite transaction selects a pending task and moves its due time five minutes ahead. A worker can recover an abandoned task after the lease expires. Requests run after commit. If the remote service accepts a request and the process stops before recording success, retry can duplicate the notification. Delivery is best effort.

- Workers check an idle queue roughly every six seconds. They wait two seconds between completed tasks. Normal HTTP timeouts are 18 seconds with an 8-second connect timeout. Magnitude has up to 180 seconds for a cold start. Responses are read through a 128 KiB limit.
- HTTP 429 uses a numeric `Retry-After` delay bounded to 30–86,400 seconds, defaulting to 900. Auth errors delay retry. Other invalid messaging requests fail permanently. Transient failures have up to four attempts with a minimum backoff of 30, 60 and 120 seconds. Each channel progresses independently.
- The model worker tries configured providers in order on the same listing. It skips cooling providers. Throttling, HTTP errors, timeouts, missing content and unusable outputs move to the next. Model tips are capped at 480 characters and rendered as text. If all fail, a retry is queued until the attempt limit. The rest of the product continues.
- There is no automatic billing upgrade, WhatsApp template fallback, model-driven recipient selection or message status webhook. An `accepted` response is not a read receipt.

### Resource use and trust

Rust ownership helps with lifetime management. It cannot guarantee bounded memory or latency on its own. Page size, message size, prompt length and worker concurrency are capped. SQLite history can grow, and a large folder can still yield a large IMAP search result. No production load or model speed measurements have been made.

The API checks Host and Origin, rejects writes without a custom header, applies request size limits and serves a restrictive content security policy. Authentication protects the API. Software with direct access to the Windows user’s files can still read local SQLite data and configuration. Do not expose it publicly. Only store job-related material you are comfortable sharing with enabled channels. Check any model tip against the actual posting.

## Why these two repositories matter

- [Rust Anything](https://github.com/erkamyaman/rust-anything) and its [verification workflow](https://github.com/erkamyaman/rust-anything/blob/main/docs/how-it-works.md) compare an original implementation against a Rust port. This workspace started empty. There was no prior executable to record. The project adopts the replay idea with fixed MIME, URL, IMAP, HTTP and model-failure fixtures. It does not install Rust Anything or claim a port-equivalence gate. If a future extractor replaces an existing implementation, record representative sanitized input and output pairs first.
- [Magnitude](https://github.com/magnitudedev/magnitude) supports a separate [OpenAI-compatible local API](https://github.com/magnitudedev/magnitude/blob/main/docs/api/overview.mdx). JobHunter uses its models and chat completions endpoints, so swapping a local model requires no relink. For supported sparse models, Magnitude can cache hot experts and read others from SSD. The engine decides placement. The Rust service never reads weight files or manages GPU buffers.

## Future scope

A later company-verification feature could ingest approved feeds from employers, keep source provenance and a first-party career URL, and distinguish evidence from confidence. Treat matching, listing freshness and employer authenticity as separate decisions. This version implements no such crawler or verification badge.
