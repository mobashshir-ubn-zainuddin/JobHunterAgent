"""Rebuild the single, versioned JobHunter engineering report with python-docx."""
import json
from pathlib import Path

from docx import Document
from docx.enum.table import WD_CELL_VERTICAL_ALIGNMENT, WD_TABLE_ALIGNMENT
from docx.enum.text import WD_ALIGN_PARAGRAPH as Align
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from docx.opc.constants import RELATIONSHIP_TYPE as RT
from docx.shared import Inches, Pt, RGBColor

docs = Path(__file__).resolve().parents[1] / "docs"
numbers = json.loads((docs / "benchmark.json").read_text(encoding="utf-8-sig"))
out = docs / "JobHunter_Engineering_Report.docx"
d = Document()
d.core_properties.title = "JobHunter engineering report"
d.core_properties.subject = "Account isolation, job matching, API contracts and measured costs"
d.core_properties.author = "JobHunter"
sec = d.sections[0]
sec.page_width, sec.page_height = Inches(8.5), Inches(11)
sec.left_margin = sec.right_margin = sec.top_margin = sec.bottom_margin = Inches(1)
sec.header_distance = sec.footer_distance = Inches(0.5)
face = "Times New Roman"
black = RGBColor.from_string("111111")

def node(kind, **attrib):
    elem = OxmlElement("w:" + kind)
    for k, v in attrib.items():
        elem.set(qn("w:" + k), str(v))
    return elem

for style, size, before, after in [
    ("Normal", 12, 0, 6), ("Title", 20, 0, 8), ("Heading 1", 17, 0, 8),
    ("Heading 2", 14, 9, 4), ("Caption", 10.5, 5, 5),
]:
    s = d.styles[style]
    s.font.name, s.font.size, s.font.color.rgb = face, Pt(size), black
    s.font.bold = style in ("Title", "Heading 1", "Heading 2")
    s.font.italic = False
    font = s.element.get_or_add_rPr().rFonts
    for key in ("asciiTheme", "hAnsiTheme", "eastAsiaTheme", "cstheme"):
        font.attrib.pop(qn("w:" + key), None)
    pf = s.paragraph_format
    pf.space_before, pf.space_after = Pt(before), Pt(after)
    pf.line_spacing = 1.1
    pf.keep_with_next = s.font.bold
    for el in s.element.xpath("./w:pPr/w:pBdr | ./w:rPr/w:spacing"):
        el.getparent().remove(el)

def furniture(para, text):
    para.alignment = Align.CENTER
    r = para.add_run(text)
    r.font.name, r.font.size, r.font.color.rgb = face, Pt(10), RGBColor.from_string("53565A")

furniture(sec.header.paragraphs[0], "JobHunter engineering record                                        15 December 2026")
foot = sec.footer.paragraphs[0]
furniture(foot, "Page ")
foot._p.append(node("fldSimple", instr="PAGE"))
furniture(foot, " of ")
foot._p.append(node("fldSimple", instr="NUMPAGES"))

def p(text, lead=""):
    para = d.add_paragraph()
    if lead:
        para.add_run(lead + "  ").bold = True
    para.add_run(text)
    return para

def chapter(text):
    para = d.add_heading(text, 1)
    para.paragraph_format.page_break_before = True

def sub(text):
    d.add_heading(text, 2)

def note(text):
    return d.add_paragraph(text, style="Caption")

def links(items):
    para = d.add_paragraph()
    para.paragraph_format.space_before = Pt(3)
    for i, (label, url) in enumerate(items):
        if i:
            para.add_run("      ")
        link = OxmlElement("w:hyperlink")
        link.set(qn("r:id"), para.part.relate_to(url, RT.HYPERLINK, is_external=True))
        r, props = node("r"), node("rPr")
        for item in [node("rFonts", ascii=face, hAnsi=face), node("color", val="234C72"),
                     node("u", val="single"), node("sz", val="22")]:
            props.append(item)
        r.append(props)
        t = node("t")
        t.text = label
        r.append(t)
        link.append(r)
        para._p.append(link)

