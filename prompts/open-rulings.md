---
description: this prompt is responsible for checking whether open rulings exist in a spec and if they do then proxying onto the `close-rulings` prompt if there are.
$schema:
    spec: file(required;eager;match(**/*spec*.md)) -> the spec which is being evaluated
    open-rulings: string[]
    original-rulings: string[] -> the spec's `open-rulings` before this run cleared it; restored if the run fails
yolo: true
agent: claude
model: sonnet
initialize:
    - set:
        original-rulings: "{{ frontmatter(spec, 'open-rulings') }}"
    - delete_frontmatter: ["{{ spec }}", "open-rulings"]

blocked:
    - when: "!is_null(original-rulings)"
      then:
          - set_frontmatter: ["{{ spec }}", "open-rulings", "{{ original-rulings }}"]
          - warn: "Restored the original `open-rulings` in the `{{parent_dir(spec)}}` spec after the run was blocked"

failure:
    - when: "!is_null(original-rulings)"
      then:
          - set_frontmatter: ["{{ spec }}", "open-rulings", "{{ original-rulings }}"]
          - warn: "Restored the original `open-rulings` in the `{{parent_dir(spec)}}` spec after the run failed"

cancelled:
    - when: "!is_null(original-rulings)"
      then:
          - set_frontmatter: ["{{ spec }}", "open-rulings", "{{ original-rulings }}"]
          - warn: "Restored the original `open-rulings` in the `{{parent_dir(spec)}}` spec after the run was cancelled"

success:
    - set:
        open-rulings: "{{ frontmatter(spec, 'open-rulings') }}"
    - when: "is_array(open-rulings) && length(open-rulings) > 0"
      then:
          - info: "There _are_ open rulings in the `{{parent_dir(spec)}}` spec file which must be addressed:\n\n{{ as_unordered_list(open-rulings) }}"
          - message: "There are open rulings in the `{{parent_dir(spec)}}` spec file which must be addressed before planning\n\n{{ as_unordered_list(open-rulings) }}"
          - proxy: 
              target: "./_rulings/close-rulings.md"
              with:
                spec: "{{spec}}"
                open-rulings: "{{open-rulings}}"
      else:
          - when: "is_array(open-rulings)"
            then:
              - info: "The `{{parent_dir(spec)}}` spec has no open rulings and is ready for planning"
              - message: "The `{{parent_dir(spec)}}` spec has no open rulings and is ready for planning"
            else:
              - warn: "The `{{parent_dir(spec)}}` spec was evaluated for open rulings but the agent didn't set the `open-rulings`"
                retry: 1
---
Evaluate the spec {{spec}} to determine if it has open ruling in it or not.

If it **does** have open rulings then set the `open-rulings` property on the spec file as an array of the open rulings.

If it **does not** have open rulings then set the `open-rulings` to an empty array

> **Important:** you are not done until you have set the `open-rulings` property of the spec file ({{spec}})

::file ./_frontmatter_edits.md
