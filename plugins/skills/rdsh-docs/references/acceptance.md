# Skill acceptance procedure

Use this procedure on the official `@deepseek-ai/dsh` package version the user intends to support. A model session can cost money or use the user's configured provider, so run it only when the user has authorized that runtime test. Never copy credentials into a test record.

## 1. Install in an isolated DSH home

From a source checkout, set `DSH_HOME` to a newly created temporary directory and run `plugins/install-skills.sh`. Confirm that `$DSH_HOME/skills/rdsh-docs/SKILL.md` and its `references` directory exist. Keep the normal DSH home untouched.

Rerun `FORCE=1 plugins/install-skills.sh`. Confirm the previous `rdsh-docs` directory is preserved under `$DSH_HOME/skill-backups/rdsh-docs/`, outside the filesystem skill search root. Confirm no `rdsh-docs.bak-*` or other backup directory appears in `$DSH_HOME/skills`.

## 2. Verify the `standard` preset

In a `web` session explicitly using `standard`:

1. Confirm the model-facing catalog lists `rdsh-docs` and the `skill` tool is visible.
2. Send `/rdsh-docs`, and confirm the session loads the full `skill_content` body and resource guidance.
3. In separate turns, use natural-language requests to check an installed DSH/rdsh feature, change a configuration, develop a plugin, and investigate a bug. For each, confirm the model loads `rdsh-docs` and consults only the version-matched references needed.
4. Confirm the answer distinguishes documented capability, current configuration, successful execution, and unverified state. Do not treat a source description or file listing as successful runtime evidence.

## 3. Verify the `cordis` preset

In a `web` session explicitly using `cordis`, repeat the catalog and body-load checks. For a request requiring runtime facts, confirm the model uses `cordis_inspect_list` and a narrow `cordis_inspect_query` where available. Confirm unavailable providers or state are reported as unknown and inspection is not described as executing a business method.

## 4. Verify preservation and reporting

Before and after the isolated test, compare only the test DSH home's directory names and the user's settings-file hashes, without printing settings contents. Confirm the normal user profile, preset, skills, and authentication files were not changed. Record the DSH version, `web` profile, selected preset, catalog visibility, body-load result, natural-language selection results, references read, and unresolved checks. Keep any unobservable item explicitly unverified.

`rdsh skills`, `rdsh profiles`, frontmatter parsing, and unit tests can support installer or file-format checks. None of them alone satisfies the model-runtime acceptance above.