def table(widths, rows, numeric=(), size=11, pad=65):
    assert abs(sum(widths) - 6.5) < 0.001
    tab = d.add_table(rows=0, cols=len(widths))
    tab.alignment = WD_TABLE_ALIGNMENT.CENTER
    tab.autofit = False
    props = tab._tbl.tblPr
    bord = node("tblBorders")
    for side in ("top", "left", "bottom", "right", "insideH", "insideV"):
        bord.append(node(side, val="single", sz=4, color="C2C7CB"))
    props.append(bord)
    margin = node("tblCellMar")
    for side in ("top", "bottom", "left", "right"):
        margin.append(node(side, w=pad if side in ("top","bottom") else 100, type="dxa"))
    props.append(margin)
    for col, width in zip(tab.columns, widths):
        col.width = Inches(width)
    for i, raw in enumerate(rows):
        assert len(raw) == len(widths)
        row = tab.add_row()
        prop = row._tr.get_or_add_trPr()
        prop.append(node("cantSplit"))
        if i == 0:
            prop.append(node("tblHeader"))
        for j, (cell, val) in enumerate(zip(row.cells, raw)):
            cell.width = Inches(widths[j])
            cell.vertical_alignment = WD_CELL_VERTICAL_ALIGNMENT.CENTER
            if i == 0:
                cell._tc.get_or_add_tcPr().append(node("shd", fill="E9ECEE"))
            para = cell.paragraphs[0]
            pf = para.paragraph_format
            pf.line_spacing, pf.space_after, pf.space_before = 1.05, Pt(0), Pt(0)
            pf.keep_with_next = i == 0
            if j in numeric:
                para.alignment = Align.RIGHT
            r = para.add_run(val)
            r.font.name, r.font.size, r.bold = face, Pt(size), i == 0
    return tab

d.add_paragraph("JobHunter engineering report", style="Title")
p("JobHunter turns LinkedIn and Wellfound alert emails into a ranked job feed. The user reviews each listing, opens the original posting and tracks progress locally. Version 0.2 adds verified accounts, education and career profiles, and private résumé storage.")
sub("Current release")
table([1.62, 4.88], [
    ("Area", "What works and what remains"),
    ("Website", "The Rust server runs on this computer. Signed-in users can import an alert or add a link, filter matches, save jobs and mark them applied or archived."),
    ("Accounts", "Supabase Auth requires email confirmation. The Mumbai project has a Postgres profile table, row policies and a private résumé bucket."),
    ("Email delivery", "The confirmation page, template and Resend SMTP setup script are ready. A verified sender, credentials and a live delivery test are still needed."),
    ("Automation", "The computer owner can enable IMAP, Telegram, WhatsApp and model tips by binding a verified account ID and configuring each service."),
    ("Scope", "Platform connections use saved-search emails. Direct account access, employer verification, independent scraping and automatic applications remain outside this release."),
])
sub("How a candidate uses JobHunter")
p("Register with a Gmail address and a separate JobHunter password. Open the confirmation link on the computer running the app, verify the address and sign in. JobHunter never needs the Google account password.", "1. Verify the address.")
p("Enter name, college, graduation year, degree, branch, preferred role and experience in months. Use zero for a first job. A PDF or DOCX résumé is optional. Open Profile and résumé to replace, download or remove it.", "2. Set up a profile.")
p("Review the sample jobs or import a real alert. Adjust roles, locations and skills in Preferences. Check the employer and posting before applying. Marking a job applied records the decision locally.", "3. Review matches.")
sub("Revision history")
table([1.49, .73, 4.28], [
    ("Date", "Version", "Changes recorded"),
    ("15 Dec 2026", "0.1", "Job feed, email parsing, local scoring, delivery queues and model fallback."),
    ("15 Dec 2026", "0.2", "Account isolation, confirmation flow, profiles, private files, regression tests and performance comparisons."),
])

