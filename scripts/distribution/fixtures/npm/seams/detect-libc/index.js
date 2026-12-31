// Test-only stand-in for the detect-libc dependency npm installs from the
// shrinkwrap; scripts/distribution/test_npm_package.py copies it into the
// package's node_modules. An empty or absent variable reads as null, as
// detect-libc reports an undetectable value.
const value = (name) => process.env[name] || null;

module.exports = {
  GLIBC: "glibc",
  MUSL: "musl",
  familySync: () => value("NPM_SEAM_LIBC_FAMILY"),
  versionSync: () => value("NPM_SEAM_LIBC_VERSION"),
  isNonGlibcLinuxSync: () => value("NPM_SEAM_LIBC_FAMILY") !== "glibc",
};
