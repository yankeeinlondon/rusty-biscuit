//! Re-export of the shared lossless JSON model, which moved to
//! `.github/lib/strict-json/` so CI actions can use it without depending on
//! this tool. Kept while this tool ships.

export * from "../../../../.github/lib/strict-json/json.ts";