chapter("High-level design and technology stack")
p("The browser talks to a Rust service at 127.0.0.1 on port 8787. The service resolves the signed-in account before choosing its local database. Hosted profile data follows the user across computers. Job history stays on the computer where it was collected.")
sub("Data flow and trust boundaries")
table([1.32, 2.26, 2.92], [
    ("Operation", "Request path", "Boundary and result"),
    ("Sign up", "Browser → Rust → Supabase Auth → Resend", "Auth creates a confirmation link. Configured SMTP delivers it. The user confirms before signing in."),
    ("Open profile", "Rust → Auth → Postgres and private Storage", "The user’s access token limits the profile and résumé metadata. File bytes travel only on request."),
    ("Collect jobs", "Manual entry or IMAP → Rust parser → SQLite", "Only the owner can poll the mailbox. Other accounts can import a saved email or a link into their own feed."),
    ("Notify", "SQLite queue → Telegram or WhatsApp", "Separate workers submit qualifying jobs to configured recipients. A provider acknowledgement only confirms acceptance."),
    ("Suggest a tip", "Queue → OpenRouter → Groq → local Magnitude", "The first usable response wins. Model failure leaves scoring, links and reminders available."),
])
sub("Implementation choices")
p("Axum routes run on a two-thread Tokio runtime. Serde validates typed bodies. The executable embeds HTML, CSS, JavaScript and SVG. Blocking SQLite queries run on a separate pool. Dedicated threads handle mailbox and delivery work.", "Rust and the browser.")
p("Supabase manages identity, Postgres and object storage. rusqlite uses bundled SQLite in write-ahead logging mode. Each account has a separate file. The private API still needs a network connection to validate the user.", "Persistence.")
p("The imap client uses TLS, mailparse decodes MIME, and scraper reads links in downloaded email. Reqwest handles Auth, storage, messaging and model HTTP calls. Secrets stay in local configuration or Supabase SMTP settings.", "Integration code.")
p("Magnitude can place model weights across SSD, RAM and supported GPUs. Sparse models may load selected experts. Dense models can need most weights per token. Rust Anything informed the use of fixed replay fixtures for behavior checks.", "Local inference.")
links([("Rust Anything", "https://github.com/erkamyaman/rust-anything"),
       ("Magnitude", "https://github.com/magnitudedev/magnitude"),
       ("Supabase Auth", "https://supabase.com/docs/guides/auth")])

chapter("Low-level design and account isolation")
sub("The Friday Cab incident")
p("Section 3.2 of the Friday Cab engineering report describes a login response cached for 24 hours under the same key, sync-user, before authentication. A second user could see the first user’s profile. The fix scoped cached writes to caller, method, URL and key, removed the shared key from identity reads and checked the returned email in the browser.")
sub("How JobHunter prevents a replay")
table([1.36, 5.14], [
    ("Layer", "Enforced behavior"),
    ("Auth service", "After the password grant, Rust asks Supabase for the current user. It checks UUID, normalized Gmail address, confirmed email and non-anonymous status. An invalid identity gets no local session."),
    ("Session", "A random 32-byte handle goes into an HttpOnly, SameSite=Strict cookie. The token stays in server memory for at most one hour. Restart clears sessions. Sign-out removes the handle before remote revocation."),
    ("Request", "Private routes check the session and Auth user, compare the expected account, then select the workspace. Responses use private, no-store. No shared response cache handles login or profile reads."),
    ("Browser", "The page checks response identity and profile ownership, drops stale requests and clears private views on logout. Tabs broadcast account changes. An identity mismatch blocks display and forces sign-in."),
    ("Database", "Row policies match auth.uid() to the profile key. Storage policies allow only that UUID’s /cv object in the private bucket. Clients cannot set the owner in the profile API."),
])
sub("Records and transactions")
p("The user_id primary key of jh_profiles references auth.users. The jh_account function runs with the caller’s privileges and returns the profile and file metadata. The app upserts the profile, seeds local role preferences, then uploads any file. Each step commits separately. A failed upload can be retried.", "Hosted data.")
p("Each UUID selects its own SQLite file. A unique job identity rejects repeated URLs and platform IDs. One transaction adds a job and eligible tasks, keyed by job and channel. Duplicate imports preserve saved and applied state. A worker leases a task, commits, then calls the provider outside the transaction.", "Local data.")
p("The preferred role seeds the scoring terms until the user edits them independently. Education, experience and résumé contents do not enter model prompts. The local operator must explicitly bind an owner UUID before automation starts.", "Privacy.")
links([("Row-level security", "https://supabase.com/docs/guides/database/postgres/row-level-security"),
       ("Storage access policies", "https://supabase.com/docs/guides/storage/security/access-control")])

