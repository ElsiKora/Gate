# T-116: the prune bounds the stored git answers

| Field | Value |
| --- | --- |
| Status | released 2026-12-31 in core 0.3.12 (found in T-113) |
| Release | core 0.3.12 |
| Writer | a writer session on `task/T-116-cache-git-answers-bound` |
| Reviewer | a session that did not write it; the lead decides after one fix round |
| Depends on | T-113 merged (`201e623`) |
| Touches | the Gate cache's git answers and its prune (`crates/gate-host`), their tests, `docs/guide/` where the cache is described, `CHANGELOG.md`, `docs/plan.md`, this task file |

## Goal

Since T-113, a generated CI job prunes its cache with an age bound before each save. A result, a
declaration or a stored git content that no run uses for that long goes. The files under
`git/answers/` do not. A run that asks git anything sets the time of every answer file, used or
not, so no answer ever ages out. An entry restored across many runs carries every answer it ever
stored.

## Required outcome

1. An answer that no run has used within the prune's age bound is removed by that prune. An answer
   a run used stays.
2. A run reads no more git answer files than it does today, and the times it sets and the files it writes
   are together no more than today. A run that learned nothing can write one file, when an answer it used
   was marked more than a day ago; so each answer causes at most one such write a day. Runs that use
   different answers can each write one on the same day.
3. A removed answer is asked again of git. It is never served wrong.
4. Nothing changes for a cache that is pruned without `--older-than`.

## Design

Approved by the lead at `cf05379a`, with the conditions below. Read from the source at `7b6d864c`.

### Today

A run reads every answer file on its first git question and sets the time of each one, used or not. It writes
one more file when it learned something, and merges all files into one when there are more than sixteen. The
prune knows one time per file, and a file holds many answers.

### A last use for each answer

- A line of an answer file gets one more field, `"used"`: the second of its last use. A line without it was used
  when its file was: the file's time. A `used` later than the file's time counts as the file's time.
- `answers/1` stays. A core up to 0.3.11 ignores the field and reads the file as before, and this core reads
  the files of an older one. No answer is asked again because of the upgrade.
- When a question stands in two files, the later use counts.

### Marking a use

At the end of a run that asked git anything, there are two cases:

- **It marks**, when an answer it used was marked more than a day ago, or a line has no mark. It writes one file
  with every answer it read and learned: `used` is now for what it used or learned, and the known use for the
  rest. Then it removes the files it read. This is the present merge, done earlier.
- **Else it does what it does today**: it sets the time of the files it read, and writes a file when it learned
  something.

| Files touched by a run that read N of them | Today | Then, no mark due | Then, a mark due |
| --- | --- | --- | --- |
| read | N | N | N |
| time set | N | N | 0 |
| written | 1 if it learned something | the same | 1 |
| removed | N when it merges | the same | N |

A mark is due only when N is at least 1, so time sets and writes together are never more than today. Two things
do grow: a run that learned nothing can write a file, once a day for the answers it uses; and it removes the N
files, as a merge does. Each file read also costs one look at its time.

### The prune

With `--older-than <days>`:

1. A file whose own time is past the bound goes whole, as today. So `--older-than 0` still removes every file.
2. In the others, a line whose last use is more than the bound and one day ago goes. The day is what a mark may
   lag behind: an answer can stay up to a day too long, and never goes too early.
3. For each file that loses lines, the prune writes one with the lines that stay, their marks unchanged, gives
   it the time of the file, and then removes that file. A file of the same content that is there already
   keeps its time when that is later.

The list and the total name such a file with the bytes it loses: `12 of 340 answers, last used more than 30 days
ago; the file stays with the others`. Without `--yes`, nothing is written.

A content under `git/blobs/` that only removed answers named goes as today: by its own age, or in a later prune
as one that no answer names.

Without `--older-than` nothing changes: no line is looked at. `--max-size` still takes whole files by their
time, which says when a run last asked git anything, as today. A file that loses lines and is then taken by
its size is one entry, removed whole.

### The first prune after an upgrade from 0.3.11

