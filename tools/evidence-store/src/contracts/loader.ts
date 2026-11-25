//! Re-export of the shared strict JSON loader, which moved to
//! `.github/lib/strict-json/` so CI actions can use it without depending on
//! this tool. Kept while this tool ships.

export * from "../../../../.github/lib/strict-json/loader.ts";