chapter("HTTP API reference")
p("All paths below start with /api. Send JSON unless the route takes a file. Writes require the X-JobHunter header with value 1. Keep the session cookie from login. Private requests also send the verified UUID in X-JobHunter-Account, except when restoring a session.")
sub("Identity, profile and résumé")
table([1.00, 1.60, 3.90], [
    ("Method", "Path", "Request and result"),
    ("POST", "/auth/signup", "Email and password start verification. No cookie is issued."),
    ("POST", "/auth/resend", "Send email to request another confirmation link."),
    ("POST", "/auth/verify", "Submit token_hash from the link, then sign in."),
    ("POST", "/auth/login", "Email and password return a user ID, email and cookie."),
    ("GET", "/auth/session", "Check the cookie and restore the verified user."),
    ("POST", "/auth/logout", "End the current local session and expire its cookie."),
    ("GET, PUT", "/profile", "Read profile and file metadata, or replace the seven required fields. The server supplies user_id."),
    ("PUT, GET, DELETE", "/resume", "Send binary PDF or DOCX bytes up to 5 MiB, download as an attachment or remove the caller’s file."),
], pad=55)
note("Profile fields are full_name, college, graduation_year (1950–2100), degree, branch, preferred_role and experience_months (0–960). Use a separate upload request for the résumé.")
sub("Feed and agent")
table([1.00, 1.60, 3.90], [
    ("Method", "Path", "Request and result"),
    ("GET", "/status", "Read preferences, enabled services, sync and task counts."),
    ("GET, POST", "/jobs", "Filter up to 40 rows per page, or add a title, company and HTTPS URL. An existing identity returns duplicate=true."),
    ("PATCH", "/jobs/{id}", "Change saved or state to track a listing."),
    ("PUT", "/preferences", "Replace matching terms and alert choices. Rescore jobs."),
    ("POST", "/email/preview", "Parse up to 2,000,000 raw email bytes for review."),
    ("POST", "/sync", "Request an owner mailbox pass if configured."),
    ("POST", "/preview/exit", "Hide examples for the current workspace."),
], pad=55)
note("Sign in again on 401. Check request headers on 403, file size on 413 and Auth settings on 503. Wait before retrying 429. See docs/api.md for PowerShell examples and the complete error table.")

chapter("Measured savings and complexity")
p("The local test used 10,000 synthetic job records. Each comparison changes one operation. The percentages describe the time or bytes saved for that operation only. They cannot be added together or used to predict total application speed.")
sub("Results from the Windows test")
def metric(title, key, precision):
    m = numbers[key]
    return (title, f"{m['baseline']:,.{precision}f}", f"{m['selected']:,.{precision}f}",
            f"{m['saved_pct']:.2f}%")

