//! Shared between the probe Worker and `cli/free-cpu-check.ts`, which must not
//! import the Worker module into Node.

/** The one repository the probe Worker registers and grants. */
export const PROBE_REPOSITORY = "1000000001";
