/**
 * The first prototype stored folder paths on the document itself. They are only
 * read to take them over, see `legacy-folders.ts`.
 */
export const legacyFolderPathsKey = "unlimitedFolderPaths";

export const readFolderPaths = (value: unknown): string[][] =>
    Array.isArray(value)
        ? value.filter(
              (path): path is string[] =>
                  Array.isArray(path) &&
                  path.length > 0 &&
                  path.every((name) => typeof name === "string" && name !== ""),
          )
        : [];