table([2.50, 1.40, 1.45, 1.15], [
    ("Workload and unit", "Baseline", "JobHunter", "Reduction"),
    metric("100 identity lookups, ms", "lookup_batch_ms", 4),
    metric("Initial listing JSON, bytes", "listing_json_bytes", 0),
    metric("Résumé body, bytes", "resume_body_bytes", 0),
], numeric=(1,2,3), pad=92)
note("Reduction = 100 × (baseline − selected value) / baseline. Raw timings and query plans are in docs/benchmark.json. Run tools/measure.py with Python to repeat the experiment.")
p(f"Python used SQLite {numbers['sqlite']} in memory. Both queries returned the same 100 IDs. One forced a table scan and the other used the unique covering index. After a warm-up, the test alternated query order and took the median of 11 batches. Adding the index consumes disk space and adds write work.", "Lookup time.")
p("The test serialized a compact array of 40 listings and compared it with all 10,000. Most rows are deferred. The result excludes the API envelope, counts and network overhead. Fetching every page would remove much of this benefit.", "First page.")
p("The test compared the same 5 MiB payload in Base64 and raw bytes. A binary body saves the encoding overhead. It does not shrink the stored file or establish a reduction in peak RAM.", "File transfer.")
sub("What grows with the workload")
table([1.35, 5.15], [
    ("Operation", "Cost and limit"),
    ("Deduplication", "A B-tree lookup costs O(log N) for N listings versus O(N) for a scan. The index needs O(N) entries. A replay adds no new job or task rows."),
    ("Feed", "A page takes O(K × B) response space for K ≤ 40 rows of average size B. Totals and substring filters can still scan all N rows."),
    ("Scoring", "With bounded term lengths, T terms over L characters cost about O(T × L) per job. Rescoring visits N jobs one at a time. Each category allows 30 terms and descriptions allow 6,000 characters."),
    ("File and login", "Rust buffers O(F) bytes per transfer, with F capped at 5 MiB. Profile reads fetch metadata. Session checks add a network call. The in-memory session map is capped at 256 entries."),
], pad=60)
note("No production latency, model throughput, memory-leak rate or end-to-end speedup was measured.")

chapter("Setup, verification and maintenance")
sub("Activate the installation")
p("The free JobHunter project is in Mumbai. The local environment file already contains the project URL and publishable key. For a new project, apply the migration under supabase/migrations once. Keep the service role and database password out of the running application.", "1. Check the project.")
p("Verify a sender domain in Resend. Run tools/configure-resend.ps1 with the Sender parameter, or use the dashboard steps in docs/accounts.md. The script prompts for a Supabase management token and Resend sending key. It sets the local site URL, enables confirmation and installs the email template.", "2. Connect email.")
p("Launch Start-JobHunter.cmd. Open http://127.0.0.1:8787/ and register. With the server running, follow the email link on this computer and confirm. Sign in, save the profile, upload a test CV, download it and sign out.", "3. Test the account.")
p("Copy your verified Account ID from Profile to JOBHUNTER_OWNER_ID in .env and restart. Configure only the connectors you need. The original unassigned job database stays separate. Back up local data and hosted files independently.", "4. Enable automation.")
sub("Verification record")
table([1.63, 4.87], [
    ("Test boundary", "Evidence and limits"),
    ("Local Rust tests", "All 11 passed. Fixtures cover two accounts sharing a request key, rejected identity changes, confirmation, profile writes, file operations, deduplication, IMAP and model fallback."),
    ("Hosted database", "A rolled-back SQL test let the owner read a profile and denied a second identity access to read, update or insert it. The bucket is private with four object policies. Anonymous profile reads are disabled."),
    ("Browser and build", "Checked sign-in, registration and mismatched passwords locally. The release built successfully. Rust lint and JavaScript syntax checks passed."),
    ("Pending live tests", "A real confirmation email and signed-in cloud file transfer still need credentials and a test account. Check message delivery and model results separately with the owner’s configured providers."),
])
sub("Ongoing work")
p("Keep this Word file as the release record. For each change, update the relevant sections and dated history in tools/build_report.py, regenerate the report and inspect every page. Remeasure affected costs before changing any performance claim.")
links([("Resend SMTP setup", "https://resend.com/docs/send-with-supabase-smtp"),
       ("Email templates", "https://supabase.com/docs/guides/auth/auth-email-templates"),
       ("Default mail limits", "https://supabase.com/docs/guides/auth/auth-smtp")])

d.save(out)
print(out)
