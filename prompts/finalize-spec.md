---
description: |-
    This prompt takes a spec and does the following:

    1. stops with an error when the spec has not been reviewed (its `reviewed` frontmatter is not set)
    2. when a reviewed spec is untracked or staged, commits it through `./commit.md` and forwards to `./open-rulings.md`
    3. when a reviewed spec has no uncommitted changes, reports it as ready for planning and stops
    4. otherwise the spec carries uncommitted review changes: an agent validates them one last time and accepts only what it agrees with, and any open rulings that remain forward to `./open-rulings.md`
$schema:
    unstaged: boolean
    untracked: boolean(required)
    dirty: boolean(required)
    reviewed: boolean(required)
    spec: file(required;eager) -> the specification file being finalized
    kind: enum(fix,feature,unknown) -> indicates whether the spec is a "fix" or "feature" spec
    has-open-rulings: boolean(required;default(false))

open-rulings: []
untracked: "{{ !contains(ctx.untracked_files, spec) }}"
dirty: "{{ contains(ctx.dirty_files, spec) }}"
staged: "{{ contains(ctx.staged_files, spec) }}"
reviewed: "{{ frontmatter(spec, 'reviewed') }}"
kind: "{{ contains(spec, 'fixes') ? 'fix' : contains(spec, 'features') ? 'feature' : 'unknown' }}"

initialize:
    - when: "!reviewed"
      then:
          - warn: "The finalize-spec prompt was run on the `${parent_dir(spec)}` specification file but this spec has **not** been reviewed yet!"
          - message: "The finalize-spec prompt was run on the `${parent_dir(spec)}` specification file but this spec has **not** been reviewed yet! [host: {{ctx.host}}, repo: {{ctx.repo}}, kind: {{kind}}, when: {{ctx.now}}]"
          - error: "spec-not-reviewed"
    - when: "reviewed && (untracked || staged)"
      then:
          - stderr: "The `${parent_dir(spec)}` spec _has_ been reviewed but the file has never been committed. We will commit now and then check for any open-rulings"
          - message: "The `${parent_dir(spec)}` spec _has_ been reviewed but the file has never been committed. We will commit now and then check for any open-rulings"
          - prep: 
              target: "./commit.md"
              with:
                  file: spec
                  context: "the specification file we are committing has been reviewed and is now ready for planning"
          - proxy: "./open-rulings.md"
    - when: "reviewed && !dirty"
      then:
          - stderr: "The `${parent_dir(spec)}` spec is already committed. We will assume that all rulings are closed and say that this spec is ready for planning"
          - message: "The `${parent_dir(spec)}` spec is already committed. We will assume that all rulings are closed and say that this spec is ready for planning"
          - stop
          
success:
    - when: "open-rulings"
      then: 
          - stderr: "The `${parent_dir(spec)}` spec has been finalized but there are open rulings which need your attention"
          - message: "The `${parent_dir(spec)}` spec has been finalized but there are open rulings which need your attention [host: {{ctx.host}}, repo: {{ctx.repo}}, kind: {{kind}}, when: {{ctx.now}}]"
          - proxy: "./open-rulings.md"
      else:   
        - stderr: "The `${parent_dir(spec)}` spec has been finalized"
        - message: "The `${parent_dir(spec)}` spec has been finalized [host: {{ctx.host}}, repo: {{ctx.repo}}, kind: {{kind}}, when: {{ctx.now}}]"
---
The draft specification was committed and we ran an inline review after that on the spec. The file `{{spec}}` has the review changes included in the spec but not committed. Review the changes and accept what you agree with.

- if rulings which were closed in the original review were re-opened during the review cycle make sure that there was a good reason to re-open the ruling (if there wasn't then close the ruling again).
- if there are ways to make the spec clearer (which you are sure don't change the intent) then you're free to make those changes.

Once you've finalized the review of the spec, set the `has-open-rulings` Frontmatter of the spec to `true` or `false` based on whether the review contains open rulings.
