# T-168: A word stands only in its own folder

| Field | Value |
| --- | --- |
| Status | planned, third batch |
| Release | the plugin the design names |
| Writer | a writer session on `task/T-168-words-in-their-own-folder` |
| Reviewer | an independent review session |
| Depends on | nothing |
| Touches | one plugin (the design names it), its pages and tests, its `CHANGELOG.md`, `docs/guide/plugins.md`, `docs/plan.md`, this task file |

## Goal

A product with several brands, tenants or customers wants the name of each in its own folder and nowhere else.
A name in a shared component shows one brand's word to the users of another. No plugin checks this.

## Scope

1. Design first. Write the shape in this file and message the lead before any code. Cover:
   - **Which plugin.** The rule reads text and names of files, not a language. `repository` is the first to
     look at.
   - **The entries.** Words, the folders where they may stand, the roots and the file endings that are read.
     Upper and lower case count as the same. A file's name is read as well as its text.
   - **Words from folder names.** The names of the folders that a glob matches are words, each allowed in its
     own folder, so that a new brand is covered without a change of the configuration.
   - **What counts as a word.** `acme` in `acme.example`, `AcmeLogo`, `acme_id` and `pacmen`: say which are
     reported and why. A short or common name (`one`, `go`) must not drown the rule.
   - **Nothing read.** A root or a glob that matches nothing is a finding.
   - **Cost.** Measured on a tree of some thousand files.
2. After the lead's yes, implement it, with synthetic names in every fixture: the word in the text of a shared
   component, in an address, in a file's name, in JSON, and the same word in its own folder.

## Done when

- One round on the farm exits 0 on the pushed tip, with the component of the plugin.
- No tag is pushed. The lead releases.

## Resume point

2026-12-30: planned by the lead, from a consumer's request.
