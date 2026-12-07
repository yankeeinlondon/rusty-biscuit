---
description: This prompt is passed a specification file and the set of _open rulings_ which need to be closed. This prompts responsibility is to ensure that the human caller is brought interactively through the process of closing all of these issues.
yolo: true
interactive: true
agent: antigravity
model: gemini-4-neon-high
$schema:
    spec: file(required;eager)
    open-rulings: string[](required;eager)

success: 
    - set_frontmatter: ["{{ spec }}", "open-rulings", "{{ [] }}"]
---

The specification file `{{spec}}` has the following open rulings:

{{ as_unordered_list(open-rulings) }}

## Task

Your task is to bring the user through these rulings and close all of them.

- you must review each item one by one
- for each item be sure to provide context, useful examples, and a recommendation
    - include WHY you are recommending something as well as any assumptions you may have made in coming up with that recommendation
    - do not assume that the human has context of this repo
    - never use jargon; clear communication is essential

## Best Practices

- always start by reading the spec so you can contextualize everything
- the order in which the open rulings are _listed_ may not be the best order to _present_ to the user
- the user is a developer with technical knowledge but never assume that they have awareness of symbols from this project; you can talk about them when providing context but always explain what their intent and relative context is to the problem you're discussing

::file ../_frontmatter_edits.md
