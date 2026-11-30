import { isMobile } from "$lib/core/platform";

/**
 * Whether an error means Android refused to change a file outside the Library, which "All files access" would allow.
 * The words come from `NO_ACCESS` in src-tauri/src/tags.rs.
 */
export const needsAllFiles = (error: unknown) => isMobile && String(error).includes("without All files access");
