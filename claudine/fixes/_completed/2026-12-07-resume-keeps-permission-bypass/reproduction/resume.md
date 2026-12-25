---
agent: claude
model: haiku
yolo: true
timeout: 30s
failure:
    - when: "err.disposition == 'transient'"
      then:
          - info: "resuming the same session after {{ err.code }}"
          - resume: "You were interrupted by a timeout. Do not wait any longer. Write the number you chose to out.txt now and stop."
---
Choose a random 5-digit number and state it in your first reply, before using any tool. Then start `sleep 120` as a background shell command and wait for it to finish. After it finishes, write only that number to the file `out.txt` in the current directory, using the Write tool.