- **After a run of the new core**, as in a generated job: that run marks every line. What it used is marked now, the
  rest with the time of its file, which is the last run of the old core. So the first prune removes nothing that
  the old core would have kept. An answer nobody uses goes 31 days after the last run of the old core.
- **Before any run**: a file goes by its own time, as today, and its lines have the same time.
- **An old core on the same cache** goes on reading the files. When it merges, the marks are lost; the next run of
  the new core marks again from the file's time, and answers stay longer. But an old core sets only the time of a
  file and no mark. So an answer that the new core marked once, and that after it only the old core uses for
  more than the bound and a day, goes in a prune of the new core. It is asked again, never served wrong.

### Two processes at once

Every file holds whole answers, a new file is in place before an old one is removed, and nobody removes a file
that it has not read. So:

- **Two runs that mark** each write their file and remove the same old ones; a file already gone is no error, as
  today. The later use counts, so no mark is lost.
- **A run beside the prune**: if the run marks after the prune has read, its file holds the removed answers once
  more, with their old marks, and the next prune removes them. If the prune removes an old file that a run used
  meanwhile, the run's own file has the answer with its new mark. A run that only sets a time can lose this
  use, but its marks are less than a day old, so the prune keeps those lines.
- **A run that reads while files change** can miss some answers and asks git again, as today.

In no case is an answer served that git did not give for that very question.

### What stays unseen

- A run that ends before its report, by an error or a signal, marks nothing. Today it has set the times by then.
- A run whose results all come from the result cache asks no question and marks nothing, as today. The answers
  behind such results can go, and are asked again when a rule runs again.
- When one rule's result comes from the cache and another rule asks git, the answers of the first are not marked,
  where today their file was. They can go too, and are asked again.
- On a full disk, the prune can fail when it writes a shortened file, since the old one goes only after that. The
  files that go whole are removed first and free space.
- When what stays of a file equals another file that is there, the plan counts these bytes twice in what is left. The
  cache is then smaller than the plan says.

### Tests

1. `answers.rs`: a line with and without `used` is read; a `used` after the file's time is cut to it; the later of
   two uses counts; a mark is set again only after a day; a run writes no more than the table says, counted on
   the directory for each column; the merge at sixteen files; a content that cannot be stored.
2. The plan: lines past the bound, within it, and within the extra day; a file past the bound goes whole; 0 days
   removes everything; without `--older-than` and with `--max-size` alone the plan is the one of today.
3. The removal: the file that stays holds exactly the kept lines with their marks and its time; nothing is written
   without `--yes`; an old file that is gone meanwhile is no error; one whose rest cannot be written stays.
4. A cache as 0.3.11 writes it: the first run marks it, the first prune removes nothing, and after more than 31
   days the unused answers go.
5. Two runs that read the same files and mark one after the other; and a run that marks between the plan and the
   removal: the used answers are there with their new marks.
6. `crates/gate/tests/plugins.rs`, the proof of this task: runs that ask different questions, some answers aged, the
   prune, and a next run with the same findings that asks git for the removed answers only when it needs them.

### The lead's conditions

1. A mark is housekeeping: a run that learned nothing and cannot write its mark reports nothing, sets the times as
   far as it can and removes no file. A run that learned something reports a failed write as before.
2. The file just written is never removed, in the mark, the merge and the prune: its name is the digest of its
   content, so it can be the name of a file that was read.
3. The prune's new file makes no file of the same content older.
4. A file that `--older-than` trims and `--max-size` takes is one entry, and its bytes count once.
5. The removal writes what was planned. A planned file that is gone was merged or pruned by another process, and
   nothing is written for it; a file that came since is not looked at.
6. The guide and the changelog say what an answer's last use is and what changes for a cache of 0.3.11.

## Proof

- A test fills a cache over runs that ask different git questions. It ages some answers past the
  bound, then shows that the prune removes the unused answers and keeps the used ones. The next run
  gives the same findings.
- All cargo runs go on the farm.

## Resume point

2026-12-31: merged. The short run of `1257a4f5` failed three new tests for the order of the keys in a line; mended. The review
said merge after fixes, with no fault in the product code; after the one fix round its second look at `c3ddc45f` says merge
with no finding. The full round is in the task file of the release, T-186.
