/**
 * Folders as collections, see unlimited/docs/folders-as-collections.md.
 *
 * A document stores its folder paths in its encrypted public metadata and is a
 * member of one collection per folder name on those paths.
 */

/** Name of the field in the document's `pubMagicMetadata`. */
export const folderPathsKey = "unlimitedFolderPaths";

export type FolderPath = string[];

const samePath = (a: FolderPath, b: FolderPath) =>
    a.length === b.length && a.every((name, i) => name === b[i]);

const startsWithPath = (path: FolderPath, prefix: FolderPath) =>
    path.length >= prefix.length &&
    samePath(path.slice(0, prefix.length), prefix);

const uniquePaths = (paths: FolderPath[]) =>
    paths.filter(
        (path, i) => paths.findIndex((other) => samePath(path, other)) === i,
    );

/** Read the stored field. Anything malformed counts as "no folder". */
export const readFolderPaths = (value: unknown): FolderPath[] =>
    Array.isArray(value)
        ? value.filter(
              (path): path is FolderPath =>
                  Array.isArray(path) &&
                  path.length > 0 &&
                  path.every((name) => typeof name === "string" && name !== ""),
          )
        : [];

/** One path per line, folder names separated by "/". */
export const parseFolderPaths = (text: string): FolderPath[] =>
    uniquePaths(
        text
            .split("\n")
            .map((line) =>
                line
                    .split("/")
                    .map((name) => name.trim())
                    .filter((name) => name !== ""),
            )
            .filter((path) => path.length > 0),
    );

export const formatFolderPath = (path: FolderPath) => path.join(" / ");

export const folderNames = (paths: FolderPath[]) => [...new Set(paths.flat())];

/** Move everything below `from` to `to`. */
export const moveFolder = (
    paths: FolderPath[],
    from: FolderPath,
    to: FolderPath,
): FolderPath[] =>
    uniquePaths(
        paths.map((path) =>
            startsWithPath(path, from)
                ? [...to, ...path.slice(from.length)]
                : path,
        ),
    );

export const isBelowFolder = (paths: FolderPath[], folder: FolderPath) =>
    paths.some((path) => startsWithPath(path, folder));

/** The sub-folders and documents shown when `folder` is open. */
export const folderContents = <T extends { folderPaths?: FolderPath[] }>(
    items: T[],
    folder: FolderPath,
) => {
    const subfolders = new Map<string, number>();
    const documents: T[] = [];
    for (const item of items) {
        const paths = item.folderPaths ?? [];
        const names = new Set<string>();
        for (const path of paths) {
            if (path.length > folder.length && startsWithPath(path, folder)) {
                names.add(path[folder.length]!);
            }
        }
        for (const name of names) {
            subfolders.set(name, (subfolders.get(name) ?? 0) + 1);
        }
        const isHere =
            folder.length === 0
                ? paths.length === 0
                : paths.some((path) => samePath(path, folder));
        if (isHere) documents.push(item);
    }
    return {
        subfolders: [...subfolders]
            .map(([name, count]) => ({ name, count }))
            .sort((a, b) => a.name.localeCompare(b.name)),
        documents,
    };
};

/**
 * The collections a document belongs to after its paths change. Collections
 * that were not derived from the old paths are kept.
 */
export const nextCollectionIDs = ({
    currentIDs,
    collectionName,
    oldPaths,
    newPaths,
    newFolderIDs,
}: {
    currentIDs: number[];
    /** Name of an own folder collection, undefined for any other. */
    collectionName: (id: number) => string | undefined;
    oldPaths: FolderPath[];
    newPaths: FolderPath[];
    newFolderIDs: number[];
}) => {
    const newNames = new Set(folderNames(newPaths));
    const dropped = new Set(
        folderNames(oldPaths).filter((name) => !newNames.has(name)),
    );
    const kept = currentIDs.filter((id) => {
        const name = collectionName(id);
        return name === undefined || !dropped.has(name);
    });
    return [...new Set([...kept, ...newFolderIDs])];
};
