---
title: Lifecycle, Sequence, and Schema Guide
description: Start with the Claudine topics for running prompts and validating frontmatter.
last_updated: 2026-12-04
---

# Lifecycle, Sequence, and Schema Guide

Claudine runs prompts with frontmatter that describes their inputs, actions,
and execution order. Use these guides to build or update a prompt:

- [Composition lifecycle](./topics/flow-control/lifecycle.md) explains how to
  run actions when a prompt starts, succeeds, or fails.
- [Sequences](./topics/flow-control/sequences.md) explains how to order work,
  run independent steps concurrently, and pass results to later steps.
- [Schema support](./topics/schemas.md) explains how to validate prompt
  frontmatter and get diagnostics in your editor.
- [Shell command permissions](./topics/configuration/permissions/shell-commands.md)
  explains how to approve commands that use values produced at runtime.
