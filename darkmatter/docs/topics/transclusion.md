# Transclusion

The term **transclusion** was coined by [Ted Nelson](https://en.wikipedia.org/wiki/Ted_Nelson) in the 1960's. Ted was a pioneer of information technology, a philosopher of computer science, and a sociologist. Ted also coined the terms **hypertext** and **hypermedia**. Basically ... Ted was a smart cookie.

The _motivation_ for **transclusion** comes from the same ideas or goals that DRY (_**D**on't **R**epeat **Y**ourself_) comes from. Where DRY posits the benefits of capturing some business logic that is known to take place two or more times in a code base and centralizing it to an abstracted function that each area of the code that needs that logic an call, _transclusion_ takes up a similar position for **prose** content.

Today, most of the professional note taking applications include at least some form of transclusion. Why? It is a powerful way of _composing_ content in a consistent way which allows for greater investment in the quality for these shared passages of text than could otherwise be afforded for a one-and-done text.

Darkmatter provides a large variety of ways of performing transclusion but the most fundamental is the `::file` directive:

```md
## Best Practices

::file best_practices_for_abc.md

::file best_practices_for_def.md
```

> this simple directive will bring the content from the two referenced files _into_ the base document.

A transclusion target may use any [file reference form](./file-referencing.md)
(`./`, bare, `&`, `^`, `@`, `~`, `{{VAR}}`, absolute). Every target resolves
against the one context the [compose request](./compose-requests.md) prepared,
so a reference behaves the same in pre-flight, validation, and composition.
Each transcluded child gets a context derived for its own folder: its `./`,
`../`, and bare references start beside the child, while its `@` references
keep the request's search order. A target that cannot be resolved reports a
[`failure` class](../errors/file-reference-failures.md).

A target written as a `file` value, such as `::file {{ spec }}` or
`::code {{ spec }}`, includes the file that value selected, not whatever its
text would find beside the including document. A caller in `/work/repo` who
composes `docs/receiver.md` with `spec=sub/mod.md` gets
`/work/repo/sub/mod.md` included even when `docs/sub/mod.md` exists, while
`{{ spec }}` in the prose still reads `sub/mod.md` (see
[File values in expressions](./darkmatter-expressions.md#file-values-in-expressions)).
The pre-flight reference check includes the same file, and its diagnostics name
it by its absolute path. A bound target passes the same admission and
containment checks as a target written at the directive, so a link that leads
out of the repository is still refused. Text the target builds, such as
`::file {{ dirname(spec) + '/x.md' }}`, is new text and resolves by ordinary
lookup from the including document.

The value also passes down: a transcluded child that inherits `spec` reads the
same file through its own `::file {{ spec }}` or `absolute(spec)`. An explicit
`set=` value replaces it, even with the same text, and is looked up as a new
value rather than reusing the parent's file. An `isolated` property stays with
the parent unless `set=` supplies it.

A value that only copies a file value keeps its file wherever the copy goes.
A copy is one `{{ … }}` that reads a property, a member, or a list item and
changes nothing. The item may be selected any way an expression can select
it: a literal, computed, or negative index (`files[0]`, `files[index]`,
`files[-1]`), an index a function computes (`files[length(files) - 1]`), a
computed key (`dict[chosen]`, `dict[chosen].path`), the arm a condition picks
(`ok ? spec : other`, `file_exists(spec) ? spec : other`,
`ctx.repo_root != null ? spec : other`), either side of `||`
(`spec || absolute(other)`), or a leaf of a list or object the expression
builds (`[spec]`, `{a: spec}`). Each of these includes
`/work/repo/sub/mod.md` in the example above:

```md
---
prologue: "{{ spec }}"        # or a list item: prologue: ["{{ spec }}"]; epilogue alike
files: "{{ [spec] }}"
---
::map files "item => item"
::file {{ item }}
::end-map

::file ./child.md set.copy='{{ spec }}'
::file ./child.md set.copy='{{ files[length(files) - 1] }}'
::file ./child.md set='{ copy: "{{ spec }}", meta: { deep: "{{ spec }}" } }'
```

In the last three lines, `child.md` reads `absolute(copy)` and `::file {{ copy }}` as
the parent's file; the object form carries it at every depth (`meta.deep`), and
a `set.NAME=` given beside it for the same member wins. The same holds for the `value` of a dictionary entry
(`::map table` with `::file {{ i.value }}`), for filter and sort callbacks,
and for `as_markdown('::file {{ spec }}')` in the frontmatter. The reference
check and the pre-flight approval walk follow the same file. A value that
builds new text, such as `{{ spec + '' }}`, `"item => item + '.md'"`, or
`set.copy='{{ dirname(spec) }}/mod.md'`, is looked up as written from the
receiving document. A setter's value must be exactly the text its one
`{{ … }}` wrote: `set.copy='./{{ spec }}'` is built text too. The file a
setter hands on is the one the expression selected when the document's body
was interpolated, so the expression runs once and a setter that waits for an
earlier `::shell` command carries the file it selects after that command
runs. A setter's file reaches only the child it sets, and a
`key=value` setter or `--set` given for the same key still wins over it.

```mermaid
flowchart LR
    S["caller, document, or with: value<br/>spec=sub/mod.md"] --> B["selected file<br/>spelling: sub/mod.md<br/>identity: /work/repo/sub/mod.md"]
    B -->|"passed to a child or transclusion<br/>(unless set= replaces it or it is isolated)"| C["child's spec<br/>same spelling and identity"]
    B --> K{"consumer's path check<br/>admission and containment"}
    C --> K
    K -->|allowed| R["read /work/repo/sub/mod.md"]
    K -->|refused| E["error at the directive;<br/>nothing is read"]
```

The `::file-links` directive discovers document files and renders them as a
linked file tree. See [File Links](../inline/file-links.md) for syntax and
options.

`::file` and `::code` also accept HTTP(S) URLs when the target host is allowed
by compose remote policy:

```md
::file https://example.com/shared/intro.md
::code https://example.com/snippets/demo.rs
```

Remote URL reads are deny-all by default. In the CLI, allow hosts with
`--allow host=HOST`; cache remote artifacts with `--cache-root`; and control stale
behavior with `--remote-freshness`, `--remote-ttl`, and `--remote-refresh`.
See [Remote URL References](../topics/remote-url-references.md) for details.

To make this transclusion grammar more powerful, **Darkmatter** adds in _conditional_ logic and other parameters the allow you to fine tune the operations effect based on the state of Frontmatter, ENV variables or other context variables.

A condition is decided before the target is read, so an optional file needs
only one line. With `focus` unset, or naming a file that does not exist, the
inclusion is left out without an error or a warning:

```md
::file "{{ focus }}" when="focus && file_exists(focus)"
```

The same holds for an inclusion inside a `::block`, `::map`, or `::filter`
whose condition or item selection leaves it out. Shell approval is the
exception: before anything runs, Darkmatter still reads every child that
exists, behind a false condition too, so that its commands can be approved
up front. See
[Conditional Transclusion](../transclusion/block-transclusion.md#conditional-transclusion)
for the order of guards, empty targets, and the `condition/always-false`
warning, and [Approval vs Execution](../inline/preflight-checks.md#approval-vs-execution)
for what the approval walk reads.
