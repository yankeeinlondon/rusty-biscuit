#!/usr/bin/env python3
"""Make a composed caller skill's local links resolve where it is installed.

`md compose` spells every local link it resolves from the repository root
(`area/docs/cli.md`), which is right inside this repository and wrong in
`~/.claude/skills/<skill>/`. Called by `_publish_use_skills` on the staged
copy of one skill, this rewrites each local link destination:

- a file the skill bundles becomes a relative link to the bundled copy. A
  skill file bundles its own source and, when its whole body is one
  `::file <ref>` line (a mirror), the page it transcludes;
- a non-Markdown file beside a mirrored page's source (such as a JSON schema
  the page links) is copied beside the mirror and linked there;
- any other file in the repository becomes a link to it on GitHub's `main`.

It then fails if any local link in the staged skill still does not resolve,
so a broken bundle is never installed.

Usage: skill_links.py REPO_ROOT SKILL_SOURCE_DIR STAGING_DIR
"""

import os
import re
import shutil
import sys

REPOSITORY_URL = "https://github.com/yankeeinlondon/rusty-biscuit"

# Link destinations: inline `](dest "title")`, reference definitions, and
# HTML `href`/`src` attributes. Group `dest` is the destination alone; only an
# inline destination in angle brackets may hold spaces.
DESTINATION = re.compile(
    r'(?P<anglelead>\]\(\s*<)(?P<angledest>[^<>\n]+)'
    r'|(?P<lead>\]\(\s*)(?P<dest>[^)\s<>]+)'
    r'|(?P<deflead>^\s{0,3}\[[^\]]+\]:\s*<?)(?P<defdest>[^\s>]+)'
    r'|(?P<attrlead>\b(?:href|src)=")(?P<attrdest>[^"]+)'
)
FENCE = re.compile(r'^\s*(```+|~~~+)')
MIRROR = re.compile(r'^::file\s+(\S+)(?:\s+[^\n]*)?$')
SCHEME = re.compile(r'^[a-z][a-z0-9+.-]*:', re.I)
SUFFIX = re.compile(r'(#.*|\?.*|:\d+(?:-\d+)?)$')


def body(text):
    """The text after a leading `---` frontmatter block."""
    if text.startswith('---\n'):
        end = text.find('\n---\n', 4)
        if end != -1:
            return text[end + 5:]
    return text


def is_local(dest):
    return not (SCHEME.match(dest) or dest.startswith(('#', '/', '~', '{{')))


def split_suffix(dest):
    match = SUFFIX.search(dest)
    return (dest[:match.start()], match.group(0)) if match else (dest, '')


def rewrite_text(text, rewrite):
    """Applies `rewrite(dest)` to every link destination outside code."""
    out, fence = [], None
    for line in text.splitlines(keepends=True):
        opened = FENCE.match(line)
        if fence:
            if opened and opened.group(1)[0] == fence[0] and len(opened.group(1)) >= len(fence):
                fence = None
            out.append(line)
            continue
        if opened:
            fence = opened.group(1)
            out.append(line)
            continue
        # Alternate prose and inline-code segments; only prose holds links.
        parts = re.split(r'(`+[^`]*`+)', line)
        for i in range(0, len(parts), 2):
            parts[i] = DESTINATION.sub(lambda m: replace(m, rewrite), parts[i])
        out.append(''.join(parts))
    return ''.join(out)


def replace(match, rewrite):
    for lead, dest in (('anglelead', 'angledest'), ('lead', 'dest'), ('deflead', 'defdest'), ('attrlead', 'attrdest')):
        if match.group(dest) is not None:
            return match.group(lead) + rewrite(match.group(dest))
    return match.group(0)


def main(repo_root, source_dir, staging):
    repo_root = os.path.realpath(repo_root)
    source_dir = os.path.realpath(source_dir)
    bundled = {}   # absolute repository path -> path inside the skill
    mirrors = {}   # absolute directory of a mirrored source -> its mirror's skill directory
    for directory, _, files in os.walk(source_dir):
        for name in files:
            source = os.path.join(directory, name)
            inside = os.path.relpath(source, source_dir)
            bundled[source] = inside
            if not name.endswith('.md'):
                continue
            with open(source, encoding='utf-8') as handle:
                mirrored = MIRROR.match(body(handle.read()).strip())
            if mirrored:
                target = os.path.realpath(os.path.join(directory, mirrored.group(1)))
                bundled.setdefault(target, inside)
                mirrors.setdefault(os.path.dirname(target), os.path.dirname(inside))

    def resolve(path, page_source):
        if path.startswith('&'):
            return os.path.realpath(os.path.join(repo_root, path[1:]))
        if not path.startswith(('./', '../')):
            candidate = os.path.realpath(os.path.join(repo_root, path))
            if os.path.exists(candidate):
                return candidate
        return os.path.realpath(os.path.join(os.path.dirname(page_source), path))

    def bundle_asset(target):
        destination_dir = mirrors.get(os.path.dirname(target))
        if destination_dir is None or target.endswith('.md') or not os.path.isfile(target):
            return None
        inside = os.path.join(destination_dir, os.path.basename(target))
        if os.path.exists(os.path.join(staging, inside)):
            sys.exit(f'skill_links: {inside} already exists in the skill; cannot bundle {target}')
        shutil.copyfile(target, os.path.join(staging, inside))
        bundled[target] = inside
        return inside

    for inside in sorted(v for v in set(bundled.values()) if v.endswith('.md')):
        page = os.path.join(staging, inside)
        page_source = os.path.join(source_dir, inside)

        def rewrite(dest):
            if not is_local(dest):
                return dest
            path, suffix = split_suffix(dest)
            if not path:
                return dest
            target = resolve(path, page_source)
            mapped = bundled.get(target) or bundle_asset(target)
            if mapped:
                return os.path.relpath(mapped, os.path.dirname(inside)).replace(os.sep, '/') + suffix
            if os.path.exists(target) and os.path.commonpath([target, repo_root]) == repo_root:
                kind = 'tree' if os.path.isdir(target) else 'blob'
                rel = os.path.relpath(target, repo_root).replace(os.sep, '/')
                return f'{REPOSITORY_URL}/{kind}/main/{rel}{suffix}'
            return dest

        with open(page, encoding='utf-8') as handle:
            text = handle.read()
        with open(page, 'w', encoding='utf-8', newline='') as handle:
            handle.write(rewrite_text(text, rewrite))

    broken = []
    for directory, _, files in os.walk(staging):
        for name in sorted(f for f in files if f.endswith('.md')):
            page = os.path.join(directory, name)

            def check(dest, page=page):
                path, _ = split_suffix(dest)
                if is_local(dest) and path and not os.path.exists(os.path.join(os.path.dirname(page), path)):
                    broken.append(f'{os.path.relpath(page, staging)}: {dest}')
                return dest

            with open(page, encoding='utf-8') as handle:
                rewrite_text(handle.read(), check)
    if broken:
        sys.exit('skill_links: local links that do not resolve in the published skill:\n  ' + '\n  '.join(broken))


if __name__ == '__main__':
    if len(sys.argv) != 4:
        sys.exit(__doc__)
    main(*sys.argv[1:])
