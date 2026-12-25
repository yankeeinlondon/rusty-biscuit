---
agent: claude
model: haiku
yolo: true
timeout: 25s
failure:
    - info: "task failure: code={{ err.code }} disposition={{ err.disposition }}"
---
Start `sleep 120` as a background shell command and wait for it to finish. Then reply `ok`.
