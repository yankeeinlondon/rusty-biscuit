# Wheel fixtures

`test_pypi_wheel.py` reads these files. Each one was produced once by the real
tools on 2026-11-23; the tests never run Docker, a compiler, or the network.
Every refusal case in the tests starts from one of these files and changes one
field.

| File | What it is |
| ---- | ---------- |
| `biscuit-hash-cli-aarch64-unknown-linux-gnu.tar.xz` | A release archive in the layout `inspect_archive.check_archive` accepts. Its `bh` is a real aarch64 ELF executable that links only `libc.so.6`. |
| `claudine-cli-aarch64-unknown-linux-gnu.tar.xz` | The same layout. Its `claudine` is a real aarch64 ELF executable that links `libasound.so.2`, as the shipping `claudine` does. |
| `biscuit-hash-cli-aarch64-apple-darwin.tar.xz` | The same layout. Its `bh` is a real thin arm64 Mach-O executable with a minimum macOS of 15.0. |
| `selection-biscuit-hash-cli.json`, `selection-claudine-cli.json` | Selections with `channels.uv` and `license` set, as `pypi_wheel.py build --selection` reads them. |
| `auditwheel-biscuit-hash-cli-aarch64-unknown-linux-gnu.json` | Unmodified `auditwheel 6.8.2 show --json` output for the intermediate `linux_aarch64` wheel built from the first archive: a compliant result, `manylinux_2_34_aarch64`, with an empty `external_libs`. |
| `auditwheel-claudine-cli-aarch64-unknown-linux-gnu.json` | The same output for the `claudine` wheel: `overall_tag` is `linux_aarch64` and `external_libs` names `libasound.so.2`. This is why `claudine-cli` keeps its `uv` channel disabled. |
| `inspect-biscuit-hash-cli-aarch64-apple-darwin.json` | Unmodified `inspect_archive.py archive --report` output for the macOS archive, the same report `build.sh` writes. |
| `make_fixture.py` | Builds an archive and selection around an executable. |

The auditwheel output contains no temporary paths: `wheel` is a filename, and
`external_libs` gives the library's path inside the build image. Nothing was
sanitized.

## How to regenerate the Linux fixtures

The fixtures were captured on an arm64 host, in the pinned Ubuntu 22.04 build
image with Python 3.10. The image's packages come from the Ubuntu archive, so a
later rebuild can produce slightly different executables.

```dockerfile
FROM ubuntu:22.04@sha256:076e7bf82319619f28dd0aa9c02ab34b055ad37100395b4f49a2ffba04fb5e11
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      python3-venv python3 gcc libc6-dev libasound2-dev patchelf binutils
RUN python3 -m venv /v && /v/bin/pip install auditwheel==6.8.2 packaging==25.0
```

Inside that container, with `scripts/distribution/` copied to `/scripts`, run:

```sh
printf '#include <stdio.h>\nint main(int argc, char **argv) { printf("bh %%d\\n", argc); return 0; }\n' > hello.c
printf '#include <stdio.h>\n#include <alsa/asoundlib.h>\nint main(void) { printf("claudine %%s\\n", snd_asoundlib_version()); return 0; }\n' > alsa.c
gcc -Os -s -o bh hello.c
gcc -Os -s -o claudine alsa.c -lasound
T=aarch64-unknown-linux-gnu
/v/bin/python /scripts/fixtures/wheel/make_fixture.py --binary bh --package biscuit-hash-cli --command bh --target $T --out fx
/v/bin/python /scripts/fixtures/wheel/make_fixture.py --binary claudine --package claudine-cli --command claudine --target $T --out fx
for pkg in biscuit-hash-cli claudine-cli; do
  /v/bin/python /scripts/pypi_wheel.py build --archive fx/$pkg-$T.tar.xz --selection fx/selection-$pkg.json \
    --target $T --out-dir out-$pkg --auditwheel /v/bin/auditwheel
  cp out-$pkg/audits/$T.json auditwheel-$pkg-$T.json
done
```

The first build exits 0 and the second exits 1 (refused). Either way, the
builder writes auditwheel's standard output unchanged as the audit file.

## How to regenerate the macOS fixtures

On an arm64 Mac, from `scripts/distribution/`:

```sh
printf '#include <stdio.h>\nint main(int argc, char **argv) { printf("bh %%d\\n", argc); return 0; }\n' > /tmp/hello.c
cc -Os -mmacosx-version-min=15.0 -o /tmp/bh /tmp/hello.c && strip /tmp/bh
python3 fixtures/wheel/make_fixture.py --binary /tmp/bh --package biscuit-hash-cli --command bh \
  --target aarch64-apple-darwin --out fixtures/wheel
python3 inspect_archive.py archive fixtures/wheel/biscuit-hash-cli-aarch64-apple-darwin.tar.xz \
  --package biscuit-hash-cli --command bh --target aarch64-apple-darwin --tag biscuit-hash-cli-v0.1.0 \
  --report fixtures/wheel/inspect-biscuit-hash-cli-aarch64-apple-darwin.json
```

The x86_64 variants the tests need are derived from these files in the test
itself: a synthetic x86_64 Mach-O header, the real ELF with its `e_machine`
changed, and the captured audit with `aarch64` replaced.
