# JobHunter development record

After every substantive development, update the same `docs/JobHunter_Engineering_Report.docx` before finishing. Edit `tools/build_report.py` to reflect changed behavior, stack, high-level and low-level design, API contracts, migrations, tests and known limits. Append a dated revision entry and retain the earlier history. Keep README and the relevant Markdown references consistent. Preserve any manual edits to the Word document in the generator before regenerating.

Report percentage savings only with a reproducible baseline, workload, units, measurement method and tradeoffs. Use synthetic data. If the affected behavior changes, rerun `python tools/measure.py` and save its JSON to `docs/benchmark.json` in UTF-8. Keep raw samples. Do not extrapolate microbenchmarks to production. If a benefit has not been measured, say so.

Run `python tools/build_report.py` with python-docx installed. Render the resulting DOCX, inspect every page for clipping and verify the date, changed sections and measurements. Keep secrets, user data and intermediate renders out of version control.

# graphify

When the user types `/graphify`, invoke the graphify skill before doing anything else. Its configuration is in `%USERPROFILE%/.Codex/skills/graphify/SKILL.md`.
