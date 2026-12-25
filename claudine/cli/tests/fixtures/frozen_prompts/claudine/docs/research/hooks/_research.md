---
file: "{{ctx.repo_root}}/claudine/docs/research/hooks/{{seq.file}}"
# NOTE: `grant:` is not implemented yet. Run with `--yolo` so the provider can
# inspect local config examples under {{seq.user_dir}} when they exist.
grant:
    read:
        - "{{seq.user_dir}}"
agent: opencode
model: kimi-for-coding/k2p7
update: "{{file_exists(file) && !markdown_body_empty(file)}}"
initialize:
    - when: "!file_exists(file) || !frontmatter(file, 'last_updated') || date_delta(frontmatter(file, 'last_updated'), ctx.today, '14d')"
      then:
          - message: "The provider **{{seq.name}}** needs to update its research on **hooks**"
    - when: "file_exists(file) && frontmatter(file, 'last_updated') && !date_delta(frontmatter(file, 'last_updated'), ctx.today, '14d')"
      then:
          - stderr: "The provider **{{seq.name}}** has research for **hooks** that is current; skipping updates"
          - skip
success:
    - when: "frontmatter(file, 'last_updated') != ctx.today"
      then:
          - stderr: "The step reported success but <b>{{file}}</b> was not updated — <code>last_updated</code> is not {{ctx.today}}."
          - error: "research file was not updated"
    - when: "frontmatter(file, 'last_updated') == ctx.today"
      then:
          - info: "The **Hooks** research on **{{seq.name}}** completed successfully: {{ link(file) }}"
          - message: "🎉  the **Hooks** research on **{{seq.name}}** completed successfully"
failure:
    message: "💥 the Hooks research on **{{seq.name}}** failed to complete!"
    warn: "The Hooks research on **{{seq.name}}** failed to complete! (err: {{ err.message }})"
---
# Hooks Research on {{seq.name}}
